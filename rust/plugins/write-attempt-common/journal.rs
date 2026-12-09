//! Descriptor-pinned, append-only create attempt journal for provider candidates.
//! Requires one administrator-provisioned persistent journal per exclusive
//! namespace. Hold one nonblocking exclusive directory lease throughout each
//! production writer; unresolved prior attempts fence subsequent writers.
//! Does not provide distributed fencing or remote atomic creation.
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
  j.lock_namespace()?;
  j.recheck()?;
  j.check_namespace()?;
  Ok(j)
 }
 // An open directory file description is the lease, not an attacker-
 // replaceable lock file. Process exit releases it without clearing records.
 fn lock_namespace(&self)->Result<()>{
  if unsafe{libc::flock(self.dir.as_raw_fd(),libc::LOCK_EX|libc::LOCK_NB)}!=0{
   return Err("Persistent writer journal already locked or lock unavailable".into());
  }
  self.recheck()
 }
 // Inspect the exact descriptor while holding the lease. Unknown entries,
 // partial writes and orphan completions are deliberately not recoverable
 // by automatic retry. An operator must independently reconcile the target.
 fn check_namespace(&self)->Result<()>{
  self.recheck()?;
  const MAX_RECORDS:usize=32768;
  let mut records=std::collections::BTreeMap::<String,(bool,bool)>::new();
  let pinned=PathBuf::from(format!("/proc/self/fd/{}",self.dir.as_raw_fd()));
  for (i,entry) in fs::read_dir(pinned)?.enumerate(){
   if i>=MAX_RECORDS{return Err("Persistent writer journal record bound exceeded; reconcile offline".into());}
   let entry=entry?;let name=entry.file_name();
   let name=name.to_str().ok_or("Unrecognized writer journal entry")?;
   let (key,suffix)=name.split_once('.').ok_or("Unrecognized writer journal entry")?;
   if key.len()!=64||!key.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))||
      !matches!(suffix,"attempt"|"complete"){return Err("Unrecognized writer journal entry".into());}
   let flags=records.entry(key.into()).or_default();
   if suffix=="attempt"{flags.0=true;}else{flags.1=true;}
  }
  for (key,(attempt,complete)) in records{
   if !attempt||!complete{return Err("Unresolved writer journal attempt; reconcile namespace before another write".into());}
   let raw=self.read_member(&key,"attempt",8192)?;
   #[derive(serde::Deserialize)]
   #[serde(deny_unknown_fields)]
   struct Record{schema:u32,target:String,sha256:String,bytes:u64}
   let record:Record=serde_json::from_slice(&raw)?;
   if record.schema!=1||record.target.is_empty()||record.target.len()>2048||record.target.chars().any(char::is_control)||
      hash(&record.target)!=key||record.bytes==0||record.sha256.len()!=64||
      !record.sha256.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))||
      self.read_member(&key,"complete",64)?!=record.sha256.as_bytes(){
    return Err("Inconsistent persistent writer journal; reconcile offline".into());
   }
  }
  self.recheck()
 }
 fn read_member(&self,key:&str,suffix:&str,max:u64)->Result<Vec<u8>>{
  let f=OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK|libc::O_CLOEXEC)
   .open(self.member(key,suffix))?;
  let m=f.metadata()?;
  if !m.is_file()||m.nlink()!=1||m.uid()!=unsafe{libc::geteuid()}||m.mode()&0o077!=0||
     m.len()>max||mount_id(&f)?!=mount_id(&self.dir)?{return Err("Unsafe persistent writer journal record".into());}
  let mut data=Vec::new();f.take(max+1).read_to_end(&mut data)?;
  if data.len() as u64!=m.len(){return Err("Writer journal record changed".into());}
  Ok(data)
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
 #[test]fn namespace_lock_serializes_different_targets_and_releases_on_drop(){
  let d=temp();let j=Journal::fixture(d.path()).unwrap();let other=Journal::fixture(d.path()).unwrap();
  j.lock_namespace().unwrap();assert!(other.lock_namespace().is_err());
  j.claim("one",&"a".repeat(64),1).unwrap().complete().unwrap();
  drop(j);other.lock_namespace().unwrap();assert!(other.check_namespace().is_ok());
 }
 #[test]fn unresolved_or_tampered_records_block_even_unrelated_new_targets(){
  let d=temp();let j=Journal::fixture(d.path()).unwrap();j.lock_namespace().unwrap();
  assert!(j.check_namespace().is_ok());
  let a=j.claim("one",&"a".repeat(64),1).unwrap();assert!(j.check_namespace().is_err());
  a.complete().unwrap();assert!(j.check_namespace().is_ok());
  fs::write(j.member(&hash("one"),"complete"),b"tamper").unwrap();
  assert!(j.check_namespace().is_err());
 }
 #[test]fn orphan_completion_and_unknown_members_are_not_ignored(){
  let d=temp();let j=Journal::fixture(d.path()).unwrap();j.lock_namespace().unwrap();
  let path=j.member(&hash("one"),"complete");j.write(&path,b"orphan").unwrap();
  assert!(j.check_namespace().is_err());fs::remove_file(path).unwrap();
  fs::write(d.path().join("unrecognized"),b"unknown").unwrap();
  assert!(j.check_namespace().is_err());
 }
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
