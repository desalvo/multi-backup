//! Independent signed mounted removable media provider.
mod adapter;
pub use multi_backup_core::{cloud_drive,execution_policy,https_object,protected_config,plugin_diagnostics};
use serde::Deserialize;
use std::path::PathBuf;
use multi_backup_core::dynamic_task::{MAX_REQUEST,encode_receipt};
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReadRequest{profile:PathBuf,filename:String,bytes:u64,sha256:String,destination:PathBuf,
    recipient:Option<String>,identity:Option<PathBuf>,rate:Option<u64>}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WriteRequest{profile:PathBuf,filename:String,archive:PathBuf,identity:PathBuf,
    bytes:u64,sha256:String,confirm:String,rate:Option<u64>}
fn execute(role:u32,body:&[u8])->Result<serde_json::Value>{
    match role{
        1|3=>{
            let r:ReadRequest=serde_json::from_slice(body)?;
            if !r.profile.is_absolute()||!r.destination.is_absolute()||
                (role==1&&(r.recipient.is_none()||r.identity.is_some()))||
                (role==3&&(r.recipient.is_some()||!r.identity.as_ref().is_some_and(|p|p.is_absolute()))){
                return Err("Invalid removable media read request".into());
            }
            adapter::read_media(adapter::Profile::load(&r.profile)?,&r.filename,r.bytes,&r.sha256,&r.destination,
                r.recipient.as_deref(),r.identity.as_deref(),r.rate)
        }
        2|4=>{
            let r:WriteRequest=serde_json::from_slice(body)?;
            if !r.profile.is_absolute()||!r.archive.is_absolute()||!r.identity.is_absolute(){
                return Err("Absolute protected paths required".into());
            }
            adapter::write_media(adapter::Profile::load(&r.profile)?,&r.filename,&r.archive,&r.identity,r.bytes,&r.sha256,
                &r.confirm,role==4,r.rate)
        }
        _=>Err("Unsupported removable media task role".into())
    }
}
#[no_mangle]pub extern "C" fn multi_backup_plugin_abi()->u32{1}
#[no_mangle]pub extern "C" fn multi_backup_plugin_probe()->i32{0}
/// # Safety
/// Caller owns valid disjoint request and receipt buffers.
#[no_mangle]pub unsafe extern "C" fn multi_backup_plugin_execute_v2(role:u32,ptr:*const u8,len:usize,
    out:*mut u8,cap:usize,out_len:*mut usize)->i32{
    if ptr.is_null()||len==0||len>MAX_REQUEST{return 2;}
    let body=unsafe{std::slice::from_raw_parts(ptr,len)};
    match std::panic::catch_unwind(||execute(role,body)){
        Ok(Ok(value))=>unsafe{encode_receipt(&value,out,cap,out_len)},_=>3
    }
}
#[cfg(test)]mod tests{
    #[test]fn strict_role_and_request(){
        assert!(super::execute(0,b"{}").is_err());
        assert!(super::execute(1,b"{}").is_err());
        assert!(super::execute(4,b"{}").is_err());
    }
}
