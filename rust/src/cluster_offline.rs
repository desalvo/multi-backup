//! Encrypted durable per-node catalogue and ordered outbox candidate.
//! No shared SQL replay, deletes, ACL changes or cluster writes while isolated.
//! Runtime must verify local identity, authorization and actual archive
//! durability before inserting a record; network receiver must authenticate
//! node identity, apply event and dedup watermark in ONE DB transaction.
use aes_gcm::{Aes256Gcm,KeyInit,Nonce,aead::{Aead,Payload}};
use fs2::FileExt;
use rand::{rngs::OsRng,RngCore};
use serde::{Deserialize,Serialize};
use sha2::{Digest,Sha256};
use std::collections::BTreeMap;
use zeroize::Zeroizing;
use std::io;
type Res<T>=Result<T,Box<dyn std::error::Error+Send+Sync>>;
const MAX_STATE:usize=15*1024*1024;
const MAX_PENDING:usize=10000;
const ZERO:&str="0000000000000000000000000000000000000000000000000000000000000000";
fn id(s:&str)->bool{!s.is_empty()&&s.len()<=128&&s!="."&&s!=".."&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b"._-".contains(&b))}
fn hash(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(deny_unknown_fields)]
pub struct Backup{
    pub backup_id:String,pub owner:String,pub owner_server:String,pub namespace:String,
    pub storage_id:String,pub manifest_sha256:String,pub bytes:u64,
    /// True only for independently verified, local-owned archive/manifest.
    pub local_complete:bool,
}
impl Backup{
    fn validate(&self,node:&str)->Res<()>{
        if !hash(&self.backup_id)||!id(&self.owner)||self.owner_server!=node||!id(&self.namespace)||
           !id(&self.storage_id)||!hash(&self.manifest_sha256)||self.bytes==0||!self.local_complete{
            return Err("Invalid or nonlocal backup record".into());
        }Ok(())
    }
}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(tag="kind",rename_all="snake_case",deny_unknown_fields)]
pub enum Activity{
    BackupCommitted{backup:Backup},
    JobStarted{job_id:String,owner:String,namespace:String},
    JobCompleted{job_id:String,owner:String,namespace:String,success:bool},
}
impl Activity{
    fn validate(&self,node:&str)->Res<()>{
        match self{
            Self::BackupCommitted{backup}=>backup.validate(node),
            Self::JobStarted{job_id,owner,namespace}|Self::JobCompleted{job_id,owner,namespace,..} if id(job_id)&&id(owner)&&id(namespace)=>Ok(()),
            _=>Err("Invalid local activity".into())
        }
    }
}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(deny_unknown_fields)]
pub struct Event{pub node:String,pub stream:String,pub sequence:u64,pub previous:String,pub activity:Activity,pub digest:String}
impl Event{
    fn calculate(&self)->Res<String>{
        Ok(hex::encode(Sha256::digest(serde_json::to_vec(&("multi-backup/offline/v1",&self.node,&self.stream,self.sequence,&self.previous,&self.activity))?)))
    }
    pub fn verify(&self)->Res<()>{
        if !id(&self.node)||!hash(&self.stream)||self.sequence==0||!hash(&self.previous)||
            !hash(&self.digest)||self.digest!=self.calculate()?{return Err("Invalid offline event chain".into());}
        self.activity.validate(&self.node)
    }
}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(deny_unknown_fields)]
pub struct Cursor{pub node:String,pub stream:String,pub sequence:u64,pub digest:String}
/// Receiver-side decision only. Apply accepted event and advance cursor
/// atomically in authoritative DB; for older duplicates consult durable
/// per-event dedup records, not an inferred sequence comparison.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Admission{Next,DuplicateHead,Conflict,Gap}
pub fn admit(cursor:&Cursor,event:&Event)->Res<Admission>{
    event.verify()?;
    if !id(&cursor.node)||!hash(&cursor.stream)||!hash(&cursor.digest)||
       (cursor.sequence==0&&cursor.digest!=ZERO){return Err("Invalid durable receiver cursor".into());}
    if cursor.node!=event.node||cursor.stream!=event.stream{return Ok(Admission::Conflict);}
    if cursor.sequence==event.sequence{return Ok(if cursor.digest==event.digest{Admission::DuplicateHead}else{Admission::Conflict});}
    if cursor.sequence.checked_add(1)!=Some(event.sequence){return Ok(if event.sequence>cursor.sequence{Admission::Gap}else{Admission::Conflict});}
    Ok(if event.previous==cursor.digest{Admission::Next}else{Admission::Conflict})
}
#[derive(Clone,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct State{schema:u8,cursor:Cursor,pending:Vec<Event>,catalog:BTreeMap<String,Backup>,
    /// Durable intent remains until verified completion, even after its
    /// start event was acknowledged. It enables recovery scan after a crash.
    running:BTreeMap<String,(String,String)>}
