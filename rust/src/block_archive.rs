//! Terminal source-compatible tombstones for static SAN archive execution.
//! Use the approved signed provider module for B-Out and R-In.
use crate::{execution_policy::ExecutionLimits,fc_snapshot::FcDevice,lvm_snapshot::Volume,nvmeof_snapshot::NvmeDevice,iscsi_snapshot::IscsiDevice};
use serde::{Deserialize,Serialize};
use std::path::{Path,PathBuf};
type Res<T>=Result<T,Box<dyn std::error::Error+Send+Sync>>;
const RETIRED:&str="Static SAN archive execution retired; use plugins dynamic-execute with an approved signed SAN module";
#[derive(Debug,Deserialize)]
#[serde(tag="kind",rename_all="kebab-case",deny_unknown_fields)]
pub enum Device{Fc{device:FcDevice},Lvm{volume:Volume},FcLvm{volume:Volume},Nvmeof{device:NvmeDevice},Iscsi{device:IscsiDevice}}
#[derive(Debug,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config{pub mountpoint:PathBuf,pub device:Device}
#[derive(Debug,Serialize)]
pub struct Receipt{pub provider:&'static str,pub archive:String,pub bytes:u64,pub sha256:String,pub encrypted:bool,pub verified:bool,pub members:usize}

impl Config{
 pub fn load(_: &Path)->Res<Self>{Err(RETIRED.into())}
 pub fn provider(&self)->&'static str{match &self.device{Device::Fc{..}|Device::FcLvm{..}=>"fc",Device::Lvm{..}=>"lvm",Device::Nvmeof{..}=>"nvmeof",Device::Iscsi{..}=>"iscsi"}}
}
pub fn backup(_: &Config,_:&Path,_:&str,_:&str,_:&Path,_:&ExecutionLimits)->Res<Receipt>{Err(RETIRED.into())}
pub fn restore(_: &Config,_:&str,_:&Path,_:&Path,_:&ExecutionLimits)->Res<Receipt>{Err(RETIRED.into())}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn retired_before_loading_any_profile(){
  assert!(Config::load(Path::new("/nonexistent")).unwrap_err().to_string().contains(RETIRED));
 }
}
