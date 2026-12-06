//! Dedicated Linux LVM provider: no activation, allocation, formatting or
//! raw destination overwrite. Clustered operation assumes an administrator
//! has established a fenced lockspace. Raw snapshots need exclusive activation;
//! shared archive mounts require DLM, GFS2 and quorum/fencing preflight.
//! Live lock checks are not a substitute for cluster fencing.
use multi_backup_core::{chunk_store::{BackupKind,Store},execution_policy::{ExecutionLimits,ThrottledReader}};
use crate::fc_snapshot::FcDevice;
use serde::{Deserialize,Serialize};
use serde_json::Value;
use sha2::{Digest,Sha256};
use std::{collections::BTreeSet,fs::{self,File,OpenOptions},io::{self,Read},
    os::unix::fs::{FileTypeExt,MetadataExt,OpenOptionsExt},path::{Path,PathBuf},process::Command,time::{Instant,Duration}};
type Res<T>=Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[derive(Debug,Clone,Copy,PartialEq,Eq,Deserialize)]
#[serde(rename_all="kebab-case")]
pub enum Mode { Local, ClusterLocal, SharedExclusive, HaExclusive, ClusterShared }
#[derive(Debug,Clone,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Volume {
    pub vg:String,pub lv:String,pub vg_uuid:String,pub lv_uuid:String,
    pub bytes:u64,pub mode:Mode,
    #[serde(default)] pub fc_backing:Vec<FcDevice>,
}
#[derive(Debug,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {pub volume:Volume,pub sha256:String}
#[derive(Debug,Serialize)]
pub struct Receipt {pub provider:&'static str,pub backup_id:String,pub bytes:u64,pub encrypted:bool,pub offline_image_only:bool}
fn name(s:&str)->bool{
    !s.is_empty()&&s.len()<=127&&s.as_bytes()[0].is_ascii_alphanumeric()&&
    s.bytes().all(|b|b.is_ascii_alphanumeric()||b"._+-".contains(&b))&&!s.contains("..")
}
fn uuid(s:&str)->bool{
    let groups:Vec<_>=s.split('-').collect();
    groups.iter().map(|g|g.len()).eq([6,4,4,4,4,4,6])&&groups.iter().all(|g|g.bytes().all(|b|b.is_ascii_alphanumeric()))
}
fn hash(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))}
fn command(bin:&str,args:&[&str])->Res<String>{
    // Fixed system tool paths; no caller-controlled executable or LVM config.
    let path=[PathBuf::from("/usr/sbin").join(bin),PathBuf::from("/sbin").join(bin)]
        .into_iter().find(|p|p.is_file()).ok_or("Required LVM system tool absent")?;
    let o=Command::new(path).env_clear().env("PATH","/usr/sbin:/usr/bin:/sbin:/bin").env("LC_ALL","C").args(args).output()?;
    if !o.status.success()||o.stdout.len()>1024*1024{return Err("LVM system report failed or exceeded bound".into());}
    Ok(String::from_utf8(o.stdout)?)
}
fn field<'a>(row:&'a Value,k:&str)->Res<&'a str>{
    row.get(k).and_then(Value::as_str).map(str::trim).ok_or_else(||format!("Missing LVM report field {k}").into())
}
fn size(s:&str)->Res<u64>{
    let s=s.strip_suffix(".00").unwrap_or(s);
    Ok(s.parse()?)
}
fn report(v:&Volume,raw:&str,ro:bool)->Res<String>{
    let j:Value=serde_json::from_str(raw)?;
    let reports=j["report"].as_array().ok_or("Missing LVM report")?;
    if reports.len()!=1{return Err("Ambiguous LVM report".into());}
    let rows=reports[0]["lv"].as_array().ok_or("Missing LV rows")?;
    if rows.len()!=1{return Err("Expected exactly one LV".into());}
    let row=&rows[0];
    for (k,expected) in [("vg_name",v.vg.as_str()),("lv_name",v.lv.as_str()),("vg_uuid",v.vg_uuid.as_str()),("lv_uuid",v.lv_uuid.as_str())]{
        if field(row,k)?!=expected{return Err("Pinned VG/LV identity mismatch".into());}
    }
    let a=field(row,"lv_attr")?.as_bytes();
    if a.len()!=10||a[4]!=b'a'||a[8]!=b'-'||(ro&&a[1]!=b'r')||(!ro&&a[1]!=b'w'){
        return Err("LV is not active, healthy and in requested access mode".into());
    }
    if size(field(row,"lv_size")?)?!=v.bytes{return Err("LV size mismatch".into());}
    // B-In requires an actual classic or thin snapshot with an origin.
    // Output requires a regular linear/thin data LV, not a pool or snapshot.
    let segment=field(row,"segtype")?;
    let origin=field(row,"origin")?;
    if ro {
        // Classic snapshots may report the COW allocation segment as linear.
        // The LV type (s) and nonempty origin identify the snapshot itself.
        if origin.is_empty()||!(a[0]==b's'||(a[0]==b'V'&&segment=="thin")){return Err("Use an existing quiesced LVM snapshot".into());}
    }else if !origin.is_empty()||!matches!(segment,"linear"|"thin"|"striped"|"raid1"|"raid5"|"raid6"|"raid10"){
        return Err("Destination must be a regular data LV, not a snapshot or pool".into());
    }
    let lock=field(row,"vg_lock_type")?;
    match v.mode{
        Mode::Local|Mode::ClusterLocal if matches!(lock,""|"none")=>{},
        Mode::SharedExclusive|Mode::HaExclusive|Mode::ClusterShared if matches!(lock,"dlm"|"sanlock")=>{},
        _=>return Err("VG lock type differs from selected LVM profile".into()),
    }
    let major:u32=field(row,"lv_kernel_major")?.parse()?;
    let minor:u32=field(row,"lv_kernel_minor")?.parse()?;
    Ok(format!("{major}:{minor}"))
}
fn lock_mode(raw:&str,id:&str)->Option<&'static str>{
    let mut matched=None;
    for line in raw.lines(){
        let w:Vec<_>=line.split_whitespace().collect();
        if w.len()>=4&&w[0]=="LK"&&w[1]=="LV"&&w[3]==id{
            let mode=match w[2]{"ex"=>"ex","sh"=>"sh",_=>return None};
            if matched.replace(mode).is_some(){return None;}
        }
    }
    matched
}
#[cfg(test)]
fn exclusive_lock(raw:&str,id:&str)->bool{lock_mode(raw,id)==Some("ex")}

