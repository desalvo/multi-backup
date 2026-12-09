//! Independent signed native cloud exact-file provider.
const PROVIDER:&str="dropbox";
#[path="../../native-cloud-common/adapter.rs"]
mod adapter;
#[cfg(target_os="linux")]
mod recursive;
#[cfg(target_os="linux")]
mod archive_transfer;
#[cfg(target_os="linux")]
#[path="../../virtual-storage-common/adapter.rs"]mod publication;
use multi_backup_core::dynamic_task::{MAX_REQUEST,encode_receipt};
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
fn execute(role:u32,body:&[u8])->Result<serde_json::Value,Box<dyn std::error::Error+Send+Sync>>{
    #[cfg(target_os="linux")]
    {
        let v:serde_json::Value=serde_json::from_slice(body)?;
        if v["operation"]=="dropbox-tree-backup-v1"{return recursive::run(role,body);}
        if matches!(v["operation"].as_str(),Some("dropbox-archive-recover-v1"|"dropbox-archive-upload-v1"|"dropbox-payload-restore-v1")){return archive_transfer::run(role,body);}
    }
    adapter::execute(PROVIDER,role,body)
}
#[cfg(test)]mod tests{
    #[test]fn deny_incomplete_and_unknown_roles(){
        for role in 0..=5{assert!(super::adapter::execute(super::PROVIDER,role,b"{}").is_err());}
    }
}
