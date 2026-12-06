//! Bounded provider-neutral ciphertext and checksum transport.
use std::{fs::{self,File,OpenOptions},io::{Read,Write},path::{Path,PathBuf},os::unix::fs::MetadataExt};
use sha2::{Digest,Sha256};
use multi_backup_core::execution_policy::StreamBudget;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
pub(crate) fn side(path:&Path)->PathBuf{PathBuf::from(format!("{}.sha256",path.display()))}
fn same(a:&fs::Metadata,b:&fs::Metadata)->bool{
    a.is_file()&&b.is_file()&&a.nlink()==1&&b.nlink()==1&&a.dev()==b.dev()&&a.ino()==b.ino()&&a.len()==b.len()&&
    a.mtime()==b.mtime()&&a.mtime_nsec()==b.mtime_nsec()&&a.ctime()==b.ctime()&&a.ctime_nsec()==b.ctime_nsec()
}
fn input(path:&Path)->Result<File>{
    let meta=fs::symlink_metadata(path)?;
    if !meta.is_file(){return Err("Only ordinary ciphertext or checksum marker".into())}
    let mut options=OpenOptions::new();options.read(true);
    #[cfg(unix)]{use std::os::unix::fs::OpenOptionsExt;options.custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK);}
    let f=options.open(path)?;
    if !same(&meta,&f.metadata()?){return Err("Unsafe or replaced ciphertext file".into())}
    Ok(f)
}
pub(crate) fn transfer(src:&Path,dst:Option<&Path>,cap:u64,budget:&mut StreamBudget)->Result<(u64,String)>{
    let mut reader=input(src)?;
    let before=reader.metadata()?;
    if before.len()>cap{return Err("Ciphertext source exceeds configured size".into());}
    let mut output=if let Some(dst)=dst{
        let mut o=OpenOptions::new();o.write(true).create_new(true);
        #[cfg(unix)]{use std::os::unix::fs::OpenOptionsExt;o.mode(0o600);}
        Some(o.open(dst)?)
    }else{None};
    let mut n=0u64;let mut h=Sha256::new();let mut buf=[0u8;65536];
    loop{
        let k=reader.read(&mut buf)?;if k==0{break;}
        n=n.checked_add(k as u64).ok_or("archive length overflow")?;
        if n>cap{return Err("archive exceeds configured size".into())}
        h.update(&buf[..k]);if let Some(out)=output.as_mut(){budget.write_all(out,&buf[..k])?;}
    }
    if n!=before.len()||!same(&before,&reader.metadata()?)||!same(&before,&fs::symlink_metadata(src)?){
        return Err("Ciphertext source changed during transfer; do not retry an existing target".into());
    }
    if let Some(mut out)=output{
        out.flush()?;out.sync_all()?;
        if let Some(path)=dst{
            if !same(&out.metadata()?,&fs::symlink_metadata(path)?) {return Err("Ciphertext target replaced".into());}
        }
    }
    Ok((n,hex::encode(h.finalize())))
}

#[cfg(test)]mod tests{
 use super::*;
 #[test]fn rejects_hardlinks_and_existing_targets(){
  let d=tempfile::tempdir().unwrap();
  let src=d.path().join("source");let dst=d.path().join("dest");
  fs::write(&src,b"ciphertext").unwrap();
  let link=d.path().join("link");fs::hard_link(&src,&link).unwrap();
  let mut budget=StreamBudget::new(None).unwrap();
  assert!(transfer(&src,Some(&dst),1024,&mut budget).is_err());
  assert!(!dst.exists());fs::remove_file(&link).unwrap();
  assert_eq!(transfer(&src,Some(&dst),1024,&mut budget).unwrap().0,10);
  assert!(transfer(&src,Some(&dst),1024,&mut budget).is_err());
  assert_eq!(fs::read(&dst).unwrap(),b"ciphertext");
 }
}
