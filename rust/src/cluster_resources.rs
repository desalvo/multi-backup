//! Terminal compatibility tombstone. Kubernetes execution lives in the
//! independently approved signed module. Never invoke a legacy fallback.
use crate::chunk_store::LogicalBackup;
use serde_json::Value;
use std::path::Path;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
const RETIRED:&str="Static Kubernetes execution retired; use authorized signed kubernetes B-In/R-Out module";
pub struct Config;
pub struct RestoreConfig;
impl Config{pub fn load(_: &Path)->Result<Self>{Err(RETIRED.into())}}
impl RestoreConfig{pub fn load(_: &Path)->Result<Self>{Err(RETIRED.into())}}
pub fn backup(_: &Config,_:&Path,_:&Path,_:&str)->Result<LogicalBackup>{Err(RETIRED.into())}
pub fn restore_services(_: &RestoreConfig,_:&Path,_:&Path,_:&str,_:&str)->Result<Value>{Err(RETIRED.into())}
pub fn restore_services_scoped(_: &RestoreConfig,_:&Path,_:&Path,_:&str,_:&str)->Result<Value>{Err(RETIRED.into())}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn retired_routes_are_terminal(){
  let p=Path::new("/never");
  assert!(Config::load(p).is_err());assert!(RestoreConfig::load(p).is_err());
  assert!(backup(&Config,p,p,"never").is_err());
  assert!(restore_services(&RestoreConfig,p,p,"never","never").is_err());
  assert!(restore_services_scoped(&RestoreConfig,p,p,"never","never").is_err());
 }
}
