//! Descriptor-pinned, append-only create attempt journal for provider candidates.
//! Requires one administrator-provisioned persistent journal per exclusive
//! namespace. Does not provide distributed fencing or remote atomic creation.
use crate::common as c;
use sha2::{Digest,Sha256};
use std::{fs::{self,File,OpenOptions},io::{Read,Write},os::{fd::AsRawFd,unix::fs::{MetadataExt,OpenOptionsExt}},path::{Path,PathBuf},process::Command};
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
fn directory(path:&Path)->Result<File>{
 c::private_dir(path)?;
 Ok(OpenOptions::new().read(true).custom_flags(libc::O_DIRECTORY|libc::O_NOFOLLOW|libc::O_CLOEXEC).open(path)?)
}
fn mount_id(f:&File)->Result<u64>{
 let info=fs::read_to_string(format!("/proc/self/fdinfo/{}",f.as_raw_fd()))?;
 Ok(info.lines().find_map(|s|s.strip_prefix("mnt_id:")).ok_or("Missing journal mount identity")?.trim().parse()?)
}
fn same(a:&File,b:&File)->Result<bool>{
 let x=a.metadata()?;let y=b.metadata()?;
 Ok(x.dev()==y.dev()&&x.ino()==y.ino()&&mount_id(a)?==mount_id(b)?)
}
fn hash(target:&str)->String{hex::encode(Sha256::digest(target.to_ascii_lowercase().as_bytes()))}
pub(crate) struct Journal{path:PathBuf,dir:File}
impl Journal{
 pub(crate) fn open(path:&Path,ram_device:u64)->Result<Self>{
  let j=Self::pin(path)?;
  if j.dir.metadata()?.dev()==ram_device{return Err("Persistent journal must be separate from RAM staging".into());}
  let mut find=Command::new("/usr/bin/findmnt");
  find.env_clear().env("PATH","/usr/bin:/bin").args(["-n","-T"]).arg(path).args(["-o","FSTYPE"]);
  let raw=c::run(find)?;
  if !matches!(std::str::from_utf8(&raw)?.trim(),"ext4"|"xfs"|"btrfs"){return Err("Persistent local ext4, XFS or Btrfs journal required".into());}
  j.recheck()?;Ok(j)
 }
 fn pin(path:&Path)->Result<Self>{
  let j=Self{path:path.to_owned(),dir:directory(path)?};j.recheck()?;Ok(j)
 }
 #[cfg(test)]
 pub(crate) fn fixture(path:&Path)->Result<Self>{Self::pin(path)}
 pub(crate) fn recheck(&self)->Result<()>{
  let meta=self.dir.metadata()?;
  if !meta.is_dir()||meta.uid()!=unsafe{libc::geteuid()}||meta.mode()&0o077!=0||
     !same(&self.dir,&directory(&self.path)?)?{return Err("Journal identity changed".into());}
  Ok(())
 }
 fn member(&self,key:&str,suffix:&str)->PathBuf{
  PathBuf::from(format!("/proc/self/fd/{}",self.dir.as_raw_fd())).join(format!("{key}.{suffix}"))
 }
 pub(crate) fn available(&self,target:&str)->Result<()>{
  self.recheck()?;let key=hash(target);
  c::absent(&self.member(&key,"attempt"))?;c::absent(&self.member(&key,"complete"))?;Ok(())
 }
 fn write(&self,path:&Path,data:&[u8])->Result<File>{
  let mut f=OpenOptions::new().read(true).write(true).create_new(true).mode(0o600)
   .custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK|libc::O_CLOEXEC).open(path)?;
  let m=f.metadata()?;
  if !m.is_file()||m.nlink()!=1||m.uid()!=unsafe{libc::geteuid()}||m.mode()&0o077!=0||
    mount_id(&f)?!=mount_id(&self.dir)?{return Err("Unsafe journal member".into());}
  f.write_all(data)?;f.sync_all()?;self.dir.sync_all()?;self.recheck()?;
  Ok(f)
 }
 pub(crate) fn claim(&self,target:&str,sha:&str,bytes:u64)->Result<Attempt<'_>>{
  if target.is_empty()||target.len()>2048||target.chars().any(char::is_control)||
     sha.len()!=64||!sha.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))||bytes==0{
   return Err("Invalid exact attempt identity".into());
  }
  self.available(target)?;
  let key=hash(target);
  let record=serde_json::to_vec(&serde_json::json!({"schema":1,"target":target,"sha256":sha,"bytes":bytes}))?;
  let f=self.write(&self.member(&key,"attempt"),&record)?;
  Ok(Attempt{journal:self,key,claim:f,record,sha:sha.into()})
 }
}
pub(crate) struct Attempt<'a>{journal:&'a Journal,key:String,claim:File,record:Vec<u8>,sha:String}
impl Attempt<'_>{
 pub(crate) fn recheck(&self)->Result<()>{
  self.journal.recheck()?;
  let f=OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK|libc::O_CLOEXEC)
   .open(self.journal.member(&self.key,"attempt"))?;
  let m=f.metadata()?;
  if !m.is_file()||m.nlink()!=1||m.uid()!=unsafe{libc::geteuid()}||m.mode()&0o077!=0||
     !same(&self.claim,&f)?||m.len()!=self.record.len() as u64{return Err("Attempt record changed".into());}
  let mut data=Vec::new();f.take(self.record.len() as u64+1).read_to_end(&mut data)?;
  if data!=self.record{return Err("Attempt record bytes changed".into());}
  Ok(())
 }
 /// Call only after provider-specific verification, including authority recheck.
 /// On any failure leave the attempt record and any partial remote result intact.
 pub(crate) fn complete(self)->Result<()>{
  self.recheck()?;
  self.journal.write(&self.journal.member(&self.key,"complete"),self.sha.as_bytes())?;
  self.recheck()?;Ok(())
 }
}
#[cfg(test)]
mod tests{
 use super::*;
 use std::os::unix::fs::{symlink,PermissionsExt};
 fn temp()->tempfile::TempDir{let d=tempfile::tempdir().unwrap();fs::set_permissions(d.path(),fs::Permissions::from_mode(0o700)).unwrap();d}
 #[test]fn ambiguous_claim_and_case_variants_never_retry(){
  let d=temp();let j=Journal::fixture(d.path()).unwrap();
  let sha="a".repeat(64);
  drop(j.claim("provider:Target",&sha,1).unwrap());
  assert!(j.claim("provider:target",&sha,1).is_err());
  assert_eq!(fs::read_dir(d.path()).unwrap().count(),1);
  j.claim("provider:other",&sha,1).unwrap().complete().unwrap();
  assert!(j.claim("provider:other",&sha,1).is_err());
  assert_eq!(fs::read_dir(d.path()).unwrap().count(),3);
 }
 #[test]fn existing_symlink_and_tampered_record_fail_closed(){
  let d=temp();let j=Journal::fixture(d.path()).unwrap();
  let sha="a".repeat(64);let p=j.member(&hash("target"),"attempt");
  symlink("/dev/null",&p).unwrap();assert!(j.claim("target",&sha,1).is_err());
  let a=j.claim("other",&sha,1).unwrap();
  fs::write(j.member(&hash("other"),"attempt"),b"tamper").unwrap();
  assert!(a.complete().is_err());assert!(c::absent(&j.member(&hash("other"),"complete")).is_ok());
 }
 #[test]fn replacement_of_journal_directory_blocks_completion(){
  let d=temp();let p=d.path().join("journal");let moved=d.path().join("old");
  fs::create_dir(&p).unwrap();fs::set_permissions(&p,fs::Permissions::from_mode(0o700)).unwrap();
  let j=Journal::fixture(&p).unwrap();let a=j.claim("target",&"a".repeat(64),1).unwrap();
  fs::rename(&p,&moved).unwrap();fs::create_dir(&p).unwrap();
  fs::set_permissions(&p,fs::Permissions::from_mode(0o700)).unwrap();
  assert!(a.complete().is_err());assert_eq!(fs::read_dir(&p).unwrap().count(),0);
  assert_eq!(fs::read_dir(&moved).unwrap().count(),1);
 }
 #[test]fn only_one_concurrent_claim_wins(){
  let d=temp();let j=Journal::fixture(d.path()).unwrap();let other=Journal::fixture(d.path()).unwrap();
  let barrier=std::sync::Barrier::new(2);
  std::thread::scope(|s|{
   let first=s.spawn(||{barrier.wait();j.claim("same",&"a".repeat(64),1).is_ok()});
   barrier.wait();let second=other.claim("same",&"b".repeat(64),1).is_ok();
   assert_ne!(first.join().unwrap(),second);
  });
  assert_eq!(fs::read_dir(d.path()).unwrap().count(),1);
 }
}
