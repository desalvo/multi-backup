//! Bounded Linux helper supervision inside an existing signed worker group.
//! Do not create a nested process group: the outer broker owns tree cleanup.
//! A timeout is a failure, never an instruction to retry a remote mutation.
use std::{io::{self,Read},os::fd::AsRawFd,process::{Child,Command,Stdio},time::{Duration,Instant},thread};
pub const DEFAULT_SECONDS:u64=60;
pub fn validate(seconds:u64)->io::Result<Duration>{
 if !(1..=1800).contains(&seconds){return Err(io::Error::new(io::ErrorKind::InvalidInput,"Operation timeout must be 1..1800 seconds"));}
 Ok(Duration::from_secs(seconds))
}
fn timed_out()->io::Error{io::Error::new(io::ErrorKind::TimedOut,"Provider operation deadline; inspect uncertain target before retry")}
struct Guard(Child);
impl Drop for Guard{
 fn drop(&mut self){
  // Never block indefinitely in wait() after cancellation (e.g. kernel I/O).
  if matches!(self.0.try_wait(),Ok(Some(_))){return;}
  let _=self.0.kill();
  let deadline=Instant::now()+Duration::from_secs(1);
  while Instant::now()<deadline {
   if matches!(self.0.try_wait(),Ok(Some(_))){return;}
   thread::sleep(Duration::from_millis(10));
  }
 }
}
/// Null stdin/stderr, bounded stdout, monotonic deadline. The caller must
/// run in a broker-supervised worker; ordinary descendants are reclaimed by
/// the outer group. This cannot cancel uninterruptible kernel operations.
pub fn capture(mut cmd:Command,seconds:u64,max:usize)->io::Result<Vec<u8>>{
 let deadline=Instant::now()+validate(seconds)?;
 if max==0||max>16*1024*1024{return Err(io::Error::new(io::ErrorKind::InvalidInput,"Invalid helper output bound"));}
 cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
 let mut child=Guard(cmd.spawn()?);
 let mut pipe=child.0.stdout.take().ok_or_else(||io::Error::other("Missing helper pipe"))?;
 let fd=pipe.as_raw_fd();let flags=unsafe{libc::fcntl(fd,libc::F_GETFL)};
 if flags<0||unsafe{libc::fcntl(fd,libc::F_SETFL,flags|libc::O_NONBLOCK)}<0{return Err(io::Error::last_os_error());}
 let mut out=zeroize::Zeroizing::new(Vec::new());
 let mut buf=zeroize::Zeroizing::new([0u8;8192]);let mut eof=false;
 loop{
  if Instant::now()>=deadline{return Err(timed_out());}
  // Bound each drain pass even if the child continuously emits output.
  if !eof{
   match pipe.read(&mut buf[..]){
    Ok(0)=>eof=true,
    Ok(n)=>{if out.len().saturating_add(n)>max{return Err(io::Error::other("Helper output exceeds bound"));}out.extend_from_slice(&buf[..n]);},
    Err(e) if matches!(e.kind(),io::ErrorKind::WouldBlock|io::ErrorKind::Interrupted)=>{},
    Err(e)=>return Err(e),
   }
  }
  if let Some(status)=child.0.try_wait()?{
   if !status.success(){return Err(io::Error::other("Provider helper failed"));}
   if eof{return Ok(std::mem::take(&mut *out));}
  }
  if !eof&&out.len()<max{thread::sleep(Duration::from_millis(2));}
  else{thread::sleep(Duration::from_millis(10));}
 }
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn bounded_success_and_output_overflow(){
  let mut c=Command::new("/bin/sh");c.args(["-c","printf proof"]);
  assert_eq!(capture(c,2,16).unwrap(),b"proof");
  let mut c=Command::new("/bin/sh");c.args(["-c","printf proof"]);
  assert!(capture(c,2,2).is_err());
 }
 #[test]fn silent_child_does_not_block_independent_parallel_operation(){
  let start=Instant::now();
  std::thread::scope(|s|{
   let stalled=s.spawn(||{let mut c=Command::new("/bin/sleep");c.arg("10");capture(c,1,16).unwrap_err().kind()});
   let mut c=Command::new("/bin/sh");c.args(["-c","printf ok"]);
   assert_eq!(capture(c,2,16).unwrap(),b"ok");
   assert_eq!(stalled.join().unwrap(),io::ErrorKind::TimedOut);
  });
  assert!(start.elapsed()<Duration::from_secs(4));
 }
 #[test]fn rejects_invalid_deadlines_before_spawn(){
  assert!(validate(0).is_err());assert!(validate(1801).is_err());assert!(validate(1800).is_ok());
 }
}
