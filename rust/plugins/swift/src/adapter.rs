//! OpenStack Swift native authenticated pinned object reads. No generic PUT
//! until distributed conditional-create/race semantics are field-qualified.
use crate::{cloud_drive::{backup_digest,private_new_target,private_cipher,create_private_cipher,auth_age,decrypt_pinned_raw},https_object::{encrypt_reader,recover_reader,pinned_copy},execution_policy::{ExecutionLimits,ThrottledReader}};
use serde::Deserialize;
use serde_json::{json,Value};
use std::{fs::{self,File,OpenOptions},io::{Read,Write,Cursor},path::{Path,PathBuf},time::Duration};
use zeroize::Zeroizing;
use crate::plugin_diagnostics::{self as diag,Phase,Outcome};
use std::time::Instant;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
const MAX:u64=32*1024*1024*1024;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile{
    pub storage_url:String,pub account:String,pub container:String,pub token_file:PathBuf,
    #[serde(default)]pub single_writer_lock:Option<PathBuf>,#[serde(default)]pub lock_dev:Option<u64>,#[serde(default)]pub lock_ino:Option<u64>
}
fn record_response(phase:Phase,response:&std::result::Result<ureq::Response,ureq::Error>,started:Instant){
    let (outcome,status)=match response{
        Ok(r)=>(if (200..300).contains(&r.status()){Outcome::Success}else{Outcome::Failed},Some(r.status())),
        Err(ureq::Error::Status(code,_))=>(Outcome::Failed,Some(*code)),
        Err(ureq::Error::Transport(_))=>(Outcome::Failed,None),
    };
    diag::record_http(phase,outcome,"swift",status,started.elapsed().as_millis().min(u64::MAX as u128) as u64);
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
            let phase=if method=="HEAD"{Phase::RequestHead}else{Phase::RequestGet};
            let start=Instant::now();
            let response=agent.request(method,&url).set("X-Auth-Token",token).set("If-Match",&if_match)
                .set("Accept-Encoding","identity").call();
            record_response(phase,&response,start);
            let r=response.map_err(|_|"Swift pinned object request refused; no redirect/retry")?;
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

// Swift If-None-Match is not a distributed compare-and-swap. This limited
// adapter only accepts a separately approved container with a single
// credential-holding writer host; every local worker uses the same pinned
// lock inode. External writers and multi-host failover are NOT supported.
impl Profile{
    fn lock_scope(&self)->String{format!("SWIFT-SINGLE-WRITER:{}:{}/{}\n",self.storage_url.trim_end_matches('/'),self.account,self.container)}
    fn confirm(&self,object:&str)->Result<String>{
        Ok(format!("NEW-SWIFT-SINGLE-WRITER:{}:{}:{}:{}:{}:{}",self.storage_url.trim_end_matches('/'),self.account,self.container,
            self.lock_dev.ok_or("Missing lock device")?,self.lock_ino.ok_or("Missing lock inode")?,object))
    }
    #[cfg(target_os="linux")]
    fn writer(&self)->Result<File>{
        use std::os::{fd::AsRawFd,unix::fs::{MetadataExt,OpenOptionsExt}};
        self.check()?;
        let path=self.single_writer_lock.as_ref().ok_or("Explicit single writer lock required")?;
        if !path.is_absolute()||path.canonicalize()?!=*path{return Err("Canonical lock path required".into())}
        let parent=path.parent().ok_or("Missing lock parent")?;
        let pm=fs::symlink_metadata(parent)?;
        if !pm.is_dir()||pm.uid()!=unsafe{libc::geteuid()}||pm.mode()&0o077!=0{return Err("Private lock directory required".into())}
        let mut f=OpenOptions::new().read(true).write(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK).open(path)?;
        let m=f.metadata()?;
        if !m.is_file()||m.nlink()!=1||m.uid()!=unsafe{libc::geteuid()}||m.mode()&0o777!=0o600||
           self.lock_dev!=Some(m.dev())||self.lock_ino!=Some(m.ino()){
            return Err("Pinned private Swift lock identity not proven".into())
        }
        if unsafe{libc::flock(f.as_raw_fd(),libc::LOCK_EX|libc::LOCK_NB)}!=0{return Err("Swift exclusive writer busy".into())}
        let mut body=String::new();(&mut f).take(4097).read_to_string(&mut body)?;
        if body!=self.lock_scope(){return Err("Swift lock scope does not match exact account/container".into())}
        Ok(f)
    }
    #[cfg(not(target_os="linux"))]
    fn writer(&self)->Result<File>{Err("Swift single-writer transport currently requires Linux flock".into())}
    fn put_single_writer(&self,object:&str,data:&[u8],sha:&str,rate:Option<u64>)->Result<String>{
        let _lock=diag::observe(Phase::Lock,Some("swift"),||self.writer())?;
        let raw=Zeroizing::new(crate::protected_config::read_owner_only(&self.token_file,16384)?);
        let token=std::str::from_utf8(&raw)?.trim();
        if token.is_empty()||!token.bytes().all(|b|b.is_ascii_graphic()){return Err("Invalid private Swift token".into())}
        let u=self.check()?;
        let url=format!("{}/{}/{}",u.as_str().trim_end_matches('/'),self.container,object);
        let agent=crate::http_tls::agent_builder().redirects(0).timeout_connect(Duration::from_secs(20))
            .timeout_read(Duration::from_secs(180)).timeout_write(Duration::from_secs(180)).build();
        // Confirm authenticated container before accepting an object 404.
        let container=format!("{}/{}",u.as_str().trim_end_matches('/'),self.container);
        let c=agent.head(&container).set("X-Auth-Token",token).set("Connection","close").call().map_err(|_|"Swift container identity not accessible")?;
        if !matches!(c.status(),200|204){return Err("Swift container not proven accessible".into())}
        // Use a fresh TLS connection for the independent absence check.
        // Never reinterpret a transport failure as HTTP 404.
        let absence_agent=crate::http_tls::agent_builder().redirects(0).timeout_connect(Duration::from_secs(20))
            .timeout_read(Duration::from_secs(180)).build();
        let start=Instant::now();
        let absence=absence_agent.head(&url).set("X-Auth-Token",token).set("Connection","close").call();
        record_response(Phase::RequestHead,&absence,start);
        match absence{
            Err(ureq::Error::Status(404,_))=>{},
            Ok(r) if r.status()==404=>{},
            Ok(r)=>return Err(format!("Swift target not proven absent under exclusive writer lock (HTTP {})",r.status()).into()),
            Err(ureq::Error::Status(code,_))=>return Err(format!("Swift target not proven absent under exclusive writer lock (HTTP {code})").into()),
            Err(ureq::Error::Transport(t))=>return Err(format!("Swift target absence transport failed ({:?}); no write",t.kind()).into())
        }
        let limits=ExecutionLimits{max_transfer_bytes_per_sec:rate,..Default::default()};limits.check_host()?;
        let started=Instant::now();
        let response=agent.put(&url).set("X-Auth-Token",token).set("If-None-Match","*")
            .set("Content-Type","application/octet-stream").set("Content-Length",&data.len().to_string())
            .send(ThrottledReader::new(Cursor::new(data),limits.clone())?);
        record_response(Phase::RequestPut,&response,started);
        let r=match response{
            Ok(r) if r.status()==201=>r,
            Err(ureq::Error::Status(409|412,_))=>return Err("Swift conditional creation refused".into()),
            _=>return Err("Swift PUT unconfirmed; inspect dedicated container before retry".into())
        };
        let version=r.header("ETag").and_then(etag).ok_or("Missing created Swift ETag")?;
        let read=self.get(object,&version,data.len() as u64)?;
        let started=Instant::now();
        diag::observe(Phase::Integrity,Some("swift"),||pinned_copy(ThrottledReader::new(read.into_reader(),limits)?,std::io::sink(),data.len() as u64,sha))?;
        diag::record_bytes(Phase::Transfer,Outcome::Success,"swift",data.len() as u64,started.elapsed().as_millis().min(u64::MAX as u128) as u64);
        Ok(version)
    }
}
pub fn write(p:Profile,object:&str,archive:&Path,identity:&Path,bytes:u64,sha:&str,confirm:&str,restore:bool,rate:Option<u64>)->Result<Value>{
    if !key(object)||bytes==0||bytes>if restore{8*1024*1024}else{16*1024*1024}||
        (restore&&!object.starts_with("restored/"))||(!restore&&(!object.starts_with("archive/")||!object.ends_with(".age")))||
        confirm!=p.confirm(object)?{
        return Err("Exact single-writer Swift container, lock and new object confirmation required".into())
    }
    let sha=backup_digest(sha)?;
    let data=if restore{decrypt_pinned_raw(archive,identity,bytes,&sha)?}else{
        let mut d=Zeroizing::new(Vec::with_capacity(bytes as usize));pinned_copy(private_cipher(archive)?,&mut *d,bytes,&sha)?;
        let tmp=tempfile::tempdir()?;let path=tmp.path().join("verified.age");
        let mut f=create_private_cipher(&path)?;f.write_all(d.as_slice())?;f.sync_all()?;drop(f);auth_age(&path,identity)?;d
    };
    let version=p.put_single_writer(object,data.as_slice(),&sha,rate)?;
    Ok(json!({"plugin":"swift","direction":if restore{"r-out"}else{"b-out"},"account":p.account,"container":p.container,
        "object":object,"etag":version,"bytes":bytes,"sha256":sha,"encrypted":!restore,
        "create_only_under_single_writer":true,"independent_readback":true,"distributed_fencing":false,"stage":"preview"}))
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn swift_endpoint_and_etag_guards(){
        let mut p=Profile{storage_url:"https://swift.example/v1/AUTH_123".into(),account:"AUTH_123".into(),
            container:"backup".into(),token_file:std::env::temp_dir().join("token"),single_writer_lock:None,lock_dev:None,lock_ino:None};
        assert!(p.check().is_ok());p.storage_url="https://swift.example/v1/AUTH_other".into();assert!(p.check().is_err());
        assert!(!key("../a"));assert!(!key("a?x"));assert!(key("a/b.age"));
        assert_eq!(etag("\"0123456789abcdef0123456789abcdef\"").as_deref(),Some("0123456789abcdef0123456789abcdef"));
        assert!(etag("W/\"0123456789abcdef0123456789abcdef\"").is_none());
    }
}
