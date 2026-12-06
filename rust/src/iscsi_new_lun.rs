//! Terminal compatibility receipt for retired static TGT provisioning.
use serde::Serialize;
use std::path::Path;
const RETIRED:&str="Static iSCSI TGT recovery retired; use signed r-out with explicit r-out-raw approval";
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[derive(Serialize)]
pub struct Receipt{
    pub provider:&'static str,pub backup_id:String,
    pub target_iqn:String,pub target_id:u32,pub lun:u32,
    pub new_backing_file:String,pub device:String,
    pub bytes:u64,pub sha256:String,
    pub created_new_lun:bool,pub verified_remote_block_readback:bool,
    pub remote_san_certified:bool
}
pub fn create_and_restore(_: &Path,_:&Path,_:&str,_:&Path,_:&str,_:u32)->Result<Receipt>{Err(RETIRED.into())}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn retired_before_target_access(){
        let p=Path::new("/dev/null");
        assert!(create_and_restore(p,p,"id",p,"iqn.2026-11.test:retired",10001).is_err());
    }
}
