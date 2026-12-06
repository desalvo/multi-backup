//! Shared protected profile guards only; no provider dispatch.
use serde::Deserialize;
use std::path::{Path,PathBuf};
use zeroize::Zeroizing;
use multi_backup_core::protected_config;
#[path="../database-snapshot-common/linux.rs"]pub(crate) mod common;
use common as c;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Profile{provider:String,access:String,config:PathBuf}
pub(crate) fn secret(path:&Path)->Result<()>{c::parent(path)?;let _raw=Zeroizing::new(protected_config::read_owner_only(path,65536)?);Ok(())}
pub(crate) fn disjoint(root:&Path,paths:&[&Path])->Result<()>{
        if paths.iter().any(|p|p.starts_with(root)||root.starts_with(p)){return Err("Protected paths must be disjoint".into())}Ok(())
    }
pub(crate) fn profile(id:&str,path:&Path,role:&str,others:&[&Path])->Result<PathBuf>{
        let p:Profile=c::profile(path)?;
        if p.provider!=id||p.access!=role||p.config==path||others.iter().any(|v|*v==path||*v==p.config){
            return Err("Distinct role-specific profile required".into());
        }
        c::parent(&p.config)?;Ok(p.config)
    }
