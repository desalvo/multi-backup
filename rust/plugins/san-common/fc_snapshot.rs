//! Linux Fibre Channel single-path, externally quiesced read-only LUN preview.
//! No target login, zoning, multipath or remote LUN creation; raw recovery
//! accepts only a separately provisioned and confirmed fully blank LUN.
//! The kernel path and port identities, WWID, size and independently pinned
//! digest must agree before the encrypted snapshot can be committed.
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
    pub initiator_wwpn:String,
    pub target_wwpn:String,
    pub lun:u64,
    pub expected_wwid:String,
    pub bytes:u64,
    pub sha256:String,
}
#[derive(Debug,Serialize)]
pub struct Receipt {
    pub provider:&'static str,pub backup_id:String,pub bytes:u64,
    pub encrypted:bool,pub verified:bool,pub offline_image_only:bool,
    pub remote_lun_restore_certified:bool,
}
fn numeric(v:&str)->bool {
    !v.is_empty() && v.len()<=20 && v.bytes().all(|b|b.is_ascii_digit())
}
fn device_name(s:&str)->Res<&str> {
    let n=s.strip_prefix("/dev/").ok_or("Expected direct SCSI block device")?;
    let suffix=n.strip_prefix("sd").ok_or("Expected SCSI disk")?;
    if suffix.is_empty()||suffix.len()>8||!suffix.bytes().all(|b|b.is_ascii_lowercase()){
        return Err("Partition, alias or multipath device not accepted".into());
    }
    Ok(n)
}
fn wwpn(s:&str)->bool {
    s.len()==18 && s.starts_with("0x") &&
      s[2..].bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f')) &&
      s!="0x0000000000000000"
}
fn safe_wwid(s:&str)->bool{
    !s.is_empty()&&s.len()<=256&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b".:_-".contains(&b))
}
fn hctl(s:&str)->Res<(&str,&str,&str,u64)>{
    let p:Vec<_>=s.split(':').collect();
    if p.len()!=4||!p.iter().all(|v|numeric(v)){return Err("Invalid kernel SCSI address".into());}
    for v in &p[..3]{v.parse::<u32>()?;}
    Ok((p[0],p[1],p[2],p[3].parse()?))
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
        device_name(&self.device)?;
        if !wwpn(&self.initiator_wwpn)||!wwpn(&self.target_wwpn)||
            !safe_wwid(&self.expected_wwid)||self.bytes==0||self.bytes%512!=0||
            self.bytes>1_099_511_627_776||!digest(&self.sha256){
            return Err("FC requires pinned initiator and target WWPN, LUN, WWID, aligned size and SHA256".into());
        }
        Ok(())
    }
}
fn attr(p:PathBuf)->Res<String>{
    let s=fs::read_to_string(p)?;
    if s.len()>4096 {return Err("Oversized sysfs attribute".into());}
    Ok(s.trim().to_owned())
}
fn topology_mode(s:&Snapshot,sys:&Path,read_only:bool,allow_holder:bool)->Res<String>{
    s.validate()?;
    let name=device_name(&s.device)?;
    let block=sys.join("class/block").join(name);
    let scsi=fs::canonicalize(block.join("device"))?;
    let address=scsi.file_name().and_then(|n|n.to_str()).ok_or("Missing SCSI address")?;
    let (host,channel,target,lun)=hctl(address)?;
    if lun!=s.lun||block.join("partition").exists(){return Err("FC LUN or whole-device identity mismatch".into());}
    // An FC transport class instance must exist and its device must be
    // the actual parent of the SCSI LUN. Merely having a WWID is not FC.
    let target_name=format!("target{host}:{channel}:{target}");
    let target_path=sys.join("class/fc_transport").join(&target_name);
    let target_device=fs::canonicalize(target_path.join("device"))?;
    if scsi.parent()!=Some(target_device.as_path()) {return Err("FC transport is not the kernel LUN parent".into());}
    let fc_host=sys.join("class/fc_host").join(format!("host{host}"));
    let host_device=fs::canonicalize(fc_host.join("device"))?;
    if !scsi.starts_with(&host_device){return Err("FC host is not an ancestor of the LUN".into());}
    if attr(fc_host.join("port_name"))?!=s.initiator_wwpn||
       attr(target_path.join("port_name"))?!=s.target_wwpn||
       attr(fc_host.join("port_state"))?!="Online"||
       attr(scsi.join("state"))?!="running"||
       attr(scsi.join("wwid"))?!=s.expected_wwid||
       attr(block.join("ro"))?!=if read_only {"1"} else {"0"}||
       attr(block.join("size"))?.parse::<u64>()?.checked_mul(512)!=Some(s.bytes){
        return Err("FC port, LUN, WWID, state, read-only flag or length mismatch".into());
    }
    // Reject a path that belongs to a device-mapper/multipath holder; also
    // deny additional visible SCSI paths with the same WWID. Only one path
    // is in scope. Refuse an unreadable identity on another SCSI disk.
    if !allow_holder&&fs::read_dir(block.join("holders"))?.next().is_some(){return Err("FC LUN has block holders".into());}
    for item in fs::read_dir(sys.join("class/block"))?{
        let item=item?;let n=item.file_name();
        let Some(n)=n.to_str() else {continue;};
        if n==name||device_name(&format!("/dev/{n}")).is_err(){continue;}
        let other=item.path().join("device/wwid");
        if attr(other)?==s.expected_wwid{return Err("FC LUN has another visible SCSI path".into());}
    }
    attr(block.join("dev"))
}
#[cfg(test)]
fn topology(s:&Snapshot,sys:&Path)->Res<String>{topology_mode(s,sys,true,false)}
fn attest(s:&Snapshot,opened:&File)->Res<()>{
    let sys_dev=topology_mode(s,Path::new("/sys"),true,false)?;
    let m=opened.metadata()?;let current=fs::symlink_metadata(&s.device)?;
    if !m.file_type().is_block_device()||!current.file_type().is_block_device()||m.rdev()!=current.rdev()||
       sys_dev!=format!("{}:{}",libc::major(m.rdev()),libc::minor(m.rdev())){
        return Err("FC block descriptor identity changed".into());
    }
    Ok(())
}
struct Proof { hash:Sha256,bytes:u64 }
struct Checked<'a>{ reader:&'a File,proof:Rc<RefCell<Proof>>,limit:u64 }
impl Read for Checked<'_>{
    fn read(&mut self,buf:&mut[u8])->io::Result<usize>{
        let n=self.reader.read(buf)?;
        let mut p=self.proof.borrow_mut();
        p.bytes=p.bytes.checked_add(n as u64).ok_or_else(||io::Error::other("FC length overflow"))?;
        if p.bytes>self.limit{return Err(io::Error::other("FC length exceeded"));}
        p.hash.update(&buf[..n]);Ok(n)
    }
}
pub fn backup(s:&Snapshot,root:&Path,key:&Path,label:&str)->Res<Receipt>{
    backup_limited(s,root,key,label,&multi_backup_core::execution_policy::ExecutionLimits::default())
}
pub fn backup_limited(s:&Snapshot,root:&Path,key:&Path,label:&str,limits:&multi_backup_core::execution_policy::ExecutionLimits)->Res<Receipt>{
    s.validate()?;
    limits.check_host()?;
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
    let name=format!("fc/{}/lun_{}.raw",s.target_wwpn,s.lun);
    let result=store.backup_stream(key,label,"",&name,&mut checked,BackupKind::Full,None,||{
        attest(s,&reader).map_err(|_|"FC LUN changed during backup".to_owned())?;
        let p=state.borrow();
        if p.bytes!=s.bytes||hex::encode(p.hash.clone().finalize())!=s.sha256 {
            return Err("FC bytes differ from independent snapshot attestation".into());
        }
        Ok(())
    })?;
    if !store.verify(key,&result.id)?.healthy{return Err("Encrypted FC backup integrity failed".into());}
    Ok(Receipt{provider:"fc",backup_id:result.id,bytes:s.bytes,encrypted:true,verified:true,
        offline_image_only:false,remote_lun_restore_certified:false})
}
pub fn restore_new_local(root:&Path,key:&Path,id:&str,dest:&Path)->Res<Receipt>{
    if !dest.is_absolute()||fs::symlink_metadata(dest).is_ok()||dest.starts_with("/dev"){
        return Err("FC restore requires a NEW absolute offline directory, never a device".into());
    }
    let store=Store::open(root,key)?;
    if !store.verify(key,id)?.healthy{return Err("Corrupt encrypted FC backup".into());}
    let snap=store.load(key,id)?;
    if snap.kind!=BackupKind::Full||snap.parent_id.is_some()||!snap.top_namespace.is_empty()||snap.entries.len()!=1 {
        return Err("Expected standalone FC image".into());
    }
    let entry=&snap.entries[0];
    let parts:Vec<_>=entry.path.split('/').collect();
    if parts.len()!=3||parts[0]!="fc"||!wwpn(parts[1])||entry.bytes==0||entry.bytes%512!=0 {
        return Err("Not a compatible FC LUN image".into());
    }
    let lun=parts[2].strip_prefix("lun_").and_then(|v|v.strip_suffix(".raw")).ok_or("Invalid FC image name")?;
    if !numeric(lun)||lun.parse::<u64>().is_err(){
        return Err("Invalid FC image identity".into());
    }
    if store.restore(key,id,None,dest)?!=1{return Err("Missing FC image".into());}
    Ok(Receipt{provider:"fc",backup_id:id.into(),bytes:entry.bytes,encrypted:true,verified:true,
        offline_image_only:true,remote_lun_restore_certified:false})
}

