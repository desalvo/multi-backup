//! Retired static VMware OVF execution. Compatibility tombstone only.
use serde::Serialize;
use std::path::Path;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
const RETIRED:&str="Static VMware OVF execution retired; use plugins dynamic-execute with an approved signed vmware module (b-in or r-out)";
pub struct Profile;
impl Profile{
    pub fn load(_: &Path)->Result<Self>{Err(RETIRED.into())}
}
#[derive(Serialize)]
pub struct Receipt {
    pub provider:&'static str,pub id:String,pub source_vm_moref:String,
    pub ovf_file_count:usize,pub vmdk_count:usize,
    pub encrypted:bool,pub offline_only:bool,
    pub source_provenance_attested:bool,pub imported_new_vm:bool,pub boot_verified:bool,pub guest_data_verified:bool,
    pub vadp_cbt_certified:bool,pub vcenter_field_certified:bool
}
pub fn backup(_: &Profile,_:&Path,_:&Path,_:&str,_:&Path)->Result<Receipt>{Err(RETIRED.into())}
pub fn backup_package(_: &Path,_:&Path,_:&Path,_:&Path,_:&str,_:&str,_:&str)->Result<Receipt>{Err(RETIRED.into())}
pub fn restore_new(_: &Profile,_:&Path,_:&Path,_:&str,_:&Path,_:&str,_:&str)->Result<Receipt>{Err(RETIRED.into())}
#[cfg(test)]mod tests{
    #[test]fn retired_routes_do_not_access_paths(){
        let p=std::path::Path::new("/nonexistent");
        assert!(super::Profile::load(p).is_err());
        assert!(super::backup_package(p,p,p,p,"","","").is_err());
    }
}
