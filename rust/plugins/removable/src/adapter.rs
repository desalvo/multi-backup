//! Mounted physical media adapter. Linux first; no partitioning, formatting,
//! raw block writes or automatic mounting. Anchor every file operation to an
//! open mount descriptor so disconnect cannot redirect writes to the host.
use crate::{cloud_drive::{backup_digest,private_cipher,create_private_cipher,auth_age,decrypt_pinned_raw,private_new_target},
    https_object::{encrypt_reader,recover_reader,pinned_copy},execution_policy::{ExecutionLimits,ThrottledReader}};
use serde::Deserialize;
use serde_json::{json,Value};
use std::{fs::{self,File,OpenOptions},io::{Read,Write,Cursor},path::{Path,PathBuf},process::{Command,Stdio}};
use zeroize::Zeroizing;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
const PLAIN:u64=8*1024*1024;const CIPHER:u64=16*1024*1024;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile{
    pub mount:PathBuf,pub fs_uuid:String,pub device:PathBuf,
    #[serde(default)]pub by_id:Option<PathBuf>,
    #[serde(default)]pub loop_backing:Option<PathBuf>,
}
fn name(s:&str)->bool{
    !s.is_empty()&&s.len()<=150&&!s.starts_with('.')&&!s.contains("..")&&
        s.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'.'|b'-'|b'_'))
}
impl Profile{
    pub fn load(path:&Path)->Result<Self>{
        let raw=Zeroizing::new(crate::protected_config::read_owner_only(path,16384)?);
        let p:Self=serde_json::from_slice(&raw)?;p.check()?;Ok(p)
    }
    fn check(&self)->Result<()>{
        if !cfg!(target_os="linux")||!self.mount.is_absolute()||self.mount==Path::new("/")||
            ["/dev","/proc","/sys","/etc","/boot","/usr","/run"].iter().any(|p|self.mount.starts_with(p))||
            !name(&self.fs_uuid)||!self.device.is_absolute()||!self.device.starts_with("/dev")||
            (self.by_id.is_some()==self.loop_backing.is_some()){
            return Err("Linux exact non-system mount, filesystem UUID and one physical ID or isolated loop backing required".into())
        }
        if let Some(p)=&self.by_id{
            if p.parent()!=Some(Path::new("/dev/disk/by-id")){return Err("Expected exact stable /dev/disk/by-id path".into())}
        }
        if let Some(p)=&self.loop_backing{
            if !p.is_absolute()||!self.device.file_name().and_then(|v|v.to_str()).is_some_and(|s|s.strip_prefix("loop").is_some_and(|n|!n.is_empty()&&n.bytes().all(|b|b.is_ascii_digit()))){
                return Err("Only explicit Linux loop device backing allowed in image lab".into())
            }
        }
        Ok(())
    }
    fn confirmation(&self,n:&str)->String{format!("NEW-MEDIA:{}:{}",self.fs_uuid,n)}
}
#[cfg(target_os="linux")]
struct Mounted{profile:Profile,dir:File,root:PathBuf,mount_id:u64}
#[cfg(target_os="linux")]
fn evidence(p:&Profile,write:bool)->Result<u64>{
    use std::os::unix::fs::{FileTypeExt,MetadataExt};
    p.check()?;
    if p.mount.canonicalize()?!=p.mount||!fs::symlink_metadata(&p.mount)?.is_dir(){
        return Err("Media mount must be an exact canonical directory".into())
    }
    if !fs::metadata(&p.device)?.file_type().is_block_device(){return Err("Expected a genuine block device".into())}
    if let Some(by)=&p.by_id{
        if !fs::symlink_metadata(by)?.file_type().is_symlink()||by.canonicalize()?!=p.device.canonicalize()?{
            return Err("Physical by-id link no longer identifies selected device".into())
        }
    }else if let Some(backing)=&p.loop_backing{
        let d=p.device.file_name().and_then(|v|v.to_str()).ok_or("Invalid loop device")?;
        let raw=fs::read_to_string(format!("/sys/class/block/{d}/loop/backing_file"))?;
        if Path::new(raw.trim()).canonicalize()?!=backing.canonicalize()?||!fs::symlink_metadata(backing)?.is_file(){
            return Err("Loop backing file identity differs".into())
        }
    }
    let out=Command::new("findmnt").args(["--json","--mountpoint",p.mount.to_str().ok_or("Non-UTF8 mount")?,
        "--output","ID,TARGET,SOURCE,FSTYPE,UUID,MAJ:MIN,OPTIONS"]).env("LC_ALL","C").stdin(Stdio::null()).stderr(Stdio::null()).output()?;
    if !out.status.success()||out.stdout.len()>65536{return Err("Exact mounted filesystem not found".into())}
    let v:Value=serde_json::from_slice(&out.stdout)?;
    let rows=v["filesystems"].as_array().filter(|v|v.len()==1).ok_or("Ambiguous mount identity")?;
    let r=&rows[0];
    let m=fs::metadata(&p.mount)?;let d=fs::metadata(&p.device)?;
    let dev=d.rdev();
    let mm=format!("{}:{}",libc::major(dev),libc::minor(dev));
    if r["target"].as_str()!=p.mount.to_str()||r["uuid"].as_str()!=Some(p.fs_uuid.as_str())||
        !matches!(r["fstype"].as_str(),Some("ext4"|"xfs"|"vfat"|"exfat"|"ntfs3"))||
        r["maj:min"].as_str()!=Some(mm.as_str())||m.dev()!=dev||
        !r["source"].as_str().is_some_and(|s|Path::new(s).canonicalize().is_ok_and(|v|p.device.canonicalize().is_ok_and(|d|d==v)))||
        (write&&!r["options"].as_str().is_some_and(|s|s.split(',').any(|v|v=="rw"))){
        return Err("Mount UUID, device, filesystem, or access state differs".into())
    }
    r["id"].as_u64().or_else(||r["id"].as_str().and_then(|s|s.parse().ok())).ok_or_else(||"Missing mount ID".into())
}
#[cfg(target_os="linux")]
impl Mounted{
    fn open(profile:Profile,write:bool)->Result<Self>{
        use std::os::{fd::AsRawFd,unix::fs::{OpenOptionsExt,MetadataExt}};
        let id=evidence(&profile,write)?;
        let dir=OpenOptions::new().read(true).custom_flags(libc::O_DIRECTORY|libc::O_NOFOLLOW).open(&profile.mount)?;
        if dir.metadata()?.dev()!=fs::metadata(&profile.device)?.rdev()||evidence(&profile,write)?!=id{
            return Err("Media changed during open".into())
        }
        let root=PathBuf::from(format!("/proc/self/fd/{}",dir.as_raw_fd()));
        Ok(Self{profile,dir,root,mount_id:id})
    }
    fn recheck(&self,write:bool)->Result<()>{
        use std::os::unix::fs::MetadataExt;
        if evidence(&self.profile,write)?!=self.mount_id||self.dir.metadata()?.dev()!=fs::metadata(&self.profile.device)?.rdev(){
            return Err("Media removed, remounted or replaced".into())
        }
        Ok(())
    }
    fn read(&self,n:&str)->Result<File>{
        use std::os::unix::fs::OpenOptionsExt;
        if !name(n){return Err("Expected flat media filename".into())}
        let f=OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK).open(self.root.join(n))?;
        if !f.metadata()?.is_file(){return Err("Media source is not an ordinary file".into())}
        Ok(f)
    }
    fn create(&self,n:&str,data:&[u8],sha:&str,l:&ExecutionLimits)->Result<()>{
        use std::os::unix::fs::OpenOptionsExt;
        self.recheck(true)?;
        let mut f=OpenOptions::new().write(true).create_new(true).mode(0o600).open(self.root.join(n))?;
        pinned_copy(ThrottledReader::new(Cursor::new(data),l.clone())?,&mut f,data.len() as u64,sha)?;
        f.sync_all()?;drop(f);self.dir.sync_all()?;
        pinned_copy(ThrottledReader::new(self.read(n)?,l.clone())?,std::io::sink(),data.len() as u64,sha)?;
        self.recheck(true)?;Ok(())
    }
    fn separate(&self,path:&Path)->Result<()>{
        let parent=path.parent().ok_or("Explicit local parent required")?.canonicalize()?;
        if parent.starts_with(&self.profile.mount)||self.profile.mount.starts_with(path){
            return Err("Local archive/key/destination must be separate from selected media".into())
        }
        Ok(())
    }
}
fn limits(rate:Option<u64>)->Result<ExecutionLimits>{
    let l=ExecutionLimits{max_transfer_bytes_per_sec:rate,..Default::default()};l.check_host()?;Ok(l)
}
#[cfg(target_os="linux")]
pub fn read_media(p:Profile,n:&str,bytes:u64,sha:&str,dest:&Path,recipient:Option<&str>,identity:Option<&Path>,rate:Option<u64>)->Result<Value>{
    let importing=recipient.is_some();
    if !name(n)||bytes==0||bytes>if importing{PLAIN}else{CIPHER}||(!importing&&identity.is_none()){
        return Err("Exact bounded media file and one role required".into())
    }
    let sha=backup_digest(sha)?;private_new_target(dest)?;
    let m=Mounted::open(p,false)?;m.separate(dest)?;let l=limits(rate)?;
    if let Some(id)=identity{m.separate(id)?;}
    // Encrypt/authenticate in a private local staging directory. Publish only
    // after the exact media has been independently re-proven.
    let parent=dest.parent().ok_or("Missing destination parent")?;
    let stage=tempfile::tempdir_in(parent)?;let path=stage.path().join("sealed.age");
    let r=ThrottledReader::new(m.read(n)?,l)?;
    let receipt=if let Some(recipient)=recipient{
        let (cb,cs)=encrypt_reader(r,bytes,&sha,recipient,&path)?;
        json!({"plugin":"removable","direction":"b-in","bytes":bytes,"sha256":sha,"ciphertext_bytes":cb,"ciphertext_sha256":cs,"encrypted":true,"stage":"preview"})
    }else{
        recover_reader(r,bytes,&sha,identity.ok_or("Missing age identity")?,&path)?;
        json!({"plugin":"removable","direction":"r-in","ciphertext_bytes":bytes,"ciphertext_sha256":sha,"age_authenticated":true,"stage":"preview"})
    };
    m.recheck(false)?;fs::hard_link(&path,dest)?;Ok(receipt)
}
#[cfg(target_os="linux")]
pub fn write_media(p:Profile,n:&str,archive:&Path,identity:&Path,bytes:u64,sha:&str,confirm:&str,restore:bool,rate:Option<u64>)->Result<Value>{
    if !name(n)||confirm!=p.confirmation(n)||bytes==0||bytes>if restore{PLAIN}else{CIPHER}||
        (restore&&!n.starts_with("restored-"))||(!restore&&(!n.starts_with("archive-")||!n.ends_with(".age"))){
        return Err("Exact new media filename and UUID confirmation required".into())
    }
    let sha=backup_digest(sha)?;let m=Mounted::open(p,true)?;m.separate(archive)?;m.separate(identity)?;
    let l=limits(rate)?;
    let data=if restore{decrypt_pinned_raw(archive,identity,bytes,&sha)?}else{
        let mut d=Zeroizing::new(Vec::with_capacity(bytes as usize));
        pinned_copy(private_cipher(archive)?,&mut *d,bytes,&sha)?;
        let t=tempfile::tempdir()?;let path=t.path().join("verified.age");
        let mut f=create_private_cipher(&path)?;f.write_all(d.as_slice())?;f.sync_all()?;drop(f);auth_age(&path,identity)?;d
    };
    m.create(n,data.as_slice(),&sha,&l)?;
    Ok(json!({"plugin":"removable","direction":if restore{"r-out"}else{"b-out"},"filename":n,"fs_uuid":m.profile.fs_uuid,
        "bytes":bytes,"sha256":sha,"encrypted":!restore,"create_only":true,"readback_verified":true,"stage":"preview"}))
}
#[cfg(not(target_os="linux"))]
pub fn read_media(_:Profile,_:&str,_:u64,_:&str,_:&Path,_:Option<&str>,_:Option<&Path>,_:Option<u64>)->Result<Value>{Err("Physical media guard not yet implemented for this platform".into())}
#[cfg(not(target_os="linux"))]
pub fn write_media(_:Profile,_:&str,_:&Path,_:&Path,_:u64,_:&str,_:&str,_:bool,_:Option<u64>)->Result<Value>{Err("Physical media guard not yet implemented for this platform".into())}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn safe_names(){assert!(name("archive-a.age"));assert!(!name("../x"));assert!(!name("a/b"));assert!(!name(".hidden"));}
}
