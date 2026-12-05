//! Encrypted archive B-Out/R-In on an explicitly mounted FC LUN or LVM LV.
//! No mount, format, zoning, allocation or write to a raw block device.
//! The open directory descriptor pins the actual filesystem even during a
//! lazy unmount. Refuse mismatched or changed mount identities before commit.
use multi_backup_core::{archive,execution_policy::{ExecutionLimits,ThrottledReader,ThrottledWriter}};
use crate::{fc_snapshot::FcDevice,lvm_snapshot::Volume,nvmeof_snapshot::NvmeDevice,iscsi_snapshot::IscsiDevice};
use serde::{Deserialize,Serialize};
use sha2::{Sha256,Digest};
use std::{fs::{self,File,OpenOptions},io::{Read,Write},os::fd::AsRawFd,
    os::unix::fs::{MetadataExt,OpenOptionsExt},path::{Path,PathBuf}};
type Res<T>=Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[derive(Debug,Deserialize)]
#[serde(tag="kind",rename_all="kebab-case",deny_unknown_fields)]
pub enum Device{Fc{device:FcDevice},Lvm{volume:Volume},FcLvm{volume:Volume},Nvmeof{device:NvmeDevice},Iscsi{device:IscsiDevice}}
#[derive(Debug,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config{pub mountpoint:PathBuf,pub device:Device}
#[derive(Debug,Serialize)]
pub struct Receipt{pub provider:&'static str,pub archive:String,pub bytes:u64,pub sha256:String,pub encrypted:bool,pub verified:bool,pub members:usize}
impl Config{
    pub fn load(path:&Path)->Res<Self>{
        let b=zeroize::Zeroizing::new(multi_backup_core::protected_config::read_owner_only(path,65536)?);
        Ok(serde_json::from_slice(&b)?)
    }
    pub fn provider(&self)->&'static str{match &self.device{Device::Fc{..}|Device::FcLvm{..}=>"fc",Device::Lvm{..}=>"lvm",Device::Nvmeof{..}=>"nvmeof",Device::Iscsi{..}=>"iscsi"}}
    fn device(&self)->Res<(String,bool)>{
        match &self.device{
            Device::Fc{device}=>Ok((device.attest(false,false)?.1,false)),
            Device::Nvmeof{device}=>Ok((device.attest_mount()?,false)),
            Device::Iscsi{device}=>Ok((device.attest_mount()?,false)),
            Device::Lvm{volume}=>volume.attest_mount(),
            Device::FcLvm{volume}=>{
                if volume.fc_backing.is_empty(){return Err("FC-backed LVM requires every underlying FC device pinned".into());}
                volume.attest_mount()
            }
        }
    }
}
fn mount_record(raw:&str,root:&Path,dev:&str,write:bool,shared:bool)->Res<String>{
    let p=root.to_str().ok_or("Non-UTF8 mountpoint")?;
    // Deliberately narrow path support: no mountinfo escape ambiguity.
    if p=="/"||!root.is_absolute()||p.bytes().any(|b|b.is_ascii_whitespace()||b==b'\\'){
        return Err("Use a dedicated absolute mountpoint without whitespace".into());
    }
    let mut matched=None;
    for line in raw.lines(){
        let (left,right)=line.split_once(" - ").ok_or("Invalid mountinfo")?;
        let a:Vec<_>=left.split_whitespace().collect();let b:Vec<_>=right.split_whitespace().collect();
        if a.len()<6||b.len()<3{return Err("Invalid mountinfo record".into());}
        if a[4]!=p{continue;}
        let fstype_ok=if shared {
            b[0]=="gfs2"&&b[2].split(',').any(|x|x=="lockproto=lock_dlm")&&
                !b[2].split(',').any(|x|matches!(x,"lockproto=lock_nolock"|"localflocks"|"spectator"))
        }else{matches!(b[0],"ext4"|"xfs")};
        if matched.is_some()||a[2]!=dev||a[3]!="/"||!fstype_ok||
           (write&&(!a[5].split(',').any(|x|x=="rw")||!b[2].split(',').any(|x|x=="rw"))){
            return Err("Mountpoint is ambiguous, not exact pinned block filesystem or not writable".into());
        }
        matched=Some(a[0].to_owned());
    }
    matched.ok_or_else(||"Pinned filesystem is not mounted at this exact path".into())
}
struct Mount<'a>{config:&'a Config,dir:File,root:PathBuf,dev:String,id:String,write:bool,shared:bool}
impl<'a> Mount<'a>{
    fn open(c:&'a Config,write:bool)->Res<Self>{
        let root=fs::canonicalize(&c.mountpoint)?;
        if root!=c.mountpoint||!fs::symlink_metadata(&root)?.file_type().is_dir(){return Err("Mountpoint must be a canonical real directory".into());}
        let (dev,shared)=c.device()?;
        let id=mount_record(&fs::read_to_string("/proc/self/mountinfo")?,&root,&dev,write,shared)?;
        let dir=OpenOptions::new().read(true).custom_flags(libc::O_DIRECTORY|libc::O_NOFOLLOW|libc::O_CLOEXEC).open(&root)?;
        let m=Self{config:c,dir,root,dev,id,write,shared};m.check()?;Ok(m)
    }
    fn check(&self)->Res<()>{
        if self.config.device()? != (self.dev.clone(),self.shared)||
           mount_record(&fs::read_to_string("/proc/self/mountinfo")?,&self.root,&self.dev,self.write,self.shared)?!=self.id{
            return Err("Mounted volume identity changed".into());
        }
        let m=self.dir.metadata()?;let current=fs::symlink_metadata(&self.root)?;
        if !current.is_dir()||m.dev()!=current.dev()||m.ino()!=current.ino()||
           self.dev!=format!("{}:{}",libc::major(m.dev()),libc::minor(m.dev())){
            return Err("Mounted directory descriptor changed".into());
        }
        Ok(())
    }
    fn file(&self,name:&str)->PathBuf{PathBuf::from(format!("/proc/self/fd/{}",self.dir.as_raw_fd())).join(name)}
}
fn filename(s:&str)->Res<()>{
    if s.len()<=11||s.len()>180||!s.ends_with(".tar.gz.age")||s.starts_with('.')||s.contains("..")||
       !s.bytes().all(|b|b.is_ascii_alphanumeric()||b"._-".contains(&b)){
        return Err("Expected safe flat .tar.gz.age name".into());
    }Ok(())
}
fn disjoint(a:&Path,b:&Path)->Res<()>{
    if a.starts_with(b)||b.starts_with(a){return Err("Source, destination, key and mounted storage must be disjoint".into());}Ok(())
}
fn digest(p:&Path)->Res<(u64,String)>{
    let mut f=OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK).open(p)?;
    if !f.metadata()?.is_file(){return Err("Expected ordinary encrypted archive".into());}
    let mut hash=Sha256::new();let n=std::io::copy(&mut f,&mut hash)?;
    Ok((n,hex::encode(hash.finalize())))
}
const MAX:u64=110*1024*1024*1024;
fn copy(m:&Mount<'_>,src:&Path,dst:&Path,limit:u64,limits:&ExecutionLimits)->Res<(u64,String)>{
    m.check()?;
    let input=OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK).open(src)?;
    if !input.metadata()?.is_file()||input.metadata()?.len()>limit{return Err("Invalid ciphertext source".into());}
    let output=OpenOptions::new().write(true).create_new(true).mode(0o600).custom_flags(libc::O_NOFOLLOW).open(dst)?;
    let mut r=ThrottledReader::new(input,limits.clone())?;
    // One rate cap per transfer (read and write serially), not two independent streams.
    let mut w=ThrottledWriter::new(output,&ExecutionLimits::default())?;
    let mut sha=Sha256::new();let mut total=0u64;let mut buf=[0u8;65536];
    let mut last=std::time::Instant::now();
    loop{
        let n=r.read(&mut buf)?;if n==0{break;}
        total=total.checked_add(n as u64).ok_or("Length overflow")?;
        if total>limit{return Err("Ciphertext exceeded limit".into());}
        if last.elapsed()>=std::time::Duration::from_secs(2){m.check()?;last=std::time::Instant::now();}
        w.write_all(&buf[..n])?;sha.update(&buf[..n]);
    }
    w.flush()?;w.into_inner().sync_all()?;m.check()?;
    Ok((total,hex::encode(sha.finalize())))
}
pub fn backup(c:&Config,source:&Path,name:&str,recipient:&str,key:&Path,limits:&ExecutionLimits)->Res<Receipt>{
    filename(name)?;limits.check_host()?;
    let m=Mount::open(c,true)?;
    if !fs::symlink_metadata(source)?.file_type().is_dir()||!fs::symlink_metadata(key)?.file_type().is_file(){return Err("Source and age identity must be ordinary non-symlink paths".into());}
    let source=fs::canonicalize(source)?;let key=fs::canonicalize(key)?;
    disjoint(&source,&m.root)?;disjoint(&key,&m.root)?;disjoint(&source,&key)?;
    let tmp=tempfile::tempdir()?;disjoint(&source,&fs::canonicalize(tmp.path())?)?;
    let local=tmp.path().join(name);let marker=format!("{name}.sha256");
    let side=tmp.path().join(&marker);
    let members=archive::create(&source,&local,recipient,"multi-backup/block-volume")?;
    if archive::verify(&local,&key)?!=members{return Err("Local age archive verification failed".into());}
    let expected=digest(&local)?;
    if expected.0>MAX||fs::symlink_metadata(m.file(name)).is_ok()||fs::symlink_metadata(m.file(&marker)).is_ok(){
        return Err("Destination exists or encrypted size exceeds limit".into());
    }
    if copy(&m,&local,&m.file(name),expected.0,limits)?!=expected{return Err("Ciphertext write mismatch".into());}
    // Separate actual readback into private local ciphertext staging.
    let readback=tmp.path().join("readback.tar.gz.age");
    if copy(&m,&m.file(name),&readback,expected.0,limits)?!=expected||
       archive::verify(&readback,&key)?!=members{return Err("Independent readback verification failed".into());}
    let mark=digest(&side)?;
    if mark.0>4096||copy(&m,&side,&m.file(&marker),mark.0,limits)?!=mark{return Err("Completion marker failed".into());}
    m.dir.sync_all()?;m.check()?;
    Ok(Receipt{provider:c.provider(),archive:name.into(),bytes:expected.0,sha256:expected.1,encrypted:true,verified:true,members})
}
pub fn restore(c:&Config,name:&str,key:&Path,dest:&Path,limits:&ExecutionLimits)->Res<Receipt>{
    filename(name)?;limits.check_host()?;
    let m=Mount::open(c,false)?;
    if !dest.is_absolute()||fs::symlink_metadata(dest).is_ok(){return Err("Restore requires a new absolute destination".into());}
    let parent=fs::canonicalize(dest.parent().ok_or("Missing restore parent")?)?;
    let dest=parent.join(dest.file_name().ok_or("Invalid destination")?);
    if !fs::symlink_metadata(key)?.file_type().is_file(){return Err("Age identity must be an ordinary non-symlink file".into());}
    let key=fs::canonicalize(key)?;disjoint(&dest,&m.root)?;disjoint(&key,&m.root)?;disjoint(&key,&dest)?;
    let tmp=tempfile::tempdir()?;
    let local=tmp.path().join(name);let marker=format!("{name}.sha256");let side=tmp.path().join(&marker);
    copy(&m,&m.file(&marker),&side,4096,limits)?;
    let text=fs::read_to_string(&side)?;let expected=text.split_whitespace().next().ok_or("Missing marker digest")?;
    if expected.len()!=64||!expected.bytes().all(|b|b.is_ascii_hexdigit()){return Err("Invalid marker digest".into());}
    let got=copy(&m,&m.file(name),&local,MAX,limits)?;
    if got.1!=expected.to_ascii_lowercase(){return Err("Ciphertext digest mismatch".into());}
    let members=archive::verify(&local,&key)?;m.check()?;
    if archive::extract(&local,&key,&dest)?.len()!=members{return Err("Restore member count mismatch".into());}
    Ok(Receipt{provider:c.provider(),archive:name.into(),bytes:got.0,sha256:got.1,encrypted:true,verified:true,members})
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn exact_mount_not_parent_or_bind(){
        let p=Path::new("/backup");
        assert_eq!(mount_record("31 1 253:7 / /backup rw - ext4 /dev/dm-7 rw",p,"253:7",true,false).unwrap(),"31");
        for bad in ["31 1 253:7 /sub /backup rw - ext4 /dev/dm-7 rw","31 1 253:8 / /backup rw - ext4 /dev/dm-8 rw","31 1 253:7 / /backup ro - ext4 /dev/dm-7 rw","31 1 253:7 / /backup rw - tmpfs none rw","31 1 253:7 / / rw - ext4 /dev/dm-7 rw"]{
            assert!(mount_record(bad,p,"253:7",true,false).is_err());
        }
        assert!(filename("../backup.tar.gz.age").is_err());
        assert!(mount_record("31 1 253:7 / /backup rw - ext4 /dev/dm-7 rw",p,"253:7",true,true).is_err());
        assert!(mount_record("31 1 253:7 / /backup rw - gfs2 /dev/dm-7 rw,lockproto=lock_nolock",p,"253:7",true,true).is_err());
        assert!(mount_record("31 1 253:7 / /backup rw - gfs2 /dev/dm-7 rw,lockproto=lock_dlm",p,"253:7",true,true).is_ok());
    }
}
