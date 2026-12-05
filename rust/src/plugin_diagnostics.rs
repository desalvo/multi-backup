//! Opt-in, bounded, structured plugin diagnostics. Never record raw errors,
//! command output, environment, paths, URLs, credentials or backup contents.
//! The caller must authorize the session and supply an application-owned,
//! per-principal private directory (not a backup/restore target).
use serde::{Deserialize,Serialize};
use std::{cell::RefCell, fs::{self,File,OpenOptions},io::{self,Write},path::{Path,PathBuf},
    rc::Rc,time::Instant};
const MAX_EVENTS:u64=4096;
const MAX_JOURNAL:u64=2*1024*1024;
pub const DEFAULT_RETENTION_DAYS:u64=30;
const MAX_SESSIONS:usize=64;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;

#[derive(Clone,Copy,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="snake_case")]
pub enum Phase { PluginCommand, Backup, Restore, BackupInput, BackupOutput, RestoreInput, RestoreOutput, ModuleProbe, Authorization, Launch, Verify, Timeout, Transfer, Cleanup, Manual, RequestHead, RequestGet, RequestPut, Lock, Integrity, WorkerCrash, WorkerTelemetry }
#[derive(Clone,Copy,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="snake_case")]
pub enum Outcome { Started, Success, Failed, Interrupted }
#[derive(Clone,Copy,Debug,Default,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="snake_case")]
enum Origin { #[default] Broker, Worker }
#[derive(Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct Event {
    #[serde(default)] origin:Origin,
    sequence:u64, offset_ms:u64, elapsed_ms:u64, phase:Phase, outcome:Outcome,
    provider:Option<String>,
    #[serde(default)] http_status:Option<u16>,
    #[serde(default)] byte_count:Option<u64>,
}
struct Inner { file:File, count:u64, bytes:u64, fault:bool, started:Instant }
thread_local! {
    static ACTIVE:RefCell<Option<Rc<RefCell<Inner>>>>=const { RefCell::new(None) };
}
pub struct Session { id:String, directory:PathBuf, inner:Rc<RefCell<Inner>> }