impl State{
    fn validate(&self,node:&str)->Res<()>{
        if self.schema!=1||self.cursor.node!=node||!hash(&self.cursor.stream)||!hash(&self.cursor.digest)||
           (self.cursor.sequence==0&&self.cursor.digest!=ZERO)||self.pending.len()>MAX_PENDING{return Err("Invalid offline catalogue state".into());}
        let mut c=self.cursor.clone();
        for e in &self.pending{
            if admit(&c,e)?!=Admission::Next{return Err("Offline journal sequence gap or fork".into());}
            c.sequence=e.sequence;c.digest=e.digest.clone();
            if let Activity::BackupCommitted{backup}= &e.activity{
                if self.catalog.get(&backup.backup_id)!=Some(backup){return Err("Catalogue/outbox mismatch".into());}
            }
        }
        for (job,(owner,namespace)) in &self.running{
            if !id(job)||!id(owner)||!id(namespace){return Err("Invalid durable job intent".into());}
        }
        for (k,v) in &self.catalog{v.validate(node)?;if k!=&v.backup_id{return Err("Invalid catalogue identity".into());}}
        Ok(())
    }
}

/// Encrypt a verified typed event for authoritative catalogue persistence.
/// The caller provides a distinct, authorized namespace key. AAD binds the
/// ciphertext to the cluster, key ID, and exact immutable event identity.
/// No plaintext backup metadata or provider credentials need be stored in PG.
fn event_aad(cluster:&str,key_id:&str,cursor:&Cursor)->Res<Vec<u8>>{
    if !id(cluster)||!id(key_id)||!id(&cursor.node)||!hash(&cursor.stream)||cursor.sequence==0||!hash(&cursor.digest){
        return Err("Invalid encrypted event context".into());
    }
    Ok(serde_json::to_vec(&("multi-backup/cluster-event/v1",cluster,key_id,cursor))?)
}
pub fn event_cursor(event:&Event)->Cursor{
    Cursor{node:event.node.clone(),stream:event.stream.clone(),sequence:event.sequence,digest:event.digest.clone()}
}
pub fn seal_event(cluster:&str,key_id:&str,event:&Event,key:&[u8;32])->Res<Vec<u8>>{
    event.verify()?;
    let aad=event_aad(cluster,key_id,&event_cursor(event))?;
    let plain=Zeroizing::new(serde_json::to_vec(event)?);
    if plain.len()>16*1024{return Err("Event too large".into());}
    let mut nonce=[0u8;12];OsRng.fill_bytes(&mut nonce);
    let cipher=Aes256Gcm::new_from_slice(key).map_err(|_|"Invalid event key")?;
    let body=cipher.encrypt(Nonce::from_slice(&nonce),Payload{msg:&plain,aad:&aad}).map_err(|_|"Event encryption failed")?;
    Ok([nonce.as_slice(),body.as_slice()].concat())
}
pub fn open_event(cluster:&str,key_id:&str,cursor:&Cursor,sealed:&[u8],key:&[u8;32])->Res<Event>{
    if sealed.len()<28||sealed.len()>16*1024+28{return Err("Invalid sealed event size".into());}
    let aad=event_aad(cluster,key_id,cursor)?;
    let cipher=Aes256Gcm::new_from_slice(key).map_err(|_|"Invalid event key")?;
    let plain=Zeroizing::new(cipher.decrypt(Nonce::from_slice(&sealed[..12]),Payload{msg:&sealed[12..],aad:&aad})
        .map_err(|_|"Event authentication failed")?);
    let e:Event=serde_json::from_slice(&plain).map_err(|_|io::Error::other("Invalid encrypted event encoding"))?;
    e.verify()?;if event_cursor(&e)!=*cursor{return Err("Event context mismatch".into());}Ok(e)
}
impl Activity{
    /// Trusted receiver derives the grant lookup from typed content.
    pub fn owner_namespace(&self)->(&str,&str){
        match self{
            Self::BackupCommitted{backup}=>(&backup.owner,&backup.namespace),
            Self::JobStarted{owner,namespace,..}|Self::JobCompleted{owner,namespace,..}=>(owner,namespace),
        }
    }
}

