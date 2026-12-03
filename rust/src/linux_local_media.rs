//! Linux-only pinned block-backed media transport. Never mounts, formats,
//! writes raw sectors or stores LUKS passwords. All media I/O uses an opened
//! directory descriptor rather than the mountpoint name.
use crate::{archive,execution_policy::StreamBudget};
use serde::Serialize;
use std::{fs::{self,File,OpenOptions},io::{Read,Write},os::{fd::AsRawFd,unix::fs::{FileTypeExt,MetadataExt,OpenOptionsExt}},path::{Path,PathBuf}};
type Res<T>=Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[derive(Clone,Debug)]
pub struct Media{pub mountpoint:PathBuf,pub uuid:String,pub luks_uuid:Option<String>}
#[derive(Clone,Debug,Serialize,PartialEq,Eq)]
pub struct Evidence{pub uuid:String,pub luks_uuid:Option<String>,pub mount_id:u64,pub read_only:bool,pub filesystem:String}
struct Pinned{media:Media,dir:File,evidence:Evidence}
fn valid_uuid(s:&str)->bool{
    !s.is_empty()&&s.len()<=64&&s.bytes().all(|b|b.is_ascii_hexdigit()||b==b'-')&&s.bytes().any(|b|b.is_ascii_hexdigit())
}
fn flat(s:&str)->bool{
    !s.is_empty()&&s.len()<=180&&!s.starts_with('.')&&!s.contains("..")&&s.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'.'|b'-'|b'_'))
}
fn name(s:&str)->Res<()>{
    if !flat(s)||!s.ends_with(".tar.gz.age"){return Err("Expected safe flat archive filename".into());}Ok(())
}
fn decode(s:&str)->Res<String>{
    let a=s.as_bytes();let mut b=Vec::new();let mut i=0;
    while i<a.len(){
        if a[i]==b'\\'{
            if i+3>=a.len()||!a[i+1..=i+3].iter().all(|c|matches!(c,b'0'..=b'7')){return Err("Invalid mount escape".into());}
            let x=(a[i+1]-b'0') as u16*64+(a[i+2]-b'0') as u16*8+(a[i+3]-b'0') as u16;
            b.push(u8::try_from(x)?);i+=4;
        }else{b.push(a[i]);i+=1;}
    }
    Ok(String::from_utf8(b)?)
}
impl Media{
    fn validate(&self)->Res<()>{
        if !self.mountpoint.is_absolute()||self.mountpoint==Path::new("/")||!valid_uuid(&self.uuid)||
            self.luks_uuid.as_deref().is_some_and(|s|!valid_uuid(s)||s.replace('-',"").len()!=32){
            return Err("Invalid explicit media mount and UUID".into());
        }Ok(())
    }
}
fn inspect_open(m:&Media,dir:&File)->Res<Evidence>{
    m.validate()?;
    let canonical=fs::canonicalize(&m.mountpoint)?;
    if canonical!=m.mountpoint{return Err("Media must be a canonical mountpoint".into());}
    let current=fs::symlink_metadata(&canonical)?;
    let opened=dir.metadata()?;
    if !current.is_dir()||current.dev()!=opened.dev()||current.ino()!=opened.ino()||opened.dev()==fs::metadata("/")?.dev(){
        return Err("Media mount changed or is on system root filesystem".into());
    }
    let fd=fs::read_to_string(format!("/proc/self/fdinfo/{}",dir.as_raw_fd()))?;
    let mount_id=fd.lines().find_map(|s|s.strip_prefix("mnt_id:")).ok_or("Missing kernel mount ID")?.trim().parse::<u64>()?;
    let dev=format!("{}:{}",libc::major(opened.dev()),libc::minor(opened.dev()));
    let mut found=None;
    for line in fs::read_to_string("/proc/self/mountinfo")?.lines(){
        let (l,r)=line.split_once(" - ").ok_or("Invalid mountinfo")?;
        let left:Vec<_>=l.split_whitespace().collect();let right:Vec<_>=r.split_whitespace().collect();
        if left.len()<6||right.len()<3{return Err("Invalid mountinfo fields".into());}
        let mp=PathBuf::from(decode(left[4])?);
        if mp!=canonical&&mp.starts_with(&canonical){return Err("Nested mount under local media refused".into());}
        if left[0].parse::<u64>()?!=mount_id{continue;}
        if found.is_some()||mp!=canonical||left[2]!=dev||decode(left[3])?!="/"||
            !matches!(right[0],"ext4"|"xfs"){
            return Err("Expected exact dedicated ext4/xfs block mount, not a subtree or network mount".into());
        }
        let source=PathBuf::from(decode(right[1])?);
        if !source.starts_with("/dev"){return Err("Expected local block source".into());}
        let src=fs::metadata(source)?;
        let by_uuid=fs::metadata(Path::new("/dev/disk/by-uuid").join(&m.uuid))?;
        if !src.file_type().is_block_device()||!by_uuid.file_type().is_block_device()||
            src.rdev()!=opened.dev()||by_uuid.rdev()!=opened.dev(){
            return Err("Filesystem UUID or device mismatch".into());
        }
        let dm=match fs::read_to_string(Path::new("/sys/dev/block").join(&dev).join("dm/uuid")){
            Ok(v)=>Some(v.trim().to_owned()),
            Err(e) if e.kind()==std::io::ErrorKind::NotFound=>None,
            Err(e)=>return Err(e.into())
        };
        match (&m.luks_uuid,dm.as_deref()){
            (Some(expected),Some(actual)) if actual.starts_with(&format!("CRYPT-LUKS2-{}-",expected.replace('-',"").to_ascii_lowercase()))=>{},
            (None,None)=>{},
            _=>return Err("Explicit LUKS2 identity mismatch or unsupported mapper".into())
        }
        found=Some(Evidence{uuid:m.uuid.clone(),luks_uuid:m.luks_uuid.clone(),mount_id,
            read_only:!left[5].split(',').any(|s|s=="rw")||!right[2].split(',').any(|s|s=="rw"),
            filesystem:right[0].into()});
    }
    found.ok_or_else(||"Pinned mount absent from mount table".into())
}
impl Pinned{
    fn open(m:&Media)->Res<Self>{
        m.validate()?;
        let dir=OpenOptions::new().read(true).custom_flags(libc::O_DIRECTORY|libc::O_NOFOLLOW|libc::O_CLOEXEC).open(&m.mountpoint)?;
        let evidence=inspect_open(m,&dir)?;
        Ok(Self{media:m.clone(),dir,evidence})
    }
    fn check(&self)->Res<()>{
        if inspect_open(&self.media,&self.dir)?!=self.evidence{return Err("Media changed during operation".into());}Ok(())
    }
    fn root(&self)->PathBuf{PathBuf::from(format!("/proc/self/fd/{}",self.dir.as_raw_fd()))}
    fn writable(&self)->Res<()>{if self.evidence.read_only{return Err("Read-only media".into());}self.check()}
    fn outside(&self,p:&Path)->Res<PathBuf>{
        let p=fs::canonicalize(p)?;
        if p.starts_with(&self.media.mountpoint)||self.media.mountpoint.starts_with(&p)||
            fs::metadata(&p)?.dev()==self.dir.metadata()?.dev(){
            return Err("Local path must be separate from pinned media".into());
        }Ok(p)
    }
}
pub fn inspect(m:&Media)->Res<Evidence>{Ok(Pinned::open(m)?.evidence)}
fn side(p:&Path)->PathBuf{let mut n=p.as_os_str().to_os_string();n.push(".sha256");PathBuf::from(n)}
const LIMIT:u64=128*1024*1024*1024;
fn copy_new(src:&Path,dst:&Path,limit:u64,bps:Option<u64>)->Res<()>{
    if !fs::symlink_metadata(src)?.is_file(){return Err("Expected ordinary encrypted file".into());}
    let mut budget=StreamBudget::new(bps)?;
    let mut input=OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK).open(src)?;
    let meta=input.metadata()?;
    if !meta.is_file()||meta.len()==0||meta.len()>limit{return Err("Invalid media file".into());}
    let mut output=OpenOptions::new().write(true).create_new(true).mode(0o600).open(dst)?;
    let mut bytes=0u64;let mut buf=[0u8;65536];
    loop{
        let n=input.read(&mut buf)?;if n==0{break;}
        bytes=bytes.checked_add(n as u64).ok_or("Media length overflow")?;
        if bytes>limit{return Err("Media file exceeds bound".into());}
        budget.write_all(&mut output,&buf[..n])?;
    }
    if bytes!=meta.len()||input.metadata()?.len()!=meta.len(){return Err("Media file changed during copy".into());}
    output.flush()?;output.sync_all()?;Ok(())
}
fn pair(src:&Path,dst:&Path,bps:Option<u64>)->Res<()>{
    if !fs::symlink_metadata(&side(src))?.is_file(){return Err("Missing encrypted completion marker".into());}
    if fs::symlink_metadata(dst).is_ok()||fs::symlink_metadata(side(dst)).is_ok(){return Err("Media archive or marker exists".into());}
    copy_new(src,dst,LIMIT,bps)?;
    // Marker last. An interrupted write is retained for explicit reconciliation.
    copy_new(&side(src),&side(dst),4096,bps)
}
/// B-Out, encrypted full archive with readback, create-only.
pub fn backup_to(m:&Media,source:&Path,filename:&str,recipient:&str,key:&Path,bps:Option<u64>)->Res<usize>{
    name(filename)?;let p=Pinned::open(m)?;p.writable()?;
    let source=p.outside(source)?;let key=p.outside(key)?;
    if key.starts_with(&source){return Err("Identity inside source tree".into());}
    let tmp=tempfile::tempdir()?;let tmp_path=p.outside(tmp.path())?;
    if tmp_path.starts_with(&source){return Err("Encrypted staging inside source".into());}
    let local=tmp_path.join(filename);
    let count=archive::create(&source,&local,recipient,"local-disk")?;
    if archive::verify(&local,&key)?!=count{return Err("Staged archive verification failed".into());}
    p.writable()?;
    let remote=p.root().join(filename);
    pair(&local,&remote,bps)?;
    p.dir.sync_all()?;p.check()?;
    let readback=tmp_path.join("readback");fs::create_dir(&readback)?;
    let actual=readback.join(filename);pair(&remote,&actual,None)?;
    if fs::read(side(&actual))?!=fs::read(side(&local))?||archive::verify(&actual,&key)?!=count{
        return Err("Independent media readback failed".into());
    }
    p.check()?;Ok(count)
}
/// R-In, authenticated ciphertext read into a fresh local restore directory.
pub fn restore_from(m:&Media,filename:&str,key:&Path,dest:&Path)->Res<usize>{
    name(filename)?;let p=Pinned::open(m)?;
    let key=p.outside(key)?;
    let parent=p.outside(dest.parent().ok_or("Explicit destination parent required")?)?;
    let dest=parent.join(dest.file_name().ok_or("Missing destination name")?);
    if fs::symlink_metadata(&dest).is_ok(){return Err("Restore destination exists".into());}
    let tmp=tempfile::tempdir()?;let local=p.outside(tmp.path())?.join(filename);
    pair(&p.root().join(filename),&local,None)?;p.check()?;
    let count=archive::verify(&local,&key)?;
    if archive::extract(&local,&key,&dest)?.len()!=count{return Err("Restore member count mismatch".into());}Ok(count)
}
/// B-In, explicit immutable read-only source child. Stage only ciphertext.
pub fn backup_from(m:&Media,folder:&str,dest:&Path,recipient:&str,key:&Path,attested:bool)->Res<usize>{
    if !flat(folder)||!attested{return Err("Explicit quiescent read-only source attestation required".into());}
    let p=Pinned::open(m)?;
    if !p.evidence.read_only{return Err("Media input must be read-only".into());}
    let key=p.outside(key)?;
    let parent=p.outside(dest.parent().ok_or("Explicit destination parent required")?)?;
    let filename=dest.file_name().and_then(|v|v.to_str()).ok_or("Invalid archive filename")?;
    name(filename)?;
    let dest=parent.join(filename);
    let tmp=tempfile::tempdir()?;let local=p.outside(tmp.path())?.join(filename);
    let count=archive::create(&p.root().join(folder),&local,recipient,"local-disk")?;
    p.check()?;
    if archive::verify(&local,&key)?!=count{return Err("Source archive authentication failed".into());}
    pair(&local,&dest,None)?;
    if archive::verify(&dest,&key)?!=count{return Err("Local archive readback failed".into());}
    Ok(count)
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn ordinary_directory_and_wrong_mount_never_accepted(){
        let dir=tempfile::tempdir().unwrap();
        let m=Media{mountpoint:dir.path().to_path_buf(),uuid:"1234-abcd".into(),luks_uuid:None};
        assert!(inspect(&m).is_err());
        assert!(name("../bad.tar.gz.age").is_err());
        assert!(name("backup.tar.gz.age").is_ok());
        assert!(decode(r"a\777").is_err());
    }
}
