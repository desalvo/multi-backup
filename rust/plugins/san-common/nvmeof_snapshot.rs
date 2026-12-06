//! Bounded Linux NVMe/TCP snapshot ingest and explicitly provisioned blank
//! namespace recovery. No target creation, controller reset or connection.
//! Every block operation is pinned to one kernel-attested controller.
use multi_backup_core::chunk_store::{BackupKind,Store};
use serde::{Deserialize,Serialize};
use sha2::{Digest,Sha256};
use std::{cell::RefCell,fs::{self,File,OpenOptions},io::{self,Read},
    os::unix::fs::{FileTypeExt,MetadataExt,OpenOptionsExt},path::{Path,PathBuf},
    rc::Rc};

type Res<T>=Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[derive(Debug,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {
    pub device:String,
    pub subsystem_nqn:String,
    pub namespace_id:u32,
    pub expected_wwid:String,
    pub bytes:u64,
    pub sha256:String,
}
#[derive(Debug,Serialize)]
pub struct Receipt {
    pub provider:&'static str,pub backup_id:String,pub bytes:u64,
    pub encrypted:bool,pub verified:bool,pub offline_image_only:bool,
    pub remote_namespace_restore_certified:bool,
}
fn numeric(v:&str)->bool {
    !v.is_empty() && v.len()<=10 && v.bytes().all(|b|b.is_ascii_digit())
}
fn device_parts(s:&str)->Res<(&str,&str)> {
    let name=s.strip_prefix("/dev/").ok_or("Expected direct NVMe device")?;
    let rest=name.strip_prefix("nvme").ok_or("Expected NVMe namespace")?;
    let (controller,ns)=rest.split_once('n').ok_or("Expected whole NVMe namespace")?;
    if !numeric(controller)||!numeric(ns) {return Err("Partition, alias or multipath device not accepted".into());}
    Ok((&name[..4+controller.len()],name))
}
fn safe_nqn(s:&str)->bool {
    s.starts_with("nqn.") && s.len()<=223 &&
      s.bytes().all(|b|b.is_ascii_alphanumeric()||b".:_-".contains(&b)) && !s.contains("..")
}
fn digest(s:&str)->bool {
    s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))
}
impl Snapshot {
    pub fn load(path:&Path)->Res<Self>{
        let raw=zeroize::Zeroizing::new(multi_backup_core::protected_config::read_owner_only(path,16384)?);
        let c:Self=serde_json::from_slice(&raw)?;
        c.validate()?;
        Ok(c)
    }
    fn validate(&self)->Res<()>{
        device_parts(&self.device)?;
        if !safe_nqn(&self.subsystem_nqn)||self.namespace_id==0||
            self.expected_wwid.is_empty()||self.expected_wwid.len()>256||
            !self.expected_wwid.bytes().all(|b|b.is_ascii_alphanumeric()||b".:_-".contains(&b))||
            self.bytes==0||self.bytes%512!=0||self.bytes>1_099_511_627_776||
            !digest(&self.sha256){
            return Err("NVMe/TCP requires pinned NQN, NSID, WWID, aligned size and SHA256".into());
        }
        Ok(())
    }
}
fn attr(p:PathBuf)->Res<String>{
    let s=fs::read_to_string(p)?;
    if s.len()>4096 {return Err("Oversized sysfs attribute".into());}
    Ok(s.trim().to_owned())
}
fn attest_mode(s:&Snapshot,opened:&File,read_only:bool)->Res<String>{
    s.validate()?;
    let (_,name)=device_parts(&s.device)?;
    let b=Path::new("/sys/class/block").join(name);
    let ns=fs::canonicalize(&b)?;
    // The block namespace index is not necessarily the controller index:
    // Linux native multipath exposes a subsystem head even with one path.
    // Bind through kernel topology; reject more than one eligible controller.
    let mut candidates=Vec::new();
    for item in fs::read_dir("/sys/class/nvme")? {
        let item=item?;
        let name=item.file_name();
        let name=name.to_str().ok_or("Non-UTF8 controller name")?;
        if !name.strip_prefix("nvme").is_some_and(numeric){continue;}
        let c=item.path();
        let ctrl=fs::canonicalize(&c)?;
        let direct=ns.starts_with(&ctrl);
        let head=ns.parent().filter(|p|
            p.file_name().and_then(|x|x.to_str()).is_some_and(|x|
                x.strip_prefix("nvme-subsys").is_some_and(numeric)));
        let linked=if let Some(subsys)=head {
            let class=Path::new("/sys/class/nvme-subsystem")
                .join(subsys.file_name().ok_or("Invalid subsystem path")?);
            fs::canonicalize(&class).ok().as_deref()==Some(subsys)&&
                fs::canonicalize(subsys.join(name)).ok().as_ref()==Some(&ctrl)
        }else{false};
        if direct||linked {candidates.push(c);}
    }
    if candidates.len()!=1 {
        return Err("Namespace must have exactly one kernel-attested controller".into());
    }
    let c=candidates.pop().ok_or("Missing controller")?;
    let m=opened.metadata()?;
    let current=fs::symlink_metadata(&s.device)?;
    if !m.file_type().is_block_device()||!current.file_type().is_block_device()||m.rdev()!=current.rdev(){
        return Err("NVMe block identity changed".into());
    }
    let sys_dev=attr(b.join("dev"))?;
    if sys_dev!=format!("{}:{}",libc::major(m.rdev()),libc::minor(m.rdev())){
        return Err("NVMe device number mismatch".into());
    }
    if attr(c.join("transport"))?!="tcp"||attr(c.join("state"))?!="live"||
        attr(c.join("subsysnqn"))?!=s.subsystem_nqn||
        attr(b.join("nsid"))?.parse::<u32>()?!=s.namespace_id||
        attr(b.join("wwid"))?!=s.expected_wwid||
        attr(b.join("ro"))?!=if read_only{"1"}else{"0"}||
        attr(b.join("size"))?.parse::<u64>()?.checked_mul(512)!=Some(s.bytes){
        return Err("NVMe/TCP namespace identity, state, read-only flag or length mismatch".into());
    }
    if fs::read_dir(b.join("holders"))?.next().is_some(){return Err("NVMe namespace has block holders".into());}
    Ok(sys_dev)
}
fn attest(s:&Snapshot,opened:&File)->Res<()>{attest_mode(s,opened,true).map(|_|())}
struct Proof { hash:Sha256,bytes:u64 }
struct Checked<'a>{ reader:&'a File,proof:Rc<RefCell<Proof>>,limit:u64 }
impl Read for Checked<'_>{
    fn read(&mut self,buf:&mut[u8])->io::Result<usize>{
        let n=self.reader.read(buf)?;
        let mut p=self.proof.borrow_mut();
        p.bytes=p.bytes.checked_add(n as u64).ok_or_else(||io::Error::other("NVMe length overflow"))?;
        if p.bytes>self.limit{return Err(io::Error::other("NVMe length exceeded"));}
        p.hash.update(&buf[..n]);Ok(n)
    }
}
pub fn backup(s:&Snapshot,root:&Path,key:&Path,label:&str)->Res<Receipt>{
    backup_limited(s,root,key,label,&multi_backup_core::execution_policy::ExecutionLimits::default())
}
pub fn backup_limited(s:&Snapshot,root:&Path,key:&Path,label:&str,limits:&multi_backup_core::execution_policy::ExecutionLimits)->Res<Receipt>{
    s.validate()?;limits.check_host()?;
    if label.trim().is_empty()||label.len()>256{return Err("Invalid backup label".into());}
    if !fs::symlink_metadata(&s.device)?.file_type().is_block_device(){
        return Err("Expected genuine block device before open".into());
    }
    let reader=OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_CLOEXEC|libc::O_NONBLOCK).open(&s.device)?;
    attest(s,&reader)?;
    let store=Store::open(root,key)?;
    let state=Rc::new(RefCell::new(Proof{hash:Sha256::new(),bytes:0}));
    let checked=Checked{reader:&reader,proof:Rc::clone(&state),limit:s.bytes};
    let mut checked=multi_backup_core::execution_policy::ThrottledReader::new(checked,limits.clone())?;
    let name=format!("nvmeof/{}/ns_{}.raw",hex::encode(s.subsystem_nqn.as_bytes()),s.namespace_id);
    let result=store.backup_stream(key,label,"",&name,&mut checked,BackupKind::Full,None,||{
        attest(s,&reader).map_err(|_|"NVMe namespace changed during backup".to_owned())?;
        let p=state.borrow();
        if p.bytes!=s.bytes||hex::encode(p.hash.clone().finalize())!=s.sha256 {
            return Err("NVMe bytes differ from independent snapshot attestation".into());
        }
        Ok(())
    })?;
    if !store.verify(key,&result.id)?.healthy{return Err("Encrypted NVMe backup integrity failed".into());}
    Ok(Receipt{provider:"nvmeof",backup_id:result.id,bytes:s.bytes,encrypted:true,verified:true,
        offline_image_only:false,remote_namespace_restore_certified:false})
}
pub fn restore_new_local(root:&Path,key:&Path,id:&str,dest:&Path)->Res<Receipt>{
    if !dest.is_absolute()||fs::symlink_metadata(dest).is_ok()||dest.starts_with("/dev"){
        return Err("NVMe restore requires a NEW absolute offline directory, never a device".into());
    }
    let store=Store::open(root,key)?;
    if !store.verify(key,id)?.healthy{return Err("Corrupt encrypted NVMe backup".into());}
    let snap=store.load(key,id)?;
    if snap.kind!=BackupKind::Full||snap.parent_id.is_some()||!snap.top_namespace.is_empty()||snap.entries.len()!=1 {
        return Err("Expected standalone NVMe image".into());
    }
    let entry=&snap.entries[0];
    let parts:Vec<_>=entry.path.split('/').collect();
    if parts.len()!=3||parts[0]!="nvmeof"||parts[1].len()>446||entry.bytes==0||entry.bytes%512!=0 {
        return Err("Not a compatible NVMe namespace image".into());
    }
    let nqn=String::from_utf8(hex::decode(parts[1])?)?;
    let nsid=parts[2].strip_prefix("ns_").and_then(|v|v.strip_suffix(".raw")).ok_or("Invalid NVMe image name")?;
    if !safe_nqn(&nqn)||!numeric(nsid)||nsid.parse::<u32>()?==0 {
        return Err("Invalid NVMe image identity".into());
    }
    if store.restore(key,id,None,dest)?!=1{return Err("Missing NVMe image".into());}
    Ok(Receipt{provider:"nvmeof",backup_id:id.into(),bytes:entry.bytes,encrypted:true,verified:true,
        offline_image_only:true,remote_namespace_restore_certified:false})
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn rejects_partition_alias_and_traversal(){
        assert_eq!(device_parts("/dev/nvme12n3").unwrap(),("nvme12","nvme12n3"));
        for bad in ["/dev/nvme0n1p1","/dev/nvme0c1n1","/dev/../nvme0n1","/tmp/nvme0n1","/dev/sda"] {
            assert!(device_parts(bad).is_err());
        }
    }
    #[test]fn rejects_unpinned_snapshot_and_device_restore(){
        let mut s=Snapshot{device:"/dev/nvme0n1".into(),subsystem_nqn:"nqn.2026-01.test:mb".into(),
            namespace_id:1,expected_wwid:"uuid.test".into(),bytes:4096,sha256:"a".repeat(64)};
        assert!(s.validate().is_ok());
        s.namespace_id=0;assert!(s.validate().is_err());
        assert!(restore_new_local(Path::new("/none"),Path::new("/none"),"invalid",Path::new("/dev/mb-test")).is_err());
    }
}

