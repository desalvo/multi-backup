//! Independent signed mounted filesystem provider; bounded exact-file candidate.
const PROVIDER:&str="posix";
const FS_TYPES:&[&str]=&["ext4","xfs","btrfs","zfs","tmpfs"];
#[path="../../mounted-file-common/adapter.rs"]
mod adapter;
#[path="../../mounted-tree-common/adapter.rs"]
mod tree;
use multi_backup_core::dynamic_task::{MAX_REQUEST,encode_receipt};
#[no_mangle]pub extern "C" fn multi_backup_plugin_abi()->u32{1}
#[no_mangle]pub extern "C" fn multi_backup_plugin_probe()->i32{0}
/// # Safety
/// Caller owns valid disjoint request and receipt buffers.
#[no_mangle]pub unsafe extern "C" fn multi_backup_plugin_execute_v2(role:u32,ptr:*const u8,len:usize,out:*mut u8,cap:usize,out_len:*mut usize)->i32{
    if ptr.is_null()||len==0||len>MAX_REQUEST{return 2;}
    let body=unsafe{std::slice::from_raw_parts(ptr,len)};
    match std::panic::catch_unwind(||tree::dispatch(PROVIDER,FS_TYPES,role,body,adapter::execute)){
        Ok(Ok(value))=>unsafe{encode_receipt(&value,out,cap,out_len)},_=>3
    }
}
#[cfg(test)]mod tests{
    #[test]fn deny_incomplete_and_unknown_roles(){
        for role in 0..=5{assert!(super::adapter::execute(super::PROVIDER,super::FS_TYPES,role,b"{}").is_err());}
    }
}
