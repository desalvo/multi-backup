//! Durable per-node outgoing heartbeat counter. Only a protected controller
//! may initialize the epoch, choose the intended peer and supply the keys.
//! Disk rollback is NOT detected locally; the authoritative receiver rejects
//! stale sequences. A restored/lost counter requires audited recovery or a
//! newly admitted epoch, never automatic reset. No production scheduler yet.
use super::{peer_id,sign_peer,Channel,Endpoint,PeerEnvelope,EventRequest,mutual_tls_client,Res};
use crate::cluster_offline::{self as offline,Cursor,Event,Store};
use std::io::Read;
use fs2::FileExt;
use hmac::{Hmac,Mac};
use serde::{Deserialize,Serialize};
use sha2::{Digest,Sha256};
use std::{fs::{self,File,OpenOptions},io::Write,os::unix::fs::{MetadataExt,OpenOptionsExt},path::{Path,PathBuf}};
use rustls::pki_types::{CertificateDer,PrivateKeyDer};
use zeroize::Zeroizing;
type Auth=Hmac<Sha256>;
const MAX:u64=4096;
#[derive(Clone,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct Counter{schema:u8,cluster:String,sender:String,epoch:u64,last:u64}
#[derive(Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct Record{counter:Counter,mac:String}
struct Held(File);
impl Drop for Held{fn drop(&mut self){let _=FileExt::unlock(&self.0);}}
pub struct SequenceStore{
 root:PathBuf,key:Zeroizing<[u8;32]>,counter:Counter,_lock:Held,poisoned:bool,
}
fn auth(c:&Counter,key:&[u8;32])->Res<Auth>{
 let mut mac=Auth::new_from_slice(key).map_err(|_|"Invalid counter key")?;
 mac.update(b"multi-backup/peer-send-counter/v1\0");mac.update(&serde_json::to_vec(c)?);Ok(mac)
}
fn context(cluster:&str,sender:&str,epoch:u64)->Res<()>{
 if !peer_id(cluster)||!peer_id(sender)||epoch==0||epoch>i64::MAX as u64{return Err("Invalid enrolled counter identity".into());}Ok(())
}
fn lock(root:&Path)->Res<Held>{
 let m=fs::symlink_metadata(root)?;
 if !root.is_absolute()||root.canonicalize()?!=root||!m.is_dir()||m.uid()!=unsafe{libc::geteuid()}||m.mode()&0o077!=0{
    return Err("Canonical owner-private counter directory required".into());
 }
 let f=OpenOptions::new().read(true).write(true).create(true).mode(0o600)
    .custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK|libc::O_CLOEXEC).open(root.join("peer-counter.lock"))?;
 let m=f.metadata()?;
 if !m.is_file()||m.nlink()!=1||m.uid()!=unsafe{libc::geteuid()}||m.mode()&0o077!=0{return Err("Invalid counter lock file".into());}
 f.try_lock_exclusive()?;Ok(Held(f))
}
impl SequenceStore{
 /// Explicit enrollment only. Never call as fallback after open failure.
 pub fn init(root:&Path,cluster:&str,sender:&str,epoch:u64,key:[u8;32])->Res<Self>{
    context(cluster,sender,epoch)?;let held=lock(root)?;
    let c=Counter{schema:1,cluster:cluster.into(),sender:sender.into(),epoch,last:0};
    let mut store=Self{root:root.into(),key:Zeroizing::new(key),counter:c.clone(),_lock:held,poisoned:false};
    store.commit(c,true)?;Ok(store)
 }
 pub fn open(root:&Path,cluster:&str,sender:&str,epoch:u64,key:[u8;32])->Res<Self>{
    context(cluster,sender,epoch)?;let held=lock(root)?;
    let key=Zeroizing::new(key);
    let bytes=crate::protected_config::read_owner_only(&root.join("peer-counter.json"),MAX)?;
    let r:Record=serde_json::from_slice(&bytes)?;
    let c=r.counter;
    if c.schema!=1||c.cluster!=cluster||c.sender!=sender||c.epoch!=epoch||c.last>i64::MAX as u64||
        r.mac.len()!=64{return Err("Counter enrollment mismatch".into());}
    auth(&c,&key)?.verify_slice(&hex::decode(r.mac)?).map_err(|_|"Counter authentication failed")?;
    Ok(Self{root:root.into(),key,counter:c,_lock:held,poisoned:false})
 }
 fn commit(&mut self,c:Counter,initial:bool)->Res<()>{
    if self.poisoned{return Err("Reopen counter after uncertain commit".into());}
    let mac=hex::encode(auth(&c,&self.key)?.finalize().into_bytes());
    let bytes=serde_json::to_vec(&Record{counter:c.clone(),mac})?;
    if bytes.len() as u64>MAX{return Err("Counter exceeds bound".into());}
    let path=self.root.join("peer-counter.json");
    // From here any write/rename/fsync error leaves this instance unusable.
    self.poisoned=true;
    let mut tmp=tempfile::Builder::new().prefix(".mb-peer-counter-").tempfile_in(&self.root)?;
    tmp.write_all(&bytes)?;tmp.as_file().sync_all()?;
    if initial{tmp.persist_noclobber(&path).map_err(|e|e.error)?;}
    else{tmp.persist(&path).map_err(|e|e.error)?;}
    File::open(&self.root)?.sync_all()?;
    self.counter=c;self.poisoned=false;Ok(())
 }
 /// Reserve globally increasing sequence for this node/epoch BEFORE signing
 /// or network I/O. Unused sequence numbers are intentionally allowed.
 pub fn heartbeat(&mut self,recipient:&str,boot_id:&str,issued_at:u64,seed:&[u8;32])->Res<PeerEnvelope>{
    self.reserve(recipient,boot_id,issued_at,seed,Channel::Heartbeat,b"")
 }
 fn reserve(&mut self,recipient:&str,boot_id:&str,issued_at:u64,seed:&[u8;32],channel:Channel,body:&[u8])->Res<PeerEnvelope>{
    if self.poisoned||!peer_id(recipient)||!peer_id(boot_id)||recipient==self.counter.sender||issued_at==0||body.len()>channel.body_limit(){
        return Err("Invalid outgoing heartbeat context".into());
    }
    let next=self.counter.last.checked_add(1).filter(|n|*n<=i64::MAX as u64).ok_or("Counter exhausted: new enrollment required")?;
    let mut c=self.counter.clone();c.last=next;self.commit(c,false)?;
    let mut e=PeerEnvelope{cluster:self.counter.cluster.clone(),sender:self.counter.sender.clone(),recipient:recipient.into(),
        boot_id:boot_id.into(),epoch:self.counter.epoch,channel,sequence:next,issued_at,
        body_sha256:hex::encode(Sha256::digest(body)),signature:String::new()};
    sign_peer(&mut e,seed)?;Ok(e)
 }
 /// A tunnel signature is tied to this TLS connection's exporter.
 pub fn tunnel(&mut self,recipient:&str,boot_id:&str,issued_at:u64,seed:&[u8;32],binding:&[u8;32])->Res<PeerEnvelope>{
    self.reserve(recipient,boot_id,issued_at,seed,Channel::DatabaseTunnel,binding)
 }
 pub fn last(&self)->Res<u64>{if self.poisoned{Err("Counter needs reopen".into())}else{Ok(self.counter.last)}}
}
/// A dedicated mTLS client bound to a single configured recipient/origin.
/// No redirect, ambient proxy, browser credentials or alternate destination.
/// Dedicated CA and expected endpoint SAN provide TLS server authentication;
/// per-node certificate enrollment on the receiver remains mandatory.
pub struct HeartbeatClient{url:url::Url,recipient:String,agent:ureq::Agent}
impl HeartbeatClient{
 pub fn new(endpoint:&Endpoint,recipient:&str,roots:Vec<CertificateDer<'static>>,chain:Vec<CertificateDer<'static>>,key:PrivateKeyDer<'static>)->Res<Self>{
    if !peer_id(recipient){return Err("Invalid configured peer".into());}
    let url=endpoint.url(Channel::Heartbeat)?;
    let agent=mutual_tls_client(roots,chain,key)?;
    Ok(Self{url,recipient:recipient.into(),agent})
 }
 pub fn send(&self,store:&mut SequenceStore,boot_id:&str,issued_at:u64,seed:&[u8;32])->Res<u64>{
    let e=store.heartbeat(&self.recipient,boot_id,issued_at,seed)?;
    let body=serde_json::to_vec(&e)?;
    if body.len()>4096{return Err("Heartbeat envelope exceeds bound".into());}
    // Never replay the same signed envelope on error. Retry with a new
    // durable sequence. Response status is trusted only over this TLS client.
    let response=self.agent.post(self.url.as_str()).set("Content-Type","application/json")
        .send_bytes(&body).map_err(|_|"Peer heartbeat not acknowledged")?;
    if response.status()!=204{return Err("Unexpected heartbeat acknowledgement".into());}
    Ok(e.sequence)
 }
 /// Transmit exactly one event; retain it until an exact durable receipt is
 /// returned on this authenticated TLS connection. Fresh wire sequence on
 /// every retry; event identity stays unchanged after a lost response.
 pub fn send_event(&self,counter:&mut SequenceStore,boot_id:&str,issued_at:u64,seed:&[u8;32],event:&Event)->Res<Cursor>{
    event.verify()?;
    if event.node!=counter.counter.sender{return Err("Local event sender mismatch".into());}
    let body=serde_json::to_vec(event)?;
    let envelope=counter.reserve(&self.recipient,boot_id,issued_at,seed,Channel::Events,&body)?;
    let request=serde_json::to_vec(&EventRequest{envelope,event:event.clone()})?;
    if request.len()>64*1024{return Err("Event request exceeds bound".into());}
    let mut url=self.url.clone();url.set_path("/api/cluster/v1/events");
    let response=self.agent.post(url.as_str()).set("Content-Type","application/json")
        .send_bytes(&request).map_err(|_|"Peer event not acknowledged")?;
    if response.status()!=200{return Err("Unexpected event acknowledgement".into());}
    let mut raw=Vec::new();response.into_reader().take(4097).read_to_end(&mut raw)?;
    if raw.len()>4096{return Err("Oversized event receipt".into());}
    let receipt:Cursor=serde_json::from_slice(&raw)?;
    if receipt!=offline::event_cursor(event){return Err("Event receipt mismatch".into());}
    Ok(receipt)
 }
 /// Transfer one bounded ciphertext shard; fresh persisted sequence on every
 /// retry. Expected receipt must be derived from a trusted local manifest.
 pub fn shard(&self,counter:&mut SequenceStore,boot_id:&str,issued_at:u64,seed:&[u8;32],
    command:&super::shard_wire::Command,data:&[u8])->Res<Vec<u8>>{
    let body=command.encode(data)?;
    let e=counter.reserve(&self.recipient,boot_id,issued_at,seed,Channel::VaultShard,&body)?;
    let header=hex::encode(serde_json::to_vec(&e)?);
    if header.len()>4096{return Err("Shard envelope exceeds bound".into());}
    let mut url=self.url.clone();url.set_path("/api/cluster/v1/vault-shard");
    let response=self.agent.post(url.as_str()).set("Content-Type","application/octet-stream")
        .set("X-MB-Peer-Envelope",&header).send_bytes(&body).map_err(|_|"Peer shard request not acknowledged")?;
    if response.status()!=200{return Err("Unexpected shard acknowledgement".into());}
    let max=match command.op{super::shard_wire::Operation::Read=>command.expected.bytes,super::shard_wire::Operation::Publish=>4096};
    let mut raw=Vec::new();response.into_reader().take(max as u64+1).read_to_end(&mut raw)?;
    if raw.len()>max{return Err("Oversized shard response".into());}
    command.verify_response(&raw)?;Ok(raw)
 }
 /// Read a bounded ciphertext shard through an explicit owned reader lease.
 /// No fallback to the unleased experimental shard route.
 pub fn leased_shard(&self,counter:&mut SequenceStore,boot_id:&str,issued_at:u64,seed:&[u8;32],request:&super::shard_wire::LeasedRead)->Res<Vec<u8>>{
    let body=request.encode()?;
    let e=counter.reserve(&self.recipient,boot_id,issued_at,seed,Channel::VaultShard,&body)?;
    let header=hex::encode(serde_json::to_vec(&e)?);
    if header.len()>4096{return Err("Lease envelope exceeds bound".into());}
    let mut url=self.url.clone();url.set_path("/api/cluster/v1/vault-shard-read");
    let response=self.agent.post(url.as_str()).set("Content-Type","application/octet-stream")
      .set("X-MB-Peer-Envelope",&header).send_bytes(&body).map_err(|_|"Leased shard read not acknowledged")?;
    if response.status()!=200{return Err("Unexpected leased shard response".into());}
    let mut raw=Vec::new();response.into_reader().take(request.expected.bytes as u64+1).read_to_end(&mut raw)?;
    request.verify_response(&raw)?;Ok(raw)
 }
 /// Send an advisory placement review on the same HTTPS origin. Every
 /// retry reserves a fresh durable sequence; never executes a plan.
 pub fn endorse_placement(&self,counter:&mut SequenceStore,boot_id:&str,issued_at:u64,seed:&[u8;32],vote:&super::PlacementVote)->Res<super::PlacementReview>{
    if vote.intent_id.len()!=36||!super::hex_digest(&vote.plan_sha256){return Err("Exact placement vote required".into());}
    let body=serde_json::to_vec(vote)?;
    let envelope=counter.reserve(&self.recipient,boot_id,issued_at,seed,Channel::Control,&body)?;
    let request=serde_json::to_vec(&super::PlacementEndorsementRequest{envelope,vote:vote.clone()})?;
    if request.len()>4096{return Err("Placement endorsement exceeds bound".into());}
    let mut url=self.url.clone();url.set_path("/api/cluster/v1/control");
    let response=self.agent.post(url.as_str()).set("Content-Type","application/json")
       .send_bytes(&request).map_err(|_|"Placement endorsement not acknowledged")?;
    if response.status()!=200{return Err("Unexpected placement review response".into());}
    let mut raw=Vec::new();response.into_reader().take(65537).read_to_end(&mut raw)?;
    if raw.len()>65536{return Err("Placement review receipt exceeds bound".into());}
    let review:super::PlacementReview=serde_json::from_slice(&raw)?;
    review.verify(vote,&counter.counter.sender)?;Ok(review)
 }
 pub fn sync_next(&self,counter:&mut SequenceStore,boot_id:&str,issued_at:u64,seed:&[u8;32],outbox:&mut Store)->Res<bool>{
    let Some(event)=outbox.pending()?.first().cloned() else{return Ok(false);};
    let receipt=self.send_event(counter,boot_id,issued_at,seed,&event)?;
    outbox.acknowledge(&receipt,true)?;Ok(true)
 }
}
#[cfg(test)]
mod tests{
 use super::*;
 use std::os::unix::fs::PermissionsExt;
 #[test]fn persistence_restart_lock_and_tamper(){
    let dir=tempfile::tempdir().unwrap();let root=dir.path().canonicalize().unwrap();
    fs::set_permissions(&root,fs::Permissions::from_mode(0o700)).unwrap();
    let mut s=SequenceStore::init(&root,"c1","n1",4,[3;32]).unwrap();
    assert!(SequenceStore::open(&root,"c1","n1",4,[3;32]).is_err());
    assert_eq!(s.heartbeat("n2","boot1",100,&[9;32]).unwrap().sequence,1);
    let old_fd=s._lock.0.try_clone().unwrap();
    drop(s);
    let mut s=SequenceStore::open(&root,"c1","n1",4,[3;32]).unwrap();
    drop(old_fd);
    assert!(SequenceStore::open(&root,"c1","n1",4,[3;32]).is_err());
    assert!(s.heartbeat("n1","boot2",101,&[9;32]).is_err());
    assert_eq!(s.heartbeat("n3","boot2",101,&[9;32]).unwrap().sequence,2);
    drop(s);
    assert!(SequenceStore::init(&root,"c1","n1",4,[3;32]).is_err());
    assert!(SequenceStore::open(&root,"c1","n1",5,[3;32]).is_err());
    assert!(SequenceStore::open(&root,"c1","n2",4,[3;32]).is_err());
    assert!(SequenceStore::open(&root,"c1","n1",4,[4;32]).is_err());
    let path=root.join("peer-counter.json");
    let mut record:Record=serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    record.counter.last=1;fs::write(&path,serde_json::to_vec(&record).unwrap()).unwrap();
    assert!(SequenceStore::open(&root,"c1","n1",4,[3;32]).is_err());
 }
}