#[cfg(test)]
mod tests{
    use super::*;
    fn config()->Snapshot{
        Snapshot{device:"/dev/sdz".into(),initiator_wwpn:"0x1000000000000001".into(),target_wwpn:"0x2000000000000002".into(),
            lun:7,expected_wwid:"naa.6000000000000001".into(),bytes:4096,sha256:"a".repeat(64)}
    }
    fn write(root:&Path,path:&str,data:&str){
        let f=root.join(path);fs::create_dir_all(f.parent().unwrap()).unwrap();fs::write(f,data).unwrap();
    }
    fn link(root:&Path,name:&str,dest:&str){
        let f=root.join(name);fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(root.join(dest),f).unwrap();
    }
    #[test] fn rejects_unpinned_alias_partition_and_device_restore(){
        let mut s=config();assert!(s.validate().is_ok());
        for v in ["/dev/sda1","/dev/mapper/mpath","/tmp/sda","/dev/../sda","/dev/nvme0n1"]{assert!(device_name(v).is_err());}
        s.target_wwpn="invalid".into();assert!(s.validate().is_err());
        assert!(restore_new_local(Path::new("/none"),Path::new("/none"),"invalid",Path::new("/dev/mb-test")).is_err());
    }
    #[test] fn synthetic_sysfs_topology_rejects_non_fc_and_changed_identity(){
        let d=tempfile::tempdir().unwrap();let r=d.path();let s=config();
        let host="devices/host2";let target="devices/host2/rport-2:0-1/target2:0:1";let lun="devices/host2/rport-2:0-1/target2:0:1/2:0:1:7";
        write(r,&format!("{lun}/wwid"),&s.expected_wwid);write(r,&format!("{lun}/state"),"running");
        write(r,"class/block/sdz/ro","1");write(r,"class/block/sdz/size","8");write(r,"class/block/sdz/dev","65:144");
        fs::create_dir(r.join("class/block/sdz/holders")).unwrap();
        link(r,"class/block/sdz/device",lun);
        assert!(topology(&s,r).is_err());
        link(r,"class/fc_transport/target2:0:1/device",target);
        link(r,"class/fc_host/host2/device",host);
        write(r,"class/fc_transport/target2:0:1/port_name",&s.target_wwpn);
        write(r,"class/fc_host/host2/port_name",&s.initiator_wwpn);write(r,"class/fc_host/host2/port_state","Online");
        assert_eq!(topology(&s,r).unwrap(),"65:144");
        write(r,"class/block/sdz/ro","0");assert!(topology(&s,r).is_err());
        write(r,"class/block/sdz/ro","1");
        write(r,"class/fc_transport/target2:0:1/port_name","0x2000000000000003");assert!(topology(&s,r).is_err());
        write(r,"class/fc_transport/target2:0:1/port_name",&s.target_wwpn);
        write(r,"class/block/sdy/device/wwid",&s.expected_wwid);assert!(topology(&s,r).is_err());
        fs::remove_dir_all(r.join("class/block/sdy")).unwrap();
        write(r,"class/block/sdz/holders/dm-0","");assert!(topology(&s,r).is_err());
    }
}

