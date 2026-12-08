//! Retired static local vault compatibility symbols. The signed provider
//! owns the original on-disk archive implementation; no ambient fallback.
use serde::Serialize;
use std::path::Path;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
const RETIRED:&str="Static local vault execution retired; use approved signed local vault provision";
#[derive(Debug,Serialize)]
pub struct VaultRecord{
    pub id:String,pub encrypted_bytes:u64,pub sha256:String,pub files:Option<usize>,pub external_worm_verified:bool,
}
pub fn init(_: &Path,_:&str)->Result<()>{Err(RETIRED.into())}
pub fn status(_: &Path)->Result<serde_json::Value>{Err(RETIRED.into())}
pub fn backup(_: &Path,_:&Path)->Result<VaultRecord>{Err(RETIRED.into())}
pub fn verify(_: &Path,_:&str,_:&Path)->Result<VaultRecord>{Err(RETIRED.into())}
pub fn restore(_: &Path,_:&str,_:&Path,_:&Path)->Result<VaultRecord>{Err(RETIRED.into())}
pub fn verify_from_memory(_: &Path,_:&str,_:&[u8])->Result<VaultRecord>{Err(RETIRED.into())}
pub fn restore_from_memory(_: &Path,_:&str,_:&[u8],_:&Path)->Result<VaultRecord>{Err(RETIRED.into())}
pub fn list(_: &Path)->Result<Vec<VaultRecord>>{Err(RETIRED.into())}
