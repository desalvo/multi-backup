//! Independent signed Oracle RMAN media preservation (not live RMAN orchestration).
mod adapter;
use serde::Deserialize;
use std::path::{Path,PathBuf};
use multi_backup_core::{dynamic_task::{MAX_REQUEST,encode_receipt},plugin_diagnostics::{self as diag,Phase}};
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct Backup{pieces:PathBuf,root:PathBuf,identity:PathBuf,label:String,completed_media_attested:bool}
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct Restore{root:PathBuf,identity:PathBuf,id:String,destination:PathBuf,confirm:String}
fn canonical(path:&Path)->Result<()>{
    if !path.is_absolute()||path.canonicalize()?!=path{return Err("Explicit canonical local path required".into());}Ok(())
}
fn execute(role:u32,body:&[u8])->Result<serde_json::Value>{
    match role{
        1=>{
            let r:Backup=serde_json::from_slice(body)?;
            if !r.completed_media_attested{return Err("Completed closed RMAN media attestation required".into());}
            for p in [&r.pieces,&r.root,&r.identity]{canonical(p)?;}
            if r.identity.starts_with(&r.root){return Err("Identity must remain outside encrypted store".into());}
            let receipt=diag::observe(Phase::BackupInput,Some("oracle"),||adapter::backup_pieces(&r.pieces,&r.root,&r.identity,&r.label))?;
            Ok(serde_json::to_value(receipt)?)
        },
        4=>{
            let r:Restore=serde_json::from_slice(body)?;
            if r.id.len()!=64||!r.id.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))||
                !r.destination.is_absolute()||r.confirm!=format!("NEW-ORACLE-MEDIA:{}",r.destination.display()){
                return Err("Exact new Oracle media destination confirmation required".into());
            }
            canonical(&r.root)?;canonical(&r.identity)?;canonical(r.destination.parent().ok_or("Missing destination parent")?)?;
            if r.identity.starts_with(&r.root){return Err("Identity must remain outside encrypted store".into());}
            let receipt=diag::observe(Phase::RestoreOutput,Some("oracle"),||adapter::restore_pieces(&r.root,&r.identity,&r.id,&r.destination))?;
            Ok(serde_json::to_value(receipt)?)
        },
        _=>Err("Unsupported Oracle media role".into())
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
