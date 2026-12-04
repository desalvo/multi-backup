//! Local immutable ciphertext shard persistence candidate. Requires an
//! independently authenticated catalog epoch, manifest key and enrolled
//! local target. Not a network handler, lease, WORM or automatic GC.
//! In-place repair of corrupted existing shards is deliberately refused.
use super::{authenticate,validate,digest,SignedManifest,Target,Res};
use hmac::Mac;
use serde::{Deserialize,Serialize};
use std::{fs::{self,File,OpenOptions},io::{Read,Write},os::unix::fs::{MetadataExt,OpenOptionsExt},path::{Path,PathBuf}};
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(deny_unknown_fields)]
pub struct Receipt{
 pub vault:String,pub stripe:String,pub epoch:u64,pub slot:usize,pub storage_id:String,pub bytes:usize,pub sha256:String,
}
/// Derive a receipt from an independently trusted manifest and expected
/// generation, never from a network-supplied manifest alone.
pub fn expected_receipt(signed:&SignedManifest,vault:&str,stripe:&str,epoch:u64,slot:usize,key:&[u8;32])->Res<Receipt>{
    let m=&signed.manifest;validate(m)?;
    authenticate(m,key)?.verify_slice(&hex::decode(&signed.mac)?).map_err(|_|"Unauthenticated shard manifest")?;
    if m.vault!=vault||m.stripe!=stripe||m.epoch!=epoch{return Err("Wrong committed shard context".into());}
    let s=m.shards.get(slot).ok_or("Invalid shard slot")?;
    Ok(Receipt{vault:vault.into(),stripe:stripe.into(),epoch,slot,storage_id:s.target.storage_id.clone(),bytes:m.shard_size,sha256:s.sha256.clone()})
}
pub struct Store{root:PathBuf,target:Target,dev:u64,ino:u64}
impl Store{
 pub fn open(root:&Path,target:Target)->Res<Self>{
    target.validate()?;
    let m=fs::symlink_metadata(root)?;
    if !root.is_absolute()||root.canonicalize()?!=root||!m.is_dir()||m.uid()!=unsafe{libc::geteuid()}||m.mode()&0o077!=0{
        return Err("Canonical owner-private shard root required".into());
    }
    Ok(Self{root:root.into(),target,dev:m.dev(),ino:m.ino()})
 }
 fn root(&self)->Res<File>{
    let d=OpenOptions::new().read(true).custom_flags(libc::O_DIRECTORY|libc::O_NOFOLLOW|libc::O_CLOEXEC).open(&self.root)?;
    let m=d.metadata()?;
    if m.dev()!=self.dev||m.ino()!=self.ino||m.uid()!=unsafe{libc::geteuid()}||m.mode()&0o077!=0{return Err("Shard root identity changed".into());}
    Ok(d)
 }
 fn context(&self,signed:&SignedManifest,vault:&str,stripe:&str,epoch:u64,slot:usize,key:&[u8;32])->Res<(PathBuf,Receipt)>{
    let m=&signed.manifest;validate(m)?;
    authenticate(m,key)?.verify_slice(&hex::decode(&signed.mac)?).map_err(|_|"Unauthenticated shard manifest")?;
    if m.vault!=vault||m.stripe!=stripe||m.epoch!=epoch{return Err("Wrong committed shard context".into());}
    let s=m.shards.get(slot).ok_or("Invalid shard slot")?;
    if s.target!=self.target{return Err("Shard assigned to another enrolled storage target".into());}
    let name=digest(&serde_json::to_vec(&("multi-backup/shard-file/v1",vault,stripe,epoch,slot,&self.target.storage_id))?);
    Ok((self.root.join(format!("{name}.shard")),Receipt{vault:vault.into(),stripe:stripe.into(),epoch,slot,
        storage_id:self.target.storage_id.clone(),bytes:m.shard_size,sha256:s.sha256.clone()}))
 }
 fn checked(path:&Path,r:&Receipt)->Res<Vec<u8>>{
    let f=OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK|libc::O_CLOEXEC).open(path)?;
    let m=f.metadata()?;
    if !m.is_file()||m.nlink()!=1||m.uid()!=unsafe{libc::geteuid()}||m.mode()&0o077!=0||m.len()!=r.bytes as u64{
        return Err("Invalid shard file identity or length".into());
    }
    let mut data=Vec::with_capacity(r.bytes);
    f.take(r.bytes as u64+1).read_to_end(&mut data)?;
    if data.len()!=r.bytes||digest(&data)!=r.sha256{return Err("Stored shard integrity failure".into());}Ok(data)
 }
 pub fn read(&self,signed:&SignedManifest,vault:&str,stripe:&str,epoch:u64,slot:usize,key:&[u8;32])->Res<Vec<u8>>{
    let _root=self.root()?;let(path,r)=self.context(signed,vault,stripe,epoch,slot,key)?;
    let data=Self::checked(&path,&r)?;self.root()?;Ok(data)
 }
 pub fn publish(&self,signed:&SignedManifest,vault:&str,stripe:&str,epoch:u64,slot:usize,key:&[u8;32],data:&[u8])->Res<Receipt>{
    let dir=self.root()?;let(path,r)=self.context(signed,vault,stripe,epoch,slot,key)?;
    if data.len()!=r.bytes||digest(data)!=r.sha256{return Err("Incoming shard integrity failure".into());}
    match fs::symlink_metadata(&path){
        Ok(_)=>{Self::checked(&path,&r)?;dir.sync_all()?;self.root()?;return Ok(r);}
        Err(e) if e.kind()==std::io::ErrorKind::NotFound=>{},
        Err(e)=>return Err(e.into()),
    }
    let mut tmp=tempfile::Builder::new().prefix(".mb-shard-").tempfile_in(&self.root)?;
    tmp.write_all(data)?;tmp.as_file().sync_all()?;self.root()?;
    match tmp.persist_noclobber(&path){
        Ok(file)=>file.sync_all()?,
        Err(e) if e.error.kind()==std::io::ErrorKind::AlreadyExists=>{drop(e.file);}
        Err(e)=>return Err(e.error.into()),
    }
    Self::checked(&path,&r)?;dir.sync_all()?;self.root()?;Ok(r)
 }
}
#[cfg(test)]
mod tests{
 use super::*;
 use crate::cluster_vault::{encode,Enrollment,Node,ClusterOffer,FailureDomain,Profile,recover};
 use std::os::unix::fs::PermissionsExt;
 #[test]fn persisted_ciphertext_recovery_and_immutable_epoch(){
    let nodes:Vec<_>=(0..4).map(|i|Node{node_id:format!("n{i}"),hostname:format!("n{i}.site.example"),site:"site.example".into(),
      local_vault_ids:vec![],clustered:Some(ClusterOffer{failure_domain:FailureDomain::Server,storage_ids:vec![format!("d{i}")]})}).collect();
    let enrollment=Enrollment::new(&nodes).unwrap();let healthy=(0..4).map(|i|format!("d{i}")).collect::<Vec<_>>();
    let key=[5;32];let data=[vec![1;2048],vec![2;4096]];
    let (meta,shards)=encode(Profile{k:2,m:1},"vault","stripe",1,&enrollment,&healthy,&data,&key).unwrap();
    let dirs:Vec<_>=(0..3).map(|_|{let d=tempfile::tempdir().unwrap();fs::set_permissions(d.path(),fs::Permissions::from_mode(0o700)).unwrap();d}).collect();
    let stores:Vec<_>=dirs.iter().zip(&meta.manifest.shards).map(|(d,s)|Store::open(&d.path().canonicalize().unwrap(),s.target.clone()).unwrap()).collect();
    for (i,s) in stores.iter().enumerate(){
        let a=s.publish(&meta,"vault","stripe",1,i,&key,&shards[i]).unwrap();
        assert_eq!(a,s.publish(&meta,"vault","stripe",1,i,&key,&shards[i]).unwrap());
        assert_eq!(s.read(&meta,"vault","stripe",1,i,&key).unwrap(),shards[i]);
        assert!(s.read(&meta,"vault","stripe",2,i,&key).is_err());
        assert!(s.read(&meta,"vault","stripe",1,i,&[6;32]).is_err());
        assert!(s.read(&meta,"vault","stripe",1,(i+1)%3,&key).is_err());
    }
    let path=stores[0].context(&meta,"vault","stripe",1,0,&key).unwrap().0;
    fs::write(&path,vec![0;shards[0].len()]).unwrap();
    assert!(stores[0].read(&meta,"vault","stripe",1,0,&key).is_err());
    assert!(stores[0].publish(&meta,"vault","stripe",1,0,&key,&shards[0]).is_err());
    let supplied=stores.iter().enumerate().map(|(i,s)|s.read(&meta,"vault","stripe",1,i,&key).ok()).collect::<Vec<_>>();
    assert_eq!(recover(&meta,"vault","stripe",1,&supplied,&key).unwrap(),shards);
    let (new,rebuilt)=encode(Profile{k:2,m:1},"vault","stripe",2,&enrollment,&healthy,&data,&key).unwrap();
    for (i,s) in stores.iter().enumerate(){s.publish(&new,"vault","stripe",2,i,&key,&rebuilt[i]).unwrap();}
    assert!(stores[0].read(&meta,"vault","stripe",1,0,&key).is_err());
    assert_eq!(stores[0].read(&new,"vault","stripe",2,0,&key).unwrap(),rebuilt[0]);
 }
}