#[derive(Debug,Clone,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FcDevice {
    pub device:String,pub initiator_wwpn:String,pub target_wwpn:String,
    pub lun:u64,pub expected_wwid:String,pub bytes:u64,
}
impl FcDevice {
    pub(crate) fn attest(&self,read_only:bool,allow_holder:bool)->Res<(String,String)>{
        // Reuse the transport identity validator; the digest is irrelevant
        // for device identity, and is never used as payload evidence here.
        let s=Snapshot{device:self.device.clone(),initiator_wwpn:self.initiator_wwpn.clone(),
            target_wwpn:self.target_wwpn.clone(),lun:self.lun,expected_wwid:self.expected_wwid.clone(),
            bytes:self.bytes,sha256:"0".repeat(64)};
        let dev=topology_mode(&s,Path::new("/sys"),read_only,allow_holder)?;
        let m=fs::symlink_metadata(&self.device)?;
        if !m.file_type().is_block_device()||dev!=format!("{}:{}",libc::major(m.rdev()),libc::minor(m.rdev())){
            return Err("FC block node differs from attested kernel identity".into());
        }
        Ok((device_name(&self.device)?.into(),dev))
    }
}

impl FcDevice {
    pub fn load(path:&Path)->Res<Self>{
        let raw=zeroize::Zeroizing::new(multi_backup_core::protected_config::read_owner_only(path,16384)?);
        Ok(serde_json::from_slice(&raw)?)
    }
}

