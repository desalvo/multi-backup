//! Retired static WORM compatibility API; signed execution is mandatory.
 //! The local immutable_vault module is a convenience append-only API and
 //! CANNOT survive administrator/root compromise. In contrast this adapter
 //! delegates actual versioned COMPLIANCE Object Lock and verified age recovery
 //! to an INDEPENDENT S3-compatible authority, with pinned manifest version.
 //! Without the external service, no "ransomware-proof" state is advertised.
use crate::s3_vault;
use serde::Serialize;
use std::path::Path;

type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;

#[derive(Debug,Serialize)]
pub struct Attestation {
    pub backend:String,
    pub encrypted:bool,
    pub externally_enforced_object_lock:bool,
    pub retention_days:i64,
    pub protected_manifest_version_required:bool,
    pub isolated_operator_credentials_recommended:bool,
    pub independent_recovery_principal_required:bool,
    pub recovery_verified:bool,
    pub remote_iam_separation_certified:bool,
    pub same_host_root_compromise_certified:bool,
    pub guarantee:&'static str,
}
#[derive(Debug,Serialize)]
pub struct Receipt {
    pub record:s3_vault::Record,
    pub attestation:Attestation,
}
const RETIRED:&str="Static WORM execution retired; use approved signed anti-ransomware-vault module";
pub fn preflight(_: &s3_vault::Config)->Result<Attestation>{Err(RETIRED.into())}
pub fn backup(_: &s3_vault::Config,_:&Path)->Result<Receipt>{Err(RETIRED.into())}
pub fn verify(_: &s3_vault::Config,_:&str,_:&str,_:&Path)->Result<Receipt>{Err(RETIRED.into())}
pub fn restore(_: &s3_vault::Config,_:&str,_:&str,_:&Path,_:&Path)->Result<Receipt>{Err(RETIRED.into())}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn retired_worm_api_never_reaches_backend(){
        let c=s3_vault::Config{provider:"minio".into(),endpoint:"https://example.test".into(),
            region:"us-east-1".into(),bucket:"test-worm".into(),prefix:"backup".into(),
            recipient:"age1qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqq".into(),
            retention_days:30,allow_loopback_http_for_testing:false};
        let p=Path::new("/nonexistent-private-worm-fixture");
        assert_eq!(preflight(&c).unwrap_err().to_string(),RETIRED);
        assert_eq!(backup(&c,p).unwrap_err().to_string(),RETIRED);
        assert_eq!(verify(&c,"id","v",p).unwrap_err().to_string(),RETIRED);
        assert_eq!(restore(&c,"id","v",p,p).unwrap_err().to_string(),RETIRED);
    }
}
