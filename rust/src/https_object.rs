//! Shared pinned stream and age publication primitives plus transitional HTTP adapter.
//! The protocol implementation is built independently in plugins/http.
use crate::cloud_drive::{private_new_target,private_cipher,create_private_cipher,auth_age};
use sha2::{Digest,Sha256};
use std::{fs,io::{Read,Write},path::Path,process::{Command,Stdio}};
use zeroize::Zeroizing;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
pub fn pinned_copy(mut reader:impl Read,mut out:impl Write,bytes:u64,sha:&str)->Result<()>{
    let mut hash=Sha256::new();let mut buf=Zeroizing::new([0u8;65536]);let mut n=0u64;
    loop{
        let k=reader.read(&mut buf[..])?;if k==0{break;}
        n=n.checked_add(k as u64).ok_or("Object length overflow")?;
        if n>bytes{return Err("Object exceeds pinned size".into())}
        hash.update(&buf[..k]);out.write_all(&buf[..k])?;
    }
    out.flush()?;
    if n!=bytes||hex::encode(hash.finalize())!=sha{return Err("Independent object SHA256/length mismatch".into())}
    Ok(())
}
pub fn encrypt_reader(reader:impl Read,bytes:u64,sha:&str,recipient:&str,dest:&Path)->Result<(u64,String)>{
    if !recipient.starts_with("age1")||recipient.len()>160||!recipient.bytes().all(|b|b.is_ascii_alphanumeric()){
        return Err("Expected public age recipient".into())
    }
    let dir=private_new_target(dest)?;let tmp=tempfile::tempdir_in(dir)?;
    let path=tmp.path().join("sealed.age");let f=create_private_cipher(&path)?;
    let mut age=Command::new("age").args(["-r",recipient]).stdin(Stdio::piped())
        .stdout(Stdio::from(f.try_clone()?)).stderr(Stdio::null()).spawn()?;
    let result=match age.stdin.take(){Some(pipe)=>pinned_copy(reader,pipe,bytes,sha),None=>Err("Missing age input".into())};
    if result.is_err(){let _=age.kill();}
    let status=age.wait()?;result?;
    if !status.success(){return Err("Age encryption failed".into())}
    f.sync_all()?;drop(f);
    let result=crate::cloud_drive::backup_copy(private_cipher(&path)?,std::io::sink(),bytes.saturating_add(16*1024*1024))?;
    fs::hard_link(&path,dest)?;
    Ok(result)
}
pub fn recover_reader(reader:impl Read,bytes:u64,sha:&str,identity:&Path,dest:&Path)->Result<()>{
    let dir=private_new_target(dest)?;let tmp=tempfile::tempdir_in(dir)?;
    let path=tmp.path().join("verified.age");let mut f=create_private_cipher(&path)?;
    pinned_copy(reader,&mut f,bytes,sha)?;f.sync_all()?;drop(f);
    auth_age(&path,identity)?;fs::hard_link(&path,dest)?;Ok(())
}

#[cfg(feature="legacy-http")]
#[path="../plugins/http/src/adapter.rs"]
mod adapter;
#[cfg(feature="legacy-http")]
pub use adapter::{Profile,backup,recover};
