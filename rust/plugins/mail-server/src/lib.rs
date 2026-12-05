//! Independent signed Dovecot/Cyrus mailbox adapter, scoped B-In/R-Out.
mod adapter;
#[path="../../ssh/src/ssh_input.rs"]mod ssh_input;
#[path="../../ssh/src/ssh_output.rs"]mod ssh_output;
use serde::Deserialize;
use std::path::PathBuf;
use multi_backup_core::{dynamic_task::{MAX_REQUEST,encode_receipt},plugin_diagnostics::{self as diag,Phase}};
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct Backup{profile:PathBuf,root:PathBuf,identity:PathBuf,label:String}
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct Restore{profile:PathBuf,config:PathBuf,new_filename:String,root:PathBuf,identity:PathBuf,id:String,confirm:String}
fn absolute(paths:&[&PathBuf])->Result<()>{
    if paths.iter().all(|p|p.is_absolute()){Ok(())}else{Err("Absolute private profile/store/identity paths required".into())}
}
fn execute(role:u32,body:&[u8])->Result<serde_json::Value>{
    match role{
        1=>{
            let r:Backup=serde_json::from_slice(body)?;absolute(&[&r.profile,&r.root,&r.identity])?;
            let profile=diag::observe(Phase::Authorization,Some("mail-server"),||adapter::MailProfile::load(&r.profile))?;
            let result=diag::observe(Phase::BackupInput,Some("mail-server"),||adapter::backup_mail(&profile,&r.root,&r.identity,&r.label))?;
            Ok(serde_json::to_value(result)?)
        }
        4=>{
            let r:Restore=serde_json::from_slice(body)?;absolute(&[&r.profile,&r.config,&r.root,&r.identity])?;
            let profile=adapter::MailProfile::load(&r.profile)?;
            let mut config=ssh_output::Config::load(&r.config)?;
            diag::observe(Phase::RestoreOutput,Some("mail-server"),||adapter::stage_mail_restore(&profile,&mut config,&r.new_filename,&r.root,&r.identity,&r.id,&r.confirm))
        }
        _=>Err("Unsupported mail task role".into())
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
#[cfg(test)]mod tests{
    #[test]fn rejects_unknown_roles_and_incomplete_requests(){
        for role in 0..=5{assert!(super::execute(role,b"{}").is_err());}
    }
}
