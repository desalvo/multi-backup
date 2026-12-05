//! Bounded database snapshots. Only Linux operational tasks are supported.
use std::{fs::{self,File,OpenOptions},io::{Read,Write},path::Path,
    os::unix::{fs::{MetadataExt,OpenOptionsExt},process::CommandExt},
    process::{Command,Stdio}};
use sha2::{Digest,Sha256};
use zeroize::Zeroizing;
use multi_backup_core::{cloud_drive,https_object,protected_config};
pub type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
pub const MAX:u64=8*1024*1024;
pub fn safe_path(path:&Path)->bool{
    path.is_absolute()&&path.to_str().is_some_and(|s|s.len()<=1024&&
        s.strip_prefix('/').is_some_and(|v|!v.is_empty()&&v.split('/').all(|c|
            !c.is_empty()&&c!="."&&c!=".."&&c.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'-'|b'_'|b'.')))))
}
pub fn private_dir(path:&Path)->Result<()>{
    if !safe_path(path)||path.canonicalize()?!=path{return Err("Canonical private directory required".into());}
    let m=fs::symlink_metadata(path)?;
    if !m.is_dir()||m.uid()!=unsafe{libc::geteuid()}||m.mode()&0o077!=0{return Err("Owner-private directory required".into());}
    Ok(())
}
pub fn parent(path:&Path)->Result<&Path>{
    if !safe_path(path){return Err("Absolute safe path required".into());}
    let p=path.parent().ok_or("Missing parent")?;private_dir(p)?;Ok(p)
}
pub fn absent(path:&Path)->Result<()>{
    match fs::symlink_metadata(path){
        Err(e) if e.kind()==std::io::ErrorKind::NotFound=>Ok(()),
        _=>Err("New destination required".into())
    }
}
pub fn profile<T:serde::de::DeserializeOwned>(path:&Path)->Result<T>{
    parent(path)?;
    let raw=Zeroizing::new(protected_config::read_owner_only(path,16384)?);
    Ok(serde_json::from_slice(&raw)?)
}
pub fn ram_proof(path:&Path)->Result<(u64,u64)>{
    private_dir(path)?;let m=fs::metadata(path)?;
    let mut c=Command::new("/usr/bin/findmnt");
    c.args(["-n","-T"]).arg(path).args(["-o","FSTYPE,OPTIONS"]);
    let o=run(c)?;
    let text=std::str::from_utf8(&o)?;let mut f=text.split_whitespace();
    let kind=f.next().unwrap_or("");let options=f.next().unwrap_or("");
    if !(kind=="ramfs"||kind=="tmpfs"&&options.split(',').any(|v|v=="noswap"))||f.next().is_some(){
        return Err("Only ramfs or explicit tmpfs noswap allowed".into());
    }
    Ok((m.dev(),m.ino()))
}
pub fn run(c:Command)->Result<Vec<u8>>{run_with_limit(c,MAX+65536)}
pub fn run_with_limit(mut c:Command,file_limit:u64)->Result<Vec<u8>>{
    c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).env("LC_ALL","C");
    unsafe{c.pre_exec(move||{
        let limit=libc::rlimit{rlim_cur:file_limit,rlim_max:file_limit};
        if libc::setrlimit(libc::RLIMIT_FSIZE,&limit)!=0{return Err(std::io::Error::last_os_error());}
        libc::umask(0o077);Ok(())
    });}
    let mut child=c.spawn()?;
    let mut out=Vec::new();
    let read=child.stdout.take().ok_or("Missing command result")?.take(65537).read_to_end(&mut out);
    if read.is_err()||out.len()>65536{let _=child.kill();}
    let status=child.wait()?;read?;
    if !status.success()||out.len()>65536{return Err("Native snapshot tool failed".into());}
    Ok(out)
}
pub fn open_snapshot(path:&Path)->Result<File>{
    parent(path)?;
    let f=OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK).open(path)?;
    let m=f.metadata()?;
    if !m.is_file()||m.uid()!=unsafe{libc::geteuid()}||m.mode()&0o077!=0||m.nlink()!=1||m.len()==0||m.len()>MAX{
        return Err("Invalid private bounded snapshot".into());
    }
    Ok(f)
}
pub fn hash(mut f:File)->Result<(u64,String)>{
    let mut buf=Zeroizing::new([0u8;65536]);let mut n=0u64;let mut sha=Sha256::new();
    loop{let count=f.read(&mut buf[..])?;if count==0{break;}
        n+=count as u64;if n>MAX{return Err("Snapshot exceeds 8 MiB candidate scope".into());}
        sha.update(&buf[..count]);}
    if n==0{return Err("Empty snapshot".into());}
    Ok((n,hex::encode(sha.finalize())))
}
pub fn seal(path:&Path,dest:&Path,recipient:&str)->Result<(u64,String,u64,String)>{
    parent(dest)?;cloud_drive::private_new_target(dest)?;
    let (n,digest)=hash(open_snapshot(path)?)?;
    let (cn,cd)=https_object::encrypt_reader(open_snapshot(path)?,n,&digest,recipient,dest)?;
    Ok((n,digest,cn,cd))
}
pub fn decrypt(archive:&Path,identity:&Path,bytes:u64,sha:&str)->Result<Zeroizing<Vec<u8>>>{
    parent(archive)?;parent(identity)?;
    cloud_drive::decrypt_pinned_raw(archive,identity,bytes,sha)
}
pub fn write_new(path:&Path,data:&[u8])->Result<()>{
    parent(path)?;
    let mut f=OpenOptions::new().write(true).create_new(true).mode(0o600).open(path)?;
    f.write_all(data)?;f.sync_all()?;Ok(())
}
pub fn publish_file(dest:&Path,data:&[u8],bytes:u64,sha:&str)->Result<()>{
    let p=parent(dest)?;absent(dest)?;
    let file=tempfile::Builder::new().prefix(".mb-db-").tempfile_in(p)?;
    let mut f=file.as_file();f.write_all(data)?;f.sync_all()?;
    fs::hard_link(file.path(),dest)?;
    drop(file);
    File::open(p)?.sync_all()?;
    if hash(open_snapshot(dest)?)? !=(bytes,sha.to_ascii_lowercase()){
        return Err("Restored file digest mismatch; inspect destination".into());
    }
    Ok(())
}
