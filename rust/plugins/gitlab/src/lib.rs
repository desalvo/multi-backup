//! Independent signed gitlab archive handoff candidate; not a service-level
//! backup scheduler, full disaster recovery or live restore implementation.
#[cfg(target_os="linux")]
#[path="../../database-snapshot-common/linux.rs"]mod common;
#[cfg(target_os="linux")]
#[path="../../forge-archive-common/adapter.rs"]mod adapter;
#[cfg(target_os="linux")]const PROVIDER:&str="gitlab";
#[cfg(target_os="linux")]const EXTENSION:&str="tar";
#[cfg(target_os="linux")]
fn validate_archive(data:&[u8])->Res<()>{
 use std::{io::{Cursor,Read},collections::BTreeSet};
 let mut archive=tar::Archive::new(Cursor::new(data));let mut seen=BTreeSet::new();let mut db=false;let mut meta=false;let mut total=0u64;
 let mut buffer=zeroize::Zeroizing::new([0u8;65536]);
 for result in archive.entries()?{
    let mut entry=result?;let path=entry.path()?.into_owned();
    let n=path.to_str().ok_or("Non-UTF8 native archive member")?.strip_prefix("./").unwrap_or(path.to_str().unwrap()).to_owned();
    if !adapter::safe_member(&n)||!seen.insert(n.trim_end_matches('/').to_owned())||seen.len()>4096{return Err("Unsafe or duplicate TAR entry".into());}
    let kind=entry.header().entry_type();
    if !kind.is_file()&&!kind.is_dir(){return Err("Special TAR member".into());}
    let size=entry.size();total=total.checked_add(size).ok_or("Archive size overflow")?;
    if total>8*1024*1024{return Err("Expanded TAR inspection bound".into());}
    if n=="backup_information.yml"&&kind.is_file()&&size>0&&size<=65536{meta=true;}
    if n=="db/database.sql.gz"&&kind.is_file()&&size>2{let mut magic=[0;2];entry.read_exact(&mut magic)?;if magic!=[0x1f,0x8b]{return Err("Database gzip magic mismatch".into());}db=true;}
    while entry.read(&mut buffer[..])?!=0{}
 }
 if !db||!meta{return Err("GitLab backup metadata and primary SQL gzip required".into());}Ok(())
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
