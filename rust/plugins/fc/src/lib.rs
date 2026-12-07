//! Independent signed SAN provider implementation; offline recovery boundary.
#[cfg(target_os="linux")]
#[path="../../san-common/iscsi_snapshot.rs"]
mod iscsi_snapshot;
#[cfg(target_os="linux")]
#[path="../../san-common/fc_snapshot.rs"]
mod fc_snapshot;
#[cfg(target_os="linux")]
#[path="../../san-common/lvm_snapshot.rs"]
mod lvm_snapshot;
#[cfg(target_os="linux")]
#[path="../../san-common/nvmeof_snapshot.rs"]
mod nvmeof_snapshot;
#[cfg(target_os="linux")]
#[path="../../san-common/block_archive.rs"]
mod block_archive;
const PROVIDER:&str="fc";
#[path="../../san-common/adapter.rs"]
mod adapter;
use multi_backup_core::dynamic_task::{MAX_REQUEST,encode_receipt};
#[no_mangle]pub extern "C" fn multi_backup_plugin_abi()->u32{1}
#[no_mangle]pub extern "C" fn multi_backup_plugin_probe()->i32{0}
/// # Safety
/// Caller owns valid disjoint request and receipt buffers.
#[no_mangle]pub unsafe extern "C" fn multi_backup_plugin_execute_v2(role:u32,ptr:*const u8,len:usize,out:*mut u8,cap:usize,out_len:*mut usize)->i32{
    if ptr.is_null()||len==0||len>MAX_REQUEST{return 2;}
    let body=unsafe{std::slice::from_raw_parts(ptr,len)};
    match std::panic::catch_unwind(||adapter::execute(PROVIDER,role,body)){
        Ok(Ok(value))=>unsafe{encode_receipt(&value,out,cap,out_len)},_=>3
    }
}
#[cfg(test)]mod tests{
    #[test]fn deny_incomplete_and_unknown_roles(){
        for role in 0..=5{assert!(super::adapter::execute(super::PROVIDER,role,b"{}").is_err());}
    }
}

// Real age encryption and exact signed-adapter dispatch (not a physical FC
// fabric or signed package admission claim; those gates remain separate).
#[cfg(all(test,target_os="linux"))]
mod offline_roundtrip{
 use super::*;
 use multi_backup_core::chunk_store::{Store,BackupKind};
 use serde_json::json;
 use std::{fs,os::unix::fs::PermissionsExt,process::Command};
 #[test]
 #[ignore="requires age binaries; mandatory SAN provider CI"]
 fn fc_offline_image_recovery_is_create_only_and_key_bound(){
    let d=tempfile::tempdir().unwrap();
    fs::set_permissions(d.path(),fs::Permissions::from_mode(0o700)).unwrap();
    let key=d.path().join("key");let wrong=d.path().join("wrong");
    for p in [&key,&wrong]{assert!(Command::new("age-keygen").arg("-o").arg(p).output().unwrap().status.success());}
    let txt=fs::read_to_string(&key).unwrap();
    let recipient=txt.lines().find_map(|s|s.strip_prefix("# public key: ")).unwrap();
    let root=d.path().join("store");Store::init(&root,recipient,1024*1024).unwrap();
    fs::set_permissions(&root,fs::Permissions::from_mode(0o700)).unwrap();
    let store=Store::open(&root,&key).unwrap();
    let data:Vec<u8>=(0..4096).map(|i|(i%251) as u8).collect();
    let path="fc/0x2000000000000002/lun_7.raw";
    let backup=store.backup_stream(&key,"fixture","",path,&mut &data[..],BackupKind::Full,None,||Ok(())).unwrap();
    let dst=d.path().join("restored");
    let execute=|id:&str,identity:&std::path::Path,destination:&std::path::Path|{
        adapter::execute(PROVIDER,4,&serde_json::to_vec(&json!({"root":root,"identity":identity,"id":id,
            "destination":destination,"confirm":format!("NEW-BLOCK-IMAGE:fc:{}",destination.display())})).unwrap())
    };
    assert!(execute(&backup.id,&wrong,&dst).is_err());assert!(!dst.exists());
    let receipt=execute(&backup.id,&key,&dst).unwrap();
    assert_eq!(receipt["verified"],true);assert_eq!(receipt["offline_image_only"],true);
    assert_eq!(receipt["block_device_written"],false);assert_eq!(receipt["create_only"],true);
    assert_eq!(fs::read(dst.join(path)).unwrap(),data);
    assert!(execute(&backup.id,&key,&dst).is_err());assert_eq!(fs::read(dst.join(path)).unwrap(),data);
    let other=store.backup_stream(&key,"other","","posix/unrelated.raw",&mut &data[..],BackupKind::Full,None,||Ok(())).unwrap();
    let bad=d.path().join("bad");assert!(execute(&other.id,&key,&bad).is_err());assert!(!bad.exists());
 }
}
