//! Shared local-only bounded plaintext materialization for cloud modules.
//! No disk spool, content in receipts, overwrite, provider mutation or mount.
use super::Result;
use std::{fs::{self,File,OpenOptions},io::{Read,Write,Seek,SeekFrom},
    os::{fd::AsRawFd,unix::fs::{MetadataExt,OpenOptionsExt,PermissionsExt}},path::{Path,PathBuf}};
use sha2::{Digest,Sha256};
use zeroize::Zeroizing;
const MAX:u64=8*1024*1024;
pub(crate) const DEFAULT_CACHE_BYTES:u64=64*1024*1024;
pub(crate) const DEFAULT_CACHE_FILES:usize=128;
const MAX_CACHE_BYTES:u64=512*1024*1024;
const MAX_CACHE_FILES:usize=4096;
fn valid_name(name:&str)->bool{
    !name.is_empty()&&name.len()<=160&&name!="."&&name!=".."&&!name.starts_with(".mb-cloud-read-")&&
        name.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'_'|b'-'|b'.'))
}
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
pub(crate) struct Stage{path:PathBuf,dir:File,identity:(u64,u64),max_bytes:u64,max_files:usize}
impl Stage{
    pub(crate) fn open(path:&Path,max_bytes:u64,max_files:usize,proof:impl Fn(&Path)->Result<(u64,u64)>)->Result<Self>{
        if !(1..=MAX_CACHE_BYTES).contains(&max_bytes)||!(1..=MAX_CACHE_FILES).contains(&max_files){
            return Err("Invalid bounded RAM cache budget".into());
        }
        host_guard()?;
        let identity=proof(path)?;
        let dir=OpenOptions::new().read(true).custom_flags(libc::O_DIRECTORY|libc::O_NOFOLLOW|libc::O_CLOEXEC).open(path)?;
        let s=Self{path:path.to_owned(),dir,identity,max_bytes,max_files};
        // Serialize budget admission and publication across provider processes
        // that share this exact directory. No lock file or indefinite wait.
        if unsafe{libc::flock(s.dir.as_raw_fd(),libc::LOCK_EX|libc::LOCK_NB)}!=0{
            return Err("RAM cache busy or exclusive lease unavailable".into());
        }
        s.check(&proof)?;Ok(s)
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
    fn usage(&self)->Result<(u64,usize)>{
        let mut bytes=0u64;let mut files=0usize;
        for entry in fs::read_dir(self.fd_path())?{
            let entry=entry?;let name=entry.file_name();
            if !name.to_str().is_some_and(valid_name){return Err("Unknown or incomplete RAM cache member; inspect before reuse".into());}
            let m=fs::symlink_metadata(entry.path())?;
            if !m.is_file()||m.uid()!=unsafe{libc::geteuid()}||m.mode()&0o777!=0o400||
                m.dev()!=self.identity.0||m.nlink()!=1||m.len()==0||m.len()>MAX{
                return Err("Unexpected RAM cache member; inspect before reuse".into());
            }
            bytes=bytes.checked_add(m.len()).ok_or("RAM cache size overflow")?;
            files+=1;
            if bytes>self.max_bytes||files>self.max_files{return Err("Existing RAM cache exceeds configured budget".into());}
        }
        Ok((bytes,files))
    }
    pub(crate) fn reserve(&self,dest:&Path,bytes:u64)->Result<()>{
        self.target(dest)?;
        let (used,files)=self.usage()?;
        if bytes==0||bytes>MAX||used.checked_add(bytes).is_none_or(|n|n>self.max_bytes)||files>=self.max_files{
            return Err("RAM cache capacity exhausted; explicit owner cleanup required".into());
        }
        Ok(())
    }
    pub(crate) fn target(&self,dest:&Path)->Result<PathBuf>{
        let name=dest.file_name().and_then(|v|v.to_str()).ok_or("Missing materialization name")?;
        if dest.parent()!=Some(self.path.as_path())||!valid_name(name){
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
        self.reserve(dest,bytes)?;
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
    #[test]fn names_reserve_internal_staging_prefix(){
        for name in ["",".","..","../x",".mb-cloud-read-abc","x/y"]{assert!(!valid_name(name));}
        assert!(valid_name("object.bin"));
    }
    // Dedicated process on a real, operator-provisioned disposable RAM mount.
    // Ignored in ordinary tests: host_guard changes this test process's dump policy.
    #[test]
    #[ignore="requires explicit no-swap RAM filesystem fixture"]
    fn real_ram_cache_publication_and_fencing(){
        let root=PathBuf::from(std::env::var_os("MB_CLOUD_RAM_TEST_ROOT").expect("RAM fixture root"));
        let proof=super::super::common::ram_proof;
        proof(&root).expect("genuine no-swap RAM mount");
        let d=tempfile::Builder::new().prefix("mb-cache-test-").tempdir_in(&root).unwrap();
        fs::set_permissions(d.path(),fs::Permissions::from_mode(0o700)).unwrap();
        let data=b"abc";let sha=hex::encode(Sha256::digest(data));
        let target=d.path().join("first");
        let second=d.path().join("second");
        let stage=Stage::open(d.path(),5,2,proof).unwrap();
        assert!(Stage::open(d.path(),5,2,proof).is_err());
        assert!(stage.reserve(&target,6).is_err());
        assert!(stage.reserve(&d.path().join(".mb-cloud-read-bad"),1).is_err());
        assert!(stage.publish(&target,data,3,&"a".repeat(64),proof).is_err());
        assert!(!target.exists());
        stage.publish(&target,data,3,&sha,proof).unwrap();
        assert_eq!(fs::read(&target).unwrap(),data);
        assert_eq!(fs::metadata(&target).unwrap().mode()&0o777,0o400);
        assert!(stage.publish(&target,data,3,&sha,proof).is_err());
        assert!(stage.reserve(&second,3).is_err());
        assert_eq!(stage.usage().unwrap(),(3,1));
        drop(stage);
        let stage=Stage::open(d.path(),5,2,proof).unwrap();
        let small=b"xy";let small_sha=hex::encode(Sha256::digest(small));
        stage.publish(&second,small,2,&small_sha,proof).unwrap();
        assert_eq!(stage.usage().unwrap(),(5,2));
        assert!(stage.reserve(&d.path().join("third"),1).is_err());
        fs::remove_file(&second).unwrap();
        fs::remove_file(&target).unwrap();
        assert_eq!(stage.usage().unwrap(),(0,0));
        std::os::unix::fs::symlink("/dev/null",d.path().join("unexpected")).unwrap();
        assert!(stage.reserve(&target,1).is_err());
        fs::remove_file(d.path().join("unexpected")).unwrap();
        assert_eq!(stage.usage().unwrap(),(0,0));
    }
    #[test]fn pins_are_bounded_and_canonical(){
        assert!(pin(1,&"a".repeat(64)).is_ok());
        assert!(pin(0,&"a".repeat(64)).is_err());
        assert!(pin(MAX+1,&"a".repeat(64)).is_err());
        assert!(pin(1,&"A".repeat(64)).is_err());
    }
}
