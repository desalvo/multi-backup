//! Independent signed LTFS and SCSI changer provider.
mod adapter;
#[cfg(target_os="linux")]mod robotics;
pub use multi_backup_core::{archive,execution_policy,mount_probe,chunk_store,portable};
use serde::Deserialize;
use std::path::{Path,PathBuf};
use multi_backup_core::{dynamic_task::{MAX_REQUEST,encode_receipt},plugin_diagnostics::{self as diag,Phase}};
use execution_policy::ExecutionLimits;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[derive(Deserialize)]#[serde(tag="action",rename_all="kebab-case",deny_unknown_fields)]
enum Request{
    Write{mount:PathBuf,volume:String,confirm_volume:String,filename:String,archive:PathBuf,identity:PathBuf,rate:Option<u64>},
    Read{mount:PathBuf,volume:String,confirm_volume:String,filename:String,archive:PathBuf,identity:PathBuf,rate:Option<u64>},
    List{mount:PathBuf,volume:String,confirm_volume:String},
    SpanPlan{archive:PathBuf,identity:PathBuf,recipient:String,volumes:Vec<String>,max_part_bytes:u64,plan:PathBuf},
    SpanWrite{mount:PathBuf,volume:String,confirm_volume:String,plan:PathBuf,archive:PathBuf,identity:PathBuf,rate:Option<u64>},
    SpanRead{mount:PathBuf,volume:String,confirm_volume:String,plan:PathBuf,parts_dir:PathBuf,identity:PathBuf,rate:Option<u64>},
    SpanAssemble{plan:PathBuf,parts_dir:PathBuf,identity:PathBuf,archive:PathBuf,rate:Option<u64>},
    RobotInventory{changer:PathBuf,serial:String},
    RobotLoad{changer:PathBuf,serial:String,slot:u32,drive:u32,volume:String,confirm:String},
    RobotUnload{changer:PathBuf,serial:String,slot:u32,drive:u32,volume:String,confirm:String},
}
fn absolute(paths:&[&Path])->Result<()>{
    if paths.iter().all(|p|p.is_absolute()){Ok(())}else{Err("Absolute explicit paths required".into())}
}
fn volume(v:&str,confirm:&str)->Result<()>{
    if v!=confirm{return Err("Confirm exact tape volume".into());}Ok(())
}
fn limits(rate:Option<u64>)->ExecutionLimits{ExecutionLimits{max_concurrent_jobs:1,threads_per_job:1,max_transfer_bytes_per_sec:rate,..Default::default()}}
fn execute(role:u32,body:&[u8])->Result<serde_json::Value>{
    use Request::*;
    let request:Request=serde_json::from_slice(body)?;
    let allowed=match &request{
        Write{..}|SpanPlan{..}|SpanWrite{..}|RobotLoad{..}|RobotUnload{..}=>role==2,
        _=>role==3
    };
    if !allowed{return Err("Tape action not authorized for exact role".into());}
    let phase=if role==2{Phase::BackupOutput}else{Phase::RestoreInput};
    diag::observe(phase,Some("tape-library"),||match request{
        Write{mount,volume:v,confirm_volume,filename,archive,identity,rate}=>{
            absolute(&[&mount,&archive,&identity])?;volume(&v,&confirm_volume)?;
            Ok(serde_json::to_value(adapter::write_tape(&mount,&v,&filename,&archive,&identity,&limits(rate))?)?)
        },
        Read{mount,volume:v,confirm_volume,filename,archive,identity,rate}=>{
            absolute(&[&mount,&archive,&identity])?;volume(&v,&confirm_volume)?;
            Ok(serde_json::to_value(adapter::read_tape(&mount,&v,&filename,&archive,&identity,&limits(rate))?)?)
        },
        List{mount,volume:v,confirm_volume}=>{
            absolute(&[&mount])?;volume(&v,&confirm_volume)?;
            let inv=adapter::inventory_tape(&mount,&v)?;
            if !inv.problems.is_empty(){return Err("Tape inventory has incomplete entries".into());}
            Ok(serde_json::to_value(inv)?)
        },
        SpanPlan{archive,identity,recipient,volumes,max_part_bytes,plan}=>{
            absolute(&[&archive,&identity,&plan])?;
            Ok(serde_json::to_value(adapter::plan_tape_span(&archive,&identity,&recipient,&volumes,max_part_bytes,&plan)?)?)
        },
        SpanWrite{mount,volume:v,confirm_volume,plan,archive,identity,rate}=>{
            absolute(&[&mount,&plan,&archive,&identity])?;volume(&v,&confirm_volume)?;
            let p=adapter::load_tape_plan(&plan,&identity)?;
            Ok(serde_json::to_value(adapter::write_tape_span(&p,&mount,&v,&archive,&identity,&limits(rate))?)?)
        },
        SpanRead{mount,volume:v,confirm_volume,plan,parts_dir,identity,rate}=>{
            absolute(&[&mount,&plan,&parts_dir,&identity])?;volume(&v,&confirm_volume)?;
            let p=adapter::load_tape_plan(&plan,&identity)?;
            Ok(serde_json::to_value(adapter::read_tape_span(&p,&mount,&v,&parts_dir,&identity,&limits(rate))?)?)
        },
        SpanAssemble{plan,parts_dir,identity,archive,rate}=>{
            absolute(&[&plan,&parts_dir,&identity,&archive])?;
            let p=adapter::load_tape_plan(&plan,&identity)?;
            adapter::assemble_tape_span(&p,&parts_dir,&identity,&archive,&limits(rate))?;
            Ok(serde_json::json!({"verified":true,"bytes":p.bytes,"sha256":p.sha256}))
        },
        RobotInventory{changer,serial}=>{
            absolute(&[&changer])?;
            #[cfg(target_os="linux")]{Ok(serde_json::to_value(robotics::inventory(&changer,&serial)?)?)}
            #[cfg(not(target_os="linux"))]{let _=serial;Err("SCSI changer requires Linux".into())}
        },
        RobotLoad{changer,serial,slot,drive,volume,confirm}=>movement(&changer,&serial,true,slot,drive,&volume,&confirm),
        RobotUnload{changer,serial,slot,drive,volume,confirm}=>movement(&changer,&serial,false,slot,drive,&volume,&confirm),
    })
}
fn movement(changer:&Path,serial:&str,load:bool,slot:u32,drive:u32,volume:&str,confirm:&str)->Result<serde_json::Value>{
    absolute(&[changer])?;
    #[cfg(target_os="linux")]{Ok(serde_json::to_value(robotics::movement(changer,serial,load,slot,drive,volume,confirm)?)?)}
    #[cfg(not(target_os="linux"))]{let _=(serial,load,slot,drive,volume,confirm);Err("SCSI changer requires Linux".into())}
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
#[cfg(test)]mod tests{
    #[test]fn denies_wrong_role_and_extra_fields(){
        assert!(super::execute(3,br#"{"action":"robot-load","changer":"/dev/sg0","serial":"x","slot":1,"drive":0,"volume":"x","confirm":"wrong"}"#).is_err());
        assert!(super::execute(2,br#"{"action":"list","mount":"/tmp","volume":"x","confirm_volume":"x"}"#).is_err());
        assert!(super::execute(3,br#"{"action":"list","mount":"/tmp","volume":"x","confirm_volume":"x","extra":true}"#).is_err());
    }
}
