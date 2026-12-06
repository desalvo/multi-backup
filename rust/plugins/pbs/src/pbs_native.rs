//! Native PBS B-In via the official Proxmox Backup Client reader, with
//! validated repository/snapshot/file, pinned TLS fingerprint (or CA),
//! authenticated age chunk publication and create-only OFFLINE raw restore.
//! No TLS bypass, no ignore-missing-signature, no deleting PBS snapshots.
//! Live PBS server and VM/CT rehydration are separately gated.
use multi_backup_core::chunk_store::{BackupKind,LogicalBackup,Store};
use serde::{Deserialize,Serialize};
use sha2::{Digest,Sha256};
use std::{cell::RefCell,fs,io::{self,Read},path::{Path,PathBuf},
          process::{Command,Stdio},rc::Rc};
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;

#[derive(Debug,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source{
    pub repository:String,pub snapshot:String,pub filename:String,
    #[serde(default)]pub namespace:Option<String>,
    pub password_file:PathBuf,
    #[serde(default)]pub tls_fingerprint:Option<String>,
    pub expected_bytes:u64,pub sha256:String
}
#[derive(Serialize)]
pub struct Receipt{
    pub provider:&'static str,pub id:String,pub snapshot:String,
    pub archive:String,pub bytes:u64,pub encrypted:bool,
    pub native_pbs_read_verified:bool,pub restored_to_new_guest:bool
}
fn safe(s:&str,max:usize,extra:&[u8])->bool{
    !s.is_empty()&&s.len()<=max&&!s.contains("..")&&
    s.bytes().all(|b|b.is_ascii_alphanumeric()||extra.contains(&b))
}
impl Source{
    pub fn load(path:&Path)->Result<Self>{
        let raw=zeroize::Zeroizing::new(multi_backup_core::protected_config::read_owner_only(path,16_384)?);
        let item:Self=serde_json::from_slice(&raw)?;
        item.validate()?;Ok(item)
    }
    fn validate(&self)->Result<()>{
        if !safe(&self.repository,255,b"@!_.:-")||
           !self.repository.contains('@')||!self.repository.contains(':')||
           !safe(&self.snapshot,180,b"/:-_")||
           self.snapshot.split('/').count()!=3||
           !self.snapshot.starts_with("vm/")||
           !safe(&self.filename,128,b"._-")||
           !self.filename.ends_with(".img.fidx")||
           self.expected_bytes==0||self.expected_bytes>1_099_511_627_776||
           self.sha256.len()!=64||
           !self.sha256.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f')){
            return Err("PBS requires exact VM snapshot, index filename, repo, SHA and bytes".into());
        }
        if let Some(ns)=&self.namespace{
            if !safe(ns,256,b"/_.-")||ns.split('/').any(|x|x.is_empty()||x=="."||x==".."){
                return Err("Invalid PBS namespace".into());
            }
        }
        let parts:Vec<_>=self.snapshot.split('/').collect();
        if parts[1].is_empty()||!parts[1].bytes().all(|b|b.is_ascii_digit())||
            parts[2].len()!=20||!parts[2].bytes().enumerate().all(|(i,b)|match i{
                4|7=>b==b'-',10=>b==b'T',13|16=>b==b':',19=>b==b'Z',_=>b.is_ascii_digit()}){
            return Err("PBS VM snapshot must identify exact numeric VM and UTC timestamp".into());
        }
        if let Some(fp)=&self.tls_fingerprint{
            if fp.split(':').count()!=32||fp.split(':').any(|p|p.len()!=2||!p.bytes().all(|b|b.is_ascii_hexdigit())){
                return Err("Invalid pinned PBS TLS fingerprint".into());
            }
        }
        if !self.password_file.is_absolute(){return Err("Use an absolute protected PBS credential path".into());}
        let secret=zeroize::Zeroizing::new(multi_backup_core::protected_config::read_owner_only(&self.password_file,4096)?);
        if secret.is_empty(){return Err("Empty PBS credential".into());}
        Ok(())
    }
    fn command(&self)->Command{
        let mut cmd=Command::new("/usr/bin/proxmox-backup-client");
        for secret in ["PBS_PASSWORD","PBS_PASSWORD_CMD","PBS_PASSWORD_FD",
                       "PBS_ENCRYPTION_PASSWORD","PBS_ENCRYPTION_PASSWORD_CMD",
                       "PBS_ENCRYPTION_PASSWORD_FILE","PBS_REPOSITORY",
                       "PBS_FINGERPRINT","PBS_NAMESPACE","ALL_PROXY","HTTPS_PROXY","HTTP_PROXY","all_proxy","https_proxy","http_proxy"]{
            cmd.env_remove(secret);
        }
        cmd.env("PBS_PASSWORD_FILE",&self.password_file);
        if let Some(fp)=&self.tls_fingerprint{cmd.env("PBS_FINGERPRINT",fp);}
        cmd
    }
    fn prove_snapshot_file(&self)->Result<()>{
        let mut cmd=self.command();
        cmd.args(["snapshot","files",&self.snapshot,"--repository",&self.repository,
                  "--output-format","json"]);
        if let Some(ns)=&self.namespace {cmd.args(["--ns",ns]);}
        let mut child=cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
        let mut bytes=Vec::new();
        let read=child.stdout.take().ok_or("PBS inventory pipe missing")?.take(2_097_153).read_to_end(&mut bytes);
        if read.is_err()||bytes.len()>2_097_152{
            let _=child.kill();let _=child.wait();
            return Err("PBS snapshot inventory exceeded bound or failed".into());
        }
        if !child.wait()?.success(){
            return Err("PBS snapshot file inventory was not authenticated".into());
        }
        let json:serde_json::Value=serde_json::from_slice(&bytes)?;
        let rows=json.as_array().ok_or("PBS file inventory response not an array")?;
        if rows.iter().filter(|r|r["filename"].as_str()==Some(&self.filename)).count()!=1{
            return Err("Requested PBS VM disk archive is missing from authenticated snapshot".into());
        }
        Ok(())
    }
}
struct Check{hash:Sha256,bytes:u64}
struct Reader<R:Read>{inner:R,proof:Rc<RefCell<Check>>,max:u64,progress:multi_backup_core::task_progress::Reporter}
impl<R:Read> Read for Reader<R>{
    fn read(&mut self,buffer:&mut [u8])->io::Result<usize>{
        let n=self.inner.read(buffer)?;
        let mut check=self.proof.borrow_mut();
        check.bytes=check.bytes.checked_add(n as u64)
            .ok_or_else(||io::Error::other("PBS raw restore overflow"))?;
        if check.bytes>self.max{return Err(io::Error::other("PBS raw source too large"));}
        check.hash.update(&buffer[..n]);self.progress.update(check.bytes);if n==0&&check.bytes==self.max{self.progress.finalizing();}Ok(n)
    }
}
pub fn backup(s:&Source,root:&Path,key:&Path,label:&str)->Result<Receipt>{
    backup_with_limits(s,root,key,label,&multi_backup_core::execution_policy::ExecutionLimits::default())
}
pub fn backup_with_limits(s:&Source,root:&Path,key:&Path,label:&str,
    limits:&multi_backup_core::execution_policy::ExecutionLimits)->Result<Receipt>{
    s.validate()?;limits.validate()?;limits.check_host()?;
    if label.is_empty()||label.len()>256{return Err("Invalid PBS backup label".into());}
    // Open/validate the destination before starting any remote transfer.
    let store=Store::open(root,key)?;
    s.prove_snapshot_file()?;
    let mut cmd=s.command();
    // The inventory exposes the .fidx suffix; the official restore CLI uses the archive name without it.
    let archive_name=s.filename.strip_suffix(".fidx").ok_or("Invalid PBS disk index name")?;
    cmd.args(["restore",&s.snapshot,archive_name,"-","--repository",&s.repository,"--crypt-mode","none"]);
    if let Some(ns)=&s.namespace{cmd.args(["--ns",ns]);}
    if let Some(n)=limits.max_transfer_bytes_per_sec{cmd.args(["--rate",&format!("{n}B")]);}
    let mut child=cmd.stdin(Stdio::null()).stdout(Stdio::piped())
        .stderr(Stdio::null()).spawn()?;
    let output=match child.stdout.take(){
        Some(output)=>output,None=>{let _=child.kill();let _=child.wait();return Err("PBS restore stream unavailable".into())}
    };
    let state=Rc::new(RefCell::new(Check{hash:Sha256::new(),bytes:0}));
    let check=Rc::clone(&state);
    let reader=Reader{inner:output,proof:state,max:s.expected_bytes,progress:multi_backup_core::task_progress::Reporter::new(multi_backup_core::task_progress::Phase::SourceTransfer,s.expected_bytes)};
    let mut reader=match multi_backup_core::execution_policy::ThrottledReader::new(reader,limits.clone()){
        Ok(r)=>r,Err(e)=>{let _=child.kill();let _=child.wait();return Err(e.into())}
    };
    let logical=format!("pbs/{}/{}",hex::encode(s.snapshot.as_bytes()),s.filename);
    let expected=s.sha256.clone();let bytes=s.expected_bytes;
    let snap=store.backup_stream(key,label,"",&logical,&mut reader,
        BackupKind::Full,None,||{
            if !child.wait().map_err(|_|"PBS client wait failed")?.success(){
                return Err("PBS native restore command failed".into());
            }
            let info=check.borrow();
            if info.bytes!=bytes||hex::encode(info.hash.clone().finalize())!=expected{
                return Err("PBS recovered disk differs from pinned SHA/length".into());
            }
            Ok(())
        });
    if snap.is_err(){let _=child.kill();let _=child.wait();}
    let snap=snap?;
    if !store.verify(key,&snap.id)?.healthy{
        return Err("PBS backup encryption or verification failed".into());
    }
    Ok(Receipt{provider:"pbs",id:snap.id,snapshot:s.snapshot.clone(),
        archive:s.filename.clone(),bytes,encrypted:true,
        native_pbs_read_verified:true,restored_to_new_guest:false})
}
pub fn restore_offline(root:&Path,key:&Path,id:&str,destination:&Path,rate:Option<u64>)->Result<Receipt>{
    multi_backup_core::execution_policy::StreamBudget::new(rate)?;
    if !destination.is_absolute()||fs::symlink_metadata(destination).is_ok(){
        return Err("PBS offline restore requires NEW absolute directory".into());
    }
    let store=Store::open(root,key)?;
    if !store.verify(key,id)?.healthy{return Err("PBS ciphertext integrity rejected".into());}
    let snap:LogicalBackup=store.load(key,id)?;
    if snap.kind!=BackupKind::Full||snap.parent_id.is_some()||
       !snap.top_namespace.is_empty()||snap.entries.len()!=1{
        return Err("PBS offline recovery requires one full image".into());
    }
    let entry=&snap.entries[0];
    let parts:Vec<_>=entry.path.split('/').collect();
    if parts.len()!=3||parts[0]!="pbs"||!parts[2].ends_with(".img.fidx"){
        return Err("Not a verified PBS VM disk image".into());
    }
    let source=String::from_utf8(hex::decode(parts[1])?)?;
    if store.restore_many_limited(key,id,&[],destination,rate)?!=1{return Err("PBS offline restore incomplete".into());}
    Ok(Receipt{provider:"pbs",id:id.into(),snapshot:source,
        archive:parts[2].into(),bytes:entry.bytes,encrypted:true,
        native_pbs_read_verified:false,restored_to_new_guest:false})
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn rejects_non_vm_and_unsafe_repository(){
        let s=Source{repository:"user@pbs!token@backup.example:datastore".into(),
            snapshot:"vm/100/2026-11-17T01:00:00Z".into(),
            filename:"drive-scsi0.img.fidx".into(),namespace:None,
            password_file:PathBuf::from("/not-existing"),tls_fingerprint:None,
            expected_bytes:4096,sha256:"a".repeat(64)};
        assert!(s.validate().is_err()); // Missing protected password file.
        let mut other=s;other.filename="../bad.img.fidx".into();
        assert!(other.validate().is_err());
        other.filename="root.pxar.didx".into();
        assert!(other.validate().is_err());
    }
}

