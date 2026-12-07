//! Independent signed mounted filesystem provider; bounded exact-file candidate.
const PROVIDER:&str="webdav";
#[path="../../remote-file-common/adapter.rs"]
mod adapter;
#[path="../../mounted-tree-common/adapter.rs"]
mod tree;
const FS_TYPES:&[&str]=&["fuse.davfs","fuse"];
type Res<T>=Result<T,Box<dyn std::error::Error+Send+Sync>>;
fn no_mounted_exact(_: &str,_:&[&str],_:u32,_:&[u8])->Res<serde_json::Value>{
    Err("WebDAV mounted access is read-only tree backup; use native HTTPS for other roles".into())
}
fn execute(role:u32,body:&[u8])->Res<serde_json::Value>{
    let v:serde_json::Value=serde_json::from_slice(body)?;
    if v["operation"]=="tree-backup-v1"{
        if role!=1{return Err("WebDAV mount is B-In only".into());}
        return tree::dispatch(PROVIDER,FS_TYPES,role,body,no_mounted_exact);
    }
    adapter::execute(PROVIDER,role,body)
}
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
#[cfg(test)]mod tests{
    #[test]fn deny_incomplete_and_unknown_roles(){
        for role in 0..=5{assert!(super::adapter::execute(super::PROVIDER,role,b"{}").is_err());}
    }
}
