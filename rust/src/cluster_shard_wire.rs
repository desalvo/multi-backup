//! Bounded binary ciphertext shard requests. Controller supplies the
//! authenticated manifest and grant, never a path or key from the wire.
use super::{peer_id,hex_digest,Res};
use crate::cluster_vault::storage::Receipt;
use serde::{Deserialize,Serialize};
use sha2::{Digest,Sha256};
pub const MAX_DATA:usize=16*1024*1024;
const MAX_META:usize=4096;
pub const MAX_WIRE:usize=MAX_DATA+MAX_META+4;
#[derive(Clone,Copy,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="snake_case")]
pub enum Operation{Read,Publish}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Command{pub op:Operation,pub expected:Receipt}
impl Command{
 pub fn validate(&self,data:&[u8])->Res<()>{
    let r=&self.expected;
    if ![&r.vault,&r.stripe,&r.storage_id].iter().all(|s|peer_id(s))||r.epoch==0||
        r.epoch>i64::MAX as u64||r.slot>=12||r.bytes==0||r.bytes>MAX_DATA||!hex_digest(&r.sha256){
        return Err("Invalid shard request bounds".into());
    }
    match self.op{
        Operation::Read if data.is_empty()=>Ok(()),
        Operation::Publish if data.len()==r.bytes&&hex::encode(Sha256::digest(data))==r.sha256=>Ok(()),
        _=>Err("Shard body mismatch".into())
    }
 }
 pub fn encode(&self,data:&[u8])->Res<Vec<u8>>{
    self.validate(data)?;
    let meta=serde_json::to_vec(self)?;
    if meta.len()>MAX_META{return Err("Shard metadata exceeds bound".into());}
    let mut out=Vec::with_capacity(4+meta.len()+data.len());
    out.extend_from_slice(&(meta.len() as u32).to_be_bytes());out.extend_from_slice(&meta);out.extend_from_slice(data);Ok(out)
 }
 pub fn decode(body:&[u8])->Res<(Self,&[u8])>{
    if body.len()<4||body.len()>MAX_WIRE{return Err("Invalid shard frame length".into());}
    let n=u32::from_be_bytes(body[..4].try_into()?) as usize;
    if n==0||n>MAX_META||n>body.len()-4{return Err("Invalid shard metadata length".into());}
    let c:Self=serde_json::from_slice(&body[4..4+n])?;let data=&body[4+n..];c.validate(data)?;Ok((c,data))
 }
 pub fn verify_response(&self,body:&[u8])->Res<()>{
    match self.op{
        Operation::Read if body.len()==self.expected.bytes&&hex::encode(Sha256::digest(body))==self.expected.sha256=>Ok(()),
        Operation::Publish if body.len()<=MAX_META&&serde_json::from_slice::<Receipt>(body)?==self.expected=>Ok(()),
        _=>Err("Shard response integrity failure".into())
    }
 }
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn bounds_and_receipt(){
    let data=b"ciphertext";let receipt=Receipt{vault:"v".into(),stripe:"s".into(),epoch:2,slot:1,storage_id:"d".into(),bytes:data.len(),sha256:hex::encode(Sha256::digest(data))};
    let cmd=Command{op:Operation::Publish,expected:receipt.clone()};let frame=cmd.encode(data).unwrap();
    assert_eq!(Command::decode(&frame).unwrap().1,data);
    assert!(Command::decode(&frame[..frame.len()-1]).is_err());assert!(Command::decode(&[255;4]).is_err());
    assert!(cmd.encode(b"wrong").is_err());assert!(cmd.verify_response(&serde_json::to_vec(&receipt).unwrap()).is_ok());
    let read=Command{op:Operation::Read,expected:receipt};assert!(read.encode(data).is_err());assert!(read.verify_response(data).is_ok());
    assert!(read.verify_response(b"bad").is_err());
 }
}

/// Separate lease-bound read request. No publish command, key, storage path
/// or reader identity may be provided by the caller. The signed envelope
/// binds both the exact receipt and canonical lease UUID.
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LeasedRead{pub lease:String,pub expected:Receipt}
impl LeasedRead{
 pub fn encode(&self)->Res<Vec<u8>>{
    if self.lease.len()!=36||!self.lease.bytes().enumerate().all(|(i,b)|if matches!(i,8|13|18|23){b==b'-'}else{b.is_ascii_digit()||matches!(b,b'a'..=b'f')}){
      return Err("Canonical reader lease UUID required".into());
    }
    Command{op:Operation::Read,expected:self.expected.clone()}.validate(b"")?;
    let raw=serde_json::to_vec(self)?;if raw.len()>MAX_META{return Err("Lease request exceeds bound".into());}Ok(raw)
 }
 pub fn decode(body:&[u8])->Res<Self>{
    if body.len()>MAX_META{return Err("Lease request exceeds bound".into());}
    let r:Self=serde_json::from_slice(body)?;
    if r.encode()?.as_slice()!=body{return Err("Noncanonical lease request".into());}Ok(r)
 }
 pub fn verify_response(&self,body:&[u8])->Res<()>{
    Command{op:Operation::Read,expected:self.expected.clone()}.verify_response(body)
 }
}
#[cfg(test)]mod leased_tests{
 use super::*;
 #[test]fn canonical_lease_read(){
    let r=LeasedRead{lease:"00000000-0000-4000-8000-000000000001".into(),expected:Receipt{vault:"v".into(),stripe:"s".into(),epoch:2,slot:1,storage_id:"d".into(),bytes:3,sha256:hex::encode(Sha256::digest(b"abc"))}};
    let body=r.encode().unwrap();assert!(LeasedRead::decode(&body).is_ok());assert!(r.verify_response(b"abc").is_ok());
    let mut bad=r.clone();bad.lease="wrong".into();assert!(bad.encode().is_err());assert!(r.verify_response(b"bad").is_err());
    let mut extra=body.clone();extra.push(b' ');assert!(LeasedRead::decode(&extra).is_err());
    assert!(Command::decode(&body).is_err());
 }
}
