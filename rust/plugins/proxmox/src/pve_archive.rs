//! PVE node-local directory storage encrypted archive B-Out/R-In candidate.
//! This is an independently managed Multi Backup ciphertext namespace, NOT
//! vzdump media, VM disk import, PBS datastore or PVE prune ownership.
use multi_backup_core::{archive,execution_policy::StreamBudget};
use serde::Deserialize;
use serde_json::{json,Value};
use std::{fs,path::{Path,PathBuf},process::Command};
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
const MAX:u64=32*1024*1024*1024;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile{
    pub node:String,pub storage:String,pub storage_path:PathBuf,
    pub storage_dev:u64,pub storage_ino:u64,pub archive_dev:u64,pub archive_ino:u64
}
fn component(s:&str)->bool{
    !s.is_empty()&&s.len()<=64&&s.as_bytes()[0].is_ascii_alphanumeric()&&!s.contains("..")&&
        s.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'.'|b'-'|b'_'))
}
fn filename(s:&str)->bool{
    s.len()>11&&s.len()<=150&&s.ends_with(".tar.gz.age")&&!s.starts_with('.')&&!s.contains("..")&&
        s.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'.'|b'-'|b'_'))
}
fn run(program:&str,args:&[&str])->Result<String>{
    let bin=match program{"hostname"=>"/usr/bin/hostname","pvesh"=>"/usr/bin/pvesh",_=>return Err("Unknown PVE helper".into())};
    let mut cmd=Command::new(bin);
    cmd.env_clear().env("PATH","/usr/sbin:/usr/bin:/sbin:/bin").args(args);
    Ok(String::from_utf8(crate::guards::common::run(cmd)?)?)
}
fn yes(v:&Value)->bool{v.as_bool()==Some(true)||v.as_u64()==Some(1)}
fn false_or_missing(v:&Value)->bool{v.is_null()||v.as_bool()==Some(false)||v.as_u64()==Some(0)}
fn storage_evidence(profile:&Profile,cfg:&Value,status:&Value)->Result<()>{
    if cfg["type"].as_str()!=Some("dir")||cfg["path"].as_str()!=profile.storage_path.to_str()||
        !false_or_missing(&cfg["shared"])||!false_or_missing(&cfg["disable"])||
        !yes(&status["active"])||!yes(&status["enabled"])||status["type"].as_str()!=Some("dir"){
        return Err("PVE storage must be the pinned active enabled node-local dir storage".into())
    }
    // A configured nodes list must explicitly include this node.
    if !cfg["nodes"].is_null()&&!cfg["nodes"].as_str().is_some_and(|s|s.split(',').any(|n|n==profile.node)){
        return Err("PVE storage is not authorized on this node".into())
    }
    Ok(())
}
impl Profile{
    pub fn load(path:&Path)->Result<Self>{
        let raw=multi_backup_core::protected_config::read_owner_only(path,16384)?;
        let p:Self=serde_json::from_slice(&raw)?;p.check()?;Ok(p)
    }
    fn check(&self)->Result<()>{
        if !cfg!(target_os="linux")||!component(&self.node)||!component(&self.storage)||
            !self.storage_path.is_absolute()||self.storage_path==Path::new("/")||
            self.storage_dev==0||self.storage_ino==0||self.archive_dev!=self.storage_dev||self.archive_ino==0||
            self.storage_ino==self.archive_ino{
            return Err("Explicit Linux PVE node, directory storage and distinct pinned archive inode required".into())
        }
        Ok(())
    }
    fn prove(&self)->Result<PathBuf>{
        self.check()?;
        if run("hostname",&["-s"])?.trim()!=self.node{return Err("Not the selected PVE node".into())}
        let config:Value=serde_json::from_str(&run("pvesh",&["get",&format!("/storage/{}",self.storage),"--output-format","json"])?)?;
        let status:Value=serde_json::from_str(&run("pvesh",&["get",&format!("/nodes/{}/storage/{}/status",self.node,self.storage),"--output-format","json"])?)?;
        storage_evidence(self,&config,&status)?;
        let dest=self.storage_path.join("multi-backup-archives");
        if self.storage_path.canonicalize()?!=self.storage_path||dest.canonicalize()?!=dest{
            return Err("PVE storage or archive path is not canonical; no symlink traversal".into())
        }
        #[cfg(unix)]{
            use std::os::unix::fs::{MetadataExt,PermissionsExt};
            let root=fs::symlink_metadata(&self.storage_path)?;let archive=fs::symlink_metadata(&dest)?;
            if !root.is_dir()||!archive.is_dir()||root.dev()!=self.storage_dev||root.ino()!=self.storage_ino||
                archive.dev()!=self.archive_dev||archive.ino()!=self.archive_ino||
                archive.uid()!=unsafe{libc::geteuid()}||archive.permissions().mode()&0o077!=0{
                return Err("PVE storage/namespace inode, device or private owner permissions mismatch".into())
            }
        }
        Ok(dest)
    }
    fn confirmation(&self,name:&str)->String{
        format!("NEW-PVE-ARCHIVE:{}:{}:{}:{}:{}",self.node,self.storage,self.archive_dev,self.archive_ino,name)
    }
}
fn sync_dir(path:&Path)->Result<()>{fs::File::open(path)?.sync_all()?;Ok(())}
pub fn backup(profile:Profile,source:&Path,name:&str,recipient:&str,identity:&Path,confirm:&str,rate:Option<u64>)->Result<Value>{
    use crate::cipher_transfer::{transfer,side};
    if !filename(name)||confirm!=profile.confirmation(name){return Err("Exact PVE node/storage/namespace identity/new archive confirmation required".into())}
    let root=profile.prove()?;
    if !fs::symlink_metadata(source)?.is_dir()||!fs::symlink_metadata(identity)?.is_file(){return Err("Ordinary source and age key required".into())}
    let source=source.canonicalize()?;let identity=identity.canonicalize()?;
    if source.starts_with(&profile.storage_path)||profile.storage_path.starts_with(&source)||
        identity.starts_with(&profile.storage_path)||identity.starts_with(&source){
        return Err("PVE source, key and target storage must be separate".into())
    }
    let stage=tempfile::tempdir()?;let local=stage.path().join(name);
    let members=archive::create(&source,&local,recipient,"multi-backup/pve-archive")?;
    if archive::verify(&local,&identity)?!=members{return Err("Local age archive not verified".into())}
    let target=root.join(name);let marker=side(&target);
    if fs::symlink_metadata(&target).is_ok()||fs::symlink_metadata(&marker).is_ok(){return Err("PVE archive already exists".into())}
    profile.prove()?;
    let mut budget=StreamBudget::new(rate)?;let mut read=StreamBudget::new(None)?;
    let expected=transfer(&local,Some(&target),MAX,&mut budget)?;
    sync_dir(&root)?;
    if transfer(&target,None,MAX,&mut read)?!=expected{return Err("PVE ciphertext readback differs".into())}
    profile.prove()?;
    let expected_marker=transfer(&side(&local),Some(&marker),4096,&mut budget)?;
    sync_dir(&root)?;
    if transfer(&marker,None,4096,&mut read)?!=expected_marker||archive::verify(&target,&identity)?!=members{
        return Err("PVE marker or authenticated readback differs".into())
    }
    profile.prove()?;
    Ok(json!({"plugin":"proxmox","direction":"b-out","node":profile.node,"storage":profile.storage,
        "filename":name,"ciphertext_bytes":expected.0,"ciphertext_sha256":expected.1,"members":members,
        "encrypted":true,"create_only":true,"independent_readback":true,"native_vzdump":false,"stage":"preview"}))
}
pub fn recover(profile:Profile,name:&str,identity:&Path,bytes:u64,sha:&str,dest:&Path,rate:Option<u64>)->Result<Value>{
    use crate::cipher_transfer::{transfer,side};
    if !filename(name)||bytes==0||bytes>MAX||sha.len()!=64||!sha.bytes().all(|b|b.is_ascii_hexdigit())||
        !dest.is_absolute()||fs::symlink_metadata(dest).is_ok(){
        return Err("Pinned PVE ciphertext and new absolute destination required".into())
    }
    let root=profile.prove()?;
    let parent=dest.parent().ok_or("Missing destination parent")?.canonicalize()?;
    if parent.starts_with(&profile.storage_path)||identity.canonicalize()?.starts_with(&profile.storage_path){
        return Err("PVE recovery destination and key must be outside source storage".into())
    }
    let stage=tempfile::tempdir()?;let local=stage.path().join(name);let target=root.join(name);
    let mut budget=StreamBudget::new(rate)?;
    transfer(&side(&target),Some(&side(&local)),4096,&mut budget)?;
    let (n,digest)=transfer(&target,Some(&local),bytes,&mut budget)?;
    if n!=bytes||!digest.eq_ignore_ascii_case(sha){return Err("Pinned PVE ciphertext bytes/SHA mismatch".into())}
    profile.prove()?;
    let members=archive::verify(&local,identity)?;
    if archive::extract(&local,identity,dest)?.len()!=members{return Err("PVE archive recovered inventory differs".into())}
    Ok(json!({"plugin":"proxmox","direction":"r-in","node":profile.node,"storage":profile.storage,
        "members":members,"ciphertext_sha256":digest,"age_authenticated":true,"create_only":true,
        "native_guest_restored":false,"stage":"preview"}))
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn exact_pve_dir_scope(){
        let p=Profile{node:"lab".into(),storage:"test".into(),storage_path:PathBuf::from("/mnt/lab"),storage_dev:1,storage_ino:2,archive_dev:1,archive_ino:3};
        let cfg=json!({"type":"dir","path":"/mnt/lab","nodes":"lab"});
        let status=json!({"type":"dir","active":1,"enabled":1});
        assert!(storage_evidence(&p,&cfg,&status).is_ok());
        for bad in [json!({"type":"pbs","path":"/mnt/lab"}),json!({"type":"dir","path":"/mnt/other"}),json!({"type":"dir","path":"/mnt/lab","shared":1}),json!({"type":"dir","path":"/mnt/lab","nodes":"other"})]{
            assert!(storage_evidence(&p,&bad,&status).is_err());
        }
        assert!(storage_evidence(&p,&cfg,&json!({"type":"dir","active":0,"enabled":1})).is_err());
        assert!(!filename("../archive.tar.gz.age"));assert!(filename("new.tar.gz.age"));
    }
}
