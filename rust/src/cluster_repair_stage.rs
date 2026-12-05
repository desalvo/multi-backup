//! Bounded repair staging coordinator. Reads and publishes through a caller
//! supplied independently authenticated transport (local store or peer HTTPS).
//! Never changes the authoritative catalog or deletes an old generation.
//! A fenced controller must issue grants, commit CAS and retire old objects.
use super::{authenticate,validate,digest,recover,repair_plan,verify_repair_readback,SignedManifest,Enrollment,Target,Res};
use super::storage::{Receipt,expected_receipt};
use hmac::Mac;
pub struct Staged{
 pub manifest:SignedManifest,pub receipts:Vec<Receipt>,pub prior_epoch:u64,
}
/// Transport must select the exact enrolled target, not a caller URL.
pub trait Transfer{
 fn read(&mut self,target:&Target,expected:&Receipt)->Res<Vec<u8>>;
 fn publish(&mut self,target:&Target,expected:&Receipt,data:&[u8])->Res<Receipt>;
}
pub fn stage<T:Transfer>(signed:&SignedManifest,vault:&str,stripe:&str,old_epoch:u64,new_epoch:u64,
    enrollment:&Enrollment,healthy:&[String],key:&[u8;32],transport:&mut T)->Res<Option<Staged>>{
 let m=&signed.manifest;validate(m)?;
 authenticate(m,key)?.verify_slice(&hex::decode(&signed.mac)?).map_err(|_|"Unauthenticated repair manifest")?;
 if m.vault!=vault||m.stripe!=stripe||m.epoch!=old_epoch||new_epoch<=old_epoch||
    m.shard_size.checked_mul(m.shards.len()).is_none_or(|n|n>64*1024*1024){
    return Err("Invalid repair context or bounded stripe budget".into());
 }
 let mut supplied=Vec::with_capacity(m.shards.len());
 for (slot,s) in m.shards.iter().enumerate(){
    let r=expected_receipt(signed,vault,stripe,old_epoch,slot,key)?;
    let value=transport.read(&s.target,&r).ok().filter(|b|b.len()==r.bytes&&digest(b)==r.sha256);
    supplied.push(value);
 }
 let plan=repair_plan(signed,vault,stripe,old_epoch,new_epoch,&supplied,enrollment,healthy,key)?;
 if plan.writes.is_empty(){return Ok(None);}
 let recovered=recover(signed,vault,stripe,old_epoch,&supplied,key)?;
 // Publish ALL slots under new epoch, including surviving ciphertext.
 // This avoids ambiguous old-object references and makes readback exact.
 // Costs more space/traffic; no automatic deletion even on partial failure.
 let mut receipts=Vec::with_capacity(recovered.len());
 for (slot,bytes) in recovered.iter().enumerate(){
    let target=&plan.candidate.manifest.shards[slot].target;
    let expected=expected_receipt(&plan.candidate,vault,stripe,new_epoch,slot,key)?;
    let actual=transport.publish(target,&expected,bytes)?;
    if actual!=expected{return Err("Repair publication receipt mismatch".into());}
    receipts.push(actual);
 }
 let mut readback=Vec::with_capacity(receipts.len());
 for (slot,r) in receipts.iter().enumerate(){
    let target=&plan.candidate.manifest.shards[slot].target;
    let b=transport.read(target,r)?;
    if b.len()!=r.bytes||digest(&b)!=r.sha256{return Err("New generation readback mismatch".into());}
    readback.push(Some(b));
 }
 verify_repair_readback(&plan,vault,stripe,new_epoch,&readback,key)?;
 Ok(Some(Staged{manifest:plan.candidate,receipts,prior_epoch:old_epoch}))
}
#[cfg(test)]mod tests{
 use super::*;
 use crate::cluster_vault::{encode,Node,ClusterOffer,FailureDomain,Profile};
 use std::collections::BTreeMap;
 struct Lab{files:BTreeMap<(String,u64,usize),Vec<u8>>,deny_new_read:bool,writes:usize}
 impl Transfer for Lab{
    fn read(&mut self,t:&Target,r:&Receipt)->Res<Vec<u8>>{
        if self.deny_new_read&&r.epoch==2{return Err("Readback unavailable".into());}
        self.files.get(&(t.storage_id.clone(),r.epoch,r.slot)).cloned().ok_or("Missing".into())
    }
    fn publish(&mut self,t:&Target,r:&Receipt,b:&[u8])->Res<Receipt>{
        let k=(t.storage_id.clone(),r.epoch,r.slot);
        if let Some(old)=self.files.get(&k){if old!=b{return Err("Conflicting generation".into());}}
        else{self.files.insert(k,b.to_vec());self.writes+=1;}
        Ok(r.clone())
    }
 }
 #[test]fn no_activation_without_full_readback_and_retry_is_immutable(){
    let nodes:Vec<_>=(0..4).map(|i|Node{node_id:format!("n{i}"),hostname:format!("n{i}.site.example"),site:"site.example".into(),
      local_vault_ids:vec![],clustered:Some(ClusterOffer{failure_domain:FailureDomain::Server,storage_ids:vec![format!("d{i}")]})}).collect();
    let enrollment=Enrollment::new(&nodes).unwrap();let all=(0..4).map(|i|format!("d{i}")).collect::<Vec<_>>();
    let key=[13;32];let (meta,shards)=encode(Profile{k:2,m:1},"vault","stripe",1,&enrollment,&all,&[vec![1;37],vec![2;71]],&key).unwrap();
    let missing=&meta.manifest.shards[0].target.storage_id;
    let healthy:Vec<_>=all.iter().filter(|id|*id!=missing).cloned().collect();
    let mut lab=Lab{files:BTreeMap::new(),deny_new_read:true,writes:0};
    for (i,s) in meta.manifest.shards.iter().enumerate().skip(1){lab.files.insert((s.target.storage_id.clone(),1,i),shards[i].clone());}
    assert!(stage(&meta,"vault","stripe",1,2,&enrollment,&healthy,&key,&mut lab).is_err());
    assert_eq!(lab.writes,3);lab.deny_new_read=false;
    let staged=stage(&meta,"vault","stripe",1,2,&enrollment,&healthy,&key,&mut lab).unwrap().unwrap();
    assert_eq!(lab.writes,3);assert_eq!(staged.receipts.len(),3);assert_eq!(staged.prior_epoch,1);
    assert_eq!(lab.files.keys().filter(|(_,epoch,_)|*epoch==1).count(),2);
    assert!(stage(&meta,"vault","stripe",1,1,&enrollment,&healthy,&key,&mut lab).is_err());
    assert!(stage(&meta,"vault","stripe",1,2,&enrollment,&healthy,&[9;32],&mut lab).is_err());
    let mut corrupt=Lab{files:BTreeMap::new(),deny_new_read:false,writes:0};
    assert!(stage(&meta,"vault","stripe",1,2,&enrollment,&healthy,&key,&mut corrupt).is_err());
    assert_eq!(corrupt.writes,0);
 }
}
