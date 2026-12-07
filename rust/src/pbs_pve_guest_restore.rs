//! Terminal source-compatible API; guest creation only via approved signed pbs.
use serde::Serialize;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
const RETIRED:&str="Static PBS guest execution retired; use signed pbs guest-restore-v1 with r-out-guest approval";
#[derive(Debug,Serialize)]
pub struct Receipt {
    pub provider:&'static str,pub source_storage:String,
    pub source_volid:String,pub kind:String,pub source_vmid:u32,
    pub new_vmid:u32,pub destination_storage:String,
    pub native_pve_guest_created:bool,pub guest_boot_verified:bool,
    pub guest_content_verified:bool,pub age_roundtrip_verified:bool
}
pub fn restore(_: &str,_:&str,_:u32,_:&str,_:u32,_:&str,_:&str)->Result<Receipt>{Err(RETIRED.into())}
#[cfg(test)]mod tests{use super::*;#[test]fn terminal_guest_restore(){assert!(restore("pbs","vm",100,"2026-11-17T07:30:00Z",101,"local","vm:101:local").unwrap_err().to_string().contains(RETIRED));}}
