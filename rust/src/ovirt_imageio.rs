//! Retired static oVirt execution. Compatibility tombstone only.
//! All operational oVirt tasks require an approved signed native module.
use crate::chunk_store::LogicalBackup;
use std::path::Path;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
const RETIRED:&str="Static oVirt IMAGEIO execution retired; use plugins dynamic-execute with an approved signed ovirt module (b-in or r-out)";
pub struct Config;
impl Config{
    pub fn load(_: &Path)->Result<Self>{Err(RETIRED.into())}
}
pub fn backup(_: &Config,_:&Path,_:&Path,_:&str)->Result<LogicalBackup>{Err(RETIRED.into())}
#[cfg(test)]mod tests{
    #[test]fn retired_static_route_is_terminal(){
        assert!(super::Config::load(std::path::Path::new("/no-read")).is_err());
        assert!(super::backup(&super::Config,std::path::Path::new("/no-write"),std::path::Path::new("/no-key"),"test").is_err());
    }
}
