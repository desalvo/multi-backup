//! Independent signed btrfs provider, all four scoped full snapshot roles.
#[path="../../snapshot-common/snapshot_send.rs"] mod snapshot_send;
#[path="../../snapshot-common/snapshot_archive.rs"] mod snapshot_archive;
#[path="../../snapshot-common/snapshot_receive.rs"] mod snapshot_receive;
pub use multi_backup_core::{cloud_drive,execution_policy,https_object,protected_config,plugin_diagnostics};
use serde::Deserialize;
use std::path::PathBuf;
use multi_backup_core::dynamic_task::{MAX_REQUEST,encode_receipt};
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct Backup{profile:PathBuf,bytes:u64,sha256:String,recipient:String,destination:PathBuf,rate:Option<u64>}
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct Upload{profile:PathBuf,filename:String,archive:PathBuf,identity:PathBuf,bytes:u64,sha256:String,confirm:String,rate:Option<u64>}
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct Recover{profile:PathBuf,filename:String,identity:PathBuf,bytes:u64,sha256:String,destination:PathBuf,rate:Option<u64>}
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct Restore{profile:PathBuf,archive:PathBuf,identity:PathBuf,bytes:u64,sha256:String,ciphertext_bytes:u64,ciphertext_sha256:String,confirm:String}
fn absolute(paths:&[&PathBuf])->Result<()>{
    if paths.iter().all(|p|p.is_absolute()){Ok(())}else{Err("Absolute protected paths required".into())}
}
fn execute(role:u32,body:&[u8])->Result<serde_json::Value>{
    match role{
        1=>{
            let r:Backup=serde_json::from_slice(body)?;absolute(&[&r.profile,&r.destination])?;
            let p=snapshot_send::Profile::load(&r.profile)?;
            if !matches!(&p,snapshot_send::Profile::Btrfs{..}){return Err("Profile provider mismatch".into());}
            snapshot_send::backup(p,r.bytes,&r.sha256,&r.recipient,&r.destination,r.rate)
        }
        2=>{
            let r:Upload=serde_json::from_slice(body)?;absolute(&[&r.profile,&r.archive,&r.identity])?;
            let p=snapshot_archive::Profile::load(&r.profile)?;
            if !matches!(&p,snapshot_archive::Profile::Btrfs{..}){return Err("Profile provider mismatch".into());}
            snapshot_archive::upload(p,&r.filename,&r.archive,&r.identity,r.bytes,&r.sha256,&r.confirm,r.rate)
        }
        3=>{
            let r:Recover=serde_json::from_slice(body)?;absolute(&[&r.profile,&r.identity,&r.destination])?;
            let p=snapshot_archive::Profile::load(&r.profile)?;
            if !matches!(&p,snapshot_archive::Profile::Btrfs{..}){return Err("Profile provider mismatch".into());}
            snapshot_archive::recover(p,&r.filename,&r.identity,r.bytes,&r.sha256,&r.destination,r.rate)
        }
        4=>{
            let r:Restore=serde_json::from_slice(body)?;absolute(&[&r.profile,&r.archive,&r.identity])?;
            let p=snapshot_receive::Target::load(&r.profile)?;
            if !matches!(&p,snapshot_receive::Target::Btrfs{..}){return Err("Profile provider mismatch".into());}
            snapshot_receive::restore(p,&r.archive,&r.identity,r.bytes,&r.sha256,r.ciphertext_bytes,&r.ciphertext_sha256,&r.confirm)
        }
        _=>Err("Unsupported snapshot role".into())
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
    #[test]fn rejects_incomplete_and_unknown_roles(){
        for role in 0..=5{assert!(super::execute(role,b"{}").is_err());}
    }
}