fn check_cluster_quorum_and_fencing_config()->Res<()>{
    let quorum=command("corosync-quorumtool",&["-s"])?;
    if quorum.lines().filter_map(|l|l.split_once(':')).filter(|(k,_)|k.trim()=="Quorate").map(|(_,v)|v.trim()).collect::<Vec<_>>()!=["Yes"]{
        return Err("Shared DLM volume requires current Corosync quorum".into());
    }
    let stonith=command("crm_attribute",&["--type","crm_config","--name","stonith-enabled","--query","--quiet"])?;
    if stonith.trim()!="true"{return Err("Shared DLM volume requires explicit enabled STONITH".into());}
    let devices=command("stonith_admin",&["--list-registered"])?;
    if !devices.lines().map(str::trim).any(|l|name(l)&&l.bytes().any(|b|b.is_ascii_alphabetic())&&!l.eq_ignore_ascii_case("none")){return Err("No registered cluster fencing device".into());}
    // These are preflight/live configuration checks, not a fencing proof.
    // The operator owns the cluster's actual fencing and storage exclusion.
    Ok(())
}
fn attr(p:PathBuf)->Res<String>{let s=fs::read_to_string(p)?;if s.len()>4096{return Err("Oversized sysfs attr".into());}Ok(s.trim().into())}
fn leaves(p:&Path,depth:u8,seen:&mut BTreeSet<PathBuf>,out:&mut BTreeSet<String>)->Res<()>{
    if depth>16||seen.len()>256{return Err("Block dependency limit".into());}
    let p=fs::canonicalize(p)?;
    if !p.starts_with("/sys/devices"){return Err("Invalid kernel dependency".into());}
    if !seen.insert(p.clone()){return Ok(());}
    let children=fs::read_dir(p.join("slaves"))?.collect::<Result<Vec<_>,_>>()?;
    if children.is_empty(){out.insert(p.file_name().and_then(|x|x.to_str()).ok_or("Invalid leaf")?.into());}
    for c in children{leaves(&c.path(),depth+1,seen,out)?;}
    Ok(())
}
impl Volume {
    pub fn load(path:&Path)->Res<Self>{
        let raw=zeroize::Zeroizing::new(multi_backup_core::protected_config::read_owner_only(path,32768)?);
        let s:Self=serde_json::from_slice(&raw)?;s.validate()?;Ok(s)
    }
    fn validate(&self)->Res<()>{
        if !name(&self.vg)||!name(&self.lv)||!uuid(&self.vg_uuid)||!uuid(&self.lv_uuid)||
           self.bytes==0||self.bytes%512!=0||self.bytes>1_099_511_627_776||self.fc_backing.len()>32{
            return Err("Invalid pinned LVM identity or length".into());
        }
        Ok(())
    }
    fn path(&self)->PathBuf{Path::new("/dev").join(&self.vg).join(&self.lv)}
    pub(crate) fn attest(&self,ro:bool)->Res<String>{Ok(self.attest_access(ro,false)?.0)}
    pub(crate) fn attest_mount(&self)->Res<(String,bool)>{self.attest_access(false,true)}
    fn attest_access(&self,ro:bool,allow_shared_mount:bool)->Res<(String,bool)>{
        self.validate()?;
        let path=self.path();
        let raw=command("lvs",&["--reportformat","json","--units","b","--nosuffix",
          "-o","vg_name,lv_name,vg_uuid,lv_uuid,lv_attr,lv_size,lv_kernel_major,lv_kernel_minor,vg_lock_type,origin,segtype",
          path.to_str().ok_or("Invalid LV path")?])?;
        let dev=report(self,&raw,ro)?;
        let mut shared=false;
        if !matches!(self.mode,Mode::Local|Mode::ClusterLocal){
            let state=command("lvmlockctl",&["-i"])?;
            match lock_mode(&state,&self.lv_uuid){
                Some("ex")=>{},
                Some("sh") if allow_shared_mount&&!ro&&self.mode==Mode::ClusterShared=>{
                    // Only DLM + a real clustered filesystem can accept
                    // simultaneous activation; never use ext4/XFS here.
                    let row=one_row(&raw,"lv")?;
                    if field(&row,"vg_lock_type")?!="dlm"{return Err("Shared mounted LV requires DLM".into());}
                    check_cluster_quorum_and_fencing_config()?;
                    shared=true;
                },
                _=>return Err("Missing required live LV lock; shared activation allowed only for a qualified clustered mount".into()),
            }
        }
        let sys=fs::canonicalize(Path::new("/sys/dev/block").join(&dev))?;
        let expected=format!("LVM-{}{}",self.vg_uuid.replace('-',""),
            self.lv_uuid.replace('-',""));
        if attr(sys.join("dm/uuid"))?!=expected||attr(sys.join("ro"))?!=if ro{"1"}else{"0"}||
           attr(sys.join("size"))?.parse::<u64>()?.checked_mul(512)!=Some(self.bytes){
            return Err("Device-mapper UUID, read-only flag or size mismatch".into());
        }
        let m=fs::metadata(&path)?;
        if !m.file_type().is_block_device()||dev!=format!("{}:{}",libc::major(m.rdev()),libc::minor(m.rdev())){
            return Err("LV device node changed".into());
        }
        if !self.fc_backing.is_empty(){
            let mut actual=BTreeSet::new();
            leaves(&sys,0,&mut BTreeSet::new(),&mut actual)?;
            let mut expected=BTreeSet::new();
            for fc in &self.fc_backing {
                // A read-only LV snapshot normally sits on writable PVs.
                // All direct leaves must be independently pinned FC disks.
                let (name,_)=fc.attest(false,true)?;
                if !expected.insert(name){return Err("Duplicate FC backing device".into());}
            }
            if actual!=expected{return Err("LVM backing devices differ from pinned FC topology".into());}
        }
        Ok((dev,shared))
    }
}
impl Snapshot {
    pub fn load(path:&Path)->Res<Self>{
        let raw=zeroize::Zeroizing::new(multi_backup_core::protected_config::read_owner_only(path,65536)?);
        let s:Self=serde_json::from_slice(&raw)?;s.volume.validate()?;
        if !hash(&s.sha256){return Err("Independent snapshot SHA256 required".into());}Ok(s)
    }
}
struct Checked<'a>{file:&'a File,volume:&'a Volume,dev:String,bytes:u64,hash:Sha256,last:Instant}
impl Read for Checked<'_>{
    fn read(&mut self,buf:&mut[u8])->io::Result<usize>{
        if self.last.elapsed()>=Duration::from_secs(2){
            if self.volume.attest(true).map_err(|e|io::Error::other(e.to_string()))?!=self.dev{return Err(io::Error::other("LV changed"));}
            self.last=Instant::now();
        }
        let n=self.file.read(buf)?;
        self.bytes=self.bytes.checked_add(n as u64).ok_or_else(||io::Error::other("Length overflow"))?;
        if self.bytes>self.volume.bytes{return Err(io::Error::other("LV exceeds pinned length"));}
        self.hash.update(&buf[..n]);Ok(n)
    }
}
pub fn backup(s:&Snapshot,root:&Path,key:&Path,label:&str,limits:&ExecutionLimits)->Res<Receipt>{
    if !hash(&s.sha256)||label.trim().is_empty()||label.len()>256{return Err("Invalid LVM snapshot digest or label".into());}
    limits.check_host()?;
    let dev=s.volume.attest(true)?;
    let actual=fs::canonicalize(s.volume.path())?;
    if !actual.starts_with("/dev")||!fs::symlink_metadata(&actual)?.file_type().is_block_device(){return Err("Expected actual LV block node".into());}
    let f=OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK|libc::O_CLOEXEC).open(actual)?;
    let m=f.metadata()?;
    if !m.file_type().is_block_device()||dev!=format!("{}:{}",libc::major(m.rdev()),libc::minor(m.rdev())){return Err("Opened LV differs from attestation".into());}
    // Shared proof remains observable in the pre-publication callback while
    // the reader holds the open block descriptor.
    let proof=std::rc::Rc::new(std::cell::RefCell::new(Checked{file:&f,volume:&s.volume,dev:dev.clone(),bytes:0,hash:Sha256::new(),last:Instant::now()}));
    struct Reader<'a>(std::rc::Rc<std::cell::RefCell<Checked<'a>>>);
    impl Read for Reader<'_>{fn read(&mut self,b:&mut[u8])->io::Result<usize>{self.0.borrow_mut().read(b)}}
    let mut reader=ThrottledReader::new(Reader(proof.clone()),limits.clone())?;
    let store=Store::open(root,key)?;
    let logical=format!("lvm/{}/{}.raw",s.volume.vg_uuid,s.volume.lv_uuid);
    let b=store.backup_stream(key,label,"",&logical,&mut reader,BackupKind::Full,None,||{
        if s.volume.attest(true).map_err(|e|e.to_string())?!=dev{return Err("LV changed before publication".into());}
        let p=proof.borrow();
        if p.bytes!=s.volume.bytes||hex::encode(p.hash.clone().finalize())!=s.sha256{return Err("LV snapshot SHA256/length differs".into());}
        Ok(())
    })?;
    if !store.verify(key,&b.id)?.healthy{return Err("LVM encrypted verification failed".into());}
    Ok(Receipt{provider:"lvm",backup_id:b.id,bytes:s.volume.bytes,encrypted:true,offline_image_only:false})
}
pub fn restore_image(root:&Path,key:&Path,id:&str,dest:&Path)->Res<Receipt>{
    if !dest.is_absolute()||dest.starts_with("/dev")||fs::symlink_metadata(dest).is_ok(){return Err("New offline restore directory required".into());}
    let store=Store::open(root,key)?;
    if !store.verify(key,id)?.healthy{return Err("LVM encrypted verification failed".into());}
    let snap=store.load(key,id)?;
    if snap.kind!=BackupKind::Full||snap.parent_id.is_some()||!snap.top_namespace.is_empty()||snap.entries.len()!=1{return Err("Expected standalone LV image".into());}
    let e=&snap.entries[0];let p:Vec<_>=e.path.split('/').collect();
    if p.len()!=3||p[0]!="lvm"||!uuid(p[1])||!p[2].strip_suffix(".raw").is_some_and(uuid)||e.bytes==0||e.bytes%512!=0{return Err("Not a typed LV image".into());}
    if store.restore(key,id,None,dest)?!=1{return Err("Incomplete LV restore".into());}
    Ok(Receipt{provider:"lvm",backup_id:id.into(),bytes:e.bytes,encrypted:true,offline_image_only:true})
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn lock_is_exact_and_exclusive(){
        let id="abcdef-abcd-abcd-abcd-abcd-abcd-abcdef";
        assert!(uuid(id));assert!(exclusive_lock(&format!("LK LV ex {id}\n"),id));
        assert!(!exclusive_lock(&format!("LK LV sh {id}\n"),id));
        assert_eq!(lock_mode(&format!("LK LV sh {id}\n"),id),Some("sh"));
        assert!(!exclusive_lock(&format!("LK LV ex {id}X\n"),id));
        assert!(!exclusive_lock(&format!("LK LV ex {id}\nLK LV ex {id}\n"),id));
    }
}

