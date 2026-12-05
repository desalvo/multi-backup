//! Bounded provider-neutral ciphertext and checksum transport.
use std::{fs::{self,File,OpenOptions},io::{Read,Write},path::{Path,PathBuf}};
use sha2::{Digest,Sha256};
use multi_backup_core::execution_policy::StreamBudget;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
pub(crate) fn side(path:&Path)->PathBuf{PathBuf::from(format!("{}.sha256",path.display()))}
fn input(path:&Path)->Result<File>{
    let meta=fs::symlink_metadata(path)?;
    if !meta.is_file(){return Err("Only ordinary ciphertext or checksum marker".into())}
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
        n=n.checked_add(k as u64).ok_or("archive length overflow")?;
        if n>cap{return Err("archive exceeds configured size".into())}
        h.update(&buf[..k]);if let Some(out)=output.as_mut(){budget.write_all(out,&buf[..k])?;}
    }
    if let Some(mut out)=output{out.flush()?;out.sync_all()?;}
    Ok((n,hex::encode(h.finalize())))
}
