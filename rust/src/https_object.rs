//! Generic HTTPS exact-object B-In and encrypted R-In. No generic writes,
//! redirects, URL credentials, plaintext HTTP or unverified object recovery.
use crate::{cloud_drive::{backup_digest,private_new_target,private_cipher,create_private_cipher,auth_age},execution_policy::{ExecutionLimits,ThrottledReader}};
use serde::Deserialize;
use serde_json::{json,Value};
use sha2::{Digest,Sha256};
use std::{fs,io::{Read,Write},path::{Path,PathBuf},process::{Command,Stdio},time::Duration};
use zeroize::Zeroizing;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
const MAX:u64=32*1024*1024*1024;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile{pub url:String,#[serde(default)]pub etag:Option<String>,#[serde(default)]pub token_file:Option<PathBuf>}
impl Profile{
    pub fn load(path:&Path)->Result<Self>{
        let raw=Zeroizing::new(crate::protected_config::read_owner_only(path,16384)?);
        let p:Self=serde_json::from_slice(&raw)?;p.check()?;Ok(p)
    }
    fn check(&self)->Result<url::Url>{
        let u=url::Url::parse(&self.url).map_err(|_|"Invalid HTTPS URL")?;
        if self.url.len()>4096||u.scheme()!="https"||u.host_str().is_none()||
            !u.username().is_empty()||u.password().is_some()||u.fragment().is_some()||
            u.query().is_some()||u.path()=="/"||u.path().ends_with('/')||
            self.token_file.as_ref().is_some_and(|p|!p.is_absolute()){
            return Err("Exact HTTPS object URL without embedded credentials/query/fragment required".into())
        }
        if let Some(e)=&self.etag{
            if e.len()<2||e.len()>256||!e.starts_with('"')||!e.ends_with('"')||
                e[1..e.len()-1].bytes().any(|b|b==b'"'||!b.is_ascii_graphic()){
                return Err("Expected strong quoted HTTP ETag".into())
            }
        }
        Ok(u)
    }
    fn get(&self,bytes:u64)->Result<ureq::Response>{
        let u=self.check()?;
        let agent=crate::http_tls::agent_builder().redirects(0)
            .timeout_connect(Duration::from_secs(20)).timeout_read(Duration::from_secs(180)).build();
        let mut req=agent.get(u.as_str()).set("Accept-Encoding","identity");
        if let Some(etag)=&self.etag{req=req.set("If-Match",etag);}
        let mut token=Zeroizing::new(String::new());
        if let Some(p)=&self.token_file{
            let raw=Zeroizing::new(crate::protected_config::read_owner_only(p,16384)?);
            let value=std::str::from_utf8(&raw)?.trim();
            if value.is_empty()||!value.bytes().all(|b|b.is_ascii_graphic()){return Err("Invalid private HTTP bearer token".into())}
            *token=format!("Bearer {value}");
            req=req.set("Authorization",token.as_str());
        }
        let r=req.call().map_err(|e|match e{
            ureq::Error::Status(_,_)=>"HTTPS source status refused; no redirect or retry",
            ureq::Error::Transport(_)=>"HTTPS source transport or TLS verification failed; no retry",
        })?;
        if r.status()!=200||r.header("Content-Encoding").is_some_and(|v|!v.eq_ignore_ascii_case("identity"))||
            r.header("Content-Range").is_some()||
            r.header("Content-Length").is_some_and(|v|v.parse::<u64>().ok()!=Some(bytes))||
            self.etag.as_ref().is_some_and(|e|r.header("ETag")!=Some(e.as_str())){
            return Err("HTTPS response does not match complete pinned object".into())
        }
        Ok(r)
    }
}
pub(crate) fn pinned_copy(mut reader:impl Read,mut out:impl Write,bytes:u64,sha:&str)->Result<()>{
    let mut hash=Sha256::new();let mut buf=Zeroizing::new([0u8;65536]);let mut n=0u64;
    loop{
        let k=reader.read(&mut buf[..])?;if k==0{break;}
        n=n.checked_add(k as u64).ok_or("Object length overflow")?;
        if n>bytes{return Err("Object exceeds pinned size".into())}
        hash.update(&buf[..k]);out.write_all(&buf[..k])?;
    }
    out.flush()?;
    if n!=bytes||hex::encode(hash.finalize())!=sha{return Err("Independent object SHA256/length mismatch".into())}
    Ok(())
}
pub(crate) fn encrypt_reader(reader:impl Read,bytes:u64,sha:&str,recipient:&str,dest:&Path)->Result<(u64,String)>{
    if !recipient.starts_with("age1")||recipient.len()>160||!recipient.bytes().all(|b|b.is_ascii_alphanumeric()){
        return Err("Expected public age recipient".into())
    }
    let dir=private_new_target(dest)?;let tmp=tempfile::tempdir_in(dir)?;
    let path=tmp.path().join("sealed.age");let f=create_private_cipher(&path)?;
    let mut age=Command::new("age").args(["-r",recipient]).stdin(Stdio::piped())
        .stdout(Stdio::from(f.try_clone()?)).stderr(Stdio::null()).spawn()?;
    let result=match age.stdin.take(){Some(pipe)=>pinned_copy(reader,pipe,bytes,sha),None=>Err("Missing age input".into())};
    if result.is_err(){let _=age.kill();}
    let status=age.wait()?;result?;
    if !status.success(){return Err("Age encryption failed".into())}
    f.sync_all()?;drop(f);
    let result=crate::cloud_drive::backup_copy(private_cipher(&path)?,std::io::sink(),bytes.saturating_add(16*1024*1024))?;
    fs::hard_link(&path,dest)?;
    Ok(result)
}
pub(crate) fn recover_reader(reader:impl Read,bytes:u64,sha:&str,identity:&Path,dest:&Path)->Result<()>{
    let dir=private_new_target(dest)?;let tmp=tempfile::tempdir_in(dir)?;
    let path=tmp.path().join("verified.age");let mut f=create_private_cipher(&path)?;
    pinned_copy(reader,&mut f,bytes,sha)?;f.sync_all()?;drop(f);
    auth_age(&path,identity)?;fs::hard_link(&path,dest)?;Ok(())
}
pub fn backup(profile:Profile,bytes:u64,sha:&str,recipient:&str,dest:&Path,rate:Option<u64>)->Result<Value>{
    if bytes==0||bytes>MAX{return Err("Invalid HTTPS object size".into())}
    let sha=backup_digest(sha)?;private_new_target(dest)?;
    let limits=ExecutionLimits{max_transfer_bytes_per_sec:rate,..Default::default()};limits.check_host()?;
    let reader=ThrottledReader::new(profile.get(bytes)?.into_reader(),limits)?;
    let (cipher_bytes,cipher_sha)=encrypt_reader(reader,bytes,&sha,recipient,dest)?;
    Ok(json!({"plugin":"http","direction":"b-in","bytes":bytes,"sha256":sha,"ciphertext_bytes":cipher_bytes,
        "ciphertext_sha256":cipher_sha,"encrypted":true,"plaintext_spool":false,"stage":"preview"}))
}
pub fn recover(profile:Profile,bytes:u64,sha:&str,identity:&Path,dest:&Path,rate:Option<u64>)->Result<Value>{
    if bytes==0||bytes>MAX{return Err("Invalid HTTPS ciphertext size".into())}
    let sha=backup_digest(sha)?;private_new_target(dest)?;
    let limits=ExecutionLimits{max_transfer_bytes_per_sec:rate,..Default::default()};limits.check_host()?;
    let reader=ThrottledReader::new(profile.get(bytes)?.into_reader(),limits)?;
    recover_reader(reader,bytes,&sha,identity,dest)?;
    Ok(json!({"plugin":"http","direction":"r-in","ciphertext_bytes":bytes,"ciphertext_sha256":sha,
        "age_authenticated":true,"create_only":true,"stage":"preview"}))
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn http_identity_guards(){
        for u in ["http://localhost/a","https://u:p@localhost/a","https://localhost/a?token=x","https://localhost/a#x","https://localhost/"]{
            assert!(Profile{url:u.into(),etag:None,token_file:None}.check().is_err());
        }
        assert!(Profile{url:"https://localhost:8443/data".into(),etag:Some("\"abc\"".into()),token_file:None}.check().is_ok());
        let hash=hex::encode(Sha256::digest(b"abc"));
        assert!(pinned_copy(&b"abc"[..],std::io::sink(),3,&hash).is_ok());
        assert!(pinned_copy(&b"abcd"[..],std::io::sink(),3,&hash).is_err());
        assert!(pinned_copy(&b"ab"[..],std::io::sink(),3,&hash).is_err());
    }
}
