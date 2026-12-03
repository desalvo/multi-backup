//! Preview adapters: no raw tape writes, no arbitrary remote commands.
//! Physical media ownership and mail export consistency remain operator gates.
use crate::{archive,chunk_store::LogicalBackup,execution_policy::{ExecutionLimits,StreamBudget},mount_probe,ssh_input};
use serde::{Deserialize,Serialize};
use sha2::{Digest,Sha256};
use std::{fs::{self,File,OpenOptions},io::{Read,Write,Seek,SeekFrom},path::Path,time::{Duration,Instant}};
type Result<T> = std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;

#[derive(Debug,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MailProfile {
    pub engine: MailEngine,
    pub mailbox: String,
    pub export_snapshot_attested: bool,
    pub ssh: ssh_input::Config,
    #[serde(default)] pub limits: ExecutionLimits,
}
#[derive(Debug,Deserialize)]
#[serde(rename_all="snake_case")]
pub enum MailEngine { Dovecot, Cyrus }
impl MailEngine { fn id(&self)->&'static str { match self { Self::Dovecot=>"dovecot",Self::Cyrus=>"cyrus" } } }
fn safe_id(s:&str)->bool {
    !s.is_empty() && s.len()<=128 && s.as_bytes()[0].is_ascii_alphanumeric()
    && s.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'.'|b'_'|b'-'|b'@'|b'+'))
}
impl MailProfile {
    pub fn load(path:&Path)->Result<Self>{
        let bytes=zeroize::Zeroizing::new(crate::protected_config::read_owner_only(path,32_768)?);
        let profile:Self=serde_json::from_slice(&bytes)?;
        profile.validate()?;
        Ok(profile)
    }
    fn validate(&self)->Result<()> {
        self.limits.validate()?;
        if !self.export_snapshot_attested||!safe_id(&self.mailbox){
            return Err("Mailbox export needs explicit snapshot attestation and safe mailbox ID".into());
        }
        Ok(())
    }
}
pub fn backup_mail(profile:&MailProfile,root:&Path,identity:&Path,label:&str)->Result<LogicalBackup>{
    profile.validate()?;
    ssh_input::backup_file_with_limits(&profile.ssh,root,identity,label,
        &format!("mailboxes/{}/{}",profile.engine.id(),hex::encode(Sha256::digest(profile.mailbox.as_bytes()))),&profile.limits)
}
/// Stage an authenticated native mailbox export on an explicitly selected
/// recovery server; native Dovecot/Cyrus import is a separate operator step.
pub fn stage_mail_restore(profile:&MailProfile,destination:&mut crate::ssh_output::Config,
    new_name:&str,root:&Path,identity:&Path,id:&str,confirm:&str)->Result<serde_json::Value>{
    profile.validate()?;
    if !new_name.ends_with(".tar")||profile.ssh.expected_bytes>8*1024*1024{return Err("Mail recovery requires a new native .tar export name and bounded 8 MiB profile".into());}
    let path=format!("{}/{}",destination.remote_directory,new_name);
    let engine=profile.engine.id();
    if confirm!=format!("NEW-MAIL:{}:{}:{}:{}:{}:{}",engine,profile.mailbox,
        destination.host,destination.port,destination.user,path){
        return Err("Confirm exact mail engine, source mailbox, recovery host, account and path".into());
    }
    if let Some(rate)=profile.limits.max_transfer_bytes_per_sec{
        destination.max_transfer_bps=Some(destination.max_transfer_bps.map_or(rate,|old|old.min(rate)));
    }
    let ns=format!("mailboxes/{}/{}",engine,hex::encode(Sha256::digest(profile.mailbox.as_bytes())));
    let target=format!("NEW-SFTP:{}:{}:{}:{}",destination.host,destination.port,destination.user,path);
    let mut receipt=crate::ssh_output::restore_pinned_source(&profile.ssh,destination,new_name,
        root,identity,id,&ns,&target)?;
    receipt["provider"]=serde_json::json!("mail-server");
    receipt["engine"]=serde_json::json!(engine);
    receipt["mailbox"]=serde_json::json!(profile.mailbox);
    receipt["native_import_required"]=serde_json::json!(true);
    receipt["mailbox_restored"]=serde_json::json!(false);
    Ok(receipt)
}
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TapeReceipt { pub volume:String,pub archive:String,pub bytes:u64,pub sha256:String }
fn filename(s:&str)->bool{safe_id(s)&&s.ends_with(".tar.gz.age")}
fn ordinary(path:&Path)->Result<File>{
    let before=fs::symlink_metadata(path)?;
    if !before.is_file(){return Err("Expected ordinary file, not link or device".into());}
    let mut options=OpenOptions::new();options.read(true);
    #[cfg(unix)]{
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK);
    }
    let file=options.open(path)?;
    let opened=file.metadata()?;
    if !opened.is_file(){return Err("Expected ordinary file descriptor".into());}
    #[cfg(unix)]{
        use std::os::unix::fs::MetadataExt;
        if before.dev()!=opened.dev()||before.ino()!=opened.ino(){return Err("Media file changed during open".into());}
    }
    Ok(file)
}
fn tape_mount(mount:&Path,volume:&str,write:bool)->Result<()> {
    if !safe_id(volume){return Err("Invalid tape volume ID".into());}
    let evidence=mount_probe::probe("tape-library",mount,None)?;
    if write&&!evidence.rw_mount_option{return Err("LTFS mount is read-only".into());}
    let mut marker=String::new();
    ordinary(&mount.join(".multi-backup-volume-id"))?.take(256).read_to_string(&mut marker)?;
    if marker.trim()!=volume{return Err("LTFS volume marker mismatch".into());}
    Ok(())
}
fn copy_hash<R:Read,W:Write>(mut r:R,mut w:W,limits:&ExecutionLimits,budget:&mut StreamBudget)->Result<(u64,String)> {
    limits.check_host()?;
    let mut check=Instant::now();
    let mut buf=[0u8;65536];let mut bytes=0u64;let mut hash=Sha256::new();
    loop {
        if check.elapsed()>=Duration::from_secs(1){limits.check_host()?;check=Instant::now();}
        let n=budget.read(&mut r,&mut buf)?;if n==0{break;}
        bytes=bytes.checked_add(n as u64).ok_or("size overflow")?;
        hash.update(&buf[..n]);w.write_all(&buf[..n])?;
    }
    w.flush()?;Ok((bytes,hex::encode(hash.finalize())))
}
fn receipt_path(mount:&Path,name:&str)->std::path::PathBuf{mount.join(format!("{name}.complete.json"))}
/// Caller must have exclusive ownership of the externally loaded cartridge.
/// Never overwrite, format, erase, rewind or automatically delete partial data.
pub fn write_tape(mount:&Path,volume:&str,name:&str,source:&Path,identity:&Path,
                  limits:&ExecutionLimits)->Result<TapeReceipt>{
    write_tape_inner(mount,volume,name,source,identity,limits,&||tape_mount(mount,volume,true))
}
// The private guard seam is used by tests only; public commands always enforce
// the kernel LTFS mount probe and volume marker.
fn write_tape_inner(mount:&Path,volume:&str,name:&str,source:&Path,identity:&Path,
    limits:&ExecutionLimits,guard:&dyn Fn()->Result<()>)->Result<TapeReceipt>{
    limits.check_host()?;
    let mut budget=StreamBudget::new(limits.max_transfer_bytes_per_sec)?;
    if !filename(name){return Err("Invalid tape archive filename".into());}
    guard()?;
    let source_file=ordinary(source)?;
    if fs::canonicalize(identity)?.starts_with(fs::canonicalize(mount)?){return Err("Age private identity must not be stored on tape".into());}
    archive::verify(source,identity)?;
    let dest=mount.join(name);
    let receipt_file=receipt_path(mount,name);
    if fs::symlink_metadata(&receipt_file).is_ok(){return Err("Tape receipt already exists".into());}
    let mut out=OpenOptions::new().write(true).create_new(true).open(&dest)?;
    let (bytes,sha256)=copy_hash(source_file,&mut out,limits,&mut budget)?;
    out.sync_all()?;drop(out);
    guard()?;
    let (actual,digest)=copy_hash(ordinary(&dest)?,std::io::sink(),limits,&mut budget)?;
    if actual!=bytes||digest!=sha256{return Err("Tape readback mismatch; no completion receipt".into());}
    archive::verify(&dest,identity)?;
    guard()?;
    let receipt=TapeReceipt{volume:volume.into(),archive:name.into(),bytes,sha256};
    let mut f=OpenOptions::new().write(true).create_new(true).open(receipt_file)?;
    serde_json::to_writer(&mut f,&receipt)?;f.sync_all()?;
    Ok(receipt)
}
/// Read ciphertext to a new local file; verify digest and age before publication.
pub fn read_tape(mount:&Path,volume:&str,name:&str,dest:&Path,identity:&Path,
                 limits:&ExecutionLimits)->Result<TapeReceipt>{
    read_tape_inner(mount,volume,name,dest,identity,limits,&||tape_mount(mount,volume,false))
}
fn load_receipt(mount:&Path,volume:&str,name:&str)->Result<TapeReceipt>{
    if !filename(name){return Err("Invalid tape archive filename".into());}
    let mut raw=Vec::new();ordinary(&receipt_path(mount,name))?.take(4097).read_to_end(&mut raw)?;
    if raw.len()>4096{return Err("Oversized tape receipt".into());}
    let receipt:TapeReceipt=serde_json::from_slice(&raw)?;
    if receipt.volume!=volume||receipt.archive!=name||receipt.bytes==0||receipt.sha256.len()!=64||!receipt.sha256.bytes().all(|b|b.is_ascii_hexdigit()){
        return Err("Tape receipt identity mismatch".into());
    }
    Ok(receipt)
}
fn read_tape_inner(mount:&Path,volume:&str,name:&str,dest:&Path,identity:&Path,
    limits:&ExecutionLimits,guard:&dyn Fn()->Result<()>)->Result<TapeReceipt>{
    limits.check_host()?;
    let mut budget=StreamBudget::new(limits.max_transfer_bytes_per_sec)?;
    guard()?;
    let receipt=load_receipt(mount,volume,name)?;
    if fs::symlink_metadata(dest).is_ok(){return Err("Restore file exists".into());}
    let parent=dest.parent().filter(|p|!p.as_os_str().is_empty()).ok_or("Explicit destination parent required")?;
    let tape_root=fs::canonicalize(mount)?;
    if fs::canonicalize(parent)?.starts_with(&tape_root)||fs::canonicalize(identity)?.starts_with(&tape_root){return Err("Recovery file and private identity must remain outside tape".into());}
    if !dest.to_string_lossy().ends_with(".tar.gz.age"){return Err("Destination must end in .tar.gz.age".into());}
    let mut temp=tempfile::Builder::new().suffix(".tar.gz.age").tempfile_in(parent)?;
    let (bytes,digest)=copy_hash(ordinary(&mount.join(name))?.take(receipt.bytes.checked_add(1).ok_or("size overflow")?),temp.as_file_mut(),limits,&mut budget)?;
    if bytes!=receipt.bytes||digest!=receipt.sha256{return Err("Tape archive integrity mismatch".into());}
    temp.as_file().sync_all()?;
    archive::verify(temp.path(),identity)?;
    guard()?;
    temp.persist_noclobber(dest)?;
    Ok(receipt)
}
/// Read-only inventory of the loaded cartridge, without seeking through all
/// ciphertext. A matching receipt and size are not proof of content integrity.
#[derive(Debug,Serialize)]
pub struct TapeInventory{pub volume:String,pub completed:Vec<TapeReceipt>,pub problems:Vec<String>}
pub fn inventory_tape(mount:&Path,volume:&str)->Result<TapeInventory>{
    inventory_inner(mount,volume,&||tape_mount(mount,volume,false))
}
fn inventory_inner(mount:&Path,volume:&str,guard:&dyn Fn()->Result<()>)->Result<TapeInventory>{
    guard()?;
    let mut names=std::collections::BTreeSet::new();
    for (i,entry) in fs::read_dir(mount)?.enumerate(){
        if i>=4096{return Err("Tape inventory exceeds 4096 directory entries".into());}
        let entry=entry?;
        let name=entry.file_name();
        let Some(name)=name.to_str() else{continue};
        if filename(name){names.insert(name.to_string());}
        else if let Some(base)=name.strip_suffix(".complete.json"){
            if filename(base){names.insert(base.to_string());}
        }
    }
    let mut completed=Vec::new();let mut problems=Vec::new();
    for name in names{
        match load_receipt(mount,volume,&name).and_then(|r|{
            if ordinary(&mount.join(&name))?.metadata()?.len()!=r.bytes{return Err("Archive length mismatch".into());}
            Ok(r)
        }){
            Ok(r)=>completed.push(r),
            Err(_)=>problems.push(format!("{name}: missing/invalid receipt or archive length mismatch"))
        }
    }
    guard()?;
    Ok(TapeInventory{volume:volume.into(),completed,problems})
}

