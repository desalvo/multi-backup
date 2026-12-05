//! Static SSH provider tombstone; use authorized signed ssh B-In.
use crate::{chunk_store::LogicalBackup,execution_policy::ExecutionLimits};
use serde::Deserialize;
use std::path::{Path,PathBuf};
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
const RETIRED:&str="Static SSH execution retired; use authorized signed ssh module";
#[derive(Deserialize,Debug)]#[serde(deny_unknown_fields)]
pub struct Config{
 pub host:String,pub port:u16,pub user:String,pub identity_file:PathBuf,pub known_hosts_file:PathBuf,
 pub remote_file:String,pub expected_sha256:String,pub expected_bytes:u64,
}
impl Config{pub fn load(_: &Path)->Result<Self>{Err(RETIRED.into())}}
pub fn backup_file(_: &Config,_:&Path,_:&Path,_:&str,_:&str)->Result<LogicalBackup>{Err(RETIRED.into())}
pub fn backup_file_with_limits(_: &Config,_:&Path,_:&Path,_:&str,_:&str,_:&ExecutionLimits)->Result<LogicalBackup>{Err(RETIRED.into())}
#[cfg(test)]mod tests{#[test]fn static_load_denied(){assert!(super::Config::load(std::path::Path::new("/never")).is_err());}}
