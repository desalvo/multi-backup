//! Independently signed azure-blob provider. Shared protocol source stays outside core.
#[path="../../object-cloud-common/adapter.rs"]
mod adapter;
pub use multi_backup_core::{cloud_drive,execution_policy,https_object,http_tls,protected_config,plugin_diagnostics};
use serde::Deserialize;
use std::path::{Path,PathBuf};
use multi_backup_core::dynamic_task::{MAX_REQUEST,encode_receipt};
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
const PROVIDER:&str="azure-blob";
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReadRequest{profile:PathBuf,object:String,version:String,bytes:u64,sha256:String,destination:PathBuf,
    recipient:Option<String>,identity:Option<PathBuf>,rate:Option<u64>}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WriteRequest{profile:PathBuf,object:String,archive:PathBuf,identity:PathBuf,
    bytes:u64,sha256:String,confirm:String,rate:Option<u64>}
fn profile(path:&Path)->Result<adapter::Profile>{
    if !path.is_absolute(){return Err("Absolute private profile required".into());}
    let p=adapter::Profile::load(path)?;
    if p.provider!=PROVIDER{return Err("Profile provider does not match signed module identity".into());}
    Ok(p)
}
fn execute(role:u32,body:&[u8])->Result<serde_json::Value>{
    match role{
        1|3=>{
            let r:ReadRequest=serde_json::from_slice(body)?;
            if !r.destination.is_absolute(){return Err("Absolute destination required".into());}
            let p=profile(&r.profile)?;
            if role==1&&r.identity.is_none(){
                adapter::backup(p,&r.object,&r.version,r.bytes,&r.sha256,r.recipient.as_deref().ok_or("Public recipient required")?,&r.destination,r.rate)
            }else if role==3&&r.recipient.is_none(){
                let identity=r.identity.as_deref().filter(|p|p.is_absolute()).ok_or("Absolute identity required")?;
                adapter::recover(p,&r.object,&r.version,r.bytes,&r.sha256,identity,&r.destination,r.rate)
            }else{Err("Invalid object read request".into())}
        }
        2|4=>{
            let r:WriteRequest=serde_json::from_slice(body)?;
            if !r.archive.is_absolute()||!r.identity.is_absolute(){return Err("Absolute protected paths required".into());}
            let p=profile(&r.profile)?;
            if role==2{adapter::upload(p,&r.object,&r.archive,&r.identity,r.bytes,&r.sha256,&r.confirm,r.rate)}
            else{adapter::restore(p,&r.object,&r.archive,&r.identity,r.bytes,&r.sha256,&r.confirm,r.rate)}
        }
        _=>Err("Unsupported object task role".into())
    }
}
#[no_mangle]pub extern "C" fn multi_backup_plugin_abi()->u32{1}
#[no_mangle]pub extern "C" fn multi_backup_plugin_probe()->i32{0}
/// # Safety
/// Caller owns valid disjoint input and output buffers.
#[no_mangle]pub unsafe extern "C" fn multi_backup_plugin_execute_v2(role:u32,ptr:*const u8,len:usize,
    out:*mut u8,cap:usize,out_len:*mut usize)->i32{
    if ptr.is_null()||len==0||len>MAX_REQUEST{return 2;}
    let body=unsafe{std::slice::from_raw_parts(ptr,len)};
    match std::panic::catch_unwind(||execute(role,body)){
        Ok(Ok(value))=>unsafe{encode_receipt(&value,out,cap,out_len)},_=>3
    }
}
#[cfg(all(test,unix))]mod tests{
    use super::*;
    #[test]fn rejects_other_provider_even_with_valid_profile(){
        use std::{fs,os::unix::fs::PermissionsExt};
        let t=tempfile::tempdir().unwrap();let path=t.path().join("profile.json");
        let other=if PROVIDER=="gcs"{"azure-blob"}else{"gcs"};
        fs::write(&path,serde_json::to_vec(&serde_json::json!({"provider":other,"account":"testaccount","bucket":"testbucket","credential_file":t.path().join("credential")})).unwrap()).unwrap();
        fs::set_permissions(&path,fs::Permissions::from_mode(0o600)).unwrap();
        assert!(adapter::Profile::load(&path).is_ok());
        assert!(profile(&path).is_err());
    }
}
