//! Terminal compatibility types: signed module is the only iSCSI provider.
use serde::{Deserialize,Serialize};
use std::path::Path;
const RETIRED:&str="Static iSCSI image execution retired; use approved signed native plugin";
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[derive(Debug,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Snapshot{
    pub device:String,
    pub target_iqn:String,
    pub lun:u32,
    pub expected_serial:String,
    pub bytes:u64,
    pub sha256:String
}
#[derive(Debug,Serialize)]
pub struct Receipt{
    pub provider:&'static str,pub backup_id:String,
    pub target_iqn:String,pub lun:u32,pub bytes:u64,
    pub encrypted:bool,pub verified:bool,
    pub create_only_local_image:bool,pub iscsi_lun_restore_certified:bool
}
impl Snapshot{pub fn load(_: &Path)->Result<Self>{Err(RETIRED.into())}}
pub fn backup(_: &Snapshot,_:&Path,_:&Path,_:&str)->Result<Receipt>{Err(RETIRED.into())}
pub fn restore_new_local(_: &Path,_:&Path,_:&str,_:&Path)->Result<Receipt>{Err(RETIRED.into())}
#[cfg(target_os="linux")]
#[derive(Debug,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IscsiDevice{
    pub device:String,pub target_iqn:String,pub lun:u32,pub expected_serial:String,pub bytes:u64
}
#[cfg(target_os="linux")]
impl IscsiDevice{
    pub(crate) fn attest_mount(&self)->Result<String>{Err("Static iSCSI mount attestation retired".into())}
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn retired_before_profile_access(){
        let p=Path::new("/dev/null");
        assert!(Snapshot::load(p).is_err());
        assert!(restore_new_local(p,p,"id",p).is_err());
    }
}
