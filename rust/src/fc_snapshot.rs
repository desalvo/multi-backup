//! Source-compatible terminal FC API. All device access is in the
//! independent signed FC module; no static fallback or device probing.
use crate::execution_policy::ExecutionLimits;
use serde::{Deserialize,Serialize};
use std::path::Path;
type Res<T>=Result<T,Box<dyn std::error::Error+Send+Sync>>;
const RETIRED:&str="Static FC execution retired; use approved signed fc plugin";
#[derive(Debug,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {
 pub device:String,pub initiator_wwpn:String,pub target_wwpn:String,pub lun:u64,
 pub expected_wwid:String,pub bytes:u64,pub sha256:String,
}
#[derive(Debug,Serialize)]
pub struct Receipt {
 pub provider:&'static str,pub backup_id:String,pub bytes:u64,pub encrypted:bool,pub verified:bool,
 pub offline_image_only:bool,pub remote_lun_restore_certified:bool,
}
impl Snapshot{pub fn load(_: &Path)->Res<Self>{Err(RETIRED.into())}}
pub fn backup(_: &Snapshot,_:&Path,_:&Path,_:&str)->Res<Receipt>{Err(RETIRED.into())}
pub fn backup_limited(_: &Snapshot,_:&Path,_:&Path,_:&str,_:&ExecutionLimits)->Res<Receipt>{Err(RETIRED.into())}
pub fn restore_new_local(_: &Path,_:&Path,_:&str,_:&Path)->Res<Receipt>{Err(RETIRED.into())}
#[derive(Debug,Clone,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FcDevice{
 pub device:String,pub initiator_wwpn:String,pub target_wwpn:String,pub lun:u64,pub expected_wwid:String,pub bytes:u64,
}
impl FcDevice{
 pub fn load(_: &Path)->Res<Self>{Err(RETIRED.into())}
}
#[derive(Debug,Serialize)]
pub struct RawRestoreReceipt{
 pub provider:&'static str,pub backup_id:String,pub target_wwpn:String,pub lun:u64,pub wwid:String,
 pub bytes:u64,pub sha256:String,pub blank_before_write:bool,pub verified_block_readback:bool,
 pub array_provisioned_by_operator:bool,
}
pub fn restore_blank_lun(_: &Path,_:&Path,_:&str,_:&FcDevice,_:&str,_:&ExecutionLimits)->Res<RawRestoreReceipt>{Err(RETIRED.into())}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn retired_fc_refuses_even_valid_target_confirmation(){
  let p=Path::new("/dev/null");
  let d=FcDevice{device:"/dev/sdz".into(),initiator_wwpn:"0x1000000000000001".into(),target_wwpn:"0x2000000000000002".into(),lun:7,expected_wwid:"fixture".into(),bytes:4096};
  assert!(Snapshot::load(p).is_err());assert!(FcDevice::load(p).is_err());
  assert!(restore_new_local(p,p,&"a".repeat(64),p).is_err());
  assert!(restore_blank_lun(p,p,&"a".repeat(64),&d,"BLANK-FC:0x2000000000000002:7:fixture:4096",&ExecutionLimits::default()).unwrap_err().to_string().contains(RETIRED));
 }
}
