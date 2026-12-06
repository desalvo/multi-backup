//! Durable local administrative signed task scheduler. No legacy fallback.
//! A task may have external side effects. An ambiguous result is latched;
//! it is never retried automatically, even after restart or clock rollback.
//! No distributed lease or production scheduler integration is claimed.
use crate::{dynamic_plugins,dynamic_task::{Role,MAX_REQUEST},protected_config};
use fs2::FileExt;
use serde::{Deserialize,Serialize};
use sha2::{Digest,Sha256};
use std::{collections::{BTreeMap,BTreeSet},fs::{self,File,OpenOptions},io::Write,path::{Path,PathBuf},time::Duration};
use zeroize::Zeroizing;
type Res<T>=Result<T,Box<dyn std::error::Error+Send+Sync>>;
const MAX_CONFIG:u64=1024*1024;
#[derive(Clone,Debug,Deserialize,Serialize)]
#[serde(deny_unknown_fields)]
pub struct Task{pub id:String,pub enabled:bool,pub interval_seconds:u64,pub plugin:String,pub role:String,
 pub module_sha256:String,pub request:PathBuf,pub request_sha256:String,pub timeout_seconds:u64,
 #[serde(default)]pub repeat:bool,
 #[serde(default)]pub depends_on:Vec<String>}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Config{schema:u32,tasks:Vec<Task>}
#[derive(Clone,Copy,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="snake_case")]
enum Phase{InFlight,Completed,Uncertain,Abandoned}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry{revision:String,phase:Phase,attempt:u64,started:u64,finished:Option<u64>,
 #[serde(default,skip_serializing_if="Option::is_none")] abandonment:Option<Abandonment>}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct Abandonment{at:u64,evidence_sha256:String}
#[derive(Default,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct State{schema:u32,tasks:BTreeMap<String,Entry>}
#[derive(Debug,Serialize,PartialEq,Eq)]
pub struct Outcome{pub id:String,pub status:&'static str,pub attempt:u64}
#[derive(Debug,Serialize)]
pub struct JournalEntry{pub id:String,pub revision:String,pub status:&'static str,pub attempt:u64,pub started:u64,pub finished:Option<u64>,
 pub abandoned_at:Option<u64>,pub evidence_sha256:Option<String>}
fn journal_entry(id:&str,e:&Entry)->JournalEntry{
 JournalEntry{id:id.into(),revision:e.revision.clone(),status:match e.phase{
  Phase::InFlight=>"in_flight_or_abandoned_by_worker",Phase::Completed=>"completed",
  Phase::Uncertain=>"blocked_reconciliation",Phase::Abandoned=>"abandoned_terminal"},
  attempt:e.attempt,started:e.started,finished:e.finished,
  abandoned_at:e.abandonment.as_ref().map(|a|a.at),
  evidence_sha256:e.abandonment.as_ref().map(|a|a.evidence_sha256.clone())}
}
fn id(s:&str)->bool{!s.is_empty()&&s.len()<=80&&s!="."&&s!=".."&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b"._-".contains(&b))}
fn digest(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))}
fn hash(data:&[u8])->String{hex::encode(Sha256::digest(data))}
impl Task{
 fn revision(&self)->Res<String>{
  // Enabled/interval can change without altering execution identity. Task
  // ID reuse with a different module, role, request or timeout is blocked.
  Ok(hash(&serde_json::to_vec(&("multi-backup/scheduled-task/v1",&self.id,&self.plugin,&self.role,&self.module_sha256,&self.request,&self.request_sha256,self.timeout_seconds,self.repeat,&self.depends_on))?))
 }
 fn validate(&self)->Res<()>{
  if !id(&self.id)||!id(&self.plugin)||Role::parse(&self.role).is_none()||
   !digest(&self.module_sha256)||!digest(&self.request_sha256)||!self.request.is_absolute()||
   self.depends_on.len()>32||self.depends_on.iter().any(|d|!id(d)||d==&self.id)||
   self.depends_on.iter().collect::<BTreeSet<_>>().len()!=self.depends_on.len()||
   !(60..=366*86400).contains(&self.interval_seconds)||!(1..=1800).contains(&self.timeout_seconds){
   return Err("Invalid exact signed schedule task".into());
  }Ok(())
 }
}
#[cfg(unix)]
fn private_dir(p:&Path)->Res<()>{
 use std::os::unix::fs::MetadataExt;
 let m=fs::symlink_metadata(p)?;
 if !p.is_absolute()||p.canonicalize()?!=p||!m.is_dir()||m.uid()!=unsafe{libc::geteuid()}||m.mode()&0o077!=0{
  return Err("Canonical owner-private schedule directory required".into());
 }Ok(())
}
#[cfg(not(unix))]
fn private_dir(_:&Path)->Res<()>{Err("Signed scheduler requires Linux".into())}
fn private_parent(p:&Path)->Res<&Path>{let parent=p.parent().ok_or("Missing schedule parent")?;private_dir(parent)?;Ok(parent)}
fn config(path:&Path)->Res<Config>{
 private_parent(path)?;let data=Zeroizing::new(protected_config::read_owner_only(path,MAX_CONFIG)?);
 let c:Config=serde_json::from_slice(&data)?;
 if c.schema!=1||c.tasks.is_empty()||c.tasks.len()>128{return Err("Invalid signed schedule schema/count".into());}
 let mut ids=BTreeSet::new();
 for t in &c.tasks{t.validate()?;if !ids.insert(&t.id){return Err("Duplicate signed schedule ID".into());}}
 validate_graph(&c)?;Ok(c)
}
fn validate_graph(c:&Config)->Res<()>{
 let mut seen=BTreeSet::new();
 for t in &c.tasks{
  // Require a topologically sorted, explicit one-shot chain. A fixed
  // request must never consume the output of an untracked repeat cycle.
  if !t.depends_on.is_empty()&&(t.repeat||t.depends_on.iter().any(|d|!seen.contains(d))){return Err("Dependencies must be earlier enabled one-shot tasks".into());}
  if t.enabled&&!t.repeat{seen.insert(t.id.clone());}
 }Ok(())
}
fn journal_lock_path(path:&Path)->Res<PathBuf>{
 private_parent(path)?;
 let lock=path.with_extension("signed-lock");
 if lock==path{return Err("Journal and lock must be distinct".into());}
 Ok(lock)
}
fn read_state(path:&Path)->Res<State>{
 match fs::symlink_metadata(path){
  Err(e) if e.kind()==std::io::ErrorKind::NotFound=>Ok(State{schema:1,..Default::default()}),
  Err(e)=>Err(e.into()),
  Ok(_)=>{let raw=Zeroizing::new(protected_config::read_owner_only(path,MAX_CONFIG)?);
   let state:State=serde_json::from_slice(&raw)?;
   if state.schema!=1||state.tasks.len()>4096||state.tasks.iter().any(|(id_,e)|!id(id_)||!digest(&e.revision)||e.attempt==0||e.started==0||
      match e.phase{
       Phase::Completed=>e.finished.is_none_or(|v|v<e.started)||e.abandonment.is_some(),
       Phase::Abandoned=>e.finished.is_some()||e.abandonment.as_ref().is_none_or(|a|a.at<e.started||!digest(&a.evidence_sha256)),
       _=>e.finished.is_some()||e.abandonment.is_some()}){
    return Err("Invalid durable signed scheduler state".into());
   }Ok(state)}
 }
}
fn persist(path:&Path,state:&State)->Res<()>{
 let parent=private_parent(path)?;
 let bytes=serde_json::to_vec(state)?;
 if bytes.len() as u64>MAX_CONFIG{return Err("Signed scheduler journal capacity exceeded".into());}
 let mut file=tempfile::NamedTempFile::new_in(parent)?;
 file.write_all(&bytes)?;file.as_file().sync_all()?;
 file.persist(path).map_err(|e|e.error)?;
 File::open(parent)?.sync_all()?;Ok(())
}
// Explicit unlock releases the flock open-file description even if a
// concurrent fork briefly inherited a descriptor. Keep the guard private:
// the lock is held for the whole journal transaction, including error paths.
struct JournalLease(File);
impl Drop for JournalLease {
 fn drop(&mut self) { let _ = FileExt::unlock(&self.0); }
}
#[cfg(unix)]
fn lock(path:&Path)->Res<JournalLease>{
 use std::os::unix::fs::{MetadataExt,OpenOptionsExt};
 private_parent(path)?;
 let f=OpenOptions::new().read(true).write(true).create(true).mode(0o600)
  .custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK|libc::O_CLOEXEC).open(path)?;
 let m=f.metadata()?;
 if !m.is_file()||m.uid()!=unsafe{libc::geteuid()}||m.mode()&0o077!=0||m.nlink()!=1{return Err("Unsafe schedule lock".into());}
 f.try_lock_exclusive()?;Ok(JournalLease(f))
}
#[cfg(not(unix))]
fn lock(_:&Path)->Res<JournalLease>{Err("Signed scheduler requires Linux".into())}
fn run_inner<F>(cfg:&Config,path:&Path,now:u64,mut execute:F)->Res<Vec<Outcome>>
where F:FnMut(&Task,&[u8])->Res<serde_json::Value>{
 if now==0{return Err("Valid scheduler clock required".into());}
 validate_graph(cfg)?;
 let _lock=lock(&journal_lock_path(path)?)?;
 let mut state=read_state(path)?;
 // All abandoned InFlight records become durable uncertain records.
 let mut changed=false;
 for e in state.tasks.values_mut(){if e.phase==Phase::InFlight{e.phase=Phase::Uncertain;changed=true;}}
 if changed{persist(path,&state)?;}
 let mut outcomes=Vec::new();
 for t in cfg.tasks.iter().filter(|x|x.enabled){
  let rev=t.revision()?;
  let mut dependencies_ready=true;
  for dep in &t.depends_on{
   let upstream=cfg.tasks.iter().find(|x|&x.id==dep).ok_or("Missing dependency")?;
   let required_revision=upstream.revision()?;
   if !state.tasks.get(dep).is_some_and(|e|e.revision==required_revision&&e.phase==Phase::Completed&&e.finished.is_some_and(|v|v<=now)){
    dependencies_ready=false;break;
   }
  }
  if !dependencies_ready{
   outcomes.push(Outcome{id:t.id.clone(),status:"blocked_dependency",attempt:state.tasks.get(&t.id).map_or(0,|e|e.attempt)});continue;
  }
  if let Some(e)=state.tasks.get(&t.id){
   if e.revision!=rev||e.phase!=Phase::Completed{
    outcomes.push(Outcome{id:t.id.clone(),status:if e.phase==Phase::Abandoned{"abandoned_terminal"}else{"blocked_reconciliation"},attempt:e.attempt});continue;
   }
   if !t.repeat{outcomes.push(Outcome{id:t.id.clone(),status:"one_shot_complete",attempt:e.attempt});continue;}
   let then=e.finished.ok_or("Missing completion time")?;
   if now<then||now-then<t.interval_seconds{
    outcomes.push(Outcome{id:t.id.clone(),status:"not_due",attempt:e.attempt});continue;
   }
  }
  // Request validation precedes durable claim. Exact bytes never enter the
  // state file or diagnostics, and no secret-bearing receipt is persisted.
  private_parent(&t.request)?;
  let raw=Zeroizing::new(protected_config::read_owner_only(&t.request,MAX_REQUEST as u64)?);
  if hash(&raw)!=t.request_sha256||!serde_json::from_slice::<serde_json::Value>(&raw)?.is_object(){
   return Err("Pinned schedule request differs".into());
  }
  if !state.tasks.contains_key(&t.id)&&state.tasks.len()>=4096{return Err("Schedule journal full".into());}
  let attempt=state.tasks.get(&t.id).map_or(Ok(1),|e|e.attempt.checked_add(1).ok_or("Attempt overflow"))?;
  state.tasks.insert(t.id.clone(),Entry{revision:rev,phase:Phase::InFlight,attempt,started:now,finished:None,abandonment:None});
  persist(path,&state)?;
  let ok=execute(t,&raw).is_ok_and(|v|v.is_object()&&v["plugin"].as_str()==Some(t.plugin.as_str())&&v["direction"].as_str()==Some(t.role.as_str()));
  let e=state.tasks.get_mut(&t.id).ok_or("Lost schedule claim")?;
  if ok{e.phase=Phase::Completed;e.finished=Some(now);}else{e.phase=Phase::Uncertain;}
  persist(path,&state)?;
  outcomes.push(Outcome{id:t.id.clone(),status:if ok{"completed"}else{"blocked_reconciliation"},attempt});
 }
 Ok(outcomes)
}
/// Read only the durable journal under its lock, never execute a provider.
pub fn inspect_journal(path:&Path)->Res<Vec<JournalEntry>>{
 if !cfg!(target_os="linux"){return Err("Signed scheduler requires Linux".into());}
 private_parent(path)?;
 let _lock=lock(&journal_lock_path(path)?)?;
 let state=read_state(path)?;
 Ok(state.tasks.iter().map(|(id,e)|journal_entry(id,e)).collect())
}
/// Terminal operator acknowledgement only. Never converts an uncertain
/// attempt to success, unlocks dependencies, clears history or retries.
pub fn abandon_attempt(path:&Path,task:&str,revision:&str,attempt:u64,evidence:&str,confirm:&str,now:u64)->Res<JournalEntry>{
 if !cfg!(target_os="linux")||!id(task)||!digest(revision)||!digest(evidence)||attempt==0||now==0||
  confirm!=format!("ABANDON:{task}:{revision}:{attempt}"){
  return Err("Exact terminal abandonment confirmation and evidence SHA256 required".into());
 }
 private_parent(path)?;
 let _lock=lock(&journal_lock_path(path)?)?;
 let mut state=read_state(path)?;
 let e=state.tasks.get_mut(task).ok_or("Unknown durable attempt")?;
 if e.revision!=revision||e.attempt!=attempt||now<e.started||!matches!(e.phase,Phase::InFlight|Phase::Uncertain){
  return Err("Only the exact current uncertain attempt may be abandoned".into());
 }
 e.phase=Phase::Abandoned;e.abandonment=Some(Abandonment{at:now,evidence_sha256:evidence.into()});
 let result=journal_entry(task,e);persist(path,&state)?;Ok(result)
}
/// Local signed-only scheduler entry point. Production callers must still
/// provision approved host/root/policy and explicitly authorize scheduling.
pub fn run_once(config_path:&Path,state_path:&Path,root:&Path,policy:&Path,host:&Path,now:u64)->Res<Vec<Outcome>>{
 if !cfg!(target_os="linux"){return Err("Signed scheduler requires Linux".into());}
 let lock_path=journal_lock_path(state_path)?;
 let c=config(config_path)?;
 private_parent(state_path)?;
 if state_path==lock_path||[config_path,policy,host,root].iter().any(|p|*p==state_path||*p==lock_path.as_path())||state_path.starts_with(root)||lock_path.starts_with(root)||
   c.tasks.iter().any(|t|t.request==state_path||t.request==lock_path){
  return Err("Distinct schedule, module, policy, host and request paths required".into());
 }
 run_inner(&c,state_path,now,|t,raw|dynamic_plugins::execute_local_pinned(root,policy,&t.plugin,
  Role::parse(&t.role).ok_or("Invalid role")?,host,raw,Duration::from_secs(t.timeout_seconds),&t.module_sha256))
}
#[cfg(all(test,unix))]mod tests{
 use super::*;
 fn fixture(dir:&Path)->Config{
  let req=dir.join("request.json");let raw=b"{\"example\":true}";
  let mut f=OpenOptions::new().write(true).create_new(true).open(&req).unwrap();
  use std::os::unix::fs::PermissionsExt;
  f.set_permissions(fs::Permissions::from_mode(0o600)).unwrap();f.write_all(raw).unwrap();
  Config{schema:1,tasks:vec![Task{id:"job".into(),enabled:true,interval_seconds:60,plugin:"posix".into(),role:"b-in".into(),module_sha256:"a".repeat(64),request:req,request_sha256:hash(raw),timeout_seconds:10,repeat:true,depends_on:Vec::new()}]}
 }
 fn private_temp()->tempfile::TempDir{
  use std::os::unix::fs::PermissionsExt;let d=tempfile::tempdir().unwrap();
  fs::set_permissions(d.path(),fs::Permissions::from_mode(0o700)).unwrap();d
 }
 #[test]fn ambiguous_execution_never_automatically_retries(){
  let d=private_temp();let c=fixture(d.path());let path=d.path().join("state");
  let a=run_inner(&c,&path,100,|_,_|Err("lost reply".into())).unwrap();assert_eq!(a[0].status,"blocked_reconciliation");
  let b=run_inner(&c,&path,1000,|_,_|panic!("retry")).unwrap();assert_eq!(b[0].status,"blocked_reconciliation");
 }
 #[test]fn completed_interval_and_revision_are_bound(){
  let d=private_temp();let mut c=fixture(d.path());let p=d.path().join("state");
  let success=|_:&Task,_:&[u8]|Ok(serde_json::json!({"plugin":"posix","direction":"b-in"}));
  assert_eq!(run_inner(&c,&p,100,success).unwrap()[0].status,"completed");
  assert_eq!(run_inner(&c,&p,99,|_,_|panic!("clock rollback")).unwrap()[0].status,"not_due");
  assert_eq!(run_inner(&c,&p,160,success).unwrap()[0].attempt,2);
  c.tasks[0].module_sha256="b".repeat(64);
  assert_eq!(run_inner(&c,&p,300,|_,_|panic!("revision changed")).unwrap()[0].status,"blocked_reconciliation");
 }
 #[test]fn crashed_claim_recovered_as_uncertain(){
  let d=private_temp();let c=fixture(d.path());let p=d.path().join("state");
  let mut s=State{schema:1,..Default::default()};
  s.tasks.insert("job".into(),Entry{revision:c.tasks[0].revision().unwrap(),phase:Phase::InFlight,attempt:1,started:10,finished:None,abandonment:None});
  persist(&p,&s).unwrap();
  assert_eq!(run_inner(&c,&p,1000,|_,_|panic!("uncertain")).unwrap()[0].status,"blocked_reconciliation");
  assert_eq!(read_state(&p).unwrap().tasks["job"].phase,Phase::Uncertain);
 }
 #[test]fn default_one_shot_cannot_repeat_a_create_only_request(){
  let d=private_temp();let mut c=fixture(d.path());c.tasks[0].repeat=false;let p=d.path().join("state");
  assert_eq!(run_inner(&c,&p,100,|_,_|Ok(serde_json::json!({"plugin":"posix","direction":"b-in"}))).unwrap()[0].status,"completed");
  assert_eq!(run_inner(&c,&p,10000,|_,_|panic!("one shot repeated")).unwrap()[0].status,"one_shot_complete");
 }
 #[test]fn dependencies_block_uncertain_upstream_and_reject_cycles(){
  let d=private_temp();let mut c=fixture(d.path());c.tasks[0].repeat=false;
  let mut downstream=c.tasks[0].clone();downstream.id="restore".into();downstream.role="r-out".into();downstream.depends_on=vec!["job".into()];c.tasks.push(downstream);
  let p=d.path().join("state");
  let a=run_inner(&c,&p,100,|t,_|{assert_eq!(t.id,"job");Err("uncertain".into())}).unwrap();
  assert_eq!(a[1].status,"blocked_dependency");assert_eq!(a[1].attempt,0);
  assert_eq!(run_inner(&c,&p,200,|_,_|panic!("retry")).unwrap()[1].status,"blocked_dependency");
  c.tasks.swap(0,1);assert!(validate_graph(&c).is_err());c.tasks.swap(0,1);
  c.tasks[0].depends_on=vec!["restore".into()];assert!(validate_graph(&c).is_err());
 }
 #[test]fn dependency_completion_requires_current_revision(){
  let d=private_temp();let mut c=fixture(d.path());c.tasks[0].repeat=false;
  let mut downstream=c.tasks[0].clone();downstream.id="restore".into();downstream.role="r-out".into();downstream.depends_on=vec!["job".into()];c.tasks.push(downstream);
  let p=d.path().join("state");let a=run_inner(&c,&p,100,|t,_|Ok(serde_json::json!({"plugin":t.plugin,"direction":t.role}))).unwrap();
  assert!(a.iter().all(|r|r.status=="completed"));
  c.tasks[0].module_sha256="b".repeat(64);
  assert_eq!(run_inner(&c,&p,200,|_,_|panic!("changed upstream")).unwrap()[1].status,"blocked_dependency");
 }
 #[test]fn abandoned_attempt_is_terminal_and_blocks_dependencies(){
  let d=private_temp();let mut c=fixture(d.path());c.tasks[0].repeat=false;
  let mut downstream=c.tasks[0].clone();downstream.id="restore".into();downstream.role="r-out".into();downstream.depends_on=vec!["job".into()];c.tasks.push(downstream);
  let p=d.path().join("state");
  run_inner(&c,&p,100,|_,_|Err("lost reply".into())).unwrap();
  let rev=c.tasks[0].revision().unwrap();let ev="c".repeat(64);let conf=format!("ABANDON:job:{rev}:1");
  assert!(abandon_attempt(&p,"job",&rev,1,&ev,"WRONG",101).is_err());
  assert!(abandon_attempt(&p,"job",&rev,2,&ev,&conf,101).is_err());
  assert!(abandon_attempt(&p,"job",&rev,1,&ev,&conf,99).is_err());
  let row=abandon_attempt(&p,"job",&rev,1,&ev,&conf,101).unwrap();
  assert_eq!(row.status,"abandoned_terminal");assert_eq!(row.evidence_sha256.as_deref(),Some(ev.as_str()));
  assert!(abandon_attempt(&p,"job",&rev,1,&ev,&conf,102).is_err());
  let entries=inspect_journal(&p).unwrap();assert_eq!(entries.len(),1);assert_eq!(entries[0].abandoned_at,Some(101));
  let rows=run_inner(&c,&p,200,|_,_|panic!("abandoned attempt or dependent retried")).unwrap();
  assert_eq!(rows[0].status,"abandoned_terminal");assert_eq!(rows[1].status,"blocked_dependency");
 }
 #[test]fn journal_never_aliases_its_lock(){
  let d=private_temp();let p=d.path().join("state.signed-lock");
  assert!(inspect_journal(&p).is_err());
  assert!(!p.exists());
  assert!(abandon_attempt(&p,"job",&"a".repeat(64),1,&"b".repeat(64),&format!("ABANDON:job:{}:1","a".repeat(64)),100).is_err());
  assert!(!p.exists());
 }
 #[test]fn completed_attempt_cannot_be_abandoned(){
  let d=private_temp();let c=fixture(d.path());let p=d.path().join("state");
  run_inner(&c,&p,100,|_,_|Ok(serde_json::json!({"plugin":"posix","direction":"b-in"}))).unwrap();
  let rev=c.tasks[0].revision().unwrap();let conf=format!("ABANDON:job:{rev}:1");
  assert!(abandon_attempt(&p,"job",&rev,1,&"a".repeat(64),&conf,101).is_err());
 }
 #[test]fn mismatched_receipt_is_uncertain(){
  let d=private_temp();let c=fixture(d.path());let p=d.path().join("state");
  assert_eq!(run_inner(&c,&p,100,|_,_|Ok(serde_json::json!({"plugin":"other","direction":"b-in"}))).unwrap()[0].status,"blocked_reconciliation");
 }
 #[test]fn lease_releases_with_inherited_descriptor(){
  let d=private_temp();let p=d.path().join("journal.signed-lock");
  let lease=lock(&p).unwrap();let inherited=lease.0.try_clone().unwrap();
  assert!(lock(&p).is_err());
  drop(lease);
  let next=lock(&p).unwrap();assert!(lock(&p).is_err());
  drop(next);drop(inherited);
  assert!(lock(&p).is_ok());
 }
 #[test]fn failed_transaction_releases_journal_lease(){
  let d=private_temp();let mut c=fixture(d.path());let p=d.path().join("state");
  c.tasks[0].request_sha256="b".repeat(64);
  assert!(run_inner(&c,&p,100,|_,_|panic!("unpinned request executed")).is_err());
  assert!(lock(&journal_lock_path(&p).unwrap()).is_ok());
  assert!(!p.exists());
 }

}
