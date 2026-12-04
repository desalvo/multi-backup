//! Signed bitbucket bounded native artifact handoff, not full service backup.
#[cfg(target_os="linux")]
#[path="../../database-snapshot-common/linux.rs"]mod common;
#[cfg(target_os="linux")]
#[path="../../forge-archive-common/adapter.rs"]mod adapter;
#[cfg(target_os="linux")]
#[path="../../bounded-artifact-common/format.rs"]mod format;
#[cfg(target_os="linux")]const PROVIDER:&str="bitbucket";
#[cfg(target_os="linux")]const EXTENSION:&str="bundle";
#[cfg(target_os="linux")]
fn validate_archive(data:&[u8])->Res<()>{format::validate(PROVIDER,data)}
use multi_backup_core::dynamic_task::{MAX_REQUEST,encode_receipt};
type Res<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
fn execute(role:u32,body:&[u8])->Res<serde_json::Value>{
 #[cfg(target_os="linux")]{adapter::execute(role,body)}
 #[cfg(not(target_os="linux"))]{let _=(role,body);Err("Linux archive worker required".into())}
}
#[no_mangle]pub extern "C" fn multi_backup_plugin_abi()->u32{1}
#[no_mangle]pub extern "C" fn multi_backup_plugin_probe()->i32{0}
/// # Safety
/// Caller owns valid disjoint input and output buffers.
#[no_mangle]pub unsafe extern "C" fn multi_backup_plugin_execute_v2(role:u32,ptr:*const u8,len:usize,out:*mut u8,cap:usize,out_len:*mut usize)->i32{
 if ptr.is_null()||len==0||len>MAX_REQUEST{return 2;}
 let body=unsafe{std::slice::from_raw_parts(ptr,len)};
 match std::panic::catch_unwind(||execute(role,body)){Ok(Ok(value))=>unsafe{encode_receipt(&value,out,cap,out_len)},_=>3}
}
#[cfg(test)]mod tests{
 #[test]fn rejects_incomplete_and_unknown_roles(){for role in 0..=5{assert!(super::execute(role,b"{}").is_err());}}
 #[cfg(target_os="linux")]
 #[test]fn rejects_invalid_archive(){assert!(super::validate_archive(b"not an archive").is_err());}
}
