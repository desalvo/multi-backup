//! Independent signed Alfresco REST document module, no ambient password.
#[cfg(target_os="linux")]mod api;
#[cfg(target_os="linux")]pub use multi_backup_core::{cloud_drive,execution_policy,http_tls};
use multi_backup_core::dynamic_task::{MAX_REQUEST,encode_receipt};
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[cfg(target_os="linux")]
#[path="../../database-snapshot-common/linux.rs"]mod common;
#[cfg(target_os="linux")]
mod linux{
    use super::*;
    use crate::common as c;
    use crate::api as a;
    use multi_backup_core::{protected_config,plugin_diagnostics::{self as diag,Phase}};
    use serde::Deserialize;
    use serde_json::{json,Value};
    use std::{fs::File,path::{Path,PathBuf}};
    use zeroize::{Zeroize,Zeroizing};
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Profile{origin:String,username:String,access:String,credential:PathBuf}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Credential{password:String}
    impl Drop for Credential{fn drop(&mut self){self.password.zeroize();}}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Input{profile:PathBuf,node:String,parent:String,bytes:u64,sha256:String,recipient:String,destination:PathBuf,rate:Option<u64>}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Recovery{profile:PathBuf,node:String,parent:String,bytes:u64,sha256:String,identity:PathBuf,destination:PathBuf,rate:Option<u64>}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Output{profile:PathBuf,archive:PathBuf,identity:PathBuf,bytes:u64,sha256:String,parent:String,name:String,confirm:String,rate:Option<u64>}
    fn profile(path:&Path,role:&str,other:&[&Path])->Result<(a::Config,Credential)>{
        let p:Profile=diag::observe(Phase::Authorization,Some("alfresco"),||c::profile(path))?;
        if p.access!=role||p.credential==path||other.iter().any(|v|*v==path||*v==p.credential){
            return Err("Distinct role-specific credential and profile required".into());
        }
        let k:Credential=diag::observe(Phase::Authorization,Some("alfresco"),||c::profile(&p.credential))?;
        Ok((a::Config{origin:p.origin,username:p.username},k))
    }
    fn secret(path:&Path)->Result<()>{c::parent(path)?;let _key=Zeroizing::new(protected_config::read_owner_only(path,65536)?);Ok(())}
    pub fn run(role:u32,body:&[u8])->Result<Value>{
        match role{
            1=>{
                let r:Input=serde_json::from_slice(body)?;
                let dir=diag::observe(Phase::Verify,Some("alfresco"),||c::parent(&r.destination))?;c::absent(&r.destination)?;
                let (p,k)=profile(&r.profile,"backup-read",&[&r.destination])?;
                let b=a::backup_scoped(p,&r.node,&r.parent,r.bytes,&r.sha256,&r.recipient,&r.destination,r.rate,&k.password)?;
                File::open(dir)?.sync_all()?;
                Ok(json!({"plugin":"alfresco","direction":"b-in","ciphertext_bytes":b["ciphertext_bytes"],"ciphertext_sha256":b["ciphertext_sha256"],"encrypted":true,"plaintext_spool":false}))
            }
            3=>{
                let r:Recovery=serde_json::from_slice(body)?;
                let dir=diag::observe(Phase::Verify,Some("alfresco"),||c::parent(&r.destination))?;c::absent(&r.destination)?;secret(&r.identity)?;
                let (p,k)=profile(&r.profile,"recovery-read",&[&r.destination,&r.identity])?;
                a::recover_scoped(p,&r.node,&r.parent,&r.identity,r.bytes,&r.sha256,&r.destination,r.rate,&k.password)?;
                File::open(dir)?.sync_all()?;
                Ok(json!({"plugin":"alfresco","direction":"r-in","ciphertext_bytes":r.bytes,"age_authenticated":true,"plaintext_spool":false}))
            }
            2|4=>{
                let r:Output=serde_json::from_slice(body)?;
                c::parent(&r.archive)?;secret(&r.identity)?;
                if r.archive==r.identity{return Err("Distinct ciphertext and identity required".into());}
                let (p,k)=profile(&r.profile,if role==2{"archive-write"}else{"restore-write"},&[&r.archive,&r.identity])?;
                let b=if role==2{a::upload_scoped(p,&r.archive,&r.identity,r.bytes,&r.sha256,&r.parent,&r.name,&r.confirm,r.rate,&k.password)?}
                    else{a::restore_scoped(p,&r.archive,&r.identity,r.bytes,&r.sha256,&r.parent,&r.name,&r.confirm,r.rate,&k.password)?};
                if b["create_only"]!=true||b["independent_remote_readback"]!=true{return Err("Missing Alfresco publication proof".into());}
                Ok(json!({"plugin":"alfresco","direction":if role==2{"b-out"}else{"r-out"},"node_id":b["node_id"],"bytes":b["bytes"],"sha256":b["sha256"],"encrypted":role==2,"create_only":true,"readback_verified":true,"independent_remote_readback":true,"repository_product_verified":b["repository_product_verified"]}))
            }
            _=>Err("Unknown Alfresco role".into())
        }
    }
}
fn execute(role:u32,body:&[u8])->Result<serde_json::Value>{
    #[cfg(target_os="linux")]{linux::run(role,body)}
    #[cfg(not(target_os="linux"))]{let _=(role,body);Err("Signed Alfresco task requires Linux".into())}
}
#[no_mangle]pub extern "C" fn multi_backup_plugin_abi()->u32{1}
#[no_mangle]pub extern "C" fn multi_backup_plugin_probe()->i32{0}
/// # Safety
/// Caller owns valid disjoint input and output buffers.
#[no_mangle]pub unsafe extern "C" fn multi_backup_plugin_execute_v2(role:u32,ptr:*const u8,len:usize,out:*mut u8,cap:usize,out_len:*mut usize)->i32{
    if ptr.is_null()||len==0||len>MAX_REQUEST{return 2;}
    let body=unsafe{std::slice::from_raw_parts(ptr,len)};
    match std::panic::catch_unwind(||execute(role,body)){
        Ok(Ok(value))=>unsafe{encode_receipt(&value,out,cap,out_len)},_=>3
    }
}
#[cfg(test)]mod tests{#[test]fn deny_incomplete_and_unknown_roles(){for role in 0..=5{assert!(super::execute(role,b"{}").is_err());}}}
