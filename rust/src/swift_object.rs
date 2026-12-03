//! OpenStack Swift native authenticated pinned object reads. No generic PUT
//! until distributed conditional-create/race semantics are field-qualified.
use crate::{cloud_drive::{backup_digest,private_new_target},https_object::{encrypt_reader,recover_reader},execution_policy::{ExecutionLimits,ThrottledReader}};
use serde::Deserialize;
use serde_json::{json,Value};
use std::{path::{Path,PathBuf},time::Duration};
use zeroize::Zeroizing;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
const MAX:u64=32*1024*1024*1024;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile{
    pub storage_url:String,pub account:String,pub container:String,pub token_file:PathBuf
}
fn component(s:&str)->bool{
    !s.is_empty()&&s.len()<=128&&!s.contains("..")&&s.as_bytes()[0].is_ascii_alphanumeric()&&
        s.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'-'|b'_'|b'.'))
}
fn key(s:&str)->bool{!s.is_empty()&&s.len()<=512&&s.split('/').all(component)}
fn etag(s:&str)->Option<String>{
    let s=s.strip_prefix('"').and_then(|v|v.strip_suffix('"')).unwrap_or(s);
    if s.len()==32&&s.bytes().all(|b|b.is_ascii_hexdigit()){Some(s.to_ascii_lowercase())}else{None}
}
impl Profile{
    pub fn load(path:&Path)->Result<Self>{
        let raw=Zeroizing::new(crate::protected_config::read_owner_only(path,16384)?);
        let p:Self=serde_json::from_slice(&raw)?;p.check()?;Ok(p)
    }
    fn check(&self)->Result<url::Url>{
        let u=url::Url::parse(&self.storage_url).map_err(|_|"Invalid Swift storage URL")?;
        if self.storage_url.len()>2048||u.scheme()!="https"||u.host_str().is_none()||
            !u.username().is_empty()||u.password().is_some()||u.query().is_some()||u.fragment().is_some()||
            !component(&self.account)||!component(&self.container)||!self.token_file.is_absolute()||
            !self.account.starts_with("AUTH_")||
            u.path().trim_end_matches('/')!=format!("/v1/{}",self.account){
            return Err("Exact HTTPS Swift /v1/AUTH_account endpoint, container and owner-private token required".into())
        }
        Ok(u)
    }
    fn get(&self,object:&str,version:&str,bytes:u64)->Result<ureq::Response>{
        let u=self.check()?;
        if !key(object){return Err("Unsafe Swift object name".into())}
        let etag=etag(version).ok_or("Expected pinned Swift simple-object ETag")?;
        let raw=Zeroizing::new(crate::protected_config::read_owner_only(&self.token_file,16384)?);
        let token=std::str::from_utf8(&raw)?.trim();
        if token.is_empty()||!token.bytes().all(|b|b.is_ascii_graphic()){return Err("Invalid private Swift token".into())}
        let agent=crate::http_tls::agent_builder().redirects(0).timeout_connect(Duration::from_secs(20))
            .timeout_read(Duration::from_secs(180)).build();
        let base=format!("{}/{}/{}",u.as_str().trim_end_matches('/'),self.container,object);
        // Query symlink=get prevents automatic resolution of a Swift symlink.
        // multipart-manifest=get exposes the manifest rather than expanding it.
        // Explicit metadata rejection below is mandatory, including on HEAD.
        let url=format!("{base}?symlink=get&multipart-manifest=get");
        let if_match=format!("\"{etag}\"");
        for method in ["HEAD","GET"]{
            let r=agent.request(method,&url).set("X-Auth-Token",token).set("If-Match",&if_match)
                .set("Accept-Encoding","identity").call().map_err(|_|"Swift pinned object request refused; no redirect/retry")?;
            if r.status()!=200||r.header("ETag").and_then(self::etag).as_deref()!=Some(etag.as_str())||
                r.header("Content-Range").is_some()||r.header("Content-Encoding").is_some_and(|v|!v.eq_ignore_ascii_case("identity"))||
                r.header("Content-Length").is_some_and(|v|v.parse::<u64>().ok()!=Some(bytes))||
                r.header("X-Object-Manifest").is_some()||r.header("X-Static-Large-Object").is_some()||
                r.header("X-Symlink-Target").is_some()||r.header("X-Symlink-Target-Account").is_some(){
                return Err("Swift response is not a pinned simple object (DLO/SLO/symlinks forbidden)".into())
            }
            if method=="GET"{return Ok(r)}
        }
        Err("Missing Swift response".into())
    }
}
pub fn read(p:Profile,object:&str,version:&str,bytes:u64,sha:&str,dest:&Path,recipient:Option<&str>,identity:Option<&Path>,rate:Option<u64>)->Result<Value>{
    if bytes==0||bytes>MAX||(recipient.is_some()==identity.is_some()){return Err("Expected one bounded Swift read role".into())}
    let sha=backup_digest(sha)?;private_new_target(dest)?;
    let l=ExecutionLimits{max_transfer_bytes_per_sec:rate,..Default::default()};l.check_host()?;
    let reader=ThrottledReader::new(p.get(object,version,bytes)?.into_reader(),l)?;
    if let Some(recipient)=recipient{
        let (cipher_bytes,cipher_sha)=encrypt_reader(reader,bytes,&sha,recipient,dest)?;
        Ok(json!({"plugin":"swift","direction":"b-in","account":p.account,"container":p.container,"object":object,
            "source_etag":version,"source_sha256":sha,"source_bytes":bytes,"ciphertext_bytes":cipher_bytes,
            "ciphertext_sha256":cipher_sha,"encrypted":true,"stage":"preview"}))
    }else{
        recover_reader(reader,bytes,&sha,identity.ok_or("Missing age identity")?,dest)?;
        Ok(json!({"plugin":"swift","direction":"r-in","account":p.account,"container":p.container,"object":object,
            "etag":version,"ciphertext_sha256":sha,"ciphertext_bytes":bytes,"age_authenticated":true,
            "create_only":true,"stage":"preview"}))
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn swift_endpoint_and_etag_guards(){
        let mut p=Profile{storage_url:"https://swift.example/v1/AUTH_123".into(),account:"AUTH_123".into(),
            container:"backup".into(),token_file:std::env::temp_dir().join("token")};
        assert!(p.check().is_ok());p.storage_url="https://swift.example/v1/AUTH_other".into();assert!(p.check().is_err());
        assert!(!key("../a"));assert!(!key("a?x"));assert!(key("a/b.age"));
        assert_eq!(etag("\"0123456789abcdef0123456789abcdef\"").as_deref(),Some("0123456789abcdef0123456789abcdef"));
        assert!(etag("W/\"0123456789abcdef0123456789abcdef\"").is_none());
    }
}
