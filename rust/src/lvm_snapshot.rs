//! Terminal source-compatible LVM types. Operational execution is exclusively
//! in the approved signed LVM plugin, including FC-backed profiles.
use crate::{execution_policy::ExecutionLimits,fc_snapshot::FcDevice};
use serde::{Deserialize,Serialize};
use std::path::Path;
type Res<T>=Result<T,Box<dyn std::error::Error+Send+Sync>>;
const RETIRED:&str="Static LVM execution retired; use approved signed lvm plugin";
#[derive(Debug,Clone,Copy,PartialEq,Eq,Deserialize)]
#[serde(rename_all="kebab-case")]
pub enum Mode { Local, ClusterLocal, SharedExclusive, HaExclusive, ClusterShared }
#[derive(Debug,Clone,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Volume {
    pub vg:String,pub lv:String,pub vg_uuid:String,pub lv_uuid:String,
    pub bytes:u64,pub mode:Mode,
    #[serde(default)] pub fc_backing:Vec<FcDevice>,
}
#[derive(Debug,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {pub volume:Volume,pub sha256:String}
#[derive(Debug,Serialize)]
pub struct Receipt {pub provider:&'static str,pub backup_id:String,pub bytes:u64,pub encrypted:bool,pub offline_image_only:bool}
impl Volume{
    pub fn load(_: &Path)->Res<Self>{Err(RETIRED.into())}
    pub(crate) fn attest(&self,_:bool)->Res<String>{Err(RETIRED.into())}
    pub(crate) fn attest_mount(&self)->Res<(String,bool)>{Err(RETIRED.into())}
}
impl Snapshot{pub fn load(_: &Path)->Res<Self>{Err(RETIRED.into())}}
pub fn backup(_: &Snapshot,_:&Path,_:&Path,_:&str,_:&ExecutionLimits)->Res<Receipt>{Err(RETIRED.into())}
pub fn restore_image(_: &Path,_:&Path,_:&str,_:&Path)->Res<Receipt>{Err(RETIRED.into())}
#[derive(Debug,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewLv {pub vg:String,pub vg_uuid:String,pub lv:String,pub mode:Mode,#[serde(default)] pub fc_backing:Vec<FcDevice>}
impl NewLv{pub fn load(_: &Path)->Res<Self>{Err(RETIRED.into())}}
#[derive(Debug,Serialize)]
pub struct NewLvReceipt{
    pub backup_id:String,pub vg_uuid:String,pub lv_uuid:String,pub device:String,pub bytes:u64,
    pub sha256:String,pub creation_tag:String,pub created_new_lv:bool,pub verified_block_readback:bool
}
pub fn restore_new_lv(_: &Path,_:&Path,_:&str,_:&NewLv,_:&str,_:&ExecutionLimits)->Res<NewLvReceipt>{Err(RETIRED.into())}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn retired_lvm_denies_before_any_profile_access(){
    let p=Path::new("/dev/null");
    assert!(Volume::load(p).is_err());
    assert!(Snapshot::load(p).is_err());
    assert!(NewLv::load(p).is_err());
    assert!(restore_image(p,p,"id",p).is_err());
 }
}
