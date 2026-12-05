//! Independent signed logical database module, fixed engine per binary.
#[path="../../logical-database-common/adapter.rs"]mod adapter;
use serde::Deserialize;
use std::path::{Path,PathBuf};
use zeroize::Zeroizing;
use multi_backup_core::{protected_config::read_owner_only,dynamic_task::{MAX_REQUEST,encode_receipt},
    execution_policy::ExecutionLimits,plugin_diagnostics::{self as diag,Phase}};
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
const PROVIDER:&str="postgresql";
const ENGINE:adapter::Engine=adapter::Engine::Postgresql;
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct Backup{profile:PathBuf,root:PathBuf,identity:PathBuf,label:String,rate:Option<u64>}
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct Restore{profile:PathBuf,root:PathBuf,identity:PathBuf,id:String,confirm:String,rate:Option<u64>}
fn profile(path:&Path,root:&Path,identity:&Path)->Result<adapter::Profile>{
    if ![path,root,identity].iter().all(|p|p.is_absolute())||root.canonicalize()?!=root||
        !std::fs::symlink_metadata(root)?.is_dir()||identity.starts_with(root){
        return Err("Explicit canonical store and separate private identity required".into());
    }
    let _identity=Zeroizing::new(read_owner_only(identity,1024*1024)?);
    let bytes=Zeroizing::new(read_owner_only(path,65536)?);
    let p:adapter::Profile=serde_json::from_slice(&bytes)?;
    if p.engine!=ENGINE{return Err("Profile engine does not match signed plugin".into());}
    p.validate()?;Ok(p)
}
fn limits(rate:Option<u64>)->ExecutionLimits{ExecutionLimits{max_transfer_bytes_per_sec:rate,..Default::default()}}
fn execute(role:u32,body:&[u8])->Result<serde_json::Value>{
    match role{
        1=>{
            let r:Backup=serde_json::from_slice(body)?;
            if r.label.trim().is_empty()||r.label.len()>256{return Err("Invalid backup label".into());}
            let p=profile(&r.profile,&r.root,&r.identity)?;
            let s=diag::observe(Phase::BackupInput,Some(PROVIDER),||adapter::backup(&p,&r.root,&r.identity,&r.label,&limits(r.rate)))?;
            Ok(serde_json::json!({"plugin":PROVIDER,"id":s.id,"encrypted":true,"full_logical":true,"verified":true}))
        },
        4=>{
            let r:Restore=serde_json::from_slice(body)?;
            if r.id.len()!=64||!r.id.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f')){return Err("Exact logical backup ID required".into());}
            let p=profile(&r.profile,&r.root,&r.identity)?;
            let n=diag::observe(Phase::RestoreOutput,Some(PROVIDER),||adapter::restore_new(&p,&r.root,&r.identity,&r.id,&r.confirm,&limits(r.rate)))?;
            Ok(serde_json::json!({"plugin":PROVIDER,"streamed_bytes":n,"overwrote_existing":false,"create_only":true}))
        },
        _=>Err("Unsupported logical database role".into())
    }
}
#[no_mangle]pub extern "C" fn multi_backup_plugin_abi()->u32{1}
#[no_mangle]pub extern "C" fn multi_backup_plugin_probe()->i32{0}
/// # Safety
/// Caller owns valid disjoint request and receipt buffers.
#[no_mangle]pub unsafe extern "C" fn multi_backup_plugin_execute_v2(role:u32,ptr:*const u8,len:usize,out:*mut u8,cap:usize,out_len:*mut usize)->i32{
    if ptr.is_null()||len==0||len>MAX_REQUEST{return 2;}
    let body=unsafe{std::slice::from_raw_parts(ptr,len)};
    match std::panic::catch_unwind(||execute(role,body)){Ok(Ok(value))=>unsafe{encode_receipt(&value,out,cap,out_len)},_=>3}
}
#[cfg(test)]mod tests{#[test]fn deny_incomplete_and_other_roles(){for role in 0..=5{assert!(super::execute(role,b"{}").is_err());}}}