#[derive(Debug,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArchiveConfig{
    pub repository:String,pub namespace:Option<String>,
    pub password_file:PathBuf,pub tls_fingerprint:String,
}
impl ArchiveConfig{
    pub fn load(path:&Path)->Result<Self>{
        let raw=zeroize::Zeroizing::new(multi_backup_core::protected_config::read_owner_only(path,16384)?);
        let c:Self=serde_json::from_slice(&raw)?;c.validate()?;Ok(c)
    }
    fn target(&self)->Result<&str>{
        let (auth,server)=self.repository.rsplit_once('@').ok_or("Explicit PBS identity required")?;
        if !auth.contains('@')||!safe(auth,200,b"@!_.-")||!safe(server,255,b"_.:-")||
           !server.contains(':')||server.starts_with('-'){
            return Err("Invalid explicit PBS repository principal and server/datastore".into());
        }
        Ok(server)
    }
    fn validate(&self)->Result<()>{
        self.target()?;
        if self.tls_fingerprint.split(':').count()!=32||
            self.tls_fingerprint.split(':').any(|p|p.len()!=2||!p.bytes().all(|b|b.is_ascii_hexdigit())){
            return Err("PBS archive requires independently pinned TLS fingerprint".into());
        }
        if self.namespace.as_ref().is_some_and(|n|!safe(n,256,b"/_.-")||n.split('/').any(|p|p.is_empty()||p==".")){
            return Err("Invalid PBS namespace".into());
        }
        if !self.password_file.is_absolute(){return Err("Use an absolute protected PBS credential path".into());}
        let secret=zeroize::Zeroizing::new(multi_backup_core::protected_config::read_owner_only(&self.password_file,4096)?);
        if secret.is_empty(){return Err("Empty PBS credential".into());}
        Ok(())
    }
    fn command(&self,arguments:&[&str],rate:Option<u64>)->Command{
        let mut c=Command::new("/usr/bin/proxmox-backup-client");
        for name in ["PBS_PASSWORD","PBS_PASSWORD_CMD","PBS_PASSWORD_FD","PBS_ENCRYPTION_PASSWORD",
            "PBS_ENCRYPTION_PASSWORD_CMD","PBS_ENCRYPTION_PASSWORD_FILE","PBS_REPOSITORY",
            "PBS_FINGERPRINT","PBS_NAMESPACE","ALL_PROXY","HTTPS_PROXY","HTTP_PROXY","all_proxy","https_proxy","http_proxy"]{
            c.env_remove(name);
        }
        c.env("PBS_PASSWORD_FILE",&self.password_file).env("PBS_FINGERPRINT",&self.tls_fingerprint)
            .args(arguments).args(["--repository",&self.repository]);
        if let Some(ns)=&self.namespace{c.args(["--ns",ns]);}
        if let Some(n)=rate{c.args(["--rate",&format!("{n}B")]);}
        c
    }
}
const MAX_ARCHIVE:u64=110*1024*1024*1024;
#[derive(Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArchivePin{
    pub server_datastore:String,pub namespace:Option<String>,pub tls_fingerprint:String,
    pub snapshot:String,pub bytes:u64,pub padded_bytes:u64,pub sha256:String,pub members:usize,
}
impl ArchivePin{
    pub fn load(path:&Path)->Result<Self>{
        let raw=zeroize::Zeroizing::new(multi_backup_core::protected_config::read_owner_only(path,16384)?);
        let p:Self=serde_json::from_slice(&raw)?;p.validate()?;Ok(p)
    }
    fn validate(&self)->Result<()>{
        let parts:Vec<_>=self.snapshot.split('/').collect();
        if parts.len()!=3||parts[0]!="host"||parts[1].len()!=35||!parts[1].starts_with("mb-")||
            !parts[1][3..].bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))||
            parts[2].len()!=20||!parts[2].bytes().enumerate().all(|(i,b)|match i{4|7=>b==b'-',10=>b==b'T',13|16=>b==b':',19=>b==b'Z',_=>b.is_ascii_digit()})||
            self.bytes==0||self.bytes>MAX_ARCHIVE||self.padded_bytes<self.bytes||
            self.padded_bytes-self.bytes>4095||self.padded_bytes%4096!=0||
            self.sha256.len()!=64||!self.sha256.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f')){
            return Err("Invalid pinned PBS ciphertext archive receipt".into());
        }Ok(())
    }
}
fn check_receipt(c:&ArchiveConfig,pin:&ArchivePin)->Result<()>{
    c.validate()?;pin.validate()?;
    if c.target()?!=pin.server_datastore||c.namespace!=pin.namespace||
        !c.tls_fingerprint.eq_ignore_ascii_case(&pin.tls_fingerprint){
        return Err("PBS restore connection differs from pinned archive location".into());
    }Ok(())
}
fn download_archive(c:&ArchiveConfig,pin:&ArchivePin,dest:&Path,limits:&multi_backup_core::execution_policy::ExecutionLimits)->Result<()>{
    use std::io::Write;
    check_receipt(c,pin)?;limits.check_host()?;
    let out=c.command(&["snapshot","files",&pin.snapshot,"--output-format","json"],None)
        .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).output()?;
    if !out.status.success()||out.stdout.len()>2_097_152{return Err("PBS snapshot inventory failed".into());}
    let list:Vec<serde_json::Value>=serde_json::from_slice(&out.stdout)?;
    if list.iter().filter(|x|x["filename"]=="mb-ciphertext.img.fidx").count()!=1{
        return Err("PBS archive index missing from pinned snapshot".into());
    }
    let mut child=c.command(&["restore",&pin.snapshot,"mb-ciphertext.img","-","--crypt-mode","none"],limits.max_transfer_bytes_per_sec)
        .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
    let result=(||->Result<()>{
        let mut input=multi_backup_core::execution_policy::ThrottledReader::new(child.stdout.take().ok_or("PBS readback pipe missing")?,limits.clone())?;
        let mut f=fs::OpenOptions::new().write(true).create_new(true).open(dest)?;
        let mut buf=[0u8;65536];let mut bytes=0u64;let mut h=Sha256::new();
        loop{
            let n=input.read(&mut buf)?;if n==0{break;}
            let end=bytes.checked_add(n as u64).ok_or("PBS readback overflow")?;
            if end>pin.padded_bytes{return Err("PBS readback exceeded pinned size".into());}
            let payload=pin.bytes.saturating_sub(bytes).min(n as u64) as usize;
            f.write_all(&buf[..payload])?;h.update(&buf[..payload]);
            if buf[payload..n].iter().any(|b|*b!=0){return Err("Invalid PBS image padding".into());}
            bytes=end;
        }
        f.sync_all()?;
        if bytes!=pin.padded_bytes||hex::encode(h.finalize())!=pin.sha256{return Err("PBS ciphertext readback mismatch".into());}Ok(())
    })();
    if result.is_err(){let _=child.kill();}
    let status=child.wait()?;result?;
    if !status.success(){return Err("PBS native restore failed".into());}Ok(())
}
pub fn backup_archive(c:&ArchiveConfig,recovery:&ArchiveConfig,source:&Path,recipient:&str,key:&Path,
    confirm:&str,limits:&multi_backup_core::execution_policy::ExecutionLimits)->Result<ArchivePin>{
    use rand::RngCore;
    use multi_backup_core::archive;
    c.validate()?;recovery.validate()?;limits.check_host()?;
    if c.target()?!=recovery.target()?||c.namespace!=recovery.namespace||
        !c.tls_fingerprint.eq_ignore_ascii_case(&recovery.tls_fingerprint)||
        c.repository==recovery.repository||
        c.password_file.canonicalize()?==recovery.password_file.canonicalize()?||
        confirm!=format!("NEW-PBS-ARCHIVE:{}:{}",c.target()?,c.namespace.as_deref().unwrap_or("/")){
        return Err("PBS output needs distinct writer/recovery principals, matching location and exact confirmation".into());
    }
    if !fs::symlink_metadata(source)?.file_type().is_dir(){return Err("Expected ordinary source directory".into());}
    let source=source.canonicalize()?;let key=key.canonicalize()?;
    for p in [&key,&c.password_file.canonicalize()?,&recovery.password_file.canonicalize()?]{
        if p.starts_with(&source){return Err("Credential must not be in backup source".into());}
    }
    let tmp=tempfile::tempdir()?;
    if tmp.path().canonicalize()?.starts_with(&source){return Err("Ciphertext staging must be outside source".into());}
    let file=tmp.path().join("archive.tar.gz.age");
    let members=archive::create(&source,&file,recipient,"multi-backup/pbs-archive")?;
    if archive::verify(&file,&key)?!=members{return Err("Local age archive verification failed".into());}
    let bytes=fs::metadata(&file)?.len();
    if bytes==0||bytes>MAX_ARCHIVE{return Err("PBS archive exceeds bounded size".into());}
    let mut hash=Sha256::new();io::copy(&mut fs::File::open(&file)?,&mut hash)?;
    let padded=(bytes+4095)/4096*4096;
    let f=fs::OpenOptions::new().write(true).open(&file)?;f.set_len(padded)?;f.sync_all()?;drop(f);
    let mut nonce=[0u8;16];rand::rngs::OsRng.fill_bytes(&mut nonce);
    let group=format!("mb-{}",hex::encode(nonce));
    let epoch=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_secs().to_string();
    let date=Command::new("date").args(["-u","-d",&format!("@{epoch}"),"+%Y-%m-%dT%H:%M:%SZ"])
        .stdin(Stdio::null()).stderr(Stdio::null()).output()?;
    if !date.status.success(){return Err("PBS archive output requires Linux GNU date".into());}
    let timestamp=String::from_utf8(date.stdout)?.trim().to_owned();
    let pin=ArchivePin{server_datastore:c.target()?.into(),namespace:c.namespace.clone(),tls_fingerprint:c.tls_fingerprint.clone(),
        snapshot:format!("host/{group}/{timestamp}"),bytes,padded_bytes:padded,sha256:hex::encode(hash.finalize()),members};
    pin.validate()?;
    let spec=format!("mb-ciphertext.img:{}",file.to_str().ok_or("Non-UTF8 ciphertext path")?);
    let status=c.command(&["backup",&spec,"--backup-type","host","--backup-id",&group,"--backup-time",&epoch,
        "--crypt-mode","none"],limits.max_transfer_bytes_per_sec)
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status()?;
    if !status.success(){return Err("PBS native backup failed; inspect possible partial new group".into());}
    let back=tmp.path().join("readback.tar.gz.age");download_archive(recovery,&pin,&back,limits)?;
    if archive::verify(&back,&key)?!=members{return Err("Independent PBS age readback failed".into());}
    Ok(pin)
}
pub fn restore_archive(c:&ArchiveConfig,pin:&ArchivePin,key:&Path,dest:&Path,
    limits:&multi_backup_core::execution_policy::ExecutionLimits)->Result<usize>{
    if !dest.is_absolute()||fs::symlink_metadata(dest).is_ok(){return Err("PBS archive restore requires NEW absolute directory".into());}
    let tmp=tempfile::tempdir()?;let file=tmp.path().join("archive.tar.gz.age");
    download_archive(c,pin,&file,limits)?;
    if multi_backup_core::archive::verify(&file,key)?!=pin.members{return Err("PBS age verification failed".into());}
    let members=multi_backup_core::archive::extract(&file,key,dest)?.len();
    if members!=pin.members{return Err("PBS archive member count mismatch".into());}Ok(members)
}
#[cfg(test)]
mod archive_tests{
    use super::*;
    #[test]fn reject_bad_pin_and_connection(){
        let mut pin=ArchivePin{server_datastore:"pbs.example:store".into(),namespace:None,tls_fingerprint:"00:".repeat(31)+"00",
            snapshot:"host/mb-0123456789abcdef0123456789abcdef/2026-12-03T08:00:00Z".into(),bytes:123,padded_bytes:4096,
            sha256:"a".repeat(64),members:1};
        assert!(pin.validate().is_ok());
        pin.padded_bytes=8192;assert!(pin.validate().is_err());
        pin.padded_bytes=4096;pin.snapshot="vm/100/2026-12-03T08:00:00Z".into();assert!(pin.validate().is_err());
    }
}
