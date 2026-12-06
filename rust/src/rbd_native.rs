//! Terminal source-compatible tombstones for retired static RBD execution.
//! All operational code belongs exclusively to rust/plugins/rbd.
use serde::{Deserialize,Serialize};
use std::path::{Path,PathBuf};
use crate::execution_policy::ExecutionLimits;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
const RETIRED:&str="Static RBD execution retired; use plugins dynamic-execute with an approved signed rbd module and explicit role-specific Ceph authority";
#[derive(Debug,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Snapshot{pub pool:String,pub image:String,pub snapshot:String,pub snapshot_id:u64,pub bytes:u64,pub sha256:String}
impl Snapshot{pub fn load(_: &Path)->Result<Self>{Err(RETIRED.into())}}
#[derive(Debug,Serialize)]
pub struct Receipt{pub provider:&'static str,pub backup_id:String,pub bytes:u64,pub sha256:String,pub created_new_image:bool,pub encrypted:bool,pub guest_consistency_certified:bool}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CephAccess{pub fsid:String,pub client:String,pub conf:PathBuf,pub keyring:PathBuf,pub role:String}
impl CephAccess{pub fn load(_: &Path)->Result<Self>{Err(RETIRED.into())}}
#[derive(Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArchivePin{pub pool:String,pub image:String,pub image_id:String,pub fsid:String,pub bytes:u64,pub image_bytes:u64,pub sha256:String,pub members:usize}
impl ArchivePin{pub fn load(_: &Path)->Result<Self>{Err(RETIRED.into())}}
pub fn backup(_: &Snapshot,_:&Path,_:&Path,_:&str)->Result<Receipt>{Err(RETIRED.into())}
pub fn backup_scoped(_: &Snapshot,_:&Path,_:&Path,_:&str,_:&CephAccess)->Result<Receipt>{Err(RETIRED.into())}
pub fn restore_new(_: &Path,_:&Path,_:&str,_:&str,_:&str,_:&str)->Result<Receipt>{Err(RETIRED.into())}
pub fn restore_new_scoped(_: &Path,_:&Path,_:&str,_:&str,_:&str,_:&str,_:&CephAccess)->Result<Receipt>{Err(RETIRED.into())}
pub fn backup_archive(_: &Path,_:&str,_:&str,_:&str,_:&str,_:&str,_:&Path,_:&ExecutionLimits)->Result<ArchivePin>{Err(RETIRED.into())}
pub fn backup_archive_scoped(_: &Path,_:&str,_:&str,_:&str,_:&str,_:&Path,_:&ExecutionLimits,_:&CephAccess,_:&CephAccess)->Result<ArchivePin>{Err(RETIRED.into())}
pub fn restore_archive(_: &ArchivePin,_:&Path,_:&Path,_:&ExecutionLimits)->Result<usize>{Err(RETIRED.into())}
pub fn restore_archive_scoped(_: &ArchivePin,_:&Path,_:&Path,_:&ExecutionLimits,_:&CephAccess)->Result<usize>{Err(RETIRED.into())}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn retired_without_credentials_or_filesystem_access(){
  let path=Path::new("/nonexistent");
  assert!(Snapshot::load(path).err().unwrap().to_string().contains(RETIRED));
  assert!(CephAccess::load(path).err().unwrap().to_string().contains(RETIRED));
  assert!(ArchivePin::load(path).err().unwrap().to_string().contains(RETIRED));
  assert!(restore_new(path,path,"id","pool","image","confirm").unwrap_err().to_string().contains(RETIRED));
  assert!(backup_archive(path,"p","i","f","c","r",path,&ExecutionLimits::default()).unwrap_err().to_string().contains(RETIRED));
 }
}
