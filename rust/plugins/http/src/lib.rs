//! Signed independent HTTPS provider. Supports only B-In and R-In.
mod adapter;
pub use multi_backup_core::{cloud_drive,execution_policy,https_object,http_tls,protected_config,plugin_diagnostics};
use serde::Deserialize;
use std::path::PathBuf;
use multi_backup_core::dynamic_task::MAX_REQUEST;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request{
    profile:PathBuf,bytes:u64,sha256:String,destination:PathBuf,
    recipient:Option<String>,identity:Option<PathBuf>,rate:Option<u64>,
}
fn execute(role:u32,body:&[u8])->Result<serde_json::Value,Box<dyn std::error::Error+Send+Sync>>{
    if !matches!(role,1|3){return Err("Unsupported HTTPS role".into());}
    let r:Request=serde_json::from_slice(body)?;
    if !r.profile.is_absolute()||!r.destination.is_absolute(){return Err("Absolute protected paths required".into());}
    match role{
        1 if r.identity.is_none()=>{
            adapter::backup(adapter::Profile::load(&r.profile)?,r.bytes,&r.sha256,
                r.recipient.as_deref().ok_or("Public recipient required")?,&r.destination,r.rate)
        }
        3 if r.recipient.is_none()=>{
            let identity=r.identity.as_deref().filter(|p|p.is_absolute()).ok_or("Absolute identity path required")?;
            adapter::recover(adapter::Profile::load(&r.profile)?,r.bytes,&r.sha256,identity,&r.destination,r.rate)
        }
        _=>return Err("Invalid HTTPS role request".into()),
    }
}
#[no_mangle]pub extern "C" fn multi_backup_plugin_abi()->u32{1}
#[no_mangle]pub extern "C" fn multi_backup_plugin_probe()->i32{0}
/// # Safety
/// Caller must supply a valid immutable slice for the duration of this call.
#[no_mangle]pub unsafe extern "C" fn multi_backup_plugin_execute_v2(role:u32,ptr:*const u8,len:usize,out:*mut u8,cap:usize,out_len:*mut usize)->i32{
    if ptr.is_null()||len==0||len>MAX_REQUEST{return 2;}
    let body=unsafe{std::slice::from_raw_parts(ptr,len)};
    match std::panic::catch_unwind(||execute(role,body)){
        Ok(Ok(value))=>unsafe{multi_backup_core::dynamic_task::encode_receipt(&value,out,cap,out_len)},
        _=>3
    }
}
#[cfg(test)]mod tests{
    #[test]fn rejects_write_roles_and_untyped_requests(){
        assert!(super::execute(2,b"{}").is_err());
        assert!(super::execute(4,b"{}").is_err());
        assert!(super::execute(1,b"{}").is_err());
    }
}
