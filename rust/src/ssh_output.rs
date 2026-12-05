//! Static SSH/SFTP provider tombstone; no legacy execution fallback.
use serde::{Deserialize,Serialize};
use std::path::{Path,PathBuf};
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
const RETIRED:&str="Static SSH execution retired; use authorized signed ssh module";
#[derive(Debug,Deserialize)]#[serde(deny_unknown_fields)]
pub struct Config{
 pub host:String,pub port:u16,pub user:String,pub identity_file:PathBuf,pub known_hosts_file:PathBuf,pub remote_directory:String,
 #[serde(default)]pub transport:Option<String>,#[serde(default)]pub max_transfer_bps:Option<u64>
}
#[derive(Serialize)]pub struct Receipt{
 pub provider:&'static str,pub remote_directory:String,pub archive:String,pub bytes:u64,pub sha256:String,
 pub encrypted:bool,pub create_only:bool,pub independent_remote_readback:bool,pub restored_members:usize
}
impl Config{pub fn load(_: &Path)->Result<Self>{Err(RETIRED.into())}}
pub fn backup(_: &Config,_:&Path,_:&str,_:&str,_:&Path)->Result<Receipt>{Err(RETIRED.into())}
pub fn restore(_: &Config,_:&str,_:&Path,_:&Path)->Result<usize>{Err(RETIRED.into())}
pub fn restore_pinned_source(_: &crate::ssh_input::Config,_:&Config,_:&str,_:&Path,_:&Path,_:&str,_:&str,_:&str)->Result<serde_json::Value>{Err(RETIRED.into())}
#[cfg(test)]mod tests{#[test]fn static_load_denied(){assert!(super::Config::load(std::path::Path::new("/never")).is_err());}}
