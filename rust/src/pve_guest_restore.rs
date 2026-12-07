//! Terminal source-compatible API; guest creation only via approved signed proxmox.
use serde::Serialize;
use std::path::Path;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
const RETIRED:&str="Static PVE guest execution retired; use signed proxmox guest-restore-v1 with r-out-guest approval";
#[derive(Debug,Serialize)]
pub struct Receipt{
    pub provider:&'static str,pub backup_id:String,pub guest_kind:String,
    pub source_id:u32,pub new_guest_id:u32,pub storage:String,
    pub restore_command:String,pub created_new_guest:bool,
    pub guest_started:bool,pub boot_verified:bool,pub guest_data_verified:bool,
}
pub fn restore_new_guest(_: &Path,_:&Path,_:&str,_:u32,_:&str,_:&Path,_:&str)->Result<Receipt>{Err(RETIRED.into())}
#[cfg(test)]mod tests{use super::*;#[test]fn terminal_guest_restore(){let p=Path::new("/missing");assert!(restore_new_guest(p,p,"id",101,"local",p,"qemu:101:local").unwrap_err().to_string().contains(RETIRED));}}
