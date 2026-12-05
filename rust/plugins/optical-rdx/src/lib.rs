//! RDX mounted removable cartridge transport; optical WORM not yet supported.
#[path="../../removable/src/adapter.rs"]mod adapter;
pub use multi_backup_core::{cloud_drive,execution_policy,https_object,protected_config,plugin_diagnostics};
use serde::Deserialize;
use std::path::PathBuf;
use multi_backup_core::dynamic_task::{MAX_REQUEST,encode_receipt};
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct Profile{media_kind:String,media_profile:PathBuf}
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct Request{profile:PathBuf,filename:String,archive:PathBuf,identity:PathBuf,bytes:u64,sha256:String,confirm:Option<String>,rate:Option<u64>}
fn execute(role:u32,body:&[u8])->Result<serde_json::Value>{
    if !matches!(role,2|3){return Err("Only RDX B-Out/R-In supported".into());}
    let r:Request=serde_json::from_slice(body)?;
    if ![&r.profile,&r.archive,&r.identity].iter().all(|p|p.is_absolute()){return Err("Absolute paths required".into());}
    let p:Profile=serde_json::from_slice(&protected_config::read_owner_only(&r.profile,16384)?)?;
    if p.media_kind!="rdx"||!p.media_profile.is_absolute(){return Err("Only explicitly selected RDX media profile supported; optical pending".into());}
    let media=adapter::Profile::load(&p.media_profile)?;
    let mut result=if role==2{
        adapter::write_media(media,&r.filename,&r.archive,&r.identity,r.bytes,&r.sha256,r.confirm.as_deref().ok_or("Explicit UUID confirmation required")?,false,r.rate)?
    }else{
        if r.confirm.is_some(){return Err("Unexpected write confirmation".into());}
        adapter::read_media(media,&r.filename,r.bytes,&r.sha256,&r.archive,None,Some(&r.identity),r.rate)?
    };
    result["plugin"]=serde_json::json!("optical-rdx");result["media_kind"]=serde_json::json!("rdx");
    Ok(result)
}
#[no_mangle]pub extern "C" fn multi_backup_plugin_abi()->u32{1}
#[no_mangle]pub extern "C" fn multi_backup_plugin_probe()->i32{0}
/// # Safety
/// Caller owns valid disjoint request and receipt buffers.
#[no_mangle]pub unsafe extern "C" fn multi_backup_plugin_execute_v2(role:u32,ptr:*const u8,len:usize,out:*mut u8,cap:usize,out_len:*mut usize)->i32{
    if ptr.is_null()||len==0||len>MAX_REQUEST{return 2;}
    let body=unsafe{std::slice::from_raw_parts(ptr,len)};
    match std::panic::catch_unwind(||execute(role,body)){
        Ok(Ok(value))=>unsafe{encode_receipt(&value,out,cap,out_len)},_=>3
    }
}
#[cfg(test)]mod tests{#[test]fn deny_incomplete_and_other_roles(){for role in 0..=5{assert!(super::execute(role,b"{}").is_err());}}}
