//! Terminal source-compatible API; use the signed proxmox module.
use serde::Deserialize;
use serde_json::Value;
use std::path::PathBuf;
use std::path::Path;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
const RETIRED:&str="Static PVE archive execution retired; use approved signed proxmox plugin";
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
pub struct Profile{
    pub node:String,pub storage:String,pub storage_path:PathBuf,
    pub storage_dev:u64,pub storage_ino:u64,pub archive_dev:u64,pub archive_ino:u64
}
impl Profile{pub fn load(_: &Path)->Result<Self>{Err(RETIRED.into())}}
pub fn backup(_:Profile,_:&Path,_:&str,_:&str,_:&Path,_:&str,_:Option<u64>)->Result<Value>{Err(RETIRED.into())}
pub fn recover(_:Profile,_:&str,_:&Path,_:u64,_:&str,_:&Path)->Result<Value>{Err(RETIRED.into())}