fn one_row(raw:&str,kind:&str)->Res<Value>{
    let value:Value=serde_json::from_str(raw)?;
    let reports=value["report"].as_array().ok_or("Missing LVM report")?;
    if reports.len()!=1{return Err("Ambiguous report".into());}
    let rows=reports[0][kind].as_array().ok_or("Missing LVM rows")?;
    if rows.len()!=1{return Err("Expected one exact LVM object".into());}
    Ok(rows[0].clone())
}

#[derive(Debug,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewLv {pub vg:String,pub vg_uuid:String,pub lv:String,pub mode:Mode,#[serde(default)] pub fc_backing:Vec<FcDevice>}
impl NewLv {
    pub fn load(path:&Path)->Res<Self>{
        let raw=zeroize::Zeroizing::new(multi_backup_core::protected_config::read_owner_only(path,16384)?);
        Ok(serde_json::from_slice(&raw)?)
    }
}
#[derive(Debug,Serialize)]
pub struct NewLvReceipt{
    pub backup_id:String,pub vg_uuid:String,pub lv_uuid:String,pub device:String,pub bytes:u64,
    pub sha256:String,pub creation_tag:String,pub created_new_lv:bool,pub verified_block_readback:bool
}
/// Direct recovery provisions a fresh LV in a pinned local VG. This path
/// never writes an existing LV, never formats it and never uses force.
/// A failed created LV is left isolated for operator inspection, not deleted.
pub fn restore_new_lv(root:&Path,key:&Path,id:&str,target:&NewLv,confirmation:&str,limits:&ExecutionLimits)->Res<NewLvReceipt>{
    use std::io::{Seek,SeekFrom,Write};
    use multi_backup_core::execution_policy::ThrottledWriter;
    if unsafe{libc::geteuid()}!=0||!name(&target.vg)||!uuid(&target.vg_uuid)||!name(&target.lv)||
        !target.lv.starts_with("mbrestore_")||target.fc_backing.len()>32||!matches!(target.mode,Mode::Local|Mode::ClusterLocal)||
        confirmation!=format!("NEW-LV:{}/{}",target.vg_uuid,target.lv){
        return Err("Direct restore requires root, pinned local VG, a new mbrestore_ LV and exact confirmation".into());
    }
    limits.check_host()?;
    let store=Store::open(root,key)?;
    let _gc_guard=store.acquire_plugin_read_lease()?;
    if !store.verify(key,id)?.healthy{return Err("Encrypted source failed verification".into());}
    let snap=store.load(key,id)?;
    if snap.kind!=BackupKind::Full||snap.parent_id.is_some()||!snap.top_namespace.is_empty()||snap.entries.len()!=1{return Err("Expected standalone LV image".into());}
    let entry=&snap.entries[0];let p:Vec<_>=entry.path.split('/').collect();
    if p.len()!=3||p[0]!="lvm"||!uuid(p[1])||!p[2].strip_suffix(".raw").is_some_and(uuid)||
       entry.bytes==0||entry.bytes>1_099_511_627_776{return Err("Not a typed LV image".into());}
    let vg=one_row(&command("vgs",&["--reportformat","json","--units","b","--nosuffix",
        "-o","vg_name,vg_uuid,vg_lock_type,vg_extent_size",&target.vg])?,"vg")?;
    if field(&vg,"vg_uuid")?!=target.vg_uuid||field(&vg,"vg_name")?!=target.vg||
        !matches!(field(&vg,"vg_lock_type")?,""|"none"){return Err("VG is not the pinned local VG".into());}
    let extent=size(field(&vg,"vg_extent_size")?)?;
    if extent==0||entry.bytes%extent!=0{return Err("Source size must fit exact target VG extents".into());}
    let path=Path::new("/dev").join(&target.vg).join(&target.lv);
    if fs::symlink_metadata(&path).is_ok(){return Err("Never overwrite an existing LV".into());}
    let mut random=[0u8;16];File::open("/dev/urandom")?.read_exact(&mut random)?;
    let tag=format!("mb_restore_{}",hex::encode(random));
    let bytes=format!("{}B",entry.bytes);
    let mut args=vec!["--yes","--activate","y","--size",&bytes,"--name",&target.lv,"--addtag",&tag,&target.vg];
    let mut pv_names=BTreeSet::new();
    for fc in &target.fc_backing{
        fc.attest(false,true)?;
        if !pv_names.insert(fc.device.as_str()){return Err("Duplicate FC PV".into());}
        let pv=one_row(&command("pvs",&["--reportformat","json","-o","vg_uuid,pv_name",&fc.device])?,"pv")?;
        if field(&pv,"vg_uuid")?!=target.vg_uuid||fs::canonicalize(field(&pv,"pv_name")?)?!=fs::canonicalize(&fc.device)?{
            return Err("Pinned FC device is not a PV of the authorized target VG".into());
        }
        args.push(&fc.device);
    }
    command("lvcreate",&args)?;
    let pathstr=path.to_str().ok_or("Invalid LV path")?;
    let row=one_row(&command("lvs",&["--reportformat","json","-o","vg_uuid,lv_uuid,lv_tags",pathstr])?,"lv")?;
    if field(&row,"vg_uuid")?!=target.vg_uuid||
       !field(&row,"lv_tags")?.split(',').any(|t|t.trim()==tag){
        return Err("New LV did not carry this recovery transaction tag".into());
    }
    let volume=Volume{vg:target.vg.clone(),lv:target.lv.clone(),vg_uuid:target.vg_uuid.clone(),
        lv_uuid:field(&row,"lv_uuid")?.into(),bytes:entry.bytes,mode:target.mode,fc_backing:target.fc_backing.clone()};
    let dev=volume.attest(false)?;
    let node=fs::canonicalize(&path)?;
    if !node.starts_with("/dev")||!fs::symlink_metadata(&node)?.file_type().is_block_device(){return Err("Expected new block device".into());}
    // O_EXCL refuses mounted/claimed block devices. Hold it through readback.
    let f=OpenOptions::new().read(true).write(true).custom_flags(libc::O_EXCL|libc::O_NOFOLLOW|libc::O_CLOEXEC).open(&node)?;
    let meta=f.metadata()?;
    if !meta.file_type().is_block_device()||dev!=format!("{}:{}",libc::major(meta.rdev()),libc::minor(meta.rdev())){
        return Err("New LV descriptor identity changed".into());
    }
    let mut writer=ThrottledWriter::new(f,limits)?;
    let mut sha=Sha256::new();let mut total=0u64;let mut last=Instant::now();
    for c in &entry.chunks{
        if last.elapsed()>=Duration::from_secs(2){
            limits.check_host()?;
            if volume.attest(false)?!=dev{return Err("New LV identity changed".into());}
            last=Instant::now();
        }
        let data=zeroize::Zeroizing::new(store.read_chunk_ref(key,c)?);
        total=total.checked_add(data.len() as u64).ok_or("Restore length overflow")?;
        if total>entry.bytes{return Err("Restore exceeds new LV size".into());}
        writer.write_all(&data)?;sha.update(&*data);
    }
    writer.flush()?;let mut f=writer.into_inner();f.sync_all()?;
    if total!=entry.bytes||volume.attest(false)?!=dev{return Err("Incomplete new LV write".into());}
    let expected=hex::encode(sha.finalize());
    f.seek(SeekFrom::Start(0))?;
    let mut reader=ThrottledReader::new(f,limits.clone())?;
    let mut hash=Sha256::new();let mut count=0u64;let mut buf=zeroize::Zeroizing::new(vec![0u8;131072]);
    loop{let n=reader.read(&mut buf[..])?;if n==0{break;}
        count=count.checked_add(n as u64).ok_or("Readback overflow")?;
        if count>total{return Err("Readback exceeded new LV".into());}
        hash.update(&buf[..n]);}
    if count!=total||hex::encode(hash.finalize())!=expected||volume.attest(false)?!=dev{return Err("New LV readback mismatch".into());}
    Ok(NewLvReceipt{backup_id:id.into(),vg_uuid:volume.vg_uuid,lv_uuid:volume.lv_uuid,
        device:pathstr.into(),bytes:total,sha256:expected,creation_tag:tag,created_new_lv:true,verified_block_readback:true})
}