#[derive(Debug,Clone,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NvmeDevice{
    pub device:String,pub subsystem_nqn:String,pub namespace_id:u32,
    pub expected_wwid:String,pub bytes:u64,
}
impl NvmeDevice{
    pub fn load(path:&Path)->Res<Self>{
        let b=zeroize::Zeroizing::new(multi_backup_core::protected_config::read_owner_only(path,16384)?);
        Ok(serde_json::from_slice(&b)?)
    }
    fn snapshot(&self)->Snapshot{
        Snapshot{device:self.device.clone(),subsystem_nqn:self.subsystem_nqn.clone(),
            namespace_id:self.namespace_id,expected_wwid:self.expected_wwid.clone(),bytes:self.bytes,sha256:"0".repeat(64)}
    }
    pub(crate) fn attest_mount(&self)->Res<String>{
        let s=self.snapshot();s.validate()?;
        if !fs::symlink_metadata(&self.device)?.file_type().is_block_device(){return Err("Expected genuine NVMe namespace".into());}
        let f=OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK|libc::O_CLOEXEC).open(&self.device)?;
        attest_mode(&s,&f,false)
    }
}

#[derive(Debug,Serialize)]
pub struct RawRestoreReceipt{
    pub provider:&'static str,pub backup_id:String,pub subsystem_nqn:String,pub namespace_id:u32,
    pub bytes:u64,pub sha256:String,pub blank_before_write:bool,pub verified_block_readback:bool
}
pub fn restore_blank_namespace(root:&Path,key:&Path,id:&str,target:&NvmeDevice,confirmation:&str,
    limits:&multi_backup_core::execution_policy::ExecutionLimits)->Res<RawRestoreReceipt>{
    if unsafe{libc::geteuid()}!=0||confirmation!=format!("BLANK-NVME:{}:{}:{}:{}",target.subsystem_nqn,target.namespace_id,target.expected_wwid,target.bytes){
        return Err("Root and exact explicit blank NVMe namespace confirmation required".into());
    }
    limits.check_host()?;
    let s=target.snapshot();s.validate()?;
    let store=Store::open(root,key)?;let _gc=store.acquire_plugin_read_lease()?;
    if !store.verify(key,id)?.healthy{return Err("Encrypted NVMe source verification failed".into());}
    let mut snap=store.load(key,id)?;
    if snap.kind!=BackupKind::Full||snap.parent_id.is_some()||!snap.top_namespace.is_empty()||snap.entries.len()!=1{
        return Err("Expected one standalone NVMe image".into());
    }
    let entry=snap.entries.pop().ok_or("Missing NVMe entry")?;
    let p:Vec<_>=entry.path.split('/').collect();
    if p.len()!=3||p[0]!="nvmeof"||p[1].len()>446||entry.bytes!=target.bytes{
        return Err("Not a compatible aligned NVMe image".into());
    }
    let nqn=String::from_utf8(hex::decode(p[1])?)?;
    let nsid:u32=p[2].strip_prefix("ns_").and_then(|v|v.strip_suffix(".raw")).ok_or("Invalid NVMe image name")?.parse()?;
    if !safe_nqn(&nqn)||nsid==0||(nqn==target.subsystem_nqn&&nsid==target.namespace_id){
        return Err("Target must differ from source namespace".into());
    }
    let (_,name)=device_parts(&target.device)?;
    crate::fc_snapshot::no_partitions(name)?;
    if !fs::symlink_metadata(&target.device)?.file_type().is_block_device(){return Err("Expected genuine NVMe namespace".into());}
    let mut f=OpenOptions::new().read(true).write(true).custom_flags(libc::O_EXCL|libc::O_NOFOLLOW|libc::O_CLOEXEC).open(&target.device)?;
    let dev=attest_mode(&s,&f,false)?;
    let sha=crate::fc_snapshot::write_blank(&mut f,&store,key,&entry,limits,|f|{
        crate::fc_snapshot::no_partitions(name)?;
        if attest_mode(&s,f,false)?!=dev{return Err("NVMe namespace identity changed".into());}Ok(())
    })?;
    Ok(RawRestoreReceipt{provider:"nvmeof",backup_id:id.into(),subsystem_nqn:target.subsystem_nqn.clone(),
        namespace_id:target.namespace_id,bytes:entry.bytes,sha256:sha,blank_before_write:true,verified_block_readback:true})
}
