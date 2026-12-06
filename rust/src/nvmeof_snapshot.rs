//! Terminal compatibility types: NVMe provider execution lives only in
//! the approved signed native module. No core device access or raw writes.
use serde::{Deserialize,Serialize};
use std::path::Path;
const RETIRED:&str="Static NVMe image execution retired; use approved signed native plugin";
const RAW_RETIRED:&str="Static NVMe raw recovery retired; use signed r-out with explicit r-out-raw approval";
type Res<T>=Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[derive(Debug,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {
    pub device:String,
    pub subsystem_nqn:String,
    pub namespace_id:u32,
    pub expected_wwid:String,
    pub bytes:u64,
    pub sha256:String,
}
#[derive(Debug,Serialize)]
pub struct Receipt {
    pub provider:&'static str,pub backup_id:String,pub bytes:u64,
    pub encrypted:bool,pub verified:bool,pub offline_image_only:bool,
    pub remote_namespace_restore_certified:bool,
}
impl Snapshot{
    pub fn load(_: &Path)->Res<Self>{Err(RETIRED.into())}
}
pub fn backup(_: &Snapshot,_:&Path,_:&Path,_:&str)->Res<Receipt>{Err(RETIRED.into())}
pub fn backup_limited(_: &Snapshot,_:&Path,_:&Path,_:&str,_:&crate::execution_policy::ExecutionLimits)->Res<Receipt>{Err(RETIRED.into())}
pub fn restore_new_local(_: &Path,_:&Path,_:&str,_:&Path)->Res<Receipt>{Err(RETIRED.into())}
#[derive(Debug,Clone,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NvmeDevice{
    pub device:String,pub subsystem_nqn:String,pub namespace_id:u32,
    pub expected_wwid:String,pub bytes:u64,
}
impl NvmeDevice{
    pub fn load(_: &Path)->Res<Self>{Err(RAW_RETIRED.into())}
    pub(crate) fn attest_mount(&self)->Res<String>{Err(RAW_RETIRED.into())}
}
#[derive(Debug,Serialize)]
pub struct RawRestoreReceipt{
    pub provider:&'static str,pub backup_id:String,pub subsystem_nqn:String,pub namespace_id:u32,
    pub bytes:u64,pub sha256:String,pub blank_before_write:bool,pub verified_block_readback:bool
}
pub fn restore_blank_namespace(_: &Path,_:&Path,_:&str,_:&NvmeDevice,_:&str,
    _:&crate::execution_policy::ExecutionLimits)->Res<RawRestoreReceipt>{Err(RAW_RETIRED.into())}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn retired_nvme_never_opens_profile_or_device(){
        let path=Path::new("/dev/null");
        assert!(Snapshot::load(path).is_err());
        assert!(NvmeDevice::load(path).is_err());
        let target=NvmeDevice{device:"/dev/null".into(),subsystem_nqn:"nqn.2026-01.test:mb".into(),namespace_id:1,expected_wwid:"test".into(),bytes:512};
        assert!(target.attest_mount().is_err());
        assert!(restore_blank_namespace(path,path,"id",&target,"confirm",&Default::default()).is_err());
        assert!(restore_new_local(path,path,"id",path).is_err());
    }
}
