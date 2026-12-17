//! Native bounded Alfresco document create-only R-Out candidate.
use crate::execution_policy::{ExecutionLimits,ThrottledReader};
use base64::Engine as _;
use serde::Deserialize;
use serde_json::{json,Value};
use sha2::{Digest,Sha256};
use rand::RngCore;
use std::{io::{Read,Cursor},path::Path,time::Duration};
use zeroize::Zeroizing;
use multi_backup_core::plugin_diagnostics::{self as diag,Phase};
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config{pub origin:String,pub username:String}
impl Config{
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
pub fn restore_scoped(c:Config,archive:&Path,identity:&Path,bytes:u64,sha:&str,parent:&str,name:&str,confirm:&str,rate:Option<u64>,password:&str)->Result<Value>{
    restore_impl(c,archive,identity,bytes,sha,parent,name,confirm,rate,password)
}
fn restore_impl(c:Config,archive:&Path,identity:&Path,bytes:u64,sha:&str,parent:&str,name:&str,confirm:&str,rate:Option<u64>,password:&str)->Result<Value>{
    c.check()?;
    if !uuid(parent)||!safe_name(name)||confirm!=format!("NEW-ALFRESCO:{}:{}:{}:{}",c.origin,c.username,parent,name){
        return Err("Explicit exact Alfresco origin/account/parent UUID/new document confirmation required".into());
    }
    let limits=ExecutionLimits{max_transfer_bytes_per_sec:rate,..Default::default()};limits.check_host()?;
    let data=crate::cloud_drive::decrypt_pinned_raw(archive,identity,bytes,sha)?;
    publish(c,parent,name,data.as_slice(),sha,&limits,"r-out",password)
}
fn connect(c:&Config,password:&str)->Result<(ureq::Agent,Zeroizing<String>)>{
    c.check()?;
    let pass=Zeroizing::new(password.to_owned());
    if pass.is_empty()||pass.len()>4096||pass.bytes().any(|b|b.is_ascii_control()){return Err("Invalid Alfresco credentials".into())}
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
    Ok((agent,auth))
}
const BASE:&str="/alfresco/api/-default-/public/alfresco/versions/1/nodes";
// An explicit full-byte Range is supported by Alfresco's native content API.
 // Accept only 200 with no Content-Range, or 206 describing the ENTIRE object.
 // Exact byte count and independent SHA256 remain mandatory on every read.
fn content_headers(status:u16,range:Option<&str>,encoding:Option<&str>,length:Option<&str>,bytes:u64)->Result<()>{
    if bytes==0||encoding.is_some_and(|s|!s.eq_ignore_ascii_case("identity"))||
        length.is_some_and(|s|s.parse::<u64>().ok()!=Some(bytes)){
        return Err("Alfresco response coding or length mismatch".into());
    }
    let full=format!("bytes 0-{}/{bytes}",bytes-1);
    if !((status==200&&range.is_none())||(status==206&&range==Some(full.as_str()))){
        return Err("Alfresco response is not a complete object".into());
    }
    Ok(())
}
fn exact_content(req:ureq::Request,bytes:u64)->Result<ureq::Response>{
    use multi_backup_core::plugin_diagnostics::Outcome;
    if bytes==0{return Err("Empty content is outside candidate scope".into());}
    let result=req.set("Connection","close").set("Accept-Encoding","identity")
        .set("Range",&format!("bytes=0-{}",bytes-1)).call();
    let r=match result{
        Ok(r)=>r,
        Err(ureq::Error::Status(code,_))=>{diag::record_http(Phase::RequestGet,Outcome::Failed,"alfresco",Some(code),0);return Err("Alfresco content HTTP error".into());},
        Err(_)=>{diag::record_http(Phase::RequestGet,Outcome::Failed,"alfresco",None,0);return Err("Alfresco content transport failed".into());}
    };
    diag::record_http(Phase::RequestGet,Outcome::Success,"alfresco",Some(r.status()),0);
    diag::observe(Phase::Verify,Some("alfresco"),||content_headers(r.status(),r.header("Content-Range"),
        r.header("Content-Encoding"),r.header("Content-Length"),bytes))?;
    Ok(r)
}
fn publish(c:Config,parent:&str,name:&str,data:&[u8],sha:&str,limits:&ExecutionLimits,direction:&str,password:&str)->Result<Value>{
    let (agent,auth)=connect(&c,password)?;
    let req=|method:&str,path:&str|agent.request(method,&format!("{}{}",c.origin,path)).set("Authorization",auth.as_str());
    let base=BASE;let bytes=data.len() as u64;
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
    body.extend_from_slice(data);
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
    let r=exact_content(req("GET",&format!("{base}/{id}/content")),bytes)?;
    let mut reader=ThrottledReader::new(r.into_reader(),limits.clone())?;
    let mut hash=Sha256::new();let mut buf=Zeroizing::new([0u8;65536]);let mut n=0u64;
    loop{let count=reader.read(&mut buf[..])?;if count==0{break;}
        n=n.checked_add(count as u64).ok_or("Alfresco length overflow")?;
        if n>bytes{return Err("Alfresco readback exceeds expected bytes".into())}hash.update(&buf[..count]);}
    let actual=hex::encode(hash.finalize());
    if n!=bytes||!actual.eq_ignore_ascii_case(sha){return Err("Independent Alfresco content mismatch; inspect node".into())}
    Ok(json!({"plugin":"alfresco","direction":direction,"node_id":id,"parent_id":parent,"name":name,
        "bytes":n,"sha256":actual,"create_only":true,"independent_remote_readback":true,
        "plaintext_spool":false,"repository_product_verified":true}))
}
fn verify_node(before:&Value,after:&Value,node:&str,parent:&str,bytes:u64)->Result<()>{
    for e in [before,after]{
        if e["id"].as_str()!=Some(node)||e["parentId"].as_str()!=Some(parent)||e["isFile"].as_bool()!=Some(true)||
           e["modifiedAt"].as_str().is_none_or(|s|s.is_empty())||
           e["content"]["sizeInBytes"].as_u64()!=Some(bytes){
            return Err("Alfresco node identity or content size differs".into());
        }
    }
    if before["modifiedAt"]!=after["modifiedAt"]||before["content"]!=after["content"]{
        return Err("Alfresco node changed during read".into());
    }
    Ok(())
}
fn read_pinned(c:&Config,node:&str,parent:&str,bytes:u64,sha:&str,limits:&ExecutionLimits,cap:u64,password:&str)->Result<Zeroizing<Vec<u8>>>{
    if !uuid(node)||!uuid(parent)||bytes==0||bytes>cap{return Err("Invalid pinned Alfresco document identity or size".into())}
    let expected=crate::cloud_drive::backup_digest(sha)?;
    let (agent,auth)=diag::observe(Phase::Authorization,Some("alfresco"),||connect(c,password))?;
    let get=|path:&str|agent.get(&format!("{}{}",c.origin,path)).set("Authorization",auth.as_str());
    let meta=diag::observe(Phase::RequestHead,Some("alfresco"),||json_response(get(&format!("{BASE}/{node}")).call().map_err(|_|"Alfresco source metadata refused")?))?;
    let e=&meta["entry"];
    diag::observe(Phase::Verify,Some("alfresco"),||verify_node(e,e,node,parent,bytes))?;
    // Use fixed 64 KiB reads and exact digest/length validation. A new
    // connection per content GET avoids stale HTTP connection reuse. No
    // partial, compressed or redirected response is accepted.
    let content=||exact_content(get(&format!("{BASE}/{node}/content")),bytes);
    let r=diag::observe(Phase::RequestGet,Some("alfresco"),content)?;
    let mut data=Zeroizing::new(Vec::with_capacity(bytes as usize));
    diag::observe(Phase::Integrity,Some("alfresco"),||
        multi_backup_core::https_object::pinned_copy(ThrottledReader::new(r.into_reader(),limits.clone())?,&mut *data,bytes,&expected))?;
    let after=diag::observe(Phase::RequestHead,Some("alfresco"),||json_response(get(&format!("{BASE}/{node}")).call().map_err(|_|"Alfresco postread metadata refused")?))?;
    diag::observe(Phase::Verify,Some("alfresco"),||verify_node(e,&after["entry"],node,parent,bytes))?;
    // Verify a fresh independent content GET, then metadata again. Never
    // publish bytes from a source that changed during either transfer.
    let r=diag::observe(Phase::RequestGet,Some("alfresco"),content)?;
    diag::observe(Phase::Integrity,Some("alfresco"),||
        multi_backup_core::https_object::pinned_copy(ThrottledReader::new(r.into_reader(),limits.clone())?,std::io::sink(),bytes,&expected))?;
    let last=diag::observe(Phase::RequestHead,Some("alfresco"),||json_response(get(&format!("{BASE}/{node}")).call().map_err(|_|"Alfresco final metadata refused")?))?;
    diag::observe(Phase::Verify,Some("alfresco"),||verify_node(e,&last["entry"],node,parent,bytes))?;
    Ok(data)
}
pub fn backup_scoped(c:Config,node:&str,parent:&str,bytes:u64,sha:&str,recipient:&str,dest:&Path,rate:Option<u64>,password:&str)->Result<Value>{
    backup_impl(c,node,parent,bytes,sha,recipient,dest,rate,password)
}
fn backup_impl(c:Config,node:&str,parent:&str,bytes:u64,sha:&str,recipient:&str,dest:&Path,rate:Option<u64>,password:&str)->Result<Value>{
    use std::{io::Write,process::{Command,Stdio}};
    use crate::cloud_drive::{private_new_target,create_private_cipher,private_cipher};
    if !multi_backup_core::age_format::recipient_with_legacy(recipient,recipient.starts_with("age1")&&recipient.len()<=160&&recipient.bytes().all(|b|b.is_ascii_alphanumeric())){
        return Err("Expected public age recipient".into())
    }
    let dir=private_new_target(dest)?;
    let limits=ExecutionLimits{max_transfer_bytes_per_sec:rate,..Default::default()};limits.check_host()?;
    let data=diag::observe(Phase::Transfer,Some("alfresco"),||read_pinned(&c,node,parent,bytes,sha,&limits,8*1024*1024,password))?;
    let work=tempfile::tempdir_in(dir)?;let path=work.path().join("sealed.age");
    let file=create_private_cipher(&path)?;
    let mut child=Command::new("age").args(["-r",recipient]).stdin(Stdio::piped())
        .stdout(Stdio::from(file.try_clone()?)).stderr(Stdio::null()).spawn()?;
    let written=child.stdin.take().ok_or("Missing age input")?.write_all(data.as_slice());
    if written.is_err(){let _=child.kill();}
    diag::observe(Phase::Integrity,Some("alfresco"),||->Result<()>{
        let status=child.wait()?;written?;
        if !status.success(){return Err("Alfresco age encryption failed".into())}Ok(())
    })?;
    file.sync_all()?;drop(file);
    let mut reader=private_cipher(&path)?;
    let mut hash=Sha256::new();let mut buf=Zeroizing::new([0u8;65536]);let mut cipher_bytes=0u64;
    loop{let n=reader.read(&mut buf[..])?;if n==0{break;}
        cipher_bytes=cipher_bytes.checked_add(n as u64).ok_or("Alfresco ciphertext size overflow")?;
        if cipher_bytes>16*1024*1024{return Err("Alfresco ciphertext exceeds limit".into());}
        hash.update(&buf[..n]);}
    let cipher_sha=hex::encode(hash.finalize());
    std::fs::hard_link(&path,dest)?;
    Ok(json!({"plugin":"alfresco","direction":"b-in","node_id":node,"parent_id":parent,
       "source_bytes":bytes,"source_sha256":sha.to_ascii_lowercase(),"ciphertext_bytes":cipher_bytes,
       "ciphertext_sha256":cipher_sha,"encrypted":true,"plaintext_spool":false,"destination":dest}))
}
pub fn upload_scoped(c:Config,archive:&Path,identity:&Path,bytes:u64,sha:&str,parent:&str,name:&str,confirm:&str,rate:Option<u64>,password:&str)->Result<Value>{
    upload_impl(c,archive,identity,bytes,sha,parent,name,confirm,rate,password)
}
fn upload_impl(c:Config,archive:&Path,identity:&Path,bytes:u64,sha:&str,parent:&str,name:&str,confirm:&str,rate:Option<u64>,password:&str)->Result<Value>{
    use std::io::Write;
    use crate::cloud_drive::{private_cipher,create_private_cipher,auth_age,backup_digest};
    if !uuid(parent)||!name.starts_with("archive-")||!name.ends_with(".age")||name.len()>150||name.contains("..")||
        !name.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'.'|b'-'|b'_'))||
        confirm!=format!("NEW-ALFRESCO-ARCHIVE:{}:{}:{}:{}",c.origin,c.username,parent,name)||
        archive.extension().and_then(|v|v.to_str())!=Some("age")||bytes==0||bytes>16*1024*1024{
        return Err("Invalid Alfresco ciphertext target, confirmation or length".into())
    }
    let limits=ExecutionLimits{max_transfer_bytes_per_sec:rate,..Default::default()};limits.check_host()?;
    let mut data=Zeroizing::new(Vec::with_capacity(bytes as usize));
    private_cipher(archive)?.take(bytes+1).read_to_end(&mut data)?;
    if data.len() as u64!=bytes||hex::encode(Sha256::digest(data.as_slice()))!=backup_digest(sha)?{
        return Err("Alfresco ciphertext size/SHA256 mismatch".into())
    }
    let work=tempfile::tempdir()?;let path=work.path().join("verified.age");
    let mut file=create_private_cipher(&path)?;file.write_all(data.as_slice())?;file.sync_all()?;drop(file);
    auth_age(&path,identity)?;
    let mut result=publish(c,parent,name,data.as_slice(),sha,&limits,"b-out",password)?;
    result["encrypted"]=json!(true);Ok(result)
}
pub fn recover_scoped(c:Config,node:&str,parent:&str,identity:&Path,bytes:u64,sha:&str,dest:&Path,rate:Option<u64>,password:&str)->Result<Value>{
    recover_impl(c,node,parent,identity,bytes,sha,dest,rate,password)
}
fn recover_impl(c:Config,node:&str,parent:&str,identity:&Path,bytes:u64,sha:&str,dest:&Path,rate:Option<u64>,password:&str)->Result<Value>{
    use std::io::Write;
    use crate::cloud_drive::{private_new_target,create_private_cipher,auth_age};
    let dir=private_new_target(dest)?;
    let limits=ExecutionLimits{max_transfer_bytes_per_sec:rate,..Default::default()};limits.check_host()?;
    let data=read_pinned(&c,node,parent,bytes,sha,&limits,16*1024*1024,password)?;
    let work=tempfile::tempdir_in(dir)?;let path=work.path().join("verified.age");
    let mut file=create_private_cipher(&path)?;file.write_all(data.as_slice())?;file.sync_all()?;drop(file);
    auth_age(&path,identity)?;std::fs::hard_link(&path,dest)?;
    Ok(json!({"plugin":"alfresco","direction":"r-in","node_id":node,"parent_id":parent,
       "ciphertext_bytes":bytes,"ciphertext_sha256":sha.to_ascii_lowercase(),"age_authenticated":true,
       "destination":dest,"plaintext_spool":false}))
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn only_complete_unencoded_content_is_accepted(){
        assert!(content_headers(200,None,None,Some("3"),3).is_ok());
        assert!(content_headers(206,Some("bytes 0-2/3"),Some("identity"),Some("3"),3).is_ok());
        for (status,range,encoding,length) in [(206,Some("bytes 0-1/3"),None,Some("2")),
            (206,Some("bytes 1-3/4"),None,Some("3")),(206,None,None,Some("3")),
            (200,Some("bytes 0-2/3"),None,Some("3")),(200,None,Some("gzip"),Some("3")),
            (200,None,None,Some("2")),(302,None,None,None)]{
            assert!(content_headers(status,range,encoding,length,3).is_err());
        }
    }
    #[test]fn metadata_requires_exact_size_and_stable_version(){
        let n="01234567-89ab-cdef-0123-456789abcdef";
        let p="01234567-89ab-cdef-0123-456789abcded";
        let e=json!({"id":n,"parentId":p,"isFile":true,"modifiedAt":"2026-01-01T00:00:00Z","content":{"sizeInBytes":3,"mimeType":"application/octet-stream"}});
        assert!(verify_node(&e,&e,n,p,3).is_ok());
        assert!(verify_node(&e,&e,n,p,4).is_err());
        let mut changed=e.clone();changed["modifiedAt"]=json!("2026-01-02T00:00:00Z");
        assert!(verify_node(&e,&changed,n,p,3).is_err());
        changed=e.clone();changed["content"]["sizeInBytes"]=json!(4);
        assert!(verify_node(&e,&changed,n,p,3).is_err());
    }
    #[test]fn narrow_target(){
        assert!(uuid("01234567-89ab-cdef-0123-456789abcdef"));
        assert!(!uuid("../01234567-89ab-cdef-0123-456789ab"));
        assert!(safe_name("restored-one.bin"));assert!(!safe_name("../restored-one"));
        assert!(!safe_name("restored-../one"));assert!(!safe_name("restored-"));
        assert!(Config{origin:"https://localhost:19122".into(),username:"ci".into()}.check().is_ok());
        assert!(Config{origin:"http://localhost:19122".into(),username:"ci".into()}.check().is_err());
    }
}
