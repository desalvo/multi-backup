//! Ceph RBD snapshot B-In and NEW-image R-Out. No shell, mapping or overwrite.
//! Consistency of a running VM is *not* guaranteed by a storage snapshot.
use crate::chunk_store::{BackupKind,LogicalBackup,Store};
use serde::{Deserialize,Serialize};
use sha2::{Digest,Sha256};
use std::{cell::RefCell,io::{Read,Write},path::Path,process::{Command,Stdio},rc::Rc};

type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[derive(Debug,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Snapshot{
    pub pool:String,pub image:String,pub snapshot:String,
    pub snapshot_id:u64,pub bytes:u64,pub sha256:String
}
#[derive(Debug,Serialize)]
pub struct Receipt{
    pub provider:&'static str,pub backup_id:String,pub bytes:u64,
    pub sha256:String,pub created_new_image:bool,
    pub encrypted:bool,pub guest_consistency_certified:bool
}
fn safe(s:&str)->bool{
    !s.is_empty()&&s.len()<=128&&s.as_bytes()[0].is_ascii_alphanumeric()&&
    !s.contains("..")&&s.bytes().all(|b|
        b.is_ascii_alphanumeric()||matches!(b,b'.'|b'_'|b'-'))
}
fn sha(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))}
impl Snapshot{
    pub fn load(path:&Path)->Result<Self>{
        let buf=zeroize::Zeroizing::new(crate::protected_config::read_owner_only(path,16_384)?);
        let s:Self=serde_json::from_slice(&buf)?;
        s.validate()?;
        Ok(s)
    }
    fn validate(&self)->Result<()>{
        if !safe(&self.pool)||!safe(&self.image)||!safe(&self.snapshot)||
           self.snapshot_id==0||self.bytes==0||self.bytes>1_099_511_627_776||
           !sha(&self.sha256){
            return Err("RBD snapshot requires pool/image/snapshot name, pinned numeric ID, size and SHA256".into());
        }
        Ok(())
    }
    fn path(&self)->String{format!("{}/{}@{}",self.pool,self.image,self.snapshot)}
}
/// Explicit, owner-provisioned Ceph authority. Never inherit CEPH_ARGS or
/// use the ambient admin keyring in the signed task path.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CephAccess{
    pub fsid:String,pub client:String,pub conf:std::path::PathBuf,pub keyring:std::path::PathBuf,pub role:String
}
impl CephAccess{
    pub fn load(path:&Path)->Result<Self>{
        let raw=zeroize::Zeroizing::new(crate::protected_config::read_owner_only(path,16384)?);
        let access:Self=serde_json::from_slice(&raw)?;access.validate()?;Ok(access)
    }
    fn validate(&self)->Result<()>{
        if self.fsid.len()!=36||!self.fsid.bytes().enumerate().all(|(i,b)|if [8,13,18,23].contains(&i){b==b'-'}else{b.is_ascii_digit()||matches!(b,b'a'..=b'f')})||
           !self.client.strip_prefix("client.").is_some_and(|s|safe(s)&&s!="admin")||
           !matches!(self.role.as_str(),"snapshot-read"|"archive-write"|"archive-read"|"restore-write")||
           !self.conf.is_absolute()||!self.keyring.is_absolute()||self.conf==self.keyring{
            return Err("Invalid scoped Ceph authority".into());
        }
        let conf=zeroize::Zeroizing::new(crate::protected_config::read_owner_only(&self.conf,65536)?);
        let key=zeroize::Zeroizing::new(crate::protected_config::read_owner_only(&self.keyring,65536)?);
        if conf.is_empty()||key.is_empty(){return Err("Missing explicit Ceph configuration/keyring".into());}
        Ok(())
    }
    fn require(&self,role:&str)->Result<()>{
        self.validate()?;
        if self.role!=role{return Err("Ceph credential role mismatch".into());}
        if cluster_fsid(Some(self))?!=self.fsid{return Err("Ceph cluster FSID mismatch".into());}Ok(())
    }
}
fn ceph_command(tool:&str,access:Option<&CephAccess>)->Result<Command>{
    if let Some(p)=access{
        p.validate()?;
        let mut c=Command::new(match tool{"rbd"=>"/usr/bin/rbd","ceph"=>"/usr/bin/ceph",_=>return Err("Unknown Ceph tool".into())});
        c.env_clear().env("PATH","/usr/bin:/bin").env("LC_ALL","C").env("HOME","/nonexistent")
            .arg("--conf").arg(&p.conf).args(["--name",&p.client,"--keyring"]).arg(&p.keyring)
            .args(["--ms-mon-client-mode=secure","--ms-client-mode=secure"]);
        Ok(c)
    }else{Ok(Command::new(tool))}
}
fn bounded_output(mut c:Command,cap:u64)->Result<Vec<u8>>{
    let mut child=c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
    let mut data=Vec::new();
    let result=child.stdout.take().ok_or("Missing Ceph response")?.take(cap+1).read_to_end(&mut data);
    if result.is_err()||data.len() as u64>cap{let _=child.kill();}
    let status=child.wait()?;result?;
    if !status.success()||data.len() as u64>cap{return Err("Ceph preflight refused or oversized".into());}
    Ok(data)
}
fn output(args:&[&str],access:Option<&CephAccess>)->Result<Vec<u8>>{
    let mut c=ceph_command("rbd",access)?;c.args(args);bounded_output(c,1_048_576)
}
fn pinned(s:&Snapshot,access:Option<&CephAccess>)->Result<()>{
    if let Some(p)=access{p.require("snapshot-read")?;}
    let image=format!("{}/{}",s.pool,s.image);
    let raw=output(&["snap","ls","--format","json",&image],access)?;
    let value:serde_json::Value=serde_json::from_slice(&raw)?;
    let snaps=value.as_array().ok_or("RBD snapshot API was not an array")?;
    if snaps.iter().filter(|x|
        x["id"].as_u64()==Some(s.snapshot_id)&&
        x["name"].as_str()==Some(s.snapshot.as_str())).count()!=1{
        return Err("RBD immutable snapshot ID changed or missing".into());
    }
    Ok(())
}
struct State{sha:Sha256,bytes:u64}
struct Checked<R:Read>{inner:R,state:Rc<RefCell<State>>,limit:u64}
impl<R:Read> Read for Checked<R>{
    fn read(&mut self,buf:&mut [u8])->std::io::Result<usize>{
        let n=self.inner.read(buf)?;
        let mut s=self.state.borrow_mut();
        s.bytes=s.bytes.checked_add(n as u64)
            .ok_or_else(||std::io::Error::other("RBD source overflow"))?;
        if s.bytes>self.limit{return Err(std::io::Error::other("RBD exceeded pinned size"));}
        s.sha.update(&buf[..n]);Ok(n)
    }
}
pub fn backup(s:&Snapshot,root:&Path,key:&Path,label:&str)->Result<Receipt>{
    backup_impl(s,root,key,label,None)
}
pub fn backup_scoped(s:&Snapshot,root:&Path,key:&Path,label:&str,access:&CephAccess)->Result<Receipt>{
    access.require("snapshot-read")?;backup_impl(s,root,key,label,Some(access))
}
fn backup_impl(s:&Snapshot,root:&Path,key:&Path,label:&str,access:Option<&CephAccess>)->Result<Receipt>{
    s.validate()?;pinned(s,access)?;
    if label.trim().is_empty()||label.len()>256{return Err("Invalid RBD backup label".into());}
    let store=Store::open(root,key)?;
    let source=s.path();
    let mut child=ceph_command("rbd",access)?.args(["export","--no-progress",&source,"-"])
        .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
    let pipe=child.stdout.take().ok_or("RBD export pipe missing")?;
    let state=Rc::new(RefCell::new(State{sha:Sha256::new(),bytes:0}));
    let result_state=Rc::clone(&state);
    let mut reader=Checked{inner:pipe,state,limit:s.bytes};
    let length=s.bytes;let expected=s.sha256.clone();
    let logical=format!("rbd/{}/{}/{}.raw",s.pool,s.image,s.snapshot);
    let result=store.backup_stream(key,label,"",&logical,&mut reader,BackupKind::Full,None,||{
        if !child.wait().map_err(|_|"RBD child wait failed")?.success(){
            return Err("RBD export returned failure".into());
        }
        pinned(s,access).map_err(|_|"RBD snapshot identity changed before publication")?;
        let check=result_state.borrow();
        if check.bytes!=length||hex::encode(check.sha.clone().finalize())!=expected{
            return Err("RBD source differs from independently pinned SHA256 or length".into());
        }
        Ok(())
    });
    if result.is_err(){let _=child.kill();let _=child.wait();}
    let snap=result?;
    pinned(s,access)?;
    if !store.verify(key,&snap.id)?.healthy{
        return Err("Encrypted RBD backup failed verification".into());
    }
    Ok(Receipt{provider:"rbd",backup_id:snap.id,bytes:s.bytes,
        sha256:s.sha256.clone(),created_new_image:false,encrypted:true,
        guest_consistency_certified:false})
}
pub fn restore_new(root:&Path,key:&Path,id:&str,pool:&str,image:&str,confirm:&str)->Result<Receipt>{
    restore_new_impl(root,key,id,pool,image,confirm,None)
}
pub fn restore_new_scoped(root:&Path,key:&Path,id:&str,pool:&str,image:&str,confirm:&str,access:&CephAccess)->Result<Receipt>{
    access.require("restore-write")?;
    if confirm!=format!("NEW-RBD:{}:{pool}/{image}",access.fsid){return Err("Exact FSID/new image confirmation required".into());}
    restore_new_impl(root,key,id,pool,image,&format!("{pool}/{image}"),Some(access))
}
fn restore_new_impl(root:&Path,key:&Path,id:&str,pool:&str,image:&str,confirm:&str,access:Option<&CephAccess>)->Result<Receipt>{
    if !safe(pool)||!safe(image)||confirm!=format!("{pool}/{image}"){
        return Err("RBD restore requires explicit confirmation of NEW pool/image".into());
    }
    let store=Store::open(root,key)?;
    if !store.verify(key,id)?.healthy{return Err("Corrupt encrypted RBD backup".into());}
    let snap:LogicalBackup=store.load(key,id)?;
    if snap.kind!=BackupKind::Full||snap.parent_id.is_some()||
       !snap.top_namespace.is_empty()||snap.entries.len()!=1 {
        return Err("RBD restore requires one standalone full image".into());
    }
    let entry=&snap.entries[0];
    if !entry.path.starts_with("rbd/")||!entry.path.ends_with(".raw")||
       entry.path.split('/').count()!=4||entry.bytes==0{
        return Err("Backup is not a valid native RBD image".into());
    }
    let existing:Vec<String>=serde_json::from_slice(
        &output(&["ls","--pool",pool,"--format","json"],access)?)?;
    if existing.iter().any(|s|s==image){
        return Err("RBD target image exists: never overwrite".into());
    }
    let target=format!("{pool}/{image}");
    if let Some(p)=access{p.require("restore-write")?;}
    let mut writer=ceph_command("rbd",access)?.args(["import","--image-format","2","-",&target])
        .stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
    let mut stdin=writer.stdin.take().ok_or("RBD new image import pipe missing")?;
    let transferred=(||->Result<(u64,String)>{
        let mut hash=Sha256::new();let mut bytes=0u64;
        for chunk in &entry.chunks{
            let data=zeroize::Zeroizing::new(store.read_chunk_ref(key,chunk)?);
            stdin.write_all(data.as_slice())?;
            hash.update(data.as_slice());
            bytes=bytes.checked_add(data.len() as u64).ok_or("RBD restore overflow")?;
        }
        stdin.flush()?;drop(stdin);
        if bytes!=entry.bytes{return Err("RBD restore size mismatch".into());}
        Ok((bytes,hex::encode(hash.finalize())))
    })();
    if transferred.is_err(){let _=writer.kill();let _=writer.wait();}
    let (length,digest)=transferred?;
    if !writer.wait()?.success(){
        return Err("RBD import failed; operator must inspect the possibly partial NEW image".into());
    }
    if let Some(p)=access{p.require("restore-write")?;}
    let mut reader=ceph_command("rbd",access)?.args(["export","--no-progress",&target,"-"])
        .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
    let verified=match reader.stdout.take(){
        Some(source)=>crate::https_object::pinned_copy(source,std::io::sink(),length,&digest),
        None=>Err("RBD remote readback missing".into())
    };
    if verified.is_err(){let _=reader.kill();}
    let status=reader.wait()?;verified?;
    if !status.success(){return Err("RBD NEW image failed independent readback integrity".into());}
    if let Some(p)=access{p.require("restore-write")?;}
    Ok(Receipt{provider:"rbd",backup_id:id.into(),bytes:length,
        sha256:digest,created_new_image:true,encrypted:true,guest_consistency_certified:false})
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn scoped_ceph_rejects_admin_and_wrong_roles(){
        let p=CephAccess{fsid:"01234567-89ab-cdef-0123-456789abcdef".into(),client:"client.admin".into(),conf:"/none/conf".into(),keyring:"/none/keyring".into(),role:"snapshot-read".into()};
        assert!(p.validate().is_err());
    }
    #[test]fn reject_unpinned_and_cross_target(){
        assert!(safe("data-pool"));assert!(!safe("../data"));assert!(!sha(&"A".repeat(64)));
        let p=Snapshot{pool:"rbd".into(),image:"disk".into(),snapshot:"s1".into(),
            snapshot_id:0,bytes:1024,sha256:"a".repeat(64)};
        assert!(p.validate().is_err());
        assert!(restore_new(Path::new("/none"),Path::new("/none"),"id",
            "pool","image","wrong").is_err());
    }
}

