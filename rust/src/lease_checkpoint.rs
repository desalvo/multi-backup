//! Invocation-private cooperative lease checkpoints for trusted signed tree
//! workers. Not a distributed storage fence, sandbox or authorization grant.
//! No DB credentials or lease token crosses the worker channel.
use std::sync::Arc;
pub type Authority=Arc<dyn Fn(bool)->Result<(),String>+Send+Sync+'static>;
#[cfg(target_os="linux")]
mod linux{
 use super::*;
 use std::{cell::Cell,io,os::{fd::{AsRawFd,FromRawFd},unix::{net::UnixDatagram,process::CommandExt}},process::Command,
  sync::atomic::{AtomicBool,AtomicUsize,Ordering},thread,time::{Duration,Instant}};
 const FD:i32=200;
 const FLAG:&str="MB_INTERNAL_LEASE_CHECKPOINT_V1";
 const MAX_SERVICES:usize=64;
 static ACTIVE:AtomicUsize=AtomicUsize::new(0);
 struct Slot;
 impl Slot{
  fn acquire()->io::Result<Self>{
   ACTIVE.fetch_update(Ordering::AcqRel,Ordering::Acquire,|n|(n<MAX_SERVICES).then_some(n+1))
    .map_err(|_|io::Error::other("Lease checkpoint service capacity exhausted"))?;Ok(Self)
  }
 }
 impl Drop for Slot{fn drop(&mut self){ACTIVE.fetch_sub(1,Ordering::AcqRel);}}
 fn seconds()->Option<u64>{std::env::var(FLAG).ok()?.parse::<u64>().ok().filter(|n|(1..=60).contains(n))}
 pub fn prepare()->bool{
  if std::env::var_os(FLAG).is_none(){return true;}
  if seconds().is_none(){return false;}
  let flags=unsafe{libc::fcntl(FD,libc::F_GETFD)};
  let mut kind:libc::c_int=0;let mut len=std::mem::size_of::<libc::c_int>() as libc::socklen_t;
  flags>=0&&unsafe{libc::getsockopt(FD,libc::SOL_SOCKET,libc::SO_TYPE,(&mut kind as *mut libc::c_int).cast(),&mut len)}==0
   &&kind==libc::SOCK_DGRAM&&unsafe{libc::fcntl(FD,libc::F_SETFD,flags|libc::FD_CLOEXEC)}==0
 }
 struct State{stop:AtomicBool,denied:AtomicBool,forced:AtomicUsize}
 pub(crate) struct Service{peer:UnixDatagram,state:Arc<State>,seconds:u64}
 impl Service{
  pub fn new(authority:Authority,seconds:u64)->io::Result<Self>{
   if !(1..=60).contains(&seconds){return Err(io::Error::other("Lease checkpoint timeout must be 1..60 seconds"));}
   let slot=Slot::acquire()?;
   let (server,peer)=UnixDatagram::pair()?;
   server.set_read_timeout(Some(Duration::from_millis(100)))?;
   server.set_write_timeout(Some(Duration::from_millis(100)))?;
   let state=Arc::new(State{stop:AtomicBool::new(false),denied:AtomicBool::new(false),forced:AtomicUsize::new(0)});
   let service=state.clone();
   // An unavailable coordinator may block its own callback. Do not join
   // it from the broker: the worker and invocation deadline stay finite.
   // The global slot remains held until that callback really exits.
   thread::Builder::new().name("mb-lease-checkpoint".into()).spawn(move||{
    let _slot=slot;let mut last=0u64;let mut b=[0u8;10];
    while !service.stop.load(Ordering::Acquire){
     let n=match server.recv(&mut b){
      Ok(n)=>n,
      Err(e) if matches!(e.kind(),io::ErrorKind::WouldBlock|io::ErrorKind::TimedOut|io::ErrorKind::Interrupted)=>continue,
      Err(_)=>{service.denied.store(true,Ordering::Release);break;}
     };
     if n!=9||b[8]>1{service.denied.store(true,Ordering::Release);break;}
     let seq=u64::from_le_bytes(b[..8].try_into().unwrap());
     if last.checked_add(1)!=Some(seq){service.denied.store(true,Ordering::Release);break;}
     last=seq;let force=b[8]==1;
     let permitted=std::panic::catch_unwind(std::panic::AssertUnwindSafe(||authority(force))).is_ok_and(|r|r.is_ok());
     if service.stop.load(Ordering::Acquire){break;}
     if !permitted{service.denied.store(true,Ordering::Release);}
     else if force{service.forced.fetch_add(1,Ordering::AcqRel);}
     b[8]=u8::from(permitted);
     if server.send(&b[..9]).ok()!=Some(9){service.denied.store(true,Ordering::Release);break;}
     if !permitted{break;}
    }
   })?;
   Ok(Self{peer,state,seconds})
  }
  pub fn configure(&self,cmd:&mut Command){
   let fd=self.peer.as_raw_fd();cmd.env(FLAG,self.seconds.to_string());
   unsafe{cmd.pre_exec(move||{
    if fd==FD{if libc::fcntl(FD,libc::F_SETFD,0)<0{return Err(io::Error::last_os_error());}}
    else if libc::dup2(fd,FD)<0{return Err(io::Error::last_os_error());}
    Ok(())
   });}
  }
  pub fn verified(&self)->bool{!self.state.denied.load(Ordering::Acquire)&&self.state.forced.load(Ordering::Acquire)>=3}
 }
 impl Drop for Service{fn drop(&mut self){self.state.stop.store(true,Ordering::Release);}}
 pub struct Checkpoint{socket:Option<UnixDatagram>,sequence:Cell<u64>,last:Cell<Option<Instant>>,failed:Cell<bool>}
 impl Checkpoint{
  pub fn new(required:bool)->Result<Self,String>{
   let active=std::env::var_os(FLAG).is_some();
   if active!=required{return Err("Required lease checkpoint channel absent or unexpected".into());}
   let socket=if required{
    let sec=seconds().ok_or("Invalid lease checkpoint deadline")?;
    let fd=unsafe{libc::fcntl(FD,libc::F_DUPFD_CLOEXEC,3)};
    if fd<0{return Err("Cannot pin lease checkpoint descriptor".into());}
    let s=unsafe{UnixDatagram::from_raw_fd(fd)};
    s.set_read_timeout(Some(Duration::from_secs(sec))).map_err(|_|"Cannot bound checkpoint read")?;
    s.set_write_timeout(Some(Duration::from_secs(sec))).map_err(|_|"Cannot bound checkpoint write")?;Some(s)
   }else{None};
   Ok(Self{socket,sequence:Cell::new(0),last:Cell::new(None),failed:Cell::new(false)})
  }
  pub fn check(&self,force:bool)->Result<(),String>{
   if self.failed.get(){return Err("Lease checkpoint permanently denied".into());}
   let Some(s)=self.socket.as_ref()else{return Ok(());};
   if !force&&self.last.get().is_some_and(|t|t.elapsed()<Duration::from_secs(1)){return Ok(());}
   let result=(||->Result<(),String>{
    let seq=self.sequence.get().checked_add(1).ok_or("Checkpoint sequence overflow")?;
    self.sequence.set(seq);let mut b=[0u8;9];b[..8].copy_from_slice(&seq.to_le_bytes());b[8]=u8::from(force);
    if s.send(&b).ok()!=Some(9){return Err("Lease checkpoint send failed".into());}
    let mut reply=[0u8;10];
    if s.recv(&mut reply).ok()!=Some(9)||reply[..8]!=b[..8]||reply[8]!=1{return Err("Lease checkpoint refused or timed out".into());}
    self.last.set(Some(Instant::now()));Ok(())
   })();
   if result.is_err(){self.failed.set(true);}result
  }
 }
 #[cfg(test)]mod tests{
  use super::*;
  fn request(s:&Service,seq:u64,force:bool)->Option<u8>{
   let mut b=[0u8;9];b[..8].copy_from_slice(&seq.to_le_bytes());b[8]=u8::from(force);
   s.peer.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
   s.peer.send(&b).unwrap();let mut reply=[0u8;10];(s.peer.recv(&mut reply).ok()==Some(9)&&reply[..8]==b[..8]).then_some(reply[8])
  }
  #[test]fn forced_checks_and_permanent_denial(){
   let n=Arc::new(AtomicUsize::new(0));let count=n.clone();
   let service=Service::new(Arc::new(move |_|if count.fetch_add(1,Ordering::AcqRel)<3{Ok(())}else{Err("revoked".into())}),1).unwrap();
   assert!(!service.verified());for seq in 1..=3{assert_eq!(request(&service,seq,true),Some(1));}
   assert!(service.verified());assert_eq!(request(&service,4,true),Some(0));assert!(!service.verified());
  }
  #[test]fn invalid_sequence_never_calls_authority(){
   let n=Arc::new(AtomicUsize::new(0));let count=n.clone();
   let service=Service::new(Arc::new(move |_|{count.fetch_add(1,Ordering::AcqRel);Ok(())}),1).unwrap();
   assert_eq!(request(&service,2,true),None);assert_eq!(n.load(Ordering::Acquire),0);assert!(!service.verified());
  }
  #[test]fn unavailable_authority_does_not_block_service_drop(){
   let (tx,rx)=std::sync::mpsc::channel::<()>();let rx=std::sync::Mutex::new(rx);
   let (ready,entered)=std::sync::mpsc::channel();
   let service=Service::new(Arc::new(move |_|{let _=ready.send(());let _=rx.lock().unwrap().recv();Ok(())}),1).unwrap();
   let mut b=[0u8;9];b[0]=1;b[8]=1;service.peer.send(&b).unwrap();
   entered.recv_timeout(Duration::from_secs(2)).unwrap();let start=Instant::now();
   drop(service);assert!(start.elapsed()<Duration::from_secs(1));tx.send(()).unwrap();
  }
 }
}
#[cfg(target_os="linux")]pub use linux::Checkpoint;
#[cfg(target_os="linux")]pub(crate) use linux::Service;
pub fn prepare_worker_channel()->bool{
 #[cfg(target_os="linux")]{linux::prepare()}
 #[cfg(not(target_os="linux"))]{true}
}
