//! Native Google Drive / Microsoft Graph create-only R-Out candidate.
//! Public provider endpoints only. No fallback to rclone overwrite, no OAuth
//! token in CLI arguments, no credential forwarding to signed upload/download URLs.
use crate::execution_policy::{ExecutionLimits,ThrottledReader};
use rand::RngCore;
use serde::Deserialize;
use serde_json::{json,Value};
use sha2::{Digest,Sha256};
use std::{io::{Read,Cursor},path::{Path,PathBuf},time::Duration};
use zeroize::Zeroizing;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
const GOOGLE:&str="https://www.googleapis.com";
const GRAPH:&str="https://graph.microsoft.com/v1.0";
const MAX:u64=8*1024*1024;
#[derive(Debug,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config{
    pub provider:String,pub principal_id:String,pub parent_id:String,
    #[serde(default)]pub drive_id:Option<String>,
    pub token_file:PathBuf,
}
fn safe_id(s:&str)->bool{
    !s.is_empty()&&s.len()<=256&&!s.contains("..")&&s.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'_'|b'-'|b'!'|b'.'))
}
fn safe_name(s:&str)->bool{
    s.starts_with("restored-")&&s.len()>9&&s.len()<=150&&!s.contains("..")&&!s.ends_with('.')&&
    s.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'_'|b'-'|b'.'))
}
impl Config{
    pub fn load(path:&Path)->Result<Self>{
        let raw=Zeroizing::new(crate::protected_config::read_owner_only(path,16384)?);
        let c:Self=serde_json::from_slice(&raw)?;c.check()?;Ok(c)
    }
    fn check(&self)->Result<()>{
        if !matches!(self.provider.as_str(),"google-drive"|"onedrive")||
            !safe_id(&self.principal_id)||!safe_id(&self.parent_id)||self.parent_id=="root"||
            !self.token_file.is_absolute()||
            (self.provider=="google-drive"&&self.drive_id.is_some())||
            (self.provider=="onedrive"&&!self.drive_id.as_deref().is_some_and(safe_id)){
            return Err("Invalid explicit cloud provider/account/drive/folder/private token file".into())
        }
        Ok(())
    }
    fn confirmation(&self,name:&str,id:Option<&str>)->String{
        format!("NEW-CLOUD:{}:{}:{}:{}:{}:{}",self.provider,self.principal_id,
            self.drive_id.as_deref().unwrap_or("-"),self.parent_id,name,id.unwrap_or("-"))
    }
}
fn json_response(r:ureq::Response)->Result<Value>{
    let mut raw=Zeroizing::new(Vec::new());
    r.into_reader().take(1_048_577).read_to_end(&mut raw)?;
    if raw.len()>1_048_576{return Err("Cloud metadata exceeds response bound".into())}
    Ok(serde_json::from_slice(&raw)?)
}
struct Client{agent:ureq::Agent,auth:Zeroizing<String>}
impl Client{
    fn connect(c:&Config)->Result<Self>{
        c.check()?;
        let raw=Zeroizing::new(crate::protected_config::read_owner_only(&c.token_file,16384)?);
        let token=std::str::from_utf8(&raw)?.trim();
        if token.len()<16||token.len()>16000||!token.bytes().all(|b|b.is_ascii_graphic()){
            return Err("Expected private short-lived OAuth access token".into())
        }
        Ok(Self{agent:crate::http_tls::agent_builder().timeout_connect(Duration::from_secs(20))
            .timeout_read(Duration::from_secs(180)).timeout_write(Duration::from_secs(180)).redirects(0).build(),
            auth:Zeroizing::new(format!("Bearer {token}"))})
    }
    fn google(&self,method:&str,path:&str)->ureq::Request{
        self.agent.request(method,&format!("{GOOGLE}{path}")).set("Authorization",self.auth.as_str())
    }
    fn graph(&self,method:&str,path:&str)->ureq::Request{
        self.agent.request(method,&format!("{GRAPH}{path}")).set("Authorization",self.auth.as_str())
    }
    fn verify_target(&self,c:&Config)->Result<()>{
        if c.provider=="google-drive"{
            let me=json_response(self.google("GET","/drive/v3/about?fields=user(permissionId)").call().map_err(|_|"Google account verification failed")?)?;
            if me["user"]["permissionId"].as_str()!=Some(c.principal_id.as_str()){
                return Err("Google account permissionId does not match target profile".into())
            }
            let folder=json_response(self.google("GET",&format!("/drive/v3/files/{}?fields=id,mimeType,trashed,capabilities(canAddChildren)&supportsAllDrives=true",c.parent_id)).call().map_err(|_|"Google folder verification failed")?)?;
            if folder["id"].as_str()!=Some(c.parent_id.as_str())||folder["mimeType"].as_str()!=Some("application/vnd.google-apps.folder")||
                folder["trashed"].as_bool()!=Some(false)||folder["capabilities"]["canAddChildren"].as_bool()!=Some(true){
                return Err("Google target is not the exact writable non-trashed folder".into())
            }
        }else{
            let me=json_response(self.graph("GET","/me?$select=id").call().map_err(|_|"Graph delegated account verification failed")?)?;
            if me["id"].as_str()!=Some(c.principal_id.as_str()){return Err("Graph account identity mismatch".into())}
            let drive=c.drive_id.as_deref().ok_or("Missing drive ID")?;
            let actual=json_response(self.graph("GET",&format!("/drives/{drive}?$select=id")).call().map_err(|_|"Graph drive verification failed")?)?;
            if actual["id"].as_str()!=Some(drive){return Err("Graph drive identity mismatch".into())}
            let folder=json_response(self.graph("GET",&format!("/drives/{drive}/items/{}?$select=id,folder,parentReference",c.parent_id)).call().map_err(|_|"Graph folder verification failed")?)?;
            if folder["id"].as_str()!=Some(c.parent_id.as_str())||!folder["folder"].is_object(){
                return Err("Graph target is not the exact folder in the selected drive".into())
            }
        }
        Ok(())
    }
}
// The Graph response may provide a preauthorized URL. Do not send the OAuth
// header, accept redirects or allow arbitrary/custom hosts, userinfo or ports.
// Only public-cloud Microsoft owned suffixes; national clouds not qualified.
fn signed_microsoft_url(s:&str)->Result<url::Url>{
    if s.len()>16384{return Err("Oversized signed Graph URL".into())}
    let u=url::Url::parse(s).map_err(|_|"Malformed signed Graph URL")?;
    let host=u.host_str().ok_or("Missing signed Graph host")?;
    if u.scheme()!="https"||u.port_or_known_default()!=Some(443)||!u.username().is_empty()||
        u.password().is_some()||u.fragment().is_some()||
        ![".1drv.com",".sharepoint.com",".onedrive.com"].iter().any(|suffix|host.ends_with(suffix)&&host.len()>suffix.len()){
        return Err("Unapproved signed Graph HTTPS endpoint".into())
    }
    Ok(u)
}
fn verify_content(r:ureq::Response,bytes:u64,expected:&str,limits:&ExecutionLimits)->Result<()>{
    if r.status()!=200||r.header("Content-Encoding").is_some_and(|s|!s.eq_ignore_ascii_case("identity")){
        return Err("Expected independent complete unencoded cloud content".into())
    }
    let mut reader=ThrottledReader::new(r.into_reader(),limits.clone())?;
    let mut buf=Zeroizing::new([0u8;65536]);let mut n=0u64;let mut h=Sha256::new();
    loop{
        let k=reader.read(&mut buf[..])?;if k==0{break;}
        n=n.checked_add(k as u64).ok_or("Cloud readback overflow")?;
        if n>bytes{return Err("Cloud readback exceeds independent length".into())}
        h.update(&buf[..k]);
    }
    if n!=bytes||hex::encode(h.finalize())!=expected{return Err("Cloud readback length/SHA256 mismatch".into())}
    Ok(())
}
pub fn reserve_google_id(c:Config,confirm:&str)->Result<Value>{
    if c.provider!="google-drive"||confirm!=format!("RESERVE-GOOGLE-ID:{}:{}",c.principal_id,c.parent_id){
        return Err("Exact Google account/folder reservation confirmation required".into())
    }
    let client=Client::connect(&c)?;client.verify_target(&c)?;
    let v=json_response(client.google("GET","/drive/v3/files/generateIds?count=1&space=drive&type=files").call().map_err(|_|"Google ID allocation failed")?)?;
    let ids=v["ids"].as_array().filter(|a|a.len()==1).ok_or("Expected exactly one generated ID")?;
    let id=ids[0].as_str().filter(|s|safe_id(s)).ok_or("Invalid generated Google ID")?;
    Ok(json!({"provider":"google-drive","principal_id":c.principal_id,"parent_id":c.parent_id,"new_id":id,"created_file":false}))
}
fn google_restore(client:&Client,c:&Config,id:&str,name:&str,data:&[u8],expected:&str,limits:&ExecutionLimits)->Result<String>{
    // Drive names are NOT unique; the independently reserved ID, not the
    // display name, is the create-only identity. Never PATCH an existing ID.
    let uri=format!("/drive/v3/files/{id}?fields=id&supportsAllDrives=true");
    match client.google("GET",&uri).call(){
        Err(ureq::Error::Status(404,_))=>{},
        _=>return Err("Google reserved ID not proven absent".into()),
    }
    let mut nonce=[0u8;24];rand::thread_rng().fill_bytes(&mut nonce);
    let boundary=format!("mb-{}",hex::encode(nonce));
    if data.windows(boundary.len()).any(|x|x==boundary.as_bytes()){return Err("Multipart boundary collision".into())}
    let metadata=json!({"id":id,"name":name,"mimeType":"application/octet-stream","parents":[c.parent_id]});
    let mut body=Zeroizing::new(Vec::new());
    body.extend_from_slice(format!("--{boundary}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{metadata}\r\n--{boundary}\r\nContent-Type: application/octet-stream\r\n\r\n").as_bytes());
    body.extend_from_slice(data);body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    let r=client.google("POST","/upload/drive/v3/files?uploadType=multipart&fields=id,name,parents,size,trashed,mimeType&supportsAllDrives=true&ignoreDefaultVisibility=true")
        .set("Content-Type",&format!("multipart/related; boundary={boundary}")).set("Content-Length",&body.len().to_string())
        .send(ThrottledReader::new(Cursor::new(body.as_slice()),limits.clone())?);
    let result=match r{
        Ok(r) if matches!(r.status(),200|201)=>json_response(r)?,
        Err(ureq::Error::Status(409,_))=>return Err("Google reserved ID already created; no overwrite".into()),
        _=>return Err("Google create rejected or uncertain; inspect reserved ID before retry".into())
    };
    if result["id"].as_str()!=Some(id)||result["name"].as_str()!=Some(name)||
        result["parents"].as_array().is_none_or(|a|a.len()!=1||a[0].as_str()!=Some(c.parent_id.as_str()))||
        result["size"].as_str().and_then(|s|s.parse::<u64>().ok())!=Some(data.len() as u64)||
        result["trashed"].as_bool()!=Some(false){
        return Err("Google created object metadata differs; inspect exact reserved ID".into())
    }
    let r=client.google("GET",&format!("/drive/v3/files/{id}?alt=media&supportsAllDrives=true"))
        .set("Accept-Encoding","identity").call().map_err(|_|"Independent Google readback failed")?;
    verify_content(r,data.len() as u64,expected,limits)?;
    Ok(id.into())
}
fn graph_restore(client:&Client,c:&Config,name:&str,data:&[u8],expected:&str,limits:&ExecutionLimits)->Result<String>{
    let drive=c.drive_id.as_deref().ok_or("Missing Graph drive ID")?;
    let path=format!("/drives/{drive}/items/{}:/{name}",c.parent_id);
    match client.graph("GET",&path).call(){
        Err(ureq::Error::Status(404,_))=>{},
        _=>return Err("Graph target not proven absent".into()),
    }
    let session=client.graph("POST",&format!("{path}:/createUploadSession")).send_json(json!({
        "item":{"@microsoft.graph.conflictBehavior":"fail","name":name}}))
        .map_err(|_|"Graph conflict-fail upload session refused or uncertain")?;
    if session.status()!=200{return Err("Graph upload session was not confirmed".into())}
    let meta=json_response(session)?;
    let upload=signed_microsoft_url(meta["uploadUrl"].as_str().ok_or("Missing Graph upload URL")?)?;
    // One bounded final fragment. The upload URL itself is a bearer secret;
    // never print it, use a redirect, or attach Graph Authorization.
    let bytes=data.len() as u64;
    let r=client.agent.put(upload.as_str()).set("Content-Type","application/octet-stream")
        .set("Content-Length",&bytes.to_string()).set("Content-Range",&format!("bytes 0-{}/{bytes}",bytes-1))
        .send(ThrottledReader::new(Cursor::new(data),limits.clone())?);
    let created=match r{
        Ok(r) if r.status()==201=>json_response(r)?,
        Err(ureq::Error::Status(409|412,_))=>return Err("Graph competing name refused; no overwrite".into()),
        _=>return Err("Graph create outcome not confirmed; inspect destination before retry".into())
    };
    let id=created["id"].as_str().filter(|s|safe_id(s)).ok_or("Missing newly created Graph item ID")?;
    let item=json_response(client.graph("GET",&format!("/drives/{drive}/items/{id}?$select=id,name,size,parentReference,file,@microsoft.graph.downloadUrl")).call().map_err(|_|"Independent Graph metadata failed")?)?;
    if item["id"].as_str()!=Some(id)||item["name"].as_str()!=Some(name)||item["size"].as_u64()!=Some(bytes)||
        item["parentReference"]["id"].as_str()!=Some(c.parent_id.as_str())||
        item["parentReference"]["driveId"].as_str()!=Some(drive)||!item["file"].is_object(){
        return Err("Graph new item identity or size mismatch; inspect target".into())
    }
    let download=signed_microsoft_url(item["@microsoft.graph.downloadUrl"].as_str().ok_or("Missing Graph download URL")?)?;
    let r=client.agent.get(download.as_str()).set("Accept-Encoding","identity").call().map_err(|_|"Independent Graph signed content readback failed")?;
    verify_content(r,bytes,expected,limits)?;
    Ok(id.into())
}
pub fn restore(c:Config,archive:&Path,identity:&Path,bytes:u64,sha:&str,name:&str,new_id:Option<&str>,confirm:&str,rate:Option<u64>)->Result<Value>{
    c.check()?;
    if !safe_name(name)||bytes==0||bytes>MAX||
        (c.provider=="google-drive"&&!new_id.is_some_and(safe_id))||
        (c.provider=="onedrive"&&new_id.is_some())||confirm!=c.confirmation(name,new_id){
        return Err("Exact cloud account/drive/folder/new-object confirmation required".into())
    }
    let expected=crate::cloud_drive::backup_digest(sha)?;
    let limits=ExecutionLimits{max_transfer_bytes_per_sec:rate,..Default::default()};limits.check_host()?;
    let data=crate::cloud_drive::decrypt_pinned_raw(archive,identity,bytes,&expected)?;
    let client=Client::connect(&c)?;client.verify_target(&c)?;
    let id=if c.provider=="google-drive"{
        google_restore(&client,&c,new_id.ok_or("Missing reserved Google ID")?,name,data.as_slice(),&expected,&limits)?
    }else{graph_restore(&client,&c,name,data.as_slice(),&expected,&limits)?};
    Ok(json!({"plugin":c.provider,"direction":"r-out","principal_id":c.principal_id,"drive_id":c.drive_id,
        "parent_id":c.parent_id,"new_id":id,"name":name,"bytes":bytes,"sha256":expected,
        "create_only":true,"independent_remote_readback":true,"plaintext_spool":false,
        "unique_name_guarantee":c.provider=="onedrive","stage":"preview"}))
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn safe_cloud_boundaries(){
        assert!(safe_id("b!ABC-123"));assert!(!safe_id("../abc"));assert!(!safe_id("a%2fb"));
        assert!(safe_name("restored-data.bin"));assert!(!safe_name("restored-../data"));assert!(!safe_name("restored-a."));
        assert!(signed_microsoft_url("https://sn3302.up.1drv.com/upload?secret=fixture").is_ok());
        assert!(signed_microsoft_url("https://tenant.sharepoint.com/path?token=fixture").is_ok());
        for v in ["http://a.sharepoint.com/a","https://sharepoint.com.attacker.invalid/a","https://user@a.sharepoint.com/a","https://a.sharepoint.com:8443/a","https://127.0.0.1/a","https://a.1drv.com/a#secret"]{
            assert!(signed_microsoft_url(v).is_err(),"{v}");
        }
        let c=Config{provider:"google-drive".into(),principal_id:"1234".into(),parent_id:"folder-1".into(),drive_id:None,token_file:std::env::temp_dir().join("token")};
        assert_eq!(c.confirmation("restored-a",Some("new-id")),"NEW-CLOUD:google-drive:1234:-:folder-1:restored-a:new-id");
    }
}