#[derive(Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArchivePin{
    pub pool:String,pub image:String,pub image_id:String,pub fsid:String,
    pub bytes:u64,pub image_bytes:u64,pub sha256:String,pub members:usize,
}
const ARCHIVE_MAX:u64=110*1024*1024*1024;
impl ArchivePin{
    pub fn load(path:&Path)->Result<Self>{
        let raw=zeroize::Zeroizing::new(crate::protected_config::read_owner_only(path,16384)?);
        let pin:Self=serde_json::from_slice(&raw)?;pin.validate()?;Ok(pin)
    }
    fn validate(&self)->Result<()>{
        if !safe(&self.pool)||!safe(&self.image)||!safe(&self.image_id)||!safe(&self.fsid)||
            !sha(&self.sha256)||self.bytes==0||self.bytes>ARCHIVE_MAX||
            self.image_bytes<self.bytes||self.image_bytes-self.bytes>4095{
            return Err("Invalid independently pinned RBD archive receipt".into());
        }Ok(())
    }
}
fn cluster_fsid(access:Option<&CephAccess>)->Result<String>{
    let mut cmd=ceph_command("ceph",access)?;cmd.arg("fsid");
    let id=String::from_utf8(bounded_output(cmd,128)?)?.trim().to_owned();
    if id.len()!=36||!safe(&id){return Err("Invalid Ceph cluster FSID".into());}Ok(id)
}
fn image_info(pool:&str,image:&str,access:Option<&CephAccess>)->Result<(String,u64)>{
    let raw=output(&["info","--format","json",&format!("{pool}/{image}")],access)?;
    let v:serde_json::Value=serde_json::from_slice(&raw)?;
    let id=v["id"].as_str().filter(|s|safe(s)).ok_or("Missing immutable RBD image ID")?;
    let size=v["size"].as_u64().ok_or("Missing RBD image size")?;
    Ok((id.into(),size))
}
fn check_archive_pin(pin:&ArchivePin,access:Option<&CephAccess>)->Result<()>{
    pin.validate()?;
    if cluster_fsid(access)?!=pin.fsid||image_info(&pin.pool,&pin.image,access)?!=(pin.image_id.clone(),pin.image_bytes){
        return Err("RBD cluster/image identity changed".into());
    }Ok(())
}
fn download_archive(pin:&ArchivePin,dest:&Path,limits:&crate::execution_policy::ExecutionLimits,access:Option<&CephAccess>)->Result<()>{
    use crate::execution_policy::ThrottledReader;
    check_archive_pin(pin,access)?;
    let mut child=ceph_command("rbd",access)?.args(["export","--no-progress",&format!("{}/{}",pin.pool,pin.image),"-"])
        .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
    let result=(||->Result<()>{
        let mut reader=ThrottledReader::new(child.stdout.take().ok_or("RBD archive export pipe unavailable")?,limits.clone())?;
        let mut f=std::fs::OpenOptions::new().write(true).create_new(true).open(dest)?;
        let mut h=Sha256::new();let mut b=[0u8;65536];let mut count=0u64;
        loop{
            let n=reader.read(&mut b)?;if n==0{break;}
            let end=count.checked_add(n as u64).ok_or("RBD archive length overflow")?;
            if end>pin.image_bytes{return Err("RBD archive exceeded pinned size".into());}
            let payload=pin.bytes.saturating_sub(count).min(n as u64) as usize;
            f.write_all(&b[..payload])?;h.update(&b[..payload]);
            if b[payload..n].iter().any(|x|*x!=0){return Err("Unexpected RBD archive padding".into());}
            count=end;
        }
        f.sync_all()?;
        if count!=pin.image_bytes||hex::encode(h.finalize())!=pin.sha256{return Err("RBD archive ciphertext hash or length mismatch".into());}
        Ok(())
    })();
    if result.is_err(){let _=child.kill();}
    let status=child.wait()?;result?;
    if !status.success(){return Err("RBD archive export failed".into());}
    check_archive_pin(pin,access)
}
/// Separate ciphertext archive image, not a restored guest disk. Never
/// imports over an existing image. A failed new image is left for inspection.
pub fn backup_archive(source:&Path,pool:&str,image:&str,fsid:&str,confirm:&str,
    recipient:&str,key:&Path,limits:&crate::execution_policy::ExecutionLimits)->Result<ArchivePin>{
    backup_archive_impl(source,pool,image,fsid,confirm,recipient,key,limits,None,None)
}
pub fn backup_archive_scoped(source:&Path,pool:&str,image:&str,confirm:&str,recipient:&str,key:&Path,
    limits:&crate::execution_policy::ExecutionLimits,writer:&CephAccess,recovery:&CephAccess)->Result<ArchivePin>{
    writer.require("archive-write")?;recovery.require("archive-read")?;
    if writer.fsid!=recovery.fsid||writer.client==recovery.client||writer.keyring==recovery.keyring{
        return Err("Separate Ceph writer/readback principals on same cluster required".into());
    }
    backup_archive_impl(source,pool,image,&writer.fsid,confirm,recipient,key,limits,Some(writer),Some(recovery))
}
fn backup_archive_impl(source:&Path,pool:&str,image:&str,fsid:&str,confirm:&str,recipient:&str,key:&Path,
    limits:&crate::execution_policy::ExecutionLimits,access:Option<&CephAccess>,recovery_access:Option<&CephAccess>)->Result<ArchivePin>{
    use crate::{archive,execution_policy::ThrottledReader};
    limits.check_host()?;
    if !safe(pool)||!safe(image)||cluster_fsid(access)?!=fsid||
       confirm!=format!("NEW-ARCHIVE:{fsid}:{pool}/{image}"){
        return Err("RBD archive requires pinned cluster FSID and exact new image confirmation".into());
    }
    if !std::fs::symlink_metadata(source)?.file_type().is_dir(){return Err("Expected ordinary source directory".into());}
    let source=source.canonicalize()?;let key=key.canonicalize()?;
    if key.starts_with(&source){return Err("Age key must not be in backup source".into());}
    let temp=tempfile::tempdir()?;
    if temp.path().canonicalize()?.starts_with(&source){return Err("Ciphertext staging must be outside source".into());}
    let encrypted=temp.path().join("archive.tar.gz.age");
    let members=archive::create(&source,&encrypted,recipient,"multi-backup/rbd-archive")?;
    if archive::verify(&encrypted,&key)?!=members{return Err("Local RBD archive verification failed".into());}
    let bytes=std::fs::metadata(&encrypted)?.len();
    if bytes==0||bytes>ARCHIVE_MAX{return Err("RBD archive exceeds bounded size".into());}
    let mut hash=Sha256::new();std::io::copy(&mut std::fs::File::open(&encrypted)?,&mut hash)?;
    let existing:Vec<String>=serde_json::from_slice(&output(&["ls","--pool",pool,"--format","json"],access)?)?;
    if existing.iter().any(|s|s==image){return Err("RBD archive image exists; never overwrite".into());}
    if cluster_fsid(access)?!=fsid{return Err("Ceph cluster identity changed".into());}
    let target=format!("{pool}/{image}");
    let mut child=ceph_command("rbd",access)?.args(["import","--no-progress","--image-format","2","-",&target])
        .stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
    let result=(||->Result<()>{
        let mut reader=ThrottledReader::new(std::fs::File::open(&encrypted)?,limits.clone())?;
        let mut out=child.stdin.take().ok_or("RBD archive import pipe unavailable")?;
        if std::io::copy(&mut reader,&mut out)?!=bytes{return Err("RBD archive upload incomplete".into());}
        out.flush()?;Ok(())
    })();
    if result.is_err(){let _=child.kill();}
    let status=child.wait()?;result?;
    if !status.success(){return Err("RBD import failed; inspect possible partial new image".into());}
    let (image_id,image_bytes)=image_info(pool,image,access)?;
    let pin=ArchivePin{pool:pool.into(),image:image.into(),image_id,fsid:fsid.into(),bytes,image_bytes,
        sha256:hex::encode(hash.finalize()),members};
    let readback=temp.path().join("readback.tar.gz.age");
    download_archive(&pin,&readback,limits,recovery_access)?;
    if archive::verify(&readback,&key)?!=members{return Err("Independent RBD age readback failed".into());}
    Ok(pin)
}
pub fn restore_archive(pin:&ArchivePin,key:&Path,dest:&Path,limits:&crate::execution_policy::ExecutionLimits)->Result<usize>{
    restore_archive_impl(pin,key,dest,limits,None)
}
pub fn restore_archive_scoped(pin:&ArchivePin,key:&Path,dest:&Path,limits:&crate::execution_policy::ExecutionLimits,access:&CephAccess)->Result<usize>{
    access.require("archive-read")?;
    if pin.fsid!=access.fsid{return Err("Ceph archive belongs to another cluster".into());}
    restore_archive_impl(pin,key,dest,limits,Some(access))
}
fn restore_archive_impl(pin:&ArchivePin,key:&Path,dest:&Path,limits:&crate::execution_policy::ExecutionLimits,access:Option<&CephAccess>)->Result<usize>{
    limits.check_host()?;
    if !dest.is_absolute()||std::fs::symlink_metadata(dest).is_ok(){return Err("RBD archive recovery requires a NEW absolute directory".into());}
    let temp=tempfile::tempdir()?;
    let file=temp.path().join("archive.tar.gz.age");
    download_archive(pin,&file,limits,access)?;
    if crate::archive::verify(&file,key)?!=pin.members{return Err("RBD age member count mismatch".into());}
    let members=crate::archive::extract(&file,key,dest)?.len();
    if members!=pin.members{return Err("RBD recovered member count mismatch".into());}Ok(members)
}
