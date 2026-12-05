//! Independent external fencing *evidence* verification. No power control,
//! distributed consensus, challenge persistence or automatic promotion here.
//! Trust root must belong to a real external fencer, not to the failed node
//! or a normal peer. The caller must enforce a durable single-use challenge
//! and independently re-observe that the fence remains latched.
use super::{Identity,Policy,Replica};
use serde::{Deserialize,Serialize};
use std::collections::BTreeSet;
type Res<T>=Result<T,String>;
#[derive(Clone,Copy,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="snake_case")]
pub enum FenceKind{PowerOffLocked,StorageWriteRevoked}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(deny_unknown_fields)]
pub struct FenceEvidence{
 pub cluster:String,pub epoch:u64,pub old_primary:String,pub old_boot:String,
 pub candidate:String,pub database:Identity,pub durable_lsn:u64,
 pub challenge:String,pub fencer:String,pub kind:FenceKind,
 pub issued_at:u64,pub expires_at:u64,pub signature:String,
}
pub struct Expected<'a>{
 pub cluster:&'a str,pub epoch:u64,pub old_primary:&'a str,pub old_boot:&'a str,
 pub candidate:&'a str,pub challenge:&'a str,pub fencer:&'a str,
 pub external_key:&'a [u8;32],pub peer_keys:&'a BTreeSet<[u8;32]>,
}
fn id(s:&str)->bool{!s.is_empty()&&s.len()<=128&&s!="."&&s!=".."&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b"._-".contains(&b))}
fn hex(s:&str,n:usize)->bool{s.len()==n&&s.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))}
impl FenceEvidence{
 pub fn signing_bytes(&self)->Res<Vec<u8>>{
  if ![&self.cluster,&self.old_primary,&self.old_boot,&self.candidate,&self.fencer].iter().all(|s|id(s))||
   self.old_primary==self.candidate||self.fencer==self.old_primary||self.fencer==self.candidate||
   self.epoch==0||self.database.system_identifier==0||self.database.major<16||self.database.timeline==0||
   !hex(&self.challenge,64)||self.challenge.bytes().all(|b|b==b'0')||self.issued_at==0||
   self.expires_at<=self.issued_at||self.expires_at-self.issued_at>60{return Err("Invalid external fence evidence".into());}
  serde_json::to_vec(&("multi-backup/external-db-fence/v1",&self.cluster,self.epoch,&self.old_primary,&self.old_boot,
    &self.candidate,&self.database,self.durable_lsn,&self.challenge,&self.fencer,self.kind,self.issued_at,self.expires_at))
    .map_err(|_|"Cannot encode fence evidence".into())
 }
 pub fn verify(&self,e:&Expected<'_>,policy:&Policy,replica:&Replica,now:u64)->Res<()>{
  let bytes=self.signing_bytes()?;
  if self.cluster!=e.cluster||self.epoch!=e.epoch||self.old_primary!=e.old_primary||self.old_boot!=e.old_boot||
   self.candidate!=e.candidate||self.challenge!=e.challenge||self.fencer!=e.fencer||
   self.database!=policy.expected||self.durable_lsn!=policy.durable_lsn||
   replica.node!=e.candidate||policy.join_state(replica)?!=super::JoinState::ReadyLearner||
   e.external_key.iter().all(|b|*b==0)||e.peer_keys.is_empty()||e.peer_keys.contains(e.external_key)||
   now<self.issued_at||now>=self.expires_at||!hex(&self.signature,128){
   return Err("Fence scope, external trust, freshness or replica state mismatch".into());
  }
  let sig=hex::decode(&self.signature).map_err(|_|"Invalid fence signature")?;
  ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519,e.external_key)
   .verify(&bytes,&sig).map_err(|_|"Invalid independent fence signature".into())
 }
}
#[cfg(test)]mod tests{
 use super::*;
 use ring::signature::{Ed25519KeyPair,KeyPair};
 #[test]fn independent_key_exact_target_epoch_replay_and_freshness(){
  let key=Ed25519KeyPair::from_seed_unchecked(&[9;32]).unwrap();
  let pk:[u8;32]=key.public_key().as_ref().try_into().unwrap();
  let peers=BTreeSet::from([[2;32],[3;32]]);
  let identity=Identity{system_identifier:42,major:16,timeline:1};
  let policy=Policy{expected:identity.clone(),durable_lsn:100,synchronous_standbys:2};
  let mut replica=Replica{node:"n2".into(),identity:identity.clone(),replay_lsn:100,streaming:true,in_recovery:true,checksum_verified:true,snapshot_verified:true,writer_fenced:true};
  let challenge="a".repeat(64);
  let e=Expected{cluster:"c",epoch:2,old_primary:"n1",old_boot:"boot1",candidate:"n2",challenge:&challenge,fencer:"pdu",external_key:&pk,peer_keys:&peers};
  let mut f=FenceEvidence{cluster:"c".into(),epoch:2,old_primary:"n1".into(),old_boot:"boot1".into(),candidate:"n2".into(),database:identity,durable_lsn:100,
   challenge:challenge.clone(),fencer:"pdu".into(),kind:FenceKind::PowerOffLocked,issued_at:100,expires_at:130,signature:String::new()};
  f.signature=hex::encode(key.sign(&f.signing_bytes().unwrap()).as_ref());
  assert!(f.verify(&e,&policy,&replica,110).is_ok());
  assert!(f.verify(&Expected{epoch:3,..e},&policy,&replica,110).is_err());
  assert!(f.verify(&Expected{old_boot:"boot2",..e},&policy,&replica,110).is_err());
  assert!(f.verify(&Expected{challenge:&"b".repeat(64),..e},&policy,&replica,110).is_err());
  assert!(f.verify(&e,&policy,&replica,99).is_err());assert!(f.verify(&e,&policy,&replica,130).is_err());
  let same=BTreeSet::from([pk]);assert!(f.verify(&Expected{peer_keys:&same,..e},&policy,&replica,110).is_err());
  replica.replay_lsn=99;assert!(f.verify(&e,&policy,&replica,110).is_err());replica.replay_lsn=100;
  f.kind=FenceKind::StorageWriteRevoked;assert!(f.verify(&e,&policy,&replica,110).is_err());
 }
}
