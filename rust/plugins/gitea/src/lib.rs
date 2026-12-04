//! Independent signed gitea archive handoff candidate; not a service-level
//! backup scheduler, full disaster recovery or live restore implementation.
#[cfg(target_os="linux")]
#[path="../../database-snapshot-common/linux.rs"]mod common;
#[cfg(target_os="linux")]
#[path="../../forge-archive-common/adapter.rs"]mod adapter;
#[cfg(target_os="linux")]const PROVIDER:&str="gitea";
#[cfg(target_os="linux")]const EXTENSION:&str="zip";
#[cfg(target_os="linux")]
fn validate_archive(data:&[u8])->Res<()>{
 use std::{io::{Cursor,Read},collections::BTreeSet};
 let mut archive=zip::ZipArchive::new(Cursor::new(data))?;
 if archive.len()==0||archive.len()>4096{return Err("ZIP entry count outside scope".into());}
 let mut seen=BTreeSet::new();let mut total=0u64;let mut db=false;let mut repos=false;
 let mut buffer=zeroize::Zeroizing::new([0u8;65536]);
 for i in 0..archive.len(){
    let mut entry=archive.by_index(i)?;let n=entry.name()?.into_owned();
    if !adapter::safe_member(&n)||!seen.insert(n.trim_end_matches('/').to_owned()){
        return Err("Unsafe or duplicate ZIP entry".into());
    }
    if entry.unix_mode().is_some_and(|m|!matches!(m&0o170000,0|0o100000|0o040000)){return Err("Special ZIP entry".into());}
    total=total.checked_add(entry.size()).ok_or("Archive size overflow")?;
    if total>32*1024*1024{return Err("Expanded archive exceeds inspection budget".into());}
    if n=="gitea-db.sql"&&!entry.is_dir()&&entry.size()>0{db=true;}
    if n.starts_with("repos/")&&!entry.is_dir(){repos=true;}
    let mut count=0u64;
    loop{let n=entry.read(&mut buffer[..])?;if n==0{break;}count+=n as u64;if count>entry.size(){return Err("ZIP length mismatch".into());}}
    if count!=entry.size(){return Err("ZIP length mismatch".into());}
 }
 if !db||!repos{return Err("Gitea dump SQL and repository members required".into());}Ok(())
}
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
