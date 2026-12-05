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
const PROVIDER:&str="nvmeof";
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
