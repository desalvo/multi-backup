//! OpenAFS encrypted archive B-Out/R-In candidate.
//! No mount creation, ACL changes, volume destruction or plaintext remote
//! writes. AFS client token and exact operator-pinned RW volume are required.
use crate::{archive,execution_policy::StreamBudget};
use serde::Deserialize;
use serde_json::{json,Value};
use sha2::{Digest,Sha256};
use std::{fs::{self,File,OpenOptions},io::{Read,Write},path::{Path,PathBuf},process::{Command,Stdio}};
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile{pub cell:String,pub volume:String,pub volume_id:u32,pub mount:PathBuf}
fn ident(s:&str)->bool{
    !s.is_empty()&&s.len()<=253&&s.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'.'|b'-'|b'_'))&&!s.contains("..")
}
fn name(s:&str)->bool{
    s.ends_with(".tar.gz.age")&&s.len()>11&&s.len()<=150&&!s.starts_with('.')&&!s.contains("..")&&
        s.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'.'|b'-'|b'_'))
}
fn sha(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_hexdigit())}
fn fs_call(args:&[&str])->Result<String>{
    let out=Command::new("fs").env("LC_ALL","C").args(args).stdin(Stdio::null()).stderr(Stdio::null()).output()?;
    if !out.status.success()||out.stdout.len()>16384{return Err("OpenAFS fs command failed".into())}
    Ok(String::from_utf8(out.stdout)?)
}
fn parse_fid(raw:&str)->Option<(u32,u32,u32)>{
    // fs getfid on Unix prints: File <path> (536870918.1.1) contained in volume 536870918
    let (_,suffix)=raw.rsplit_once(" (")?;
    let (tuple,rest)=suffix.split_once(')')?;
    let mut nums=tuple.split('.').map(|s|s.parse::<u32>().ok());
    let id=nums.next()??;let vnode=nums.next()??;let unique=nums.next()??;
    if nums.next().is_some()||rest.trim().strip_prefix("contained in volume ")?.parse::<u32>().ok()!=Some(id){return None}
    Some((id,vnode,unique))
}
fn parse_cell(raw:&str,cell:&str)->bool{
    raw.trim().ends_with(&format!(" lives in cell '{cell}'"))
}
fn parse_mount(raw:&str,cell:&str,volume:&str)->bool{
    let suffix=raw.trim().rsplit_once(" is a mount point for volume '").map(|(_,s)|s);
    suffix==Some(format!("%{cell}:{volume}'").as_str())||suffix==Some(format!("%{volume}'").as_str())
}
impl Profile{
    pub fn load(path:&Path)->Result<Self>{
        let raw=crate::protected_config::read_owner_only(path,16384)?;
        let p:Self=serde_json::from_slice(&raw)?;p.check()?;Ok(p)
    }
    fn check(&self)->Result<()>{
        if !cfg!(target_os="linux")||!ident(&self.cell)||!ident(&self.volume)||self.volume_id==0||
            !self.mount.is_absolute()||!self.mount.starts_with(Path::new("/afs").join(format!(".{}",self.cell)))||
            self.mount.components().any(|c|matches!(c,std::path::Component::ParentDir|std::path::Component::CurDir)){
            return Err("Linux AFS explicit cell/volume ID/RW mount required".into())
        }
        Ok(())
    }
    fn prove(&self,write:bool)->Result<PathBuf>{
        self.check()?;
        let meta=fs::symlink_metadata(&self.mount)?;
        if !meta.is_dir()||meta.file_type().is_symlink()||self.mount.canonicalize()?!=self.mount{
            return Err("AFS mount must be an exact ordinary canonical volume mount".into())
        }
        let m=self.mount.to_str().ok_or("Non-UTF8 AFS mount")?;
        if !parse_cell(&fs_call(&["whichcell","-path",m])?,&self.cell)||
            !parse_mount(&fs_call(&["lsmount","-dir",m])?,&self.cell,&self.volume)||
            parse_fid(&fs_call(&["getfid","-path",m])?)!=Some((self.volume_id,1,1)){
            return Err("AFS volume name/cell/FID not proven".into())
        }
        let token=Command::new("tokens").env("LC_ALL","C").stdin(Stdio::null()).stderr(Stdio::null()).output()?;
        if !token.status.success()||token.stdout.len()>32768||
            !String::from_utf8(token.stdout)?.lines().any(|l|l.contains(&format!("afs@{} ",self.cell))&&l.contains("[Expires")){
            return Err("Authenticated AFS cell token required".into())
        }
        let rights=fs_call(&["getcalleraccess","-path",m])?;
        let rights=rights.trim().rsplit_once(" is ").map(|(_,v)|v).ok_or("Cannot prove AFS access")?;
        if !rights.contains('r')||!rights.contains('l')||(write&&(!rights.contains('i')||!rights.contains('w'))){
            return Err("AFS caller lacks required volume rights".into())
        }
        Ok(self.mount.clone())
    }
    fn confirmation(&self,name:&str)->String{format!("NEW-AFS-ARCHIVE:{}:{}:{}:{}",self.cell,self.volume,self.volume_id,name)}
}
pub(crate) fn side(path:&Path)->PathBuf{PathBuf::from(format!("{}.sha256",path.display()))}
fn input(path:&Path)->Result<File>{
    let meta=fs::symlink_metadata(path)?;
    if !meta.is_file(){return Err("Only ordinary AFS ciphertext or checksum marker".into())}
    let mut options=OpenOptions::new();options.read(true);
    #[cfg(unix)]{use std::os::unix::fs::OpenOptionsExt;options.custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK);}
    let f=options.open(path)?;
    if !f.metadata()?.is_file(){return Err("Unsafe opened file".into())}
    Ok(f)
}
pub(crate) fn transfer(src:&Path,dst:Option<&Path>,cap:u64,budget:&mut StreamBudget)->Result<(u64,String)>{
    let mut reader=input(src)?;
    let mut output=if let Some(dst)=dst{
        let mut o=OpenOptions::new();o.write(true).create_new(true);
        #[cfg(unix)]{use std::os::unix::fs::OpenOptionsExt;o.mode(0o600);}
        Some(o.open(dst)?)
    }else{None};
    let mut n=0u64;let mut h=Sha256::new();let mut buf=[0u8;65536];
    loop{
        let k=reader.read(&mut buf)?;if k==0{break;}
        n=n.checked_add(k as u64).ok_or("AFS archive length overflow")?;
        if n>cap{return Err("AFS archive exceeds configured size".into())}
        h.update(&buf[..k]);if let Some(out)=output.as_mut(){budget.write_all(out,&buf[..k])?;}
    }
    if let Some(mut out)=output{out.flush()?;out.sync_all()?;}
    Ok((n,hex::encode(h.finalize())))
}
fn flush(path:&Path)->Result<()>{
    fs_call(&["flush","-path",path.to_str().ok_or("Non-UTF8 AFS archive")?])?;Ok(())
}
const MAX:u64=32*1024*1024*1024;
pub fn backup(profile:Profile,source:&Path,filename:&str,recipient:&str,identity:&Path,confirm:&str,rate:Option<u64>)->Result<Value>{
    if !name(filename)||confirm!=profile.confirmation(filename){return Err("Exact AFS volume ID/new archive confirmation required".into())}
    let mount=profile.prove(true)?;
    if !fs::symlink_metadata(source)?.is_dir()||!fs::symlink_metadata(identity)?.is_file(){return Err("Ordinary source directory and private identity required".into())}
    let source=source.canonicalize()?;let identity=identity.canonicalize()?;
    if source.starts_with(&mount)||mount.starts_with(&source)||identity.starts_with(&mount)||identity.starts_with(&source){
        return Err("Source, private identity and AFS destination must be separate".into())
    }
    let stage=tempfile::tempdir()?;let sealed=stage.path().join(filename);
    let members=archive::create(&source,&sealed,recipient,"multi-backup/afs-output")?;
    if archive::verify(&sealed,&identity)?!=members{return Err("Local age archive verification failed".into())}
    let mut budget=StreamBudget::new(rate)?;
    let target=mount.join(filename);let marker=side(&target);
    if fs::symlink_metadata(&target).is_ok()||fs::symlink_metadata(&marker).is_ok(){return Err("AFS target or completion marker already exists".into())}
    profile.prove(true)?;
    let expected=transfer(&sealed,Some(&target),MAX,&mut budget)?;
    flush(&target)?;
    let mut unlimited=StreamBudget::new(None)?;
    if transfer(&target,None,MAX,&mut unlimited)?!=expected{return Err("AFS independent ciphertext readback differs".into())}
    // Publish marker only after readback. A failed transfer leaves an incomplete
    // new object for explicit reconciliation; never delete or overwrite it.
    let marker_expected=transfer(&side(&sealed),Some(&marker),4096,&mut budget)?;
    flush(&marker)?;
    if transfer(&marker,None,4096,&mut unlimited)?!=marker_expected{return Err("AFS marker readback differs".into())}
    profile.prove(false)?;
    Ok(json!({"plugin":"afs","direction":"b-out","cell":profile.cell,"volume":profile.volume,"volume_id":profile.volume_id,
        "filename":filename,"ciphertext_bytes":expected.0,"ciphertext_sha256":expected.1,"members":members,
        "encrypted":true,"create_only":true,"independent_readback":true,"stage":"preview"}))
}
pub fn recover(profile:Profile,filename:&str,identity:&Path,expected_bytes:u64,expected_sha:&str,dest:&Path)->Result<Value>{
    if !name(filename)||!sha(expected_sha)||expected_bytes==0||expected_bytes>MAX||fs::symlink_metadata(dest).is_ok(){
        return Err("Pinned AFS archive and new recovery directory required".into())
    }
    let mount=profile.prove(false)?;
    let parent=dest.parent().ok_or("Explicit destination parent required")?.canonicalize()?;
    if parent.starts_with(&mount)||identity.canonicalize()?.starts_with(&mount){
        return Err("Restore and key must be outside AFS source".into())
    }
    let stage=tempfile::tempdir()?;let target=mount.join(filename);let marker=side(&target);
    let local=stage.path().join(filename);let mut budget=StreamBudget::new(None)?;
    flush(&marker)?;flush(&target)?;
    transfer(&marker,Some(&side(&local)),4096,&mut budget)?;
    let (n,digest)=transfer(&target,Some(&local),expected_bytes,&mut budget)?;
    if n!=expected_bytes||!digest.eq_ignore_ascii_case(expected_sha){return Err("Pinned AFS ciphertext identity differs".into())}
    profile.prove(false)?;
    let members=archive::verify(&local,identity)?;
    if archive::extract(&local,identity,dest)?.len()!=members{return Err("AFS recovered inventory differs".into())}
    Ok(json!({"plugin":"afs","direction":"r-in","volume_id":profile.volume_id,"members":members,
        "ciphertext_sha256":digest,"age_authenticated":true,"create_only":true,"stage":"preview"}))
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn exact_afs_evidence_parsers(){
        assert_eq!(parse_fid("File /afs/.example.org/archive (536870918.1.1) contained in volume 536870918\n"),Some((536870918,1,1)));
        assert!(parse_fid("File /afs/.example.org/archive (536870918.1.1) contained in volume 1").is_none());
        assert!(parse_cell("File /afs/.example.org/archive lives in cell 'example.org'\n","example.org"));
        assert!(!parse_cell("File /afs/.example.org/archive lives in cell 'wrong.org'","example.org"));
        assert!(parse_mount("'/afs/.example.org/archive' is a mount point for volume '%example.org:backup'","example.org","backup"));
        assert!(!parse_mount("'/afs/.example.org/archive' is a mount point for volume '#example.org:backup'","example.org","backup"));
    }
    #[test]fn ciphertext_transport_refuses_overwrite(){
        let t=tempfile::tempdir().unwrap();let src=t.path().join("cipher");let dest=t.path().join("new");
        fs::write(&src,b"ciphertext-fixture").unwrap();
        let mut b=StreamBudget::new(None).unwrap();
        let v=transfer(&src,Some(&dest),1024,&mut b).unwrap();
        assert_eq!(v,transfer(&dest,None,1024,&mut b).unwrap());
        assert!(transfer(&src,Some(&dest),1024,&mut b).is_err());
        assert_eq!(fs::read(dest).unwrap(),b"ciphertext-fixture");
    }
}
