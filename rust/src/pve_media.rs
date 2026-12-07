//! Terminal source-compatible API; use the signed proxmox module.
use serde::Serialize;
use crate::virtualization_inventory as pve;
use std::path::Path;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
const RETIRED:&str="Static PVE data execution retired; use approved signed proxmox plugin";
#[derive(Serialize)]
pub struct Receipt{
    pub provider:&'static str,pub id:String,pub guest_kind:String,
    pub vmid:u32,pub archive:String,pub bytes:u64,pub encrypted:bool,
    pub restore_new_guest_certified:bool
}
pub fn backup(_: &pve::Config,_:&str,_:&str,_:&str,_:u32,_:&str,_:&str,_:&str,_:u64,_:&Path,_:&Path,_:&str)->Result<Receipt>{Err(RETIRED.into())}
pub fn restore_offline(_: &Path,_:&Path,_:&str,_:&Path)->Result<Receipt>{Err(RETIRED.into())}
