//! Fixed-provider signed anti-ransomware-vault candidate; legacy callers not retired.
const PROVIDER:&str="anti-ransomware-vault";
#[cfg(target_os="linux")]
#[path="../../service-bridge-common/adapter.rs"]mod guards;
#[cfg(target_os="linux")]
#[path="../../virtual-storage-common/adapter.rs"]mod publication;
#[cfg(target_os="linux")]
mod local_preview;
#[cfg(target_os="linux")]
mod local_store;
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
    #[test]fn historical_receipt_adoption_is_recovery_only_and_requires_exact_confirmation(){
        let body=br#"{"operation":"worm-adopt-receipt-v1","profile":"/missing/profile","identity":"/missing/key","backup_id":"historical","manifest_version":"v1","confirm":"wrong"}"#;
        for role in 0..=5{
            let error=super::adapter::execute(super::PROVIDER,role,body).unwrap_err().to_string();
            assert!(error.contains("recovery-only role")||error.contains("historical WORM manifest confirmation"));
        }
    }
    #[test]fn deny_incomplete_and_unknown_roles(){
        for role in 0..=5{assert!(super::adapter::execute(super::PROVIDER,role,b"{}").is_err());}
    }
}
