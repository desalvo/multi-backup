//! Finite contention waits for local store and bandwidth accounting locks.
//! No lease is stolen. A timeout does not certify external mutation failure.
use std::{fs::File,io,time::{Duration,Instant},thread};
pub const DEFAULT_SECONDS:u64=30;
pub const MAX_SECONDS:u64=1800;
pub fn configured_seconds()->io::Result<u64>{
 match std::env::var("MULTI_BACKUP_LOCK_TIMEOUT_SECONDS"){
  Ok(v)=>{let seconds=v.parse::<u64>().map_err(|_|io::Error::other("Invalid lock timeout"))?;validate(seconds)?;Ok(seconds)},
  Err(std::env::VarError::NotPresent)=>Ok(DEFAULT_SECONDS),
  Err(_)=>Err(io::Error::other("Invalid lock timeout encoding")),
 }
}
pub fn validate(seconds:u64)->io::Result<()>{
 if !(1..=MAX_SECONDS).contains(&seconds){return Err(io::Error::new(io::ErrorKind::InvalidInput,"Lock timeout must be 1..1800 seconds"));}
 Ok(())
}
pub fn deadline()->io::Result<Instant>{Ok(Instant::now()+Duration::from_secs(configured_seconds()?))}
pub fn acquire_until(file:&File,deadline:Instant)->io::Result<()>{
 loop{
  if Instant::now()>=deadline{return Err(io::Error::new(io::ErrorKind::TimedOut,"Storage or bandwidth lock deadline; existing owner not disturbed"));}
  match fs2::FileExt::try_lock_exclusive(file){
   Ok(())=>return Ok(()),
   Err(e) if e.kind()==io::ErrorKind::WouldBlock||e.kind()==io::ErrorKind::Interrupted=>{},
   Err(e)=>return Err(e),
  }
  thread::sleep(Duration::from_millis(20).min(deadline.saturating_duration_since(Instant::now())));
 }
}
pub fn acquire(file:&File)->io::Result<()>{acquire_until(file,deadline()?)}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn contention_timeout_does_not_steal_lock(){
  let d=tempfile::tempdir().unwrap();
  let open=||std::fs::OpenOptions::new().read(true).write(true).create(true).open(d.path().join("lock")).unwrap();
  let held=open();let other=open();
  fs2::FileExt::try_lock_exclusive(&held).unwrap();
  let start=Instant::now();
  assert_eq!(acquire_until(&other,start+Duration::from_millis(100)).unwrap_err().kind(),io::ErrorKind::TimedOut);
  assert!(start.elapsed()<Duration::from_secs(3));
  assert!(fs2::FileExt::try_lock_exclusive(&other).is_err());
  fs2::FileExt::unlock(&held).unwrap();
  acquire_until(&other,Instant::now()+Duration::from_secs(1)).unwrap();
 }
 #[test]fn rejects_zero_and_unbounded_timeout(){assert!(validate(0).is_err());assert!(validate(1801).is_err());assert!(validate(30).is_ok());}
}