#[derive(Debug,Serialize)]
pub struct RawRestoreReceipt{
    pub provider:&'static str,pub backup_id:String,pub target_wwpn:String,pub lun:u64,pub wwid:String,
    pub bytes:u64,pub sha256:String,pub blank_before_write:bool,pub verified_block_readback:bool,
    pub array_provisioned_by_operator:bool
}
fn fc_entry(store:&Store,key:&Path,id:&str)->Res<multi_backup_core::chunk_store::Entry>{
    if !store.verify(key,id)?.healthy{return Err("FC encrypted source verification failed".into());}
    let mut snap=store.load(key,id)?;
    if snap.kind!=BackupKind::Full||snap.parent_id.is_some()||!snap.top_namespace.is_empty()||snap.entries.len()!=1{
        return Err("Expected one standalone FC LUN image".into());
    }
    let entry=snap.entries.pop().ok_or("Missing FC entry")?;
    let parts:Vec<_>=entry.path.split('/').collect();
    if parts.len()!=3||parts[0]!="fc"||!wwpn(parts[1])||
       !parts[2].strip_prefix("lun_").and_then(|v|v.strip_suffix(".raw")).is_some_and(|v|numeric(v)&&v.parse::<u64>().is_ok())||
       entry.bytes==0||entry.bytes%512!=0||entry.bytes>1_099_511_627_776{
        return Err("Not a typed aligned FC LUN image".into());
    }
    Ok(entry)
}
pub(crate) fn no_partitions(name:&str)->Res<()>{
    let sys=fs::canonicalize(Path::new("/sys/class/block").join(name))?;
    for child in fs::read_dir(sys)?{
        let child=child?;
        if child.path().join("partition").is_file(){return Err("Target has existing partitions".into());}
    }
    Ok(())
}
fn check_descriptor(target:&FcDevice,file:&File,expected:&str)->Res<()>{
    let (name,dev)=target.attest(false,false)?;
    no_partitions(&name)?;
    let m=file.metadata()?;
    if !m.file_type().is_block_device()||dev!=expected||
       dev!=format!("{}:{}",libc::major(m.rdev()),libc::minor(m.rdev())){
        return Err("FC target block descriptor changed".into());
    }
    Ok(())
}
/// Crate-private byte-stream primitive, never exposed as a regular-file or arbitrary
/// device writer. The production caller holds the exclusive genuine FC block
/// descriptor and the GC lock throughout preflight, write and readback.
pub(crate) fn write_blank<F:FnMut(&File)->Res<()>>(
    file:&mut File,store:&Store,key:&Path,entry:&multi_backup_core::chunk_store::Entry,
    limits:&multi_backup_core::execution_policy::ExecutionLimits,mut guard:F
)->Res<String>{
    use std::io::{Seek,SeekFrom,Write};
    use multi_backup_core::execution_policy::{ThrottledReader,ThrottledWriter};
    use std::time::{Instant,Duration};
    guard(file)?;
    file.seek(SeekFrom::Start(0))?;
    let mut buffer=zeroize::Zeroizing::new(vec![0u8;131072]);
    let mut last=Instant::now();
    let mut total=0u64;
    {
        let mut reader=ThrottledReader::new(file.try_clone()?,limits.clone())?;
        loop{
            let n=reader.read(&mut buffer[..])?;if n==0{break;}
            total=total.checked_add(n as u64).ok_or("Blank scan length overflow")?;
            if total>entry.bytes||buffer[..n].iter().any(|b|*b!=0){
                return Err("Refusing target: entire LUN must be zero-filled and exactly sized".into());
            }
            if last.elapsed()>=Duration::from_secs(2){guard(file)?;last=Instant::now();}
        }
    }
    if total!=entry.bytes{return Err("Blank LUN length mismatch".into());}
    guard(file)?;
    file.seek(SeekFrom::Start(0))?;
    let mut total=0u64;let mut expected=Sha256::new();
    {
        let mut writer=ThrottledWriter::new(file.try_clone()?,limits)?;
        for chunk in &entry.chunks{
            if last.elapsed()>=Duration::from_secs(2){guard(file)?;limits.check_host()?;last=Instant::now();}
            let data=zeroize::Zeroizing::new(store.read_chunk_ref(key,chunk)?);
            total=total.checked_add(data.len() as u64).ok_or("FC write length overflow")?;
            if total>entry.bytes{return Err("FC chunk stream exceeds target".into());}
            writer.write_all(&data)?;expected.update(&*data);
        }
        writer.flush()?;writer.into_inner().sync_all()?;
    }
    if total!=entry.bytes{return Err("FC target write incomplete".into());}
    guard(file)?;
    file.seek(SeekFrom::Start(0))?;
    let mut observed=Sha256::new();let mut count=0u64;
    {
        let mut reader=ThrottledReader::new(file.try_clone()?,limits.clone())?;
        loop{
            let n=reader.read(&mut buffer[..])?;if n==0{break;}
            count=count.checked_add(n as u64).ok_or("FC readback overflow")?;
            if count>total{return Err("FC readback exceeds target length".into());}
            observed.update(&buffer[..n]);
            if last.elapsed()>=Duration::from_secs(2){guard(file)?;last=Instant::now();}
        }
    }
    guard(file)?;
    let sha=hex::encode(expected.finalize());
    if count!=total||hex::encode(observed.finalize())!=sha{return Err("Independent FC readback failed".into());}
    Ok(sha)
}
/// Restore only to a separately provisioned, externally isolated, fully blank
/// LUN. No zoning, array API, SAN reservation or cluster fencing is performed.
pub fn restore_blank_lun(root:&Path,key:&Path,id:&str,target:&FcDevice,confirmation:&str,
    limits:&multi_backup_core::execution_policy::ExecutionLimits)->Res<RawRestoreReceipt>{
    if unsafe{libc::geteuid()}!=0||
       confirmation!=format!("BLANK-FC:{}:{}:{}:{}",target.target_wwpn,target.lun,target.expected_wwid,target.bytes){
        return Err("Root and exact explicit blank FC LUN confirmation required".into());
    }
    limits.check_host()?;
    let store=Store::open(root,key)?;
    let _gc_guard=store.acquire_plugin_read_lease()?;
    let entry=fc_entry(&store,key,id)?;
    if entry.bytes!=target.bytes||entry.path==format!("fc/{}/lun_{}.raw",target.target_wwpn,target.lun){
        return Err("Target must differ from original FC LUN and match exact image size".into());
    }
    let (name,dev)=target.attest(false,false)?;
    no_partitions(&name)?;
    let mut f=OpenOptions::new().read(true).write(true)
        .custom_flags(libc::O_EXCL|libc::O_NOFOLLOW|libc::O_CLOEXEC).open(&target.device)?;
    let sha=write_blank(&mut f,&store,key,&entry,limits,|f|check_descriptor(target,f,&dev))?;
    Ok(RawRestoreReceipt{provider:"fc",backup_id:id.into(),target_wwpn:target.target_wwpn.clone(),lun:target.lun,
        wwid:target.expected_wwid.clone(),bytes:entry.bytes,sha256:sha,
        blank_before_write:true,verified_block_readback:true,array_provisioned_by_operator:true})
}
#[cfg(test)]
mod raw_restore_tests{
    use super::*;
    use std::process::Command;
    #[test]
    #[ignore="requires real age binary; run in SAN provider CI"]
    fn raw_writer_refuses_nonblank_and_roundtrips_authenticated_chunks(){
        let d=tempfile::tempdir().unwrap();let key=d.path().join("key");
        assert!(Command::new("age-keygen").arg("-o").arg(&key).output().unwrap().status.success());
        let txt=fs::read_to_string(&key).unwrap();
        let recipient=txt.lines().find_map(|s|s.strip_prefix("# public key: ")).unwrap();
        let root=d.path().join("store");Store::init(&root,recipient,1024*1024).unwrap();
        let store=Store::open(&root,&key).unwrap();
        let data:Vec<u8>=(0..4096).map(|i|(i%251) as u8).collect();
        let b=store.backup_stream(&key,"fixture","","fc/0x2000000000000002/lun_7.raw",&mut &data[..],BackupKind::Full,None,||Ok(())).unwrap();
        let entry=fc_entry(&store,&key,&b.id).unwrap();
        let target=d.path().join("raw-fixture");
        fs::write(&target,vec![1u8;4096]).unwrap();
        let mut f=OpenOptions::new().read(true).write(true).open(&target).unwrap();
        let limits=multi_backup_core::execution_policy::ExecutionLimits::default();
        assert!(write_blank(&mut f,&store,&key,&entry,&limits,|_|Ok(())).is_err());
        assert_eq!(fs::read(&target).unwrap(),vec![1u8;4096]);
        fs::write(&target,vec![0u8;4096]).unwrap();
        let sha=write_blank(&mut f,&store,&key,&entry,&limits,|_|Ok(())).unwrap();
        assert_eq!(sha,hex::encode(Sha256::digest(&data)));
        assert_eq!(fs::read(&target).unwrap(),data);
        assert!(write_blank(&mut f,&store,&key,&entry,&limits,|_|Ok(())).is_err());
        assert!(restore_blank_lun(&root,&key,&b.id,&FcDevice{device:"/dev/null".into(),initiator_wwpn:"".into(),
            target_wwpn:"".into(),lun:0,expected_wwid:"".into(),bytes:4096},"wrong",&limits).is_err());
    }
}