/// Local-only authorization is independently established, not inferred from
/// cached cluster admin roles. Delegated offline grants must be bounded and
/// tied to this node, with a trusted clock and explicit stale-ACL risk policy.
pub struct LocalGrant<'a>{pub node:&'a str,pub principal:&'a str,pub expires_at:u64,pub authenticated:bool,pub local_admin:bool}
fn can_read(g:&LocalGrant<'_>,node:&str,b:&Backup,now:u64)->bool{
    g.authenticated&&g.node==node&&id(g.principal)&&now<g.expires_at&&b.owner_server==node&&
        b.local_complete&&(g.principal==b.owner||g.local_admin)
}
#[cfg(unix)]
mod disk{
    use super::*;
    use std::{fs::{self,File,OpenOptions},io::Write,os::unix::fs::{MetadataExt,OpenOptionsExt},path::{Path,PathBuf}};
    const MAGIC:&[u8]=b"MB-OFFLINE-1\0";
    pub struct Store{root:PathBuf,key:Zeroizing<[u8;32]>,state:State,_lock:File,poisoned:bool}
    fn aad(node:&str)->Vec<u8>{[MAGIC,node.as_bytes()].concat()}
    fn directory(root:&Path)->Res<()>{
        let m=fs::symlink_metadata(root)?;
        if !root.is_absolute()||root.canonicalize()?!=root||!m.is_dir()||m.uid()!=unsafe{libc::geteuid()}||m.mode()&0o077!=0{
            return Err("Canonical owner-private offline directory required".into());
        }Ok(())
    }
    fn lock(root:&Path)->Res<File>{
        let f=OpenOptions::new().read(true).write(true).create(true).mode(0o600)
            .custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK|libc::O_CLOEXEC).open(root.join("offline.lock"))?;
        let m=f.metadata()?;
        if !m.is_file()||m.nlink()!=1||m.uid()!=unsafe{libc::geteuid()}||m.mode()&0o077!=0{return Err("Invalid offline lock".into());}
        f.try_lock_exclusive()?;Ok(f)
    }
    impl Store{
        /// Explicit initialization; never silently recreate a lost journal.
        /// Key must be separately provisioned per node and recovered securely.
        pub fn init(root:&Path,node:&str,key:[u8;32])->Res<Self>{
            directory(root)?;if !id(node){return Err("Invalid offline node".into());}
            let lock=lock(root)?;
            if fs::symlink_metadata(root.join("catalogue.enc")).is_ok(){return Err("Offline state already exists".into());}
            let mut stream=[0u8;32];OsRng.fill_bytes(&mut stream);
            let state=State{schema:1,cursor:Cursor{node:node.into(),stream:hex::encode(stream),sequence:0,digest:ZERO.into()},pending:vec![],catalog:BTreeMap::new(),running:BTreeMap::new()};
            let mut s=Self{root:root.into(),key:Zeroizing::new(key),state,_lock:lock,poisoned:false};
            let next=s.state.clone();s.commit(next,true)?;Ok(s)
        }
        pub fn open(root:&Path,node:&str,key:[u8;32])->Res<Self>{
            directory(root)?;let lock=lock(root)?;
            let raw=crate::protected_config::read_owner_only(&root.join("catalogue.enc"),(MAX_STATE+128) as u64)?;
            if !raw.starts_with(MAGIC)||raw.len()<MAGIC.len()+12+16{return Err("Invalid encrypted offline state".into());}
            let key=Zeroizing::new(key);let c=Aes256Gcm::new_from_slice(key.as_ref()).map_err(|_|"Invalid offline key")?;
            let off=MAGIC.len();
            let plain=Zeroizing::new(c.decrypt(Nonce::from_slice(&raw[off..off+12]),Payload{msg:&raw[off+12..],aad:&aad(node)})
                .map_err(|_|"Offline state authentication failed")?);
            let state:State=serde_json::from_slice(&plain).map_err(|_|"Invalid offline state encoding")?;state.validate(node)?;
            Ok(Self{root:root.into(),key,state,_lock:lock,poisoned:false})
        }
        fn commit(&mut self,next:State,initial:bool)->Res<()>{
            if self.poisoned{return Err("Reopen offline state after uncertain commit".into());}
            next.validate(&self.state.cursor.node)?;
            let plain=Zeroizing::new(serde_json::to_vec(&next)?);
            if plain.len()>MAX_STATE{return Err("Offline storage capacity reached; preserve queued events and pause new jobs".into());}
            let mut nonce=[0u8;12];OsRng.fill_bytes(&mut nonce);
            let c=Aes256Gcm::new_from_slice(self.key.as_ref()).map_err(|_|"Invalid offline key")?;
            let encrypted=c.encrypt(Nonce::from_slice(&nonce),Payload{msg:&plain,aad:&aad(&next.cursor.node)})
                .map_err(|_|"Offline state encryption failed")?;
            let mut temp=tempfile::NamedTempFile::new_in(&self.root)?;
            temp.write_all(MAGIC)?;temp.write_all(&nonce)?;temp.write_all(&encrypted)?;temp.as_file().sync_all()?;
            let path=self.root.join("catalogue.enc");
            // If rename or directory fsync fails, fail closed. Never accept
            // another event from an uncertain in-memory cursor.
            self.poisoned=true;
            if initial{temp.persist_noclobber(path).map_err(|e|e.error)?;}else{temp.persist(path).map_err(|e|e.error)?;}
            File::open(&self.root)?.sync_all()?;
            self.state=next;self.poisoned=false;Ok(())
        }
        pub fn record(&mut self,activity:Activity)->Res<Event>{
            activity.validate(&self.state.cursor.node)?;
            if self.state.pending.len()>=MAX_PENDING{return Err("Offline outbox full; pause new jobs without discarding events".into());}
            let mut next=self.state.clone();
            match &activity{
                Activity::JobStarted{job_id,owner,namespace}=>{
                    // Reserve headroom for a bounded completion/manifest.
                    // Production admission must additionally reserve physical
                    // disk capacity for archive and journal before execution.
                    if next.pending.len()+3>=MAX_PENDING||serde_json::to_vec(&next)?.len()>MAX_STATE-65536{
                        return Err("Insufficient offline journal headroom for job intent".into());
                    }
                    if next.running.contains_key(job_id){return Err("Job already has a durable intent; reconcile before retry".into());}
                    next.running.insert(job_id.clone(),(owner.clone(),namespace.clone()));
                }
                Activity::JobCompleted{job_id,owner,namespace,..}=>{
                    if next.running.get(job_id)!=Some(&(owner.clone(),namespace.clone())){
                        return Err("Completion without matching durable job intent".into());
                    }
                    next.running.remove(job_id);
                }
                _=>{}
            }
            if let Activity::BackupCommitted{backup}=&activity{
                if let Some(old)=next.catalog.get(&backup.backup_id){
                    if old!=backup{return Err("Immutable backup identity conflict".into());}
                }
                next.catalog.insert(backup.backup_id.clone(),backup.clone());
            }
            let (seq,prev)=next.pending.last().map(|e|(e.sequence,e.digest.clone())).unwrap_or((next.cursor.sequence,next.cursor.digest.clone()));
            let mut e=Event{node:next.cursor.node.clone(),stream:next.cursor.stream.clone(),sequence:seq.checked_add(1).ok_or("Offline sequence overflow")?,
                previous:prev,activity,digest:String::new()};
            e.digest=e.calculate()?;next.pending.push(e.clone());self.commit(next,false)?;Ok(e)
        }
        pub fn incomplete_jobs(&self)->Res<Vec<String>>{
            if self.poisoned{return Err("Uncertain offline state".into());}
            Ok(self.state.running.keys().cloned().collect())
        }
        pub fn pending(&self)->Res<&[Event]>{if self.poisoned{return Err("Uncertain offline state".into());}Ok(&self.state.pending)}
        pub fn cursor(&self)->Res<&Cursor>{if self.poisoned{return Err("Uncertain offline state".into());}Ok(&self.state.cursor)}
        /// Accept only a receipt from the enrolled authoritative cluster,
        /// after its durable transaction/sync ACK. Never discard on HTTP
        /// success alone. Exact node/stream/sequence/digest required.
        pub fn acknowledge(&mut self,receipt:&Cursor,authenticated_durable:bool)->Res<()>{
            if !authenticated_durable||receipt.node!=self.state.cursor.node||receipt.stream!=self.state.cursor.stream{
                return Err("Untrusted offline acknowledgement".into());
            }
            if receipt==&self.state.cursor{return Ok(());}
            let index=self.state.pending.iter().position(|e|e.sequence==receipt.sequence&&e.digest==receipt.digest)
                .ok_or("Unknown or conflicting acknowledgement")?;
            let mut next=self.state.clone();next.cursor=receipt.clone();next.pending.drain(..=index);self.commit(next,false)
        }
        pub fn list_local(&self,grant:&LocalGrant<'_>,now:u64)->Res<Vec<Backup>>{
            if self.poisoned{return Err("Uncertain offline state".into());}
            if !grant.authenticated||grant.node!=self.state.cursor.node||now>=grant.expires_at{return Err("Expired or foreign local authorization".into());}
            Ok(self.state.catalog.values().filter(|b|can_read(grant,&self.state.cursor.node,b,now)).cloned().collect())
        }
    }
    #[cfg(test)]mod tests{
        use super::*;use std::os::unix::fs::PermissionsExt;
        fn root() -> tempfile::TempDir {
            // macOS may expose TMPDIR through /var -> /private/var.
            // Resolve the test parent only, never relax the store's path check.
            let parent = std::env::temp_dir().canonicalize().unwrap();
            let d = tempfile::tempdir_in(parent).unwrap();
            fs::set_permissions(d.path(), fs::Permissions::from_mode(0o700)).unwrap();
            d
        }
        #[test]
        fn reject_aliased_parent_before_creating_offline_state() {
            let d = root();
            let target = d.path().join("real");
            fs::create_dir(&target).unwrap();
            fs::set_permissions(&target, fs::Permissions::from_mode(0o700)).unwrap();
            let alias = d.path().join("alias");
            std::os::unix::fs::symlink(d.path(), &alias).unwrap();
            assert!(Store::init(&alias.join("real"), "n1", [7; 32]).is_err());
            assert!(fs::read_dir(&target).unwrap().next().is_none());
            Store::init(&target, "n1", [7; 32]).unwrap();
        }
        fn backup()->Activity{Activity::BackupCommitted{backup:Backup{backup_id:"a".repeat(64),owner:"user-a".into(),owner_server:"n1".into(),namespace:"private".into(),storage_id:"local".into(),manifest_sha256:"b".repeat(64),bytes:42,local_complete:true}}}
        #[test]fn durable_restart_and_exact_ack(){
            let d=root();let path=d.path();let key=[7;32];
            let mut s=Store::init(path,"n1",key).unwrap();
            let first=s.record(backup()).unwrap();
            assert!(Store::open(path,"n1",key).is_err());
            let second=s.record(Activity::JobStarted{job_id:"job".into(),owner:"user-a".into(),namespace:"private".into()}).unwrap();
            drop(s);let mut s=Store::open(path,"n1",key).unwrap();
            assert_eq!(s.pending().unwrap(),&[first.clone(),second.clone()]);
            assert_eq!(s.incomplete_jobs().unwrap(),vec!["job".to_owned()]);
            assert_eq!(admit(s.cursor().unwrap(),&second).unwrap(),Admission::Gap);
            let receipt=Cursor{node:first.node.clone(),stream:first.stream.clone(),sequence:first.sequence,digest:first.digest.clone()};
            assert!(s.acknowledge(&receipt,false).is_err());
            let mut wrong=receipt.clone();wrong.digest="c".repeat(64);assert!(s.acknowledge(&wrong,true).is_err());
            s.acknowledge(&receipt,true).unwrap();s.acknowledge(&receipt,true).unwrap();
            assert_eq!(admit(s.cursor().unwrap(),&first).unwrap(),Admission::DuplicateHead);
            assert_eq!(admit(s.cursor().unwrap(),&second).unwrap(),Admission::Next);
            drop(s);let s=Store::open(path,"n1",key).unwrap();assert_eq!(s.pending().unwrap().len(),1);
            let mut g=LocalGrant{node:"n1",principal:"user-a",expires_at:100,authenticated:true,local_admin:false};
            assert_eq!(s.list_local(&g,50).unwrap().len(),1);
            g.principal="user-b";assert!(s.list_local(&g,50).unwrap().is_empty());
            g.local_admin=true;assert_eq!(s.list_local(&g,50).unwrap().len(),1);
            assert!(s.list_local(&g,100).is_err());
            drop(s);let mut s=Store::open(path,"n1",key).unwrap();
            let wrong=Activity::JobCompleted{job_id:"job".into(),owner:"user-b".into(),namespace:"private".into(),success:true};
            assert!(s.record(wrong).is_err());
            let receipt=Cursor{node:second.node.clone(),stream:second.stream.clone(),sequence:second.sequence,digest:second.digest.clone()};
            s.acknowledge(&receipt,true).unwrap();assert_eq!(s.incomplete_jobs().unwrap(),vec!["job".to_owned()]);
            let completed=s.record(Activity::JobCompleted{job_id:"job".into(),owner:"user-a".into(),namespace:"private".into(),success:true}).unwrap();
            assert!(s.incomplete_jobs().unwrap().is_empty());
            let receipt=Cursor{node:completed.node.clone(),stream:completed.stream.clone(),sequence:completed.sequence,digest:completed.digest.clone()};
            s.acknowledge(&receipt,true).unwrap();assert!(s.pending().unwrap().is_empty());
            assert_eq!(s.list_local(&LocalGrant{node:"n1",principal:"user-a",expires_at:100,authenticated:true,local_admin:false},50).unwrap().len(),1);
        }
        #[test]fn encrypted_wrong_node_key_and_tamper(){
            let d=root();let key=[8;32];let mut s=Store::init(d.path(),"n1",key).unwrap();
            s.record(backup()).unwrap();drop(s);
            let path=d.path().join("catalogue.enc");let mut raw=fs::read(&path).unwrap();
            assert!(!raw.windows(6).any(|w|w==b"user-a"));
            assert!(Store::open(d.path(),"n2",key).is_err());assert!(Store::open(d.path(),"n1",[9;32]).is_err());
            let i=raw.len()-1;raw[i]^=1;fs::write(&path,raw).unwrap();
            assert!(Store::open(d.path(),"n1",key).is_err());
        }
    }
}
#[cfg(unix)]pub use disk::Store;
