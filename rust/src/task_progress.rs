//! Live, numeric, invocation-scoped task telemetry. Never authorization,
//! completion evidence, or a persistent support log. Work totals refer to
//! an explicitly identified phase, not unknown future verification work.
use std::{cell::RefCell,sync::{Arc,Mutex},time::{Duration,Instant}};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
#[repr(u8)]
pub enum Phase { SourceTransfer=1, RestoreTransfer=2, Finalizing=3 }
#[derive(Clone,Copy,Debug)]
pub struct View {
 pub phase:Phase,pub done:u64,pub total:u64,pub bytes_per_second:Option<u64>,
 pub eta_seconds:Option<u64>,pub stalled:bool,
}
impl Phase {
 pub fn name(self)->&'static str{match self{Self::SourceTransfer=>"source_transfer",Self::RestoreTransfer=>"restore_transfer",Self::Finalizing=>"finalizing"}}
}
#[derive(Default)]
pub struct Tracker{sample:Option<Sample>}
struct Sample{phase:Phase,done:u64,total:u64,anchor:Instant,anchor_done:u64,last_change:Instant,rate:Option<f64>}
impl Tracker{
 fn accept(&mut self,phase:Phase,done:u64,total:u64,now:Instant)->bool{
  if phase==Phase::Finalizing {
   if done!=0||total!=0||self.sample.is_none(){return false;}
   self.sample=Some(Sample{phase,done,total,anchor:now,anchor_done:0,last_change:now,rate:None});return true;
  }
  if total==0||done>total{return false;}
  if let Some(s)=self.sample.as_mut(){
   // One measured payload phase per current worker. A future multi-phase
   // plan must provide explicit phase IDs/weights rather than reset counts.
   if s.phase!=phase||s.total!=total||done<s.done{return false;}
   if done>s.done{s.last_change=now;}
   s.done=done;
   let dt=now.saturating_duration_since(s.anchor).as_secs_f64();
   if dt>=0.5&&done>s.anchor_done{
    let rate=(done-s.anchor_done) as f64/dt;
    s.rate=Some(s.rate.map_or(rate,|old|0.65*rate+0.35*old));
    s.anchor=now;s.anchor_done=done;
   }
   true
  }else{
   self.sample=Some(Sample{phase,done,total,anchor:now,anchor_done:done,last_change:now,rate:None});true
  }
 }
 pub fn view(&self,now:Instant)->Option<View>{
  let s=self.sample.as_ref()?;
  let stalled=s.phase!=Phase::Finalizing&&s.done<s.total&&now.saturating_duration_since(s.last_change)>=Duration::from_secs(10);
  let speed=s.rate.filter(|v|!stalled&&v.is_finite()&&*v>=1.0&&s.done<s.total);
  Some(View{phase:s.phase,done:s.done,total:s.total,bytes_per_second:speed.map(|v|v as u64),
   eta_seconds:speed.map(|v|(((s.total-s.done) as f64/v).ceil() as u64).max(1)),stalled})
 }
}
pub type Shared=Arc<Mutex<Tracker>>;
thread_local!{static ACTIVE:RefCell<Option<Shared>>=const{RefCell::new(None)};}
pub fn scope<T>(tracker:Shared,f:impl FnOnce()->T)->T{
 struct Reset(Option<Shared>);
 impl Drop for Reset{fn drop(&mut self){ACTIVE.with(|a|{a.replace(self.0.take());});}}
 let old=ACTIVE.with(|a|a.replace(Some(tracker)));let _reset=Reset(old);f()
}
#[cfg(target_os="linux")]
pub(crate) mod wire{
 use super::*;
 use std::{io,os::{fd::AsRawFd,unix::{net::UnixDatagram,process::CommandExt}},process::Command};
 const FD:i32=199;
 const FLAG:&str="MB_INTERNAL_TASK_PROGRESS_V1";
 const MAGIC:[u8;4]=*b"MBP1";
 pub fn enabled()->bool{std::env::var_os(FLAG).is_some_and(|s|s=="1")}
 pub fn prepare()->bool{
  if !enabled(){return true;}
  let flags=unsafe{libc::fcntl(FD,libc::F_GETFD)};
  if flags<0{return false;}
  let mut kind:libc::c_int=0;let mut len=std::mem::size_of::<libc::c_int>() as libc::socklen_t;
  if unsafe{libc::getsockopt(FD,libc::SOL_SOCKET,libc::SO_TYPE,(&mut kind as *mut libc::c_int).cast(),&mut len)}!=0||kind!=libc::SOCK_DGRAM{return false;}
  unsafe{libc::fcntl(FD,libc::F_SETFD,flags|libc::FD_CLOEXEC)==0}
 }
 fn encode(phase:Phase,done:u64,total:u64)->[u8;24]{
  let mut b=[0;24];b[..4].copy_from_slice(&MAGIC);b[4]=phase as u8;
  b[8..16].copy_from_slice(&done.to_le_bytes());b[16..24].copy_from_slice(&total.to_le_bytes());b
 }
 fn decode(b:&[u8])->Option<(Phase,u64,u64)>{
  if b.len()!=24||b[..4]!=MAGIC||b[5..8]!=[0;3]{return None;}
  let phase=match b[4]{1=>Phase::SourceTransfer,2=>Phase::RestoreTransfer,3=>Phase::Finalizing,_=>return None};
  Some((phase,u64::from_le_bytes(b[8..16].try_into().ok()?),u64::from_le_bytes(b[16..24].try_into().ok()?)))
 }
 pub fn send(phase:Phase,done:u64,total:u64){
  if !enabled(){return;}
  let b=encode(phase,done,total);
  let _=unsafe{libc::send(FD,b.as_ptr().cast(),b.len(),libc::MSG_DONTWAIT|libc::MSG_NOSIGNAL)};
 }
 pub struct Capture{reader:UnixDatagram,writer:UnixDatagram,tracker:Shared}
 impl Capture{
  pub fn active()->io::Result<Option<Self>>{
   let Some(tracker)=ACTIVE.with(|a|a.borrow().clone()) else{return Ok(None)};
   let (reader,writer)=UnixDatagram::pair()?;reader.set_nonblocking(true)?;writer.set_nonblocking(true)?;
   Ok(Some(Self{reader,writer,tracker}))
  }
  pub fn configure(&self,cmd:&mut Command){
   let fd=self.writer.as_raw_fd();cmd.env(FLAG,"1");
   unsafe{cmd.pre_exec(move||{
    if fd==FD{if libc::fcntl(FD,libc::F_SETFD,0)<0{return Err(io::Error::last_os_error());}}
    else if libc::dup2(fd,FD)<0{return Err(io::Error::last_os_error());}
    Ok(())
   });}
  }
  pub fn drain(&mut self){
   // Bounded work per broker iteration; progress must never prevent timeout.
   let mut b=[0;25];
   for _ in 0..64{
    match self.reader.recv(&mut b){
     Ok(n)=>{if let Some((phase,done,total))=decode(&b[..n]){
      if let Ok(mut t)=self.tracker.try_lock(){t.accept(phase,done,total,Instant::now());}
     }},
     Err(e) if e.kind()==io::ErrorKind::Interrupted=>continue,
     Err(_)=>break,
    }
   }
  }
 }
 #[cfg(test)]
 mod tests{
  use super::*;
  #[test]fn numeric_wire_and_invocation_isolation(){
   let a=Shared::default();let b=Shared::default();
   let mut cap=scope(a.clone(),||Capture::active().unwrap().unwrap());
   cap.writer.send(b"secret not telemetry").unwrap();
   cap.writer.send(&encode(Phase::SourceTransfer,15,100)).unwrap();
   cap.drain();
   assert_eq!(a.lock().unwrap().view(Instant::now()).unwrap().done,15);
   assert!(b.lock().unwrap().view(Instant::now()).is_none());
   assert!(Capture::active().unwrap().is_none());
  }
 }
}
pub fn prepare_worker_channel()->bool{
 #[cfg(target_os="linux")]{wire::prepare()}
 #[cfg(not(target_os="linux"))]{true}
}
fn send(phase:Phase,done:u64,total:u64){
 #[cfg(target_os="linux")]{wire::send(phase,done,total);}
 #[cfg(not(target_os="linux"))]{let _=(phase,done,total);}
}
/// Rate-limited cumulative reporter, based on actual processed bytes.
/// Parallel adapters must aggregate unique completed work before reporting.
pub struct Reporter{phase:Phase,total:u64,last:Instant}
impl Reporter{
 pub fn new(phase:Phase,total:u64)->Self{
  if total>0{send(phase,0,total);}
  Self{phase,total,last:Instant::now()}
 }
 pub fn update(&mut self,done:u64){
  if self.total==0||done>self.total{return;}
  if done==self.total||self.last.elapsed()>=Duration::from_millis(250){
   send(self.phase,done,self.total);self.last=Instant::now();
  }
 }
 pub fn finalizing(&self){if self.total>0{send(Phase::Finalizing,0,0);}}
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn current_rate_updates_and_stale_eta_disappears(){
  let mut t=Tracker::default();let start=Instant::now();
  assert!(t.accept(Phase::SourceTransfer,0,1000,start));
  assert!(t.view(start).unwrap().eta_seconds.is_none());
  let later=start+Duration::from_secs(1);
  assert!(t.accept(Phase::SourceTransfer,100,1000,later));
  let v=t.view(later).unwrap();assert_eq!(v.bytes_per_second,Some(100));assert_eq!(v.eta_seconds,Some(9));
  let next=later+Duration::from_secs(1);
  assert!(t.accept(Phase::SourceTransfer,400,1000,next));
  assert!(t.view(next).unwrap().eta_seconds.unwrap()<9);
  let stale=t.view(next+Duration::from_secs(11)).unwrap();assert!(stale.stalled);assert!(stale.eta_seconds.is_none());
 }
 #[test]fn rejects_inconsistent_and_regressive_counts(){
  let mut t=Tracker::default();let now=Instant::now();
  assert!(!t.accept(Phase::SourceTransfer,2,1,now));
  assert!(t.accept(Phase::SourceTransfer,5,10,now));
  assert!(!t.accept(Phase::SourceTransfer,4,10,now));
  assert!(!t.accept(Phase::SourceTransfer,5,11,now));
  assert!(!t.accept(Phase::RestoreTransfer,5,10,now));
  assert!(t.accept(Phase::Finalizing,0,0,now));
  assert!(t.view(now).unwrap().eta_seconds.is_none());
  assert!(!t.accept(Phase::SourceTransfer,10,10,now));
 }
}
