//! Terminal source-compatible tombstones for retired static PBS data operations.
//! Direct PBS-to-PVE guest creation remains a separate field candidate.
use serde::{Deserialize,Serialize};
use std::path::{Path,PathBuf};
use crate::execution_policy::ExecutionLimits;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
const RETIRED:&str="Static PBS data execution retired; use plugins dynamic-execute with an approved signed pbs module";
#[derive(Debug,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source{
 pub repository:String,pub snapshot:String,pub filename:String,
 #[serde(default)]pub namespace:Option<String>,
 pub password_file:PathBuf,
 #[serde(default)]pub tls_fingerprint:Option<String>,
 pub expected_bytes:u64,pub sha256:String
}
impl Source{pub fn load(_: &Path)->Result<Self>{Err(RETIRED.into())}}
#[derive(Debug,Serialize)]
pub struct Receipt{
 pub provider:&'static str,pub id:String,pub snapshot:String,pub archive:String,pub bytes:u64,pub encrypted:bool,
 pub native_pbs_read_verified:bool,pub restored_to_new_guest:bool
}
#[derive(Debug,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArchiveConfig{pub repository:String,pub namespace:Option<String>,pub password_file:PathBuf,pub tls_fingerprint:String}
impl ArchiveConfig{pub fn load(_: &Path)->Result<Self>{Err(RETIRED.into())}}
#[derive(Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArchivePin{
 pub server_datastore:String,pub namespace:Option<String>,pub tls_fingerprint:String,
 pub snapshot:String,pub bytes:u64,pub padded_bytes:u64,pub sha256:String,pub members:usize
}
impl ArchivePin{pub fn load(_: &Path)->Result<Self>{Err(RETIRED.into())}}
pub fn backup(_: &Source,_:&Path,_:&Path,_:&str)->Result<Receipt>{Err(RETIRED.into())}
pub fn backup_with_limits(_: &Source,_:&Path,_:&Path,_:&str,_:&ExecutionLimits)->Result<Receipt>{Err(RETIRED.into())}
pub fn restore_offline(_: &Path,_:&Path,_:&str,_:&Path)->Result<Receipt>{Err(RETIRED.into())}
pub fn backup_archive(_: &ArchiveConfig,_:&ArchiveConfig,_:&Path,_:&str,_:&Path,_:&str,_:&ExecutionLimits)->Result<ArchivePin>{Err(RETIRED.into())}
pub fn restore_archive(_: &ArchiveConfig,_:&ArchivePin,_:&Path,_:&Path,_:&ExecutionLimits)->Result<usize>{Err(RETIRED.into())}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn static_data_operations_terminal(){
  let p=Path::new("/nonexistent");
  assert!(Source::load(p).unwrap_err().to_string().contains(RETIRED));
  assert!(ArchiveConfig::load(p).unwrap_err().to_string().contains(RETIRED));
  assert!(ArchivePin::load(p).unwrap_err().to_string().contains(RETIRED));
  assert!(restore_offline(p,p,"id",p).unwrap_err().to_string().contains(RETIRED));
 }
}
