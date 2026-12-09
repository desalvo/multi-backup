//! Historical AFS archives: compatibility symbols and fixed signed R-In broker.
use serde::Deserialize;
use serde_json::{json,Value};
use std::path::{Path,PathBuf};
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
const RETIRED:&str="Static AFS archive execution retired; approved signed module required";
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
pub struct Profile{pub cell:String,pub volume:String,pub volume_id:u32,pub mount:PathBuf}
impl Profile{pub fn load(_path:&Path)->Result<Self>{Err(RETIRED.into())}}
pub fn backup(_profile:Profile,_source:&Path,_filename:&str,_recipient:&str,_identity:&Path,_confirm:&str,_rate:Option<u64>)->Result<Value>{Err(RETIRED.into())}
pub fn recover(_profile:Profile,_filename:&str,_identity:&Path,_expected_bytes:u64,_expected_sha:&str,_dest:&Path)->Result<Value>{Err(RETIRED.into())}
pub fn recover_signed(config:&Path,filename:&str,identity:&Path,bytes:u64,sha:&str,dest:&Path)->Result<Value>{
    use crate::{dynamic_plugins,dynamic_task::Role,protected_config};
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Provision{module_root:PathBuf,policy:PathBuf,host:PathBuf,module_digest:String,profile:PathBuf,
        cell:String,volume_id:u32,vnode:u32,unique:u32,filename:String,bytes:u64,sha256:String,
        identity:PathBuf,destination:PathBuf,timeout_seconds:u64}
    if !config.is_absolute()||config.canonicalize()?!=config{return Err("Canonical private AFS archive provision required".into());}
    let raw=zeroize::Zeroizing::new(protected_config::read_owner_only(config,16384)?);
    let p:Provision=serde_json::from_slice(&raw)?;
    if filename!=p.filename||identity!=p.identity||bytes!=p.bytes||sha!=p.sha256||dest!=p.destination||
        p.volume_id==0||p.vnode==0||p.unique==0||!(1..=1800).contains(&p.timeout_seconds)||
        crate::cloud_drive::backup_digest(sha)?!=sha{return Err("AFS archive recovery differs from approved exact provision".into());}
    let confirm=format!("RECOVER-AFS-ARCHIVE:{}:{}:{}:{}:{}:{}",p.cell,p.volume_id,p.vnode,p.unique,sha,dest.display());
    let req=json!({"operation":"afs-archive-recover-v1","profile":p.profile,"filename":filename,
        "vnode":p.vnode,"unique":p.unique,"bytes":bytes,"sha256":sha,"identity":identity,"destination":dest,"confirm":confirm});
    let v=dynamic_plugins::execute_local_pinned(&p.module_root,&p.policy,"afs",Role::RestoreInput,&p.host,
        &serde_json::to_vec(&req)?,std::time::Duration::from_secs(p.timeout_seconds),&p.module_digest)?;
    if v["plugin"]!="afs"||v["direction"]!="r-in"||v["operation"]!="afs-archive-recover-v1"||
        v["volume_id"].as_u64()!=Some(p.volume_id as u64)||v["vnode"].as_u64()!=Some(p.vnode as u64)||
        v["unique"].as_u64()!=Some(p.unique as u64)||v["ciphertext_bytes"].as_u64()!=Some(bytes)||
        v["ciphertext_sha256"]!=sha||v["destination"]!=json!(dest)||v["age_authenticated"]!=true||
        v["independent_descriptor_read"]!=true||v["create_only"]!=true||v["remote_modified"]!=false{
        return Err("Signed AFS archive recovery receipt mismatch".into());
    }
    Ok(v)
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn retired_archive_never_reads_paths(){
        let p=Path::new("/never-open");
        assert!(Profile::load(p).is_err());
        let profile=||Profile{cell:"example.org".into(),volume:"archive".into(),volume_id:1,mount:p.into()};
        assert!(backup(profile(),p,"x","bad",p,"bad",None).is_err());
        assert!(recover(profile(),"x",p,1,"bad",p).is_err());
    }
}
