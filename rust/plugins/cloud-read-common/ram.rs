//! Shared local-only bounded plaintext materialization for cloud modules.
//! No disk spool, content in receipts, overwrite, provider mutation or mount.
use super::Result;
use std::{fs::{self,File,OpenOptions},io::{Read,Write,Seek,SeekFrom},
    os::{fd::AsRawFd,unix::fs::{MetadataExt,OpenOptionsExt,PermissionsExt}},path::{Path,PathBuf}};
use sha2::{Digest,Sha256};
use zeroize::Zeroizing;
const MAX:u64=8*1024*1024;
pub(crate) fn pin(bytes:u64,sha:&str)->Result<()>{
    if bytes==0||bytes>MAX||sha.len()!=64||!sha.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f')){
        return Err("Explicit nonempty bounded file and lowercase independent SHA256 required".into());
    }Ok(())
}
fn host_guard()->Result<()>{
    // Reject active swap before any plaintext transfer. Limit core dump
    // exposure in the isolated worker; this is not an OS sandbox.
    let swaps=fs::read_to_string("/proc/swaps")?;
    let mut lines=swaps.lines();
    if !lines.next().is_some_and(|l|l.starts_with("Filename"))||lines.any(|l|!l.trim().is_empty()){
        return Err("Active swap forbidden for plaintext materialization".into());
    }
    let limit=libc::rlimit{rlim_cur:0,rlim_max:0};
    if unsafe{libc::setrlimit(libc::RLIMIT_CORE,&limit)}!=0||
       unsafe{libc::prctl(libc::PR_SET_DUMPABLE,0 as libc::c_ulong,0 as libc::c_ulong,0 as libc::c_ulong,0 as libc::c_ulong)}!=0{
        return Err("Unable to disable worker core dumps".into());
    }Ok(())
}
pub(crate) struct Stage{path:PathBuf,dir:File,identity:(u64,u64)}
impl Stage{
    pub(crate) fn open(path:&Path,proof:impl Fn(&Path)->Result<(u64,u64)>)->Result<Self>{
        host_guard()?;
        let identity=proof(path)?;
        let dir=OpenOptions::new().read(true).custom_flags(libc::O_DIRECTORY|libc::O_NOFOLLOW|libc::O_CLOEXEC).open(path)?;
        let s=Self{path:path.to_owned(),dir,identity};s.check(&proof)?;Ok(s)
    }
    fn check(&self,proof:impl Fn(&Path)->Result<(u64,u64)>)->Result<()>{
        host_guard()?;
        let m=self.dir.metadata()?;
        if !m.is_dir()||m.uid()!=unsafe{libc::geteuid()}||m.mode()&0o077!=0||
            (m.dev(),m.ino())!=self.identity||proof(&self.path)?!=self.identity{
            return Err("Private RAM directory identity changed".into());
        }
        Ok(())
    }
    fn fd_path(&self)->PathBuf{PathBuf::from(format!("/proc/self/fd/{}",self.dir.as_raw_fd()))}
    pub(crate) fn target(&self,dest:&Path)->Result<PathBuf>{
        let name=dest.file_name().and_then(|v|v.to_str()).ok_or("Missing materialization name")?;
        if dest.parent()!=Some(self.path.as_path())||name.len()>160||name=="."||name==".."||
            !name.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'_'|b'-'|b'.')){
            return Err("Exact direct child of private RAM stage required".into());
        }
        let target=self.fd_path().join(name);
        match fs::symlink_metadata(&target){
            Err(e) if e.kind()==std::io::ErrorKind::NotFound=>Ok(target),
            _=>Err("Materialization target already exists or is inaccessible".into())
        }
    }
    pub(crate) fn publish(&self,dest:&Path,data:&[u8],bytes:u64,sha:&str,proof:impl Fn(&Path)->Result<(u64,u64)>)->Result<()>{
        pin(bytes,sha)?;self.check(&proof)?;
        if data.len() as u64!=bytes||hex::encode(Sha256::digest(data))!=sha{return Err("Materialization digest mismatch".into());}
        let target=self.target(dest)?;
        let mut file=tempfile::Builder::new().prefix(".mb-cloud-read-").tempfile_in(self.fd_path())?;
        let mut f=file.as_file_mut();f.write_all(data)?;f.sync_all()?;
        f.seek(SeekFrom::Start(0))?;
        let mut copy=Zeroizing::new(Vec::new());
        (&mut f).take(bytes+1).read_to_end(&mut *copy)?;
        if copy.as_slice()!=data{return Err("Independent RAM readback differs".into());}
        f.set_permissions(fs::Permissions::from_mode(0o400))?;f.sync_all()?;
        self.check(&proof)?;
        // Both pathnames resolve through the already opened RAM directory.
        fs::hard_link(file.path(),&target)?;
        drop(file);
        self.dir.sync_all()?;self.check(&proof)?;
        let published=OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK).open(target)?;
        let m=published.metadata()?;
        if !m.is_file()||m.uid()!=unsafe{libc::geteuid()}||m.mode()&0o777!=0o400||
            m.dev()!=self.identity.0||m.nlink()!=1||m.len()!=bytes{return Err("Uncertain RAM publication; inspect local target".into());}
        let mut verified=Zeroizing::new(Vec::new());
        published.take(bytes+1).read_to_end(&mut *verified)?;
        if verified.as_slice()!=data{return Err("Published RAM file readback differs".into());}
        Ok(())
    }
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn pins_are_bounded_and_canonical(){
        assert!(pin(1,&"a".repeat(64)).is_ok());
        assert!(pin(0,&"a".repeat(64)).is_err());
        assert!(pin(MAX+1,&"a".repeat(64)).is_err());
        assert!(pin(1,&"A".repeat(64)).is_err());
    }
}