/// Operator-managed multi-cartridge transport of one already encrypted age
/// archive. The trusted external plan is mandatory; no autonomous robotics,
/// media formatting or end-of-medium recovery is attempted.
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(deny_unknown_fields)]
pub struct TapePart{pub volume:String,pub offset:u64,pub bytes:u64,pub sha256:String}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(deny_unknown_fields)]
pub struct TapeSpanPlan{pub schema:u8,pub bytes:u64,pub sha256:String,pub parts:Vec<TapePart>}
fn span_digest(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))}
impl TapeSpanPlan{
    fn validate(&self)->Result<()>{
        if self.schema!=1||self.bytes==0||!span_digest(&self.sha256)||self.parts.is_empty()||self.parts.len()>128{
            return Err("Invalid tape span plan".into());
        }
        let mut offset=0u64;let mut volumes=std::collections::BTreeSet::new();
        for p in &self.parts{
            if !safe_id(&p.volume)||!volumes.insert(&p.volume)||p.offset!=offset||p.bytes==0||!span_digest(&p.sha256){
                return Err("Invalid or duplicate tape segment".into());
            }
            offset=offset.checked_add(p.bytes).ok_or("Tape span length overflow")?;
        }
        if offset!=self.bytes{return Err("Tape span length mismatch".into());}Ok(())
    }
    fn part(&self,volume:&str)->Result<(usize,&TapePart)>{
        self.validate()?;
        self.parts.iter().enumerate().find(|(_,p)|p.volume==volume).ok_or_else(||"Volume not in trusted tape plan".into())
    }
    fn name(&self,i:usize)->String{format!("mb-span-{}-{:04}.bin",&self.sha256[..24],i+1)}
}
pub fn load_tape_plan(path:&Path,identity:&Path)->Result<TapeSpanPlan>{
    let mut raw=Vec::new();ordinary(path)?.take(1024*1024+1).read_to_end(&mut raw)?;
    if raw.is_empty()||raw.len()>1024*1024{return Err("Invalid encrypted tape plan size".into());}
    let decoded=crate::chunk_store::age(&raw,None,Some(identity))?;
    if decoded.len()>1024*1024{return Err("Invalid decoded tape plan size".into());}
    let plan:TapeSpanPlan=serde_json::from_slice(&decoded)?;plan.validate()?;Ok(plan)
}
pub fn plan_tape_span(source:&Path,identity:&Path,recipient:&str,volumes:&[String],max_part_bytes:u64,output:&Path)->Result<TapeSpanPlan>{
    if max_part_bytes<1024||volumes.is_empty()||volumes.len()>128||fs::symlink_metadata(output).is_ok(){
        return Err("Need new plan, 1..128 volume IDs and part size >=1024 bytes".into());
    }
    if volumes.iter().any(|v|!safe_id(v))||volumes.iter().collect::<std::collections::BTreeSet<_>>().len()!=volumes.len(){
        return Err("Tape plan requires distinct safe volume IDs".into());
    }
    archive::verify(source,identity)?;
    let mut file=ordinary(source)?;let bytes=file.metadata()?.len();
    if bytes==0||bytes.div_ceil(max_part_bytes)!=volumes.len() as u64{return Err("Supply exactly one volume ID per planned part".into());}
    let mut all=Sha256::new();let mut offset=0u64;let mut parts=Vec::new();
    let mut buf=[0u8;65536];
    for volume in volumes{
        let len=max_part_bytes.min(bytes-offset);let mut remaining=len;let mut hash=Sha256::new();
        while remaining>0{
            let count=remaining.min(buf.len() as u64) as usize;
            file.read_exact(&mut buf[..count])?;hash.update(&buf[..count]);all.update(&buf[..count]);remaining-=count as u64;
        }
        parts.push(TapePart{volume:volume.clone(),offset,bytes:len,sha256:hex::encode(hash.finalize())});
        offset+=len;
    }
    if file.read(&mut buf[..1])?!=0{return Err("Source grew while planning".into());}
    let plan=TapeSpanPlan{schema:1,bytes,sha256:hex::encode(all.finalize()),parts};plan.validate()?;
    let encoded=serde_json::to_vec(&plan)?;
    let encrypted=crate::chunk_store::age(&encoded,Some(recipient),None)?;
    if crate::chunk_store::age(&encrypted,None,Some(identity))?!=encoded{return Err("Plan recipient and identity mismatch".into());}
    let parent=output.parent().filter(|p|!p.as_os_str().is_empty()).ok_or("Explicit plan parent required")?;
    let mut temp=tempfile::NamedTempFile::new_in(parent)?;temp.write_all(&encrypted)?;temp.as_file().sync_all()?;temp.persist_noclobber(output)?;
    Ok(plan)
}
fn span_write_inner(plan:&TapeSpanPlan,mount:&Path,volume:&str,source:&Path,limits:&ExecutionLimits,guard:&dyn Fn()->Result<()>)->Result<TapePart>{
    let (i,p)=plan.part(volume)?;guard()?;
    let mut file=ordinary(source)?;
    if file.metadata()?.len()!=plan.bytes{return Err("Source length differs from plan".into());}
    file.seek(SeekFrom::Start(p.offset))?;
    let name=plan.name(i);let dest=mount.join(&name);
    let receipt=mount.join(format!("{name}.complete.json"));
    if fs::symlink_metadata(&receipt).is_ok(){return Err("Segment receipt already exists".into());}
    let mut budget=StreamBudget::new(limits.max_transfer_bytes_per_sec)?;
    limits.check_host()?;
    let mut out=OpenOptions::new().write(true).create_new(true).open(&dest)?;
    let (bytes,hash)=copy_hash(file.take(p.bytes),&mut out,limits,&mut budget)?;
    out.sync_all()?;drop(out);
    if bytes!=p.bytes||hash!=p.sha256{return Err("Source segment mismatch; no receipt".into());}
    guard()?;
    let (bytes,hash)=copy_hash(ordinary(&dest)?.take(p.bytes.checked_add(1).ok_or("Segment size overflow")?),std::io::sink(),limits,&mut budget)?;
    if bytes!=p.bytes||hash!=p.sha256{return Err("Tape segment readback mismatch; no receipt".into());}
    guard()?;
    let mut out=OpenOptions::new().write(true).create_new(true).open(receipt)?;
    serde_json::to_writer(&mut out,p)?;out.sync_all()?;Ok(p.clone())
}
pub fn write_tape_span(plan:&TapeSpanPlan,mount:&Path,volume:&str,source:&Path,identity:&Path,limits:&ExecutionLimits)->Result<TapePart>{
    if fs::canonicalize(identity)?.starts_with(fs::canonicalize(mount)?){return Err("Private identity must stay off tape".into());}
    span_write_inner(plan,mount,volume,source,limits,&||tape_mount(mount,volume,true))
}
fn span_read_inner(plan:&TapeSpanPlan,mount:&Path,volume:&str,parts_dir:&Path,limits:&ExecutionLimits,guard:&dyn Fn()->Result<()>)->Result<TapePart>{
    let (i,p)=plan.part(volume)?;guard()?;
    if fs::canonicalize(parts_dir)?.starts_with(fs::canonicalize(mount)?){return Err("Recovery staging must stay off tape".into());}
    let name=plan.name(i);let mut raw=Vec::new();
    ordinary(&mount.join(format!("{name}.complete.json")))?.take(4097).read_to_end(&mut raw)?;
    if raw.len()>4096||serde_json::from_slice::<TapePart>(&raw)?!=*p{return Err("Missing or mismatched tape segment receipt".into());}
    let mut budget=StreamBudget::new(limits.max_transfer_bytes_per_sec)?;
    let mut stage=tempfile::NamedTempFile::new_in(parts_dir)?;
    let (bytes,hash)=copy_hash(ordinary(&mount.join(&name))?.take(p.bytes.checked_add(1).ok_or("Segment size overflow")?),stage.as_file_mut(),limits,&mut budget)?;
    if bytes!=p.bytes||hash!=p.sha256{return Err("Tape segment digest mismatch".into());}
    stage.as_file().sync_all()?;guard()?;stage.persist_noclobber(parts_dir.join(name))?;Ok(p.clone())
}
pub fn read_tape_span(plan:&TapeSpanPlan,mount:&Path,volume:&str,parts_dir:&Path,identity:&Path,limits:&ExecutionLimits)->Result<TapePart>{
    if fs::canonicalize(identity)?.starts_with(fs::canonicalize(mount)?){return Err("Private identity must stay off tape".into());}
    span_read_inner(plan,mount,volume,parts_dir,limits,&||tape_mount(mount,volume,false))
}
pub fn assemble_tape_span(plan:&TapeSpanPlan,parts_dir:&Path,identity:&Path,destination:&Path,limits:&ExecutionLimits)->Result<()>{
    plan.validate()?;
    if !destination.to_string_lossy().ends_with(".tar.gz.age")||fs::symlink_metadata(destination).is_ok(){
        return Err("Assembly requires a new .tar.gz.age destination".into());
    }
    let parent=destination.parent().filter(|p|!p.as_os_str().is_empty()).ok_or("Explicit destination parent required")?;
    let mut stage=tempfile::Builder::new().suffix(".tar.gz.age").tempfile_in(parent)?;
    let mut budget=StreamBudget::new(limits.max_transfer_bytes_per_sec)?;
    for (i,p) in plan.parts.iter().enumerate(){
        let (bytes,hash)=copy_hash(ordinary(&parts_dir.join(plan.name(i)))?.take(p.bytes.checked_add(1).ok_or("Segment size overflow")?),stage.as_file_mut(),limits,&mut budget)?;
        if bytes!=p.bytes||hash!=p.sha256{return Err("Missing, corrupt or wrong segment".into());}
    }
    stage.as_file().sync_all()?;
    let (bytes,hash)=crate::portable::hash_file(stage.path())?;
    if bytes!=plan.bytes||hash!=plan.sha256{return Err("Assembled archive differs from trusted plan".into());}
    archive::verify(stage.path(),identity)?;
    stage.persist_noclobber(destination)?;Ok(())
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn archive_names_cannot_escape(){
        assert!(filename("backup-001.tar.gz.age"));
        for name in ["../a.tar.gz.age","/a.tar.gz.age","a.zip","a b.tar.gz.age"]{assert!(!filename(name));}
    }
    #[test]fn copy_is_bounded_and_hashes_exact_bytes(){
        let mut out=Vec::new();let limits=ExecutionLimits{max_transfer_bytes_per_sec:Some(65536),..Default::default()};
        let mut budget=StreamBudget::new(limits.max_transfer_bytes_per_sec).unwrap();
        let (bytes,hash)=copy_hash(&b"abc"[..],&mut out,&limits,&mut budget).unwrap();
        assert_eq!(bytes,3);assert_eq!(out,b"abc");
        assert_eq!(hash,"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
    #[test]fn real_age_media_protocol_on_disposable_filesystem(){
        use std::process::Command;
        let temp=tempfile::tempdir().unwrap();
        let root=temp.path();let key=root.join("key");
        assert!(Command::new("age-keygen").arg("-o").arg(&key).output().unwrap().status.success());
        let recipient=String::from_utf8(Command::new("age-keygen").arg("-y").arg(&key).output().unwrap().stdout).unwrap();
        let src=root.join("source");fs::create_dir(&src).unwrap();fs::write(src.join("proof"),b"tape recovery proof").unwrap();
        let original=root.join("original.tar.gz.age");archive::create(&src,&original,recipient.trim(),"fixture").unwrap();
        let tape=root.join("media");fs::create_dir(&tape).unwrap();
        let marker=tape.join(".multi-backup-volume-id");fs::write(&marker,b"ABC123L9\n").unwrap();
        let guard=||->Result<()>{
            if fs::read_to_string(&marker)?.trim()!="ABC123L9"{return Err("Wrong media".into());}Ok(())
        };
        let name="backup.tar.gz.age";let limits=ExecutionLimits{max_concurrent_jobs:1,threads_per_job:1,..Default::default()};
        // Public operation must still refuse ordinary filesystems.
        assert!(write_tape(&tape,"ABC123L9",name,&original,&key,&limits).is_err());
        let receipt=write_tape_inner(&tape,"ABC123L9",name,&original,&key,&limits,&guard).unwrap();
        assert_eq!(inventory_inner(&tape,"ABC123L9",&guard).unwrap().completed,vec![receipt.clone()]);
        assert!(write_tape_inner(&tape,"ABC123L9",name,&original,&key,&limits,&guard).is_err());
        fs::write(tape.join("unfinished.tar.gz.age"),b"partial").unwrap();
        assert_eq!(inventory_inner(&tape,"ABC123L9",&guard).unwrap().problems.len(),1);
        let recovered=root.join("recovered.tar.gz.age");
        assert_eq!(read_tape_inner(&tape,"ABC123L9",name,&recovered,&key,&limits,&guard).unwrap(),receipt);
        assert_eq!(fs::read(&recovered).unwrap(),fs::read(&original).unwrap());
        let output=root.join("restored");archive::extract(&recovered,&key,&output).unwrap();
        assert_eq!(fs::read(output.join("fixture/proof")).unwrap(),b"tape recovery proof");
        assert!(read_tape_inner(&tape,"ABC123L9",name,&recovered,&key,&limits,&guard).is_err());
        let mut corrupt=fs::read(tape.join(name)).unwrap();corrupt[0]^=1;fs::write(tape.join(name),corrupt).unwrap();
        let refused=root.join("refused.tar.gz.age");
        assert!(read_tape_inner(&tape,"ABC123L9",name,&refused,&key,&limits,&guard).is_err());
        assert!(!refused.exists());
        fs::write(&marker,b"WRONG").unwrap();
        assert!(inventory_inner(&tape,"ABC123L9",&guard).is_err());
    }
    #[test]fn multicartridge_ciphertext_roundtrip_and_missing_part_rejection(){
        use std::process::Command;
        use rand::RngCore;
        let temp=tempfile::tempdir().unwrap();let root=temp.path();let key=root.join("key");
        assert!(Command::new("age-keygen").arg("-o").arg(&key).output().unwrap().status.success());
        let recipient=String::from_utf8(Command::new("age-keygen").arg("-y").arg(&key).output().unwrap().stdout).unwrap();
        let src=root.join("source");fs::create_dir(&src).unwrap();let mut proof=vec![0u8;8192];rand::thread_rng().fill_bytes(&mut proof);fs::write(src.join("proof"),&proof).unwrap();
        let original=root.join("original.tar.gz.age");archive::create(&src,&original,recipient.trim(),"fixture").unwrap();
        let volumes=vec!["VOL001".to_string(),"VOL002".to_string()];
        let path=root.join("span-plan.age");
        let plan=plan_tape_span(&original,&key,recipient.trim(),&volumes,fs::metadata(&original).unwrap().len().div_ceil(2),&path).unwrap();
        assert_eq!(load_tape_plan(&path,&key).unwrap(),plan);
        let stage=root.join("parts");fs::create_dir(&stage).unwrap();let limits=ExecutionLimits::default();
        for (i,volume) in volumes.iter().enumerate(){
            let mount=root.join(volume);fs::create_dir(&mount).unwrap();
            let guard=||Ok(());
            assert!(write_tape_span(&plan,&mount,volume,&original,&key,&limits).is_err());
            span_write_inner(&plan,&mount,volume,&original,&limits,&guard).unwrap();
            assert!(span_write_inner(&plan,&mount,volume,&original,&limits,&guard).is_err());
            span_read_inner(&plan,&mount,volume,&stage,&limits,&guard).unwrap();
            if i==0{let missing=root.join("missing.tar.gz.age");assert!(assemble_tape_span(&plan,&stage,&key,&missing,&limits).is_err());assert!(!missing.exists());}
        }
        let restored=root.join("restored.tar.gz.age");
        assemble_tape_span(&plan,&stage,&key,&restored,&limits).unwrap();
        assert_eq!(fs::read(&restored).unwrap(),fs::read(&original).unwrap());
        let output=root.join("recovered");archive::extract(&restored,&key,&output).unwrap();
        assert_eq!(fs::read(output.join("fixture/proof")).unwrap(),proof);
        fs::write(stage.join(plan.name(1)),b"corruption").unwrap();
        let bad=root.join("bad.tar.gz.age");assert!(assemble_tape_span(&plan,&stage,&key,&bad,&limits).is_err());assert!(!bad.exists());
    }
    #[test]fn tape_copy_budget_spans_write_and_readback(){
        let limits=ExecutionLimits{max_transfer_bytes_per_sec:Some(1024),..Default::default()};
        let mut budget=StreamBudget::new(limits.max_transfer_bytes_per_sec).unwrap();
        let start=Instant::now();
        for _ in 0..2{copy_hash(&[42u8;1024][..],std::io::sink(),&limits,&mut budget).unwrap();}
        assert!(start.elapsed()>=Duration::from_millis(900));
    }
    #[test]fn ordinary_directory_cannot_be_used_as_tape(){
        let temp=tempfile::tempdir().unwrap();
        assert!(tape_mount(temp.path(),"ABC123L9",true).is_err());
    }
}
