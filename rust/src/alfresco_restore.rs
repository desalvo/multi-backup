//! Native bounded Alfresco document create-only R-Out candidate.
use crate::execution_policy::{ExecutionLimits,ThrottledReader};
use base64::Engine as _;
use serde::Deserialize;
use serde_json::{json,Value};
use sha2::{Digest,Sha256};
use rand::RngCore;
use std::{io::{Read,Cursor},path::Path,time::Duration};
use zeroize::Zeroizing;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config{pub origin:String,pub username:String}
impl Config{
    pub fn load(path:&Path)->Result<Self>{
        let raw=Zeroizing::new(crate::protected_config::read_owner_only(path,16384)?);
        let c:Self=serde_json::from_slice(&raw)?;
        c.check()?;Ok(c)
    }
    fn check(&self)->Result<()>{
        let u=url::Url::parse(&self.origin)?;
        if u.scheme()!="https"||u.host_str().is_none()||u.path()!="/"||
           !u.username().is_empty()||u.password().is_some()||u.query().is_some()||u.fragment().is_some()||
           self.origin!=u.as_str().trim_end_matches('/')||
           self.username.is_empty()||self.username.len()>128||
           !self.username.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'.'|b'-'|b'_'|b'@')){
            return Err("Bare canonical HTTPS origin without trailing slash and safe username required".into());
        }Ok(())
    }
}
fn uuid(s:&str)->bool{
    s.len()==36&&s.bytes().enumerate().all(|(i,b)|if [8,13,18,23].contains(&i){b==b'-'}else{b.is_ascii_hexdigit()})
}
fn safe_name(s:&str)->bool{
    s.starts_with("restored-")&&s.len()>9&&s.len()<=150&&!s.contains("..")&&
    s.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'.'|b'-'|b'_'))
}
fn json_response(r:ureq::Response)->Result<Value>{
    let mut raw=Vec::new();r.into_reader().take(262145).read_to_end(&mut raw)?;
    if raw.len()>262144{return Err("Alfresco metadata response exceeds bound".into())}
    Ok(serde_json::from_slice(&raw)?)
}
pub fn restore(c:Config,archive:&Path,identity:&Path,bytes:u64,sha:&str,parent:&str,name:&str,confirm:&str,rate:Option<u64>)->Result<Value>{
    c.check()?;
    if !uuid(parent)||!safe_name(name)||confirm!=format!("NEW-ALFRESCO:{}:{}:{}:{}",c.origin,c.username,parent,name){
        return Err("Explicit exact Alfresco origin/account/parent UUID/new document confirmation required".into());
    }
    let limits=ExecutionLimits{max_transfer_bytes_per_sec:rate,..Default::default()};limits.check_host()?;
    let data=crate::cloud_drive::decrypt_pinned_raw(archive,identity,bytes,sha)?;
    let pass=Zeroizing::new(std::env::var("MULTI_BACKUP_ALFRESCO_PASSWORD")?);
    if pass.is_empty()||pass.len()>4096||pass.contains('\r')||pass.contains('\n'){return Err("Invalid Alfresco credentials".into())}
    let pair=Zeroizing::new(format!("{}:{}",c.username,pass.as_str()));
    let auth=Zeroizing::new(format!("Basic {}",base64::engine::general_purpose::STANDARD.encode(pair.as_bytes())));
    let agent=crate::http_tls::agent_builder().timeout_connect(Duration::from_secs(20))
        .timeout_read(Duration::from_secs(180)).timeout_write(Duration::from_secs(180)).redirects(0).build();
    let req=|method:&str,path:&str|agent.request(method,&format!("{}{}",c.origin,path)).set("Authorization",auth.as_str());
    let discovery=json_response(req("GET","/alfresco/api/discovery").call().map_err(|_|"Alfresco discovery refused")?)?;
    let repo=&discovery["entry"]["repository"];
    if !matches!(repo["edition"].as_str(),Some("Community")|Some("Enterprise")|Some("community")|Some("enterprise"))||
       !repo["version"]["display"].as_str().is_some_and(|s|!s.is_empty()){
        return Err("Alfresco repository product discovery not verified".into());
    }
    let base="/alfresco/api/-default-/public/alfresco/versions/1/nodes";
    let folder=json_response(req("GET",&format!("{base}/{parent}")).call().map_err(|_|"Alfresco target folder verification failed")?)?;
    if folder["entry"]["id"].as_str()!=Some(parent)||folder["entry"]["isFolder"].as_bool()!=Some(true){
        return Err("Alfresco target is not the pinned folder".into());
    }
    let mut nonce=[0u8;24];rand::thread_rng().fill_bytes(&mut nonce);
    let boundary=format!("mb-{}",hex::encode(nonce));
    if data.windows(boundary.len()).any(|x|x==boundary.as_bytes()){return Err("Multipart boundary collision".into())}
    let mut body=Zeroizing::new(Vec::new());
    for (field,val) in [("name",name),("nodeType","cm:content"),("autoRename","false"),("overwrite","false")]{
        body.extend_from_slice(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{field}\"\r\n\r\n{val}\r\n").as_bytes());
    }
    body.extend_from_slice(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"filedata\"; filename=\"{name}\"\r\nContent-Type: application/octet-stream\r\n\r\n").as_bytes());
    body.extend_from_slice(data.as_slice());
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    let result=req("POST",&format!("{base}/{parent}/children"))
        .set("Content-Type",&format!("multipart/form-data; boundary={boundary}"))
        .set("Content-Length",&body.len().to_string())
        .send(ThrottledReader::new(Cursor::new(body.as_slice()),limits.clone())?);
    let response=match result{
        Ok(r) if r.status()==201=>r,
        Err(ureq::Error::Status(409,_))=>return Err("Alfresco duplicate name refused; no overwrite".into()),
        _=>return Err("Alfresco document create refused or uncertain; inspect target, do not retry blindly".into())
    };
    let created=json_response(response)?;
    let e=&created["entry"];
    let id=e["id"].as_str().filter(|s|uuid(s)).ok_or("Missing new Alfresco node UUID")?;
    if e["parentId"].as_str()!=Some(parent)||e["name"].as_str()!=Some(name)||e["isFile"].as_bool()!=Some(true){
        return Err("Unexpected created Alfresco node; inspect target".into());
    }
    let r=req("GET",&format!("{base}/{id}/content")).call().map_err(|_|"Independent Alfresco content GET failed")?;
    if r.status()!=200{return Err("Alfresco content GET did not return 200".into())}
    let mut reader=ThrottledReader::new(r.into_reader(),limits)?;
    let mut hash=Sha256::new();let mut buf=Zeroizing::new([0u8;65536]);let mut n=0u64;
    loop{let count=reader.read(&mut buf[..])?;if count==0{break;}
        n=n.checked_add(count as u64).ok_or("Alfresco length overflow")?;
        if n>bytes{return Err("Alfresco readback exceeds expected bytes".into())}hash.update(&buf[..count]);}
    let actual=hex::encode(hash.finalize());
    if n!=bytes||!actual.eq_ignore_ascii_case(sha){return Err("Independent Alfresco content mismatch; inspect node".into())}
    Ok(json!({"plugin":"alfresco","direction":"r-out","node_id":id,"parent_id":parent,"name":name,
        "bytes":n,"sha256":actual,"create_only":true,"independent_remote_readback":true,
        "plaintext_spool":false,"repository_product_verified":true}))
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn narrow_target(){
        assert!(uuid("01234567-89ab-cdef-0123-456789abcdef"));
        assert!(!uuid("../01234567-89ab-cdef-0123-456789ab"));
        assert!(safe_name("restored-one.bin"));assert!(!safe_name("../restored-one"));
        assert!(!safe_name("restored-../one"));assert!(!safe_name("restored-"));
        assert!(Config{origin:"https://localhost:19122".into(),username:"ci".into()}.check().is_ok());
        assert!(Config{origin:"http://localhost:19122".into(),username:"ci".into()}.check().is_err());
    }
}