#[cfg(unix)]
fn private_dir(path:&Path)->Result<()> {
    use std::os::unix::fs::MetadataExt;
    let m=fs::symlink_metadata(path)?;
    if !path.is_absolute()||!m.is_dir()||m.uid()!=unsafe{libc::geteuid()}||m.mode()&0o077!=0 {
        return Err("Diagnostic directory must be absolute, private and service-owned".into());
    }
    Ok(())
}
#[cfg(not(unix))]
fn private_dir(_: &Path)->Result<()> {
    Err("Persistent diagnostic capture requires qualified private directory ACLs on this platform".into())
}
fn valid_id(id:&str)->bool {
    id.len()==32 && id.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))
}
fn create_private_dir(path:&Path)->io::Result<()> {
    let mut b=fs::DirBuilder::new();
    #[cfg(unix)] { use std::os::unix::fs::DirBuilderExt; b.mode(0o700); }
    b.create(path)
}
fn create_journal(path:&Path)->io::Result<File> {
    let mut o=OpenOptions::new(); o.write(true).create_new(true);
    #[cfg(unix)] { use std::os::unix::fs::OpenOptionsExt; o.mode(0o600); }
    o.open(path)
}
/// Local housekeeping metadata is never included in a support archive.
/// A per-root advisory lock serializes session creation, recovery and purge.
#[cfg(unix)]
fn root_lock(root:&Path)->Result<File>{
    use std::os::unix::fs::{OpenOptionsExt,MetadataExt};
    private_dir(root)?;
    let f=OpenOptions::new().read(true).write(true).create(true).mode(0o600)
        .custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK).open(root.join(".diagnostics.lock"))?;
    let m=f.metadata()?;
    if !m.is_file()||m.uid()!=unsafe{libc::geteuid()}||m.mode()&0o077!=0||m.nlink()!=1{
        return Err("Invalid private diagnostic lock".into());
    }
    fs2::FileExt::lock_exclusive(&f)?;
    Ok(f)
}
#[cfg(not(unix))]
fn root_lock(_: &Path)->Result<File>{Err("Diagnostic retention requires qualified private directory ACLs".into())}
#[cfg(unix)]
fn journal_for_cleanup(path:&Path)->Result<File>{
    use std::os::unix::fs::{OpenOptionsExt,MetadataExt};
    let f=OpenOptions::new().read(true).write(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK).open(path)?;
    let m=f.metadata()?;
    if !m.is_file()||m.uid()!=unsafe{libc::geteuid()}||m.mode()&0o077!=0||m.nlink()!=1||m.len()>MAX_JOURNAL{
        return Err("Invalid diagnostic journal".into());
    }
    Ok(f)
}
#[cfg(unix)]
fn cleanup_locked(root:&Path,days:u64,now:std::time::SystemTime)->Result<(usize,usize)>{
    use std::time::Duration;
    if !(1..=365).contains(&days){return Err("Diagnostic retention must be 1..365 days".into());}
    let max_age=Duration::from_secs(days*86400);
    let mut remaining=0usize;let mut removed=0usize;
    for entry in fs::read_dir(root)?{
        let entry=entry?;
        let name=entry.file_name();
        let Some(id)=name.to_str() else{continue;};
        if !valid_id(id){continue;}
        // Fail closed on unexpected session layout; never recursively delete
        // arbitrary content, symlinks, exports or other user directories.
        let dir=entry.path();
        private_dir(&dir)?;
        let mut children=fs::read_dir(&dir)?;
        let first=children.next().transpose()?.ok_or("Missing session journal")?;
        if first.file_name()!="events.jsonl"||children.next().is_some(){return Err("Unexpected diagnostic session contents".into());}
        let journal=journal_for_cleanup(&first.path())?;
        let expired=now.duration_since(journal.metadata()?.modified()?).is_ok_and(|age|age>=max_age);
        if expired{
            match fs2::FileExt::try_lock_exclusive(&journal){
                Ok(())=>{
                    fs::remove_file(first.path())?;
                    fs::remove_dir(&dir)?;
                    removed+=1;
                    continue;
                }
                Err(e) if e.kind()==io::ErrorKind::WouldBlock=>{},
                Err(e)=>return Err(e.into())
            }
        }
        remaining+=1;
    }
    Ok((remaining,removed))
}
#[cfg(not(unix))]
fn cleanup_locked(_:&Path,_:u64,_:std::time::SystemTime)->Result<(usize,usize)>{
    Err("Diagnostic retention requires qualified private directory ACLs".into())
}
/// Explicit owner-scoped cleanup. Active sessions and exported bundles survive.
pub fn purge_expired(root:&Path,days:u64)->Result<usize>{
    let _lock=root_lock(root)?;
    let (_,removed)=cleanup_locked(root,days,std::time::SystemTime::now())?;
    Ok(removed)
}
impl Session {
    /// Disabled means no filesystem access, allocation of a session or capture.
    pub fn start(enabled:bool,root:&Path)->Result<Option<Self>> {
        Self::start_with_retention(enabled,root,DEFAULT_RETENTION_DAYS)
    }
    pub fn start_with_retention(enabled:bool,root:&Path,days:u64)->Result<Option<Self>>{
        if !enabled {return Ok(None);}
        let _lock=root_lock(root)?;
        let (remaining,_)=cleanup_locked(root,days,std::time::SystemTime::now())?;
        if remaining>=MAX_SESSIONS{return Err("Diagnostic session quota reached; export/purge expired sessions".into());}
        let id=hex::encode(rand::random::<[u8;16]>());
        let directory=root.join(&id);
        create_private_dir(&directory)?;
        let file=match create_journal(&directory.join("events.jsonl")) {
            Ok(f)=>f,Err(e)=>{let _=fs::remove_dir(&directory);return Err(e.into());}
        };
        if let Err(e)=fs2::FileExt::try_lock_exclusive(&file){
            drop(file);let _=fs::remove_file(directory.join("events.jsonl"));let _=fs::remove_dir(&directory);
            return Err(e.into());
        }
        let session=Self{id,directory,inner:Rc::new(RefCell::new(Inner{file,count:0,bytes:0,fault:false,started:Instant::now()}))};
        session.scope(|| record(Phase::Manual,Outcome::Started,None,0));
        if session.capture_failed(){return Err("Diagnostic journal initialization failed".into());}
        Ok(Some(session))
    }
    pub fn id(&self)->&str{&self.id}
    pub fn capture_failed(&self)->bool{self.inner.borrow().fault}
    /// Scope is deliberately thread-local: never shares personal sessions
    /// between jobs. Asynchronous workers must explicitly bind their own scope.
    pub fn scope<T>(&self,f:impl FnOnce()->T)->T{
        struct Reset(Option<Rc<RefCell<Inner>>>);
        impl Drop for Reset {fn drop(&mut self){ACTIVE.with(|a|{a.replace(self.0.take());});}}
        let old=ACTIVE.with(|a|a.replace(Some(self.inner.clone())));
        let _reset=Reset(old);
        f()
    }
    pub fn finish(&self,success:bool){self.scope(||record(Phase::Manual,if success{Outcome::Success}else{Outcome::Failed},None,0));}
    pub fn export(&self)->Result<Vec<u8>> {
        if self.capture_failed(){return Err("Diagnostic capture encountered a write error".into());}
        recover(self.directory.parent().ok_or("Missing diagnostic root")?,&self.id)
    }
}
/// Only catalog-owned provider identifiers are accepted; never arbitrary text.
fn provider_id(provider:Option<&str>)->Option<String>{
    provider.and_then(|id| {
        if let Some(p)=crate::plugins::find(id){return Some(p.id.to_owned());}
        // Fixed expansion IDs, not user-supplied arbitrary names.
        let canonical=match id{
            "ftps"|"ftp"=>"ftp-ftps","https"=>"http","openzfs"=>"zfs","removable-disk"=>"removable",
            "swift"|"rados"|"ftp-ftps"|"rsync"|"azure-blob"|"gcs"|"http"|"zfs"|"btrfs"|"removable"|"sqlite"|"redis"|"etcd"|"ldap"|"libvirt"|"raw-disk"|"tape-library"|"optical-rdx"|"restic-borg-import"=>id,
            _=>return None,
        };
        Some(canonical.to_owned())
    })
}
pub fn record(phase:Phase,outcome:Outcome,provider:Option<&str>,elapsed_ms:u64){
    emit(phase,outcome,provider,elapsed_ms,None,None);
}
/// Only a numeric HTTP status is accepted. Never headers, body or endpoint.
pub fn record_http(phase:Phase,outcome:Outcome,provider:&str,status:Option<u16>,elapsed_ms:u64){
    emit(phase,outcome,Some(provider),elapsed_ms,status.filter(|v|(100..=599).contains(v)),None);
}
/// Aggregate byte counts are reduced to a power-of-two bucket at capture.
pub fn record_bytes(phase:Phase,outcome:Outcome,provider:&str,bytes:u64,elapsed_ms:u64){
    emit(phase,outcome,Some(provider),elapsed_ms,None,Some(bytes));
}
// Time resolution is 100 ms; no wall clock, exact file size or account ID.
fn coarse_ms(n:u64)->u64{n/100*100}
fn byte_bucket(n:u64)->u64{if n==0{0}else{1u64<<(63-n.leading_zeros())}}
fn emit(phase:Phase,outcome:Outcome,provider:Option<&str>,elapsed_ms:u64,http_status:Option<u16>,byte_count:Option<u64>){
    if !capture_active(){
        #[cfg(target_os="linux")]
        worker_wire::send(phase,outcome,elapsed_ms,http_status,byte_count);
        return;
    }
    emit_local(phase,outcome,provider,elapsed_ms,http_status,byte_count,Origin::Broker);
}
pub(crate) fn capture_active()->bool{ACTIVE.with(|a|a.borrow().is_some())}
fn emit_local(phase:Phase,outcome:Outcome,provider:Option<&str>,elapsed_ms:u64,http_status:Option<u16>,byte_count:Option<u64>,origin:Origin){
    ACTIVE.with(|a|{
        let slot=a.borrow();
        let Some(inner)=slot.as_ref() else{return};
        let Ok(mut i)=inner.try_borrow_mut() else{return};
        if i.fault||i.count>=MAX_EVENTS{return;}
        let offset_ms=coarse_ms(i.started.elapsed().as_millis().min(u64::MAX as u128) as u64);
        let event=Event{origin,sequence:i.count,offset_ms,elapsed_ms:coarse_ms(elapsed_ms),phase,outcome,
            provider:provider_id(provider),http_status,byte_count:byte_count.map(byte_bucket)};
        let Ok(mut line)=serde_json::to_vec(&event) else{i.fault=true;return;};
        line.push(b'\n');
        if i.bytes.saturating_add(line.len() as u64)>MAX_JOURNAL{i.fault=true;return;}
        if i.file.write_all(&line).and_then(|_|i.file.sync_data()).is_err(){i.fault=true;return;}
        i.count+=1;i.bytes+=line.len() as u64;
    });
}
/// Records only typed outcomes. Raw errors are returned to the original caller,
/// never to the diagnostic collector. A panic produces an interrupted event
/// on unwind; an abort leaves a durable unmatched Started event.
pub fn observe<T,E>(phase:Phase,provider:Option<&str>,f:impl FnOnce()->std::result::Result<T,E>)
    ->std::result::Result<T,E>{
    let enabled=capture_active();
    #[cfg(target_os="linux")]
    let enabled=enabled||worker_wire::enabled();
    if !enabled{return f();}
    struct Guard<'a>{phase:Phase,provider:Option<&'a str>,start:Instant,done:bool}
    impl Guard<'_>{fn elapsed(&self)->u64{self.start.elapsed().as_millis().min(u64::MAX as u128) as u64}}
    impl Drop for Guard<'_>{fn drop(&mut self){if !self.done{record(self.phase,Outcome::Interrupted,self.provider,self.elapsed());}}}
    record(phase,Outcome::Started,provider,0);
    let mut guard=Guard{phase,provider,start:Instant::now(),done:false};
    let result=f();
    record(phase,if result.is_ok(){Outcome::Success}else{Outcome::Failed},provider,guard.elapsed());
    guard.done=true;
    result
}
/// Fixed-size binary worker telemetry. The signed worker is not trusted to
/// supply provider names, JSON, strings or unrestricted numbers. A private
/// datagram pair is provisioned only for an active diagnostic session; no
/// journal paths or filesystem write authority are passed to the worker.
#[cfg(target_os="linux")]
pub(crate) mod worker_wire {
    use super::*;
    use std::{os::{fd::AsRawFd,unix::{net::UnixDatagram,process::CommandExt}},process::Command};
    const FD:i32=198;
    const FLAG:&str="MB_INTERNAL_WORKER_DIAGNOSTICS_V1";
    const LIMIT:usize=256;
    const PHASES:&[Phase]=&[Phase::PluginCommand,Phase::Backup,Phase::Restore,Phase::BackupInput,
        Phase::BackupOutput,Phase::RestoreInput,Phase::RestoreOutput,Phase::ModuleProbe,
        Phase::Authorization,Phase::Launch,Phase::Verify,Phase::Timeout,Phase::Transfer,
        Phase::Cleanup,Phase::Manual,Phase::RequestHead,Phase::RequestGet,Phase::RequestPut,
        Phase::Lock,Phase::Integrity,Phase::WorkerCrash];
    const OUTCOMES:&[Outcome]=&[Outcome::Started,Outcome::Success,Outcome::Failed,Outcome::Interrupted];
    pub fn enabled()->bool{std::env::var_os(FLAG).is_some_and(|s|s=="1")}
    pub fn prepare()->bool{
        if !enabled(){return true;}
        let flags=unsafe{libc::fcntl(FD,libc::F_GETFD)};
        if flags<0{return false;}
        let mut kind:libc::c_int=0;let mut len=std::mem::size_of::<libc::c_int>() as libc::socklen_t;
        if unsafe{libc::getsockopt(FD,libc::SOL_SOCKET,libc::SO_TYPE,(&mut kind as *mut libc::c_int).cast(),&mut len)}!=0||
           kind!=libc::SOCK_DGRAM{return false;}
        // External protocol helpers do not inherit this descriptor.
        unsafe{libc::fcntl(FD,libc::F_SETFD,flags|libc::FD_CLOEXEC)==0}
    }
    pub fn send(phase:Phase,outcome:Outcome,elapsed:u64,http:Option<u16>,bytes:Option<u64>){
        if !enabled(){return;}
        let Some(phase)=PHASES.iter().position(|v|*v==phase) else{return;};
        let Some(outcome)=OUTCOMES.iter().position(|v|*v==outcome) else{return;};
        let elapsed=(elapsed/100).min(18000) as u16;
        let http=http.filter(|v|(100..=599).contains(v)).unwrap_or(0);
        let bucket=bytes.map(|v|if v==0{1}else{(65-v.leading_zeros()) as u8}).unwrap_or(0);
        let e=elapsed.to_le_bytes();let h=http.to_le_bytes();
        let wire=[phase as u8+1,outcome as u8+1,e[0],e[1],h[0],h[1],bucket,0xA7];
        // Nonblocking, no strings, no raw error or arbitrary memory bytes.
        let _=unsafe{libc::send(FD,wire.as_ptr().cast(),wire.len(),libc::MSG_DONTWAIT|libc::MSG_NOSIGNAL)};
    }
    pub struct Capture{reader:UnixDatagram,writer:UnixDatagram,count:usize,invalid:bool,capped:bool}
    impl Capture{
        pub fn new()->Result<Self>{
            let (reader,writer)=UnixDatagram::pair()?;
            reader.set_nonblocking(true)?;writer.set_nonblocking(true)?;
            Ok(Self{reader,writer,count:0,invalid:false,capped:false})
        }
        pub fn configure(&self,cmd:&mut Command){
            let fd=self.writer.as_raw_fd();
            cmd.env(FLAG,"1");
            unsafe{cmd.pre_exec(move||{
                if fd==FD{
                    if libc::fcntl(FD,libc::F_SETFD,0)<0{return Err(io::Error::last_os_error());}
                }else if libc::dup2(fd,FD)<0{return Err(io::Error::last_os_error());}
                Ok(())
            });}
        }
        pub fn drain(&mut self,provider:&str){
            let mut wire=[0u8;9];
            while self.count<LIMIT{
                match self.reader.recv(&mut wire){
                    Ok(n)=>{
                        self.count+=1;
                        if n!=8||wire[7]!=0xA7||wire[0]==0||wire[1]==0{
                            self.invalid=true;continue;
                        }
                        let Some(phase)=PHASES.get((wire[0]-1) as usize).copied() else{self.invalid=true;continue;};
                        let Some(outcome)=OUTCOMES.get((wire[1]-1) as usize).copied() else{self.invalid=true;continue;};
                        let elapsed=u16::from_le_bytes([wire[2],wire[3]]);
                        let http=u16::from_le_bytes([wire[4],wire[5]]);
                        let bucket=wire[6];
                        if elapsed>18000||(http!=0&&!(100..=599).contains(&http))||bucket>65{
                            self.invalid=true;continue;
                        }
                        let bytes=match bucket{0=>None,1=>Some(0),v=>Some(1u64<<(v-2))};
                        emit_local(phase,outcome,Some(provider),u64::from(elapsed)*100,
                            (http!=0).then_some(http),bytes,Origin::Worker);
                    }
                    Err(e) if e.kind()==io::ErrorKind::WouldBlock=>return,
                    Err(e) if e.kind()==io::ErrorKind::Interrupted=>continue,
                    Err(_)=>{self.invalid=true;return;}
                }
            }
            self.capped=true;
        }
        pub fn finish(mut self,provider:&str){
            self.drain(provider);
            record(Phase::WorkerTelemetry,if self.invalid||self.capped{Outcome::Interrupted}else{Outcome::Success},Some(provider),0);
        }
    }
    #[cfg(test)]
    mod tests{
        use super::*;
        #[test]fn fixed_wire_refuses_strings_bad_values_and_bounds(){
            let mut c=Capture::new().unwrap();
            c.writer.send(b"private credential or URL").unwrap();
            c.writer.send(&[255,1,0,0,0,0,0,0xA7]).unwrap();
            c.writer.send(&[20,2,1,0,0,0,11,0xA7]).unwrap();
            c.drain("swift");
            assert!(c.invalid);assert_eq!(c.count,3);
            // Bound total accepted datagrams even across multiple drain passes.
            for _ in 3..LIMIT{c.writer.send(&[20,2,0,0,0,0,0,0xA7]).unwrap();c.drain("swift");}
            assert!(c.capped);assert_eq!(c.count,LIMIT);
        }
    }
}
/// Host-side descriptor validation and close-on-exec before module loading.
pub fn prepare_worker_channel()->bool{
    #[cfg(target_os="linux")]{worker_wire::prepare()}
    #[cfg(not(target_os="linux"))]{true}
}
fn add<W:Write>(tar:&mut tar::Builder<W>,name:&str,bytes:&[u8])->io::Result<()>{
    let mut h=tar::Header::new_gnu();
    h.set_size(bytes.len() as u64);h.set_mode(0o600);h.set_cksum();
    tar.append_data(&mut h,name,bytes)
}
/// Recovery/export is explicit, never automatically uploads or copies a
/// diagnostic bundle. The trusted caller must enforce exact session ownership.
/// Unknown fields, invalid sequences and non-catalog identifiers are refused.
pub fn recover(root:&Path,id:&str)->Result<Vec<u8>>{
    if !valid_id(id){return Err("Invalid diagnostic session identifier".into());}
    let _lock=root_lock(root)?;
    let dir=root.join(id);private_dir(&dir)?;
    let raw=crate::protected_config::read_owner_only(&dir.join("events.jsonl"),MAX_JOURNAL)?;
    let mut events=Vec::new();
    let mut lines=raw.split_inclusive(|b|*b==b'\n');
    let mut incomplete=false;
    for line in &mut lines{
        if !line.ends_with(b"\n"){incomplete=true;break;}
        let event:Event=serde_json::from_slice(line)?;
        if event.sequence!=events.len() as u64||event.sequence>=MAX_EVENTS||event.http_status.is_some_and(|s|!(100..=599).contains(&s))||
            event.provider.as_deref().is_some_and(|p|provider_id(Some(p)).is_none()){
            return Err("Invalid diagnostic event".into());
        }
        events.push(event);
    }
    let metadata=serde_json::to_vec_pretty(&serde_json::json!({
        "schema":3,"worker_event_order":"worker events collected during task and after termination; durations are local, offsets are broker collection times","privacy":"relative_time_100ms_power_of_two_byte_buckets_no_local_session_id","core_version":env!("CARGO_PKG_VERSION"),
        "exporter_os":std::env::consts::OS,"exporter_arch":std::env::consts::ARCH,
        "event_count":events.len(),"limit_reached":events.len() as u64>=MAX_EVENTS,
        "partial_tail":incomplete,
        "note":"Unmatched started events indicate incomplete observation; not proof of crash."
    }))?;
    let mut jsonl=Vec::new();
    for mut event in events{
        event.offset_ms=coarse_ms(event.offset_ms);event.elapsed_ms=coarse_ms(event.elapsed_ms);
        event.byte_count=event.byte_count.map(byte_bucket);
        serde_json::to_writer(&mut jsonl,&event)?;jsonl.push(b'\n');
    }
    let mut tar=tar::Builder::new(flate2::write::GzEncoder::new(Vec::new(),flate2::Compression::default()));
    add(&mut tar,"manifest.json",&metadata)?;
    add(&mut tar,"events.jsonl",&jsonl)?;
    Ok(tar.into_inner()?.finish()?)
}

/// Publish an explicit export to a new file under a private directory.
pub fn export_to(root:&Path,id:&str,destination:&Path)->Result<()>{
    private_dir(destination.parent().ok_or("Missing private output directory")?)?;
    let bundle=recover(root,id)?;
    let mut output=create_journal(destination)?;
    if let Err(e)=output.write_all(&bundle).and_then(|_|output.sync_all()){
        drop(output);let _=fs::remove_file(destination);return Err(e.into());
    }
    Ok(())
}

/// Encrypted support archive: only a public age recipient is needed.
/// The validated, minimized tar.gz remains in memory. Publish only verified
/// ciphertext through the existing create-only archive helper.
pub fn export_to_age(root:&Path,id:&str,destination:&Path,recipient:&str)->Result<()>{
    use sha2::{Digest,Sha256};
    private_dir(destination.parent().ok_or("Missing private output directory")?)?;
    let bundle=zeroize::Zeroizing::new(recover(root,id)?);
    let digest=hex::encode(Sha256::digest(bundle.as_slice()));
    crate::https_object::encrypt_reader(bundle.as_slice(),bundle.len() as u64,&digest,recipient,destination)?;
    Ok(())
}

#[cfg(all(test,unix))]
mod tests{
    use super::*;
    fn root()->tempfile::TempDir{
        use std::os::unix::fs::PermissionsExt;
        let t=tempfile::tempdir().unwrap();
        fs::set_permissions(t.path(),fs::Permissions::from_mode(0o700)).unwrap();t
    }
    #[test]fn disabled_has_no_side_effect(){
        assert!(Session::start(false,Path::new("/nonexistent-diagnostic-root")).unwrap().is_none());
        let x:std::result::Result<u8,&str>=observe(Phase::Backup,Some("posix"),||Ok(7));
        assert_eq!(x,Ok(7));
    }
    #[test]fn journal_is_scoped_and_excludes_raw_errors(){
        let r=root();let a=Session::start(true,r.path()).unwrap().unwrap();
        let b=Session::start(true,r.path()).unwrap().unwrap();
        let e:std::result::Result<(),&str>=a.scope(||{
            record_http(Phase::RequestHead,Outcome::Failed,"swift",Some(404),12);
            record_bytes(Phase::Transfer,Outcome::Success,"swift",1437,30);
            record(Phase::Manual,Outcome::Failed,Some("user@example.invalid"),19);
            observe(Phase::Backup,Some("posix"),||Err("private error text"))
        });
        assert!(e.is_err());
        let raw=fs::read_to_string(a.directory.join("events.jsonl")).unwrap();
        assert!(raw.contains("posix")&&raw.contains("failed")&&!raw.contains("private error text"));
        assert!(raw.contains("\"http_status\":404")&&raw.contains("\"byte_count\":1024"));
        assert!(!raw.contains("1437")&&!raw.contains("unix_ms")&&!raw.contains("user@example.invalid")&&!raw.contains(a.id()));
        assert!(!fs::read_to_string(b.directory.join("events.jsonl")).unwrap().contains("failed"));
        let bundle=a.export().unwrap();
        let mut archive=tar::Archive::new(flate2::read::GzDecoder::new(bundle.as_slice()));
        let mut names=Vec::new();
        for item in archive.entries().unwrap(){
            use std::io::Read;
            let mut item=item.unwrap();names.push(item.path().unwrap().into_owned());
            let mut payload=String::new();item.read_to_string(&mut payload).unwrap();
            assert!(!payload.contains(a.id())&&!payload.contains("unix_ms")&&!payload.contains("user@example.invalid"));
        }
        assert_eq!(names,vec![PathBuf::from("manifest.json"),PathBuf::from("events.jsonl")]);
        let out=r.path().join("diagnostic.tar.gz");export_to(r.path(),a.id(),&out).unwrap();
        assert!(export_to(r.path(),a.id(),&out).is_err());
        assert!(recover(r.path(),"../escape").is_err());
    }
    #[test]fn interrupted_and_recovered_tail(){
        let r=root();let s=Session::start(true,r.path()).unwrap().unwrap();
        let _=std::panic::catch_unwind(std::panic::AssertUnwindSafe(||s.scope(||{
            let _:std::result::Result<(),()>=observe(Phase::Restore,Some("posix"),||panic!("not collected"));
        })));
        let p=s.directory.join("events.jsonl");
        assert!(fs::read_to_string(&p).unwrap().contains("interrupted"));
        let id=s.id().to_owned();drop(s);
        OpenOptions::new().append(true).open(p).unwrap().write_all(b"{").unwrap();
        assert!(!recover(r.path(),&id).unwrap().is_empty());
    }
    #[test]fn retention_skips_active_and_exports_and_refuses_unknown_contents(){
        use std::time::{Duration,SystemTime};
        let r=root();let active=Session::start(true,r.path()).unwrap().unwrap();
        let closed=Session::start(true,r.path()).unwrap().unwrap();
        let closed_id=closed.id().to_owned();drop(closed);
        let output=r.path().join("export.tar.gz");
        export_to(r.path(),active.id(),&output).unwrap();
        let later=SystemTime::now()+Duration::from_secs(31*86400);
        {
            let _guard=root_lock(r.path()).unwrap();
            assert_eq!(cleanup_locked(r.path(),30,later).unwrap(),(1,1));
        }
        assert!(active.directory.is_dir()&&!r.path().join(closed_id).exists()&&output.is_file());
        fs::write(active.directory.join("unexpected"),b"preserve").unwrap();
        assert!(purge_expired(r.path(),30).is_err());
        assert!(active.directory.join("unexpected").exists());
    }
    #[test]fn session_limit_and_disabled_capture(){
        let r=root();
        for _ in 0..MAX_SESSIONS{drop(Session::start(true,r.path()).unwrap().unwrap());}
        assert!(Session::start(true,r.path()).is_err());
        assert!(Session::start(false,r.path()).unwrap().is_none());
    }
    #[test]fn rejects_unprivate_root(){
        use std::os::unix::fs::PermissionsExt;
        let r=root();fs::set_permissions(r.path(),fs::Permissions::from_mode(0o755)).unwrap();
        assert!(Session::start(true,r.path()).is_err());
    }
}

#[cfg(all(test,not(unix)))]
mod unsupported_persistence_tests{
    use super::*;
    #[test]fn opt_in_fails_closed_without_qualified_private_acl(){
        let root=tempfile::tempdir().unwrap();
        assert!(Session::start(false,root.path()).unwrap().is_none());
        assert!(Session::start(true,root.path()).is_err());
        assert_eq!(fs::read_dir(root.path()).unwrap().count(),0);
    }
}
