//! Native Google Drive / Microsoft Graph / Dropbox / Box exact-file candidates.
//! Public provider endpoints only. No fallback to rclone overwrite, no OAuth
//! token in CLI arguments, no credential forwarding to signed upload/download URLs.
use multi_backup_core::{execution_policy::{ExecutionLimits,ThrottledReader},task_progress::{ParallelPlan,Phase}};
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
fn numeric(s:&str)->bool{!s.is_empty()&&s.len()<=40&&s.bytes().all(|b|b.is_ascii_digit())}
fn safe_name(s:&str)->bool{
    s.starts_with("restored-")&&s.len()>9&&s.len()<=150&&!s.contains("..")&&!s.ends_with('.')&&
    s.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'_'|b'-'|b'.'))
}
impl Config{
    pub fn load(path:&Path)->Result<Self>{
        let raw=Zeroizing::new(multi_backup_core::protected_config::read_owner_only(path,16384)?);
        let c:Self=serde_json::from_slice(&raw)?;c.check()?;c.module_bound()?;Ok(c)
    }
    fn check(&self)->Result<()>{
        if !matches!(self.provider.as_str(),"google-drive"|"onedrive"|"dropbox"|"box")||
            !(if self.provider=="dropbox"{self.principal_id.strip_prefix("dbid:").is_some_and(safe_id)&&self.parent_id.strip_prefix("id:").is_some_and(safe_id)}
              else if self.provider=="box"{numeric(&self.principal_id)&&numeric(&self.parent_id)&&self.parent_id!="0"}
              else{safe_id(&self.principal_id)&&safe_id(&self.parent_id)&&self.parent_id!="root"})||
            !self.token_file.is_absolute()||
            (self.provider!="onedrive"&&self.drive_id.is_some())||
            (self.provider=="onedrive"&&!self.drive_id.as_deref().is_some_and(safe_id)){
            return Err("Invalid explicit cloud provider/account/drive/folder/private token file".into())
        }
        Ok(())
    }
    fn module_bound(&self)->Result<()>{
        if self.provider!=crate::PROVIDER{return Err("Cloud provider differs from compiled module identity".into());}Ok(())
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
pub(crate) struct Client{agent:ureq::Agent,auth:Zeroizing<String>}
impl Client{
    pub(crate) fn connect(c:&Config)->Result<Self>{
        c.check()?;c.module_bound()?;
        let raw=Zeroizing::new(multi_backup_core::protected_config::read_owner_only(&c.token_file,16384)?);
        let token=std::str::from_utf8(&raw)?.trim();
        if token.len()<16||token.len()>16000||!token.bytes().all(|b|b.is_ascii_graphic()){
            return Err("Expected private short-lived OAuth access token".into())
        }
        Ok(Self{agent:multi_backup_core::http_tls::agent_builder().timeout_connect(Duration::from_secs(20))
            .timeout_read(Duration::from_secs(180)).timeout_write(Duration::from_secs(180)).redirects(0).build(),
            auth:Zeroizing::new(format!("Bearer {token}"))})
    }
    fn google(&self,method:&str,path:&str)->ureq::Request{
        self.agent.request(method,&format!("{GOOGLE}{path}")).set("Authorization",self.auth.as_str())
    }
    fn graph(&self,method:&str,path:&str)->ureq::Request{
        self.agent.request(method,&format!("{GRAPH}{path}")).set("Authorization",self.auth.as_str())
    }
    fn box_request(&self,method:&str,path:&str)->ureq::Request{
        self.agent.request(method,&format!("https://api.box.com/2.0{path}")).set("Authorization",self.auth.as_str())
    }
    fn dropbox(&self,path:&str)->ureq::Request{
        self.agent.post(&format!("https://api.dropboxapi.com/2/{path}")).set("Authorization",self.auth.as_str())
    }
    fn dropbox_meta(&self,path:&str)->Result<Value>{
        json_response(self.dropbox("files/get_metadata").send_json(json!({"path":path})).map_err(|_|"Dropbox exact metadata refused")?)
    }
    fn dropbox_folder(&self,c:&Config)->Result<String>{
        let folder=self.dropbox_meta(&c.parent_id)?;
        if folder["id"].as_str()!=Some(c.parent_id.as_str())||folder[".tag"]!="folder"{return Err("Dropbox exact folder required".into())}
        let path=folder["path_lower"].as_str().filter(|v|v.starts_with('/')&&!v.ends_with('/')).ok_or("Dropbox folder is not mounted in this namespace")?;
        Ok(path.into())
    }
    fn verify_target(&self,c:&Config)->Result<()>{self.verify_folder(c,true)}
    fn verify_folder(&self,c:&Config,write:bool)->Result<()>{
        if c.provider=="google-drive"{
            let me=json_response(self.google("GET","/drive/v3/about?fields=user(permissionId)").call().map_err(|_|"Google account verification failed")?)?;
            if me["user"]["permissionId"].as_str()!=Some(c.principal_id.as_str()){
                return Err("Google account permissionId does not match target profile".into())
            }
            let folder=json_response(self.google("GET",&format!("/drive/v3/files/{}?fields=id,mimeType,trashed,capabilities(canAddChildren)&supportsAllDrives=true",c.parent_id)).call().map_err(|_|"Google folder verification failed")?)?;
            if folder["id"].as_str()!=Some(c.parent_id.as_str())||folder["mimeType"].as_str()!=Some("application/vnd.google-apps.folder")||
                folder["trashed"].as_bool()!=Some(false)||(write&&folder["capabilities"]["canAddChildren"].as_bool()!=Some(true)){
                return Err("Google target is not the exact writable non-trashed folder".into())
            }
        }else if c.provider=="onedrive"{
            let me=json_response(self.graph("GET","/me?$select=id").call().map_err(|_|"Graph delegated account verification failed")?)?;
            if me["id"].as_str()!=Some(c.principal_id.as_str()){return Err("Graph account identity mismatch".into())}
            let drive=c.drive_id.as_deref().ok_or("Missing drive ID")?;
            let actual=json_response(self.graph("GET",&format!("/drives/{drive}?$select=id")).call().map_err(|_|"Graph drive verification failed")?)?;
            if actual["id"].as_str()!=Some(drive){return Err("Graph drive identity mismatch".into())}
            let folder=json_response(self.graph("GET",&format!("/drives/{drive}/items/{}?$select=id,folder,parentReference",c.parent_id)).call().map_err(|_|"Graph folder verification failed")?)?;
            if folder["id"].as_str()!=Some(c.parent_id.as_str())||!folder["folder"].is_object(){
                return Err("Graph target is not the exact folder in the selected drive".into())
            }
        }else if c.provider=="dropbox"{
            let me=json_response(self.dropbox("users/get_current_account").send_json(Value::Null).map_err(|_|"Dropbox account verification failed")?)?;
            if me["account_id"].as_str()!=Some(c.principal_id.as_str()){return Err("Dropbox account mismatch".into())}
            self.dropbox_folder(c)?;
        }else if c.provider=="box"{
            let me=json_response(self.box_request("GET","/users/me?fields=id").call().map_err(|_|"Box account verification failed")?)?;
            if me["id"].as_str()!=Some(c.principal_id.as_str()){return Err("Box account mismatch".into())}
            let folder=json_response(self.box_request("GET",&format!("/folders/{}?fields=id,type,item_status",c.parent_id)).call().map_err(|_|"Box folder verification failed")?)?;
            if folder["id"].as_str()!=Some(c.parent_id.as_str())||folder["type"]!="folder"||folder["item_status"]!="active"{
                return Err("Box exact active folder required".into());
            }
        }else{return Err("Unsupported cloud provider".into())}
        Ok(())
    }
}
// Recursive Dropbox only: exact account/folder checks use the same fixed
// endpoints and secret-bearing client as the signed exact-object path.
impl Client{
    pub(crate) fn recursive_dropbox_folder(&self,c:&Config)->Result<String>{
        if crate::PROVIDER!="dropbox"||c.provider!="dropbox"{return Err("Dropbox recursive module required".into());}
        self.verify_folder(c,false)?;
        self.dropbox_folder(c)
    }
    pub(crate) fn recursive_dropbox_page(&self,c:&Config,cursor:Option<&str>)->Result<Value>{
        if crate::PROVIDER!="dropbox"||c.provider!="dropbox"{return Err("Dropbox recursive module required".into());}
        let (endpoint,body)=match cursor{
            Some(cur) if !cur.is_empty()&&cur.len()<=16384=>("files/list_folder/continue",json!({"cursor":cur})),
            None=>("files/list_folder",json!({"path":c.parent_id,"recursive":true,"include_deleted":false,"limit":100})),
            _=>return Err("Invalid Dropbox cursor".into()),
        };
        json_response(self.dropbox(endpoint).send_json(body).map_err(|_|"Dropbox listing refused")?)
    }
    pub(crate) fn archive_dropbox_member(&self,c:&Config,id:&str)->Result<()>{
        if crate::PROVIDER!="dropbox"||c.provider!="dropbox"{return Err("Dropbox archive module required".into());}
        self.verify_folder(c,false)?;
        let _=metadata(self,c,id)?;
        Ok(())
    }
    pub(crate) fn archive_dropbox_target(&self,c:&Config)->Result<String>{
        if crate::PROVIDER!="dropbox"||c.provider!="dropbox"{return Err("Dropbox archive module required".into());}
        self.verify_target(c)?;self.dropbox_folder(c)
    }
    pub(crate) fn archive_dropbox_upload_chunk(&self,c:&Config,method:&str,args:&Value,data:&[u8])->Result<Value>{
        if crate::PROVIDER!="dropbox"||c.provider!="dropbox"||!matches!(method,"upload_session/start"|"upload_session/append_v2"|"upload_session/finish")||data.len()>4*1024*1024{
            return Err("Invalid Dropbox bounded upload session operation".into());
        }
        let arg=args.to_string();
        if !arg.is_ascii()||arg.len()>4096{return Err("Invalid Dropbox session argument".into());}
        let response=self.agent.post(&format!("https://content.dropboxapi.com/2/files/{method}"))
            .set("Authorization",self.auth.as_str()).set("Dropbox-API-Arg",&arg)
            .set("Content-Type","application/octet-stream").send_bytes(data)
            .map_err(|_|"Dropbox upload rejected or uncertain; inspect remote target before retry")?;
        if response.status()!=200{return Err("Dropbox upload not confirmed".into());}
        if method=="upload_session/append_v2"{return Ok(Value::Null);}
        json_response(response)
    }
    pub(crate) fn recursive_dropbox_download(&self,c:&Config,id:&str,rev:&str,bytes:u64,hash:&str)->Result<ureq::Response>{
        if crate::PROVIDER!="dropbox"||c.provider!="dropbox"||!file_id(c,id)||!version_token(rev){
            return Err("Invalid exact Dropbox revision".into());
        }
        let r=self.agent.post("https://content.dropboxapi.com/2/files/download").set("Authorization",self.auth.as_str())
            .set("Dropbox-API-Arg",&json!({"path":format!("rev:{rev}")}).to_string())
            .set("Accept-Encoding","identity").call().map_err(|_|"Dropbox pinned revision refused")?;
        let proof:Value=serde_json::from_str(r.header("Dropbox-API-Result").filter(|s|s.len()<=32768).ok_or("Missing Dropbox download proof")?)?;
        if r.status()!=200||r.header("Content-Range").is_some()||r.header("Content-Encoding").is_some_and(|s|!s.eq_ignore_ascii_case("identity"))||
            proof["id"]!=id||proof["rev"]!=rev||proof["size"].as_u64()!=Some(bytes)||proof["content_hash"]!=hash{
            return Err("Dropbox revision/content proof mismatch".into());
        }
        Ok(r)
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
    if r.status()!=200||r.header("Content-Range").is_some()||r.header("Content-Encoding").is_some_and(|s|!s.eq_ignore_ascii_case("identity")){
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
    if crate::PROVIDER!="google-drive"||c.provider!="google-drive"||confirm!=format!("RESERVE-GOOGLE-ID:{}:{}",c.principal_id,c.parent_id){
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
pub fn signed_restore(c:Config,archive:&Path,identity:&Path,bytes:u64,sha:&str,name:&str,new_id:Option<&str>,confirm:&str,rate:Option<u64>)->Result<Value>{
    c.check()?;
    if !safe_name(name)||bytes==0||bytes>MAX||
        (c.provider=="google-drive"&&!new_id.is_some_and(safe_id))||
        (c.provider!="google-drive"&&new_id.is_some())||confirm!=c.confirmation(name,new_id){
        return Err("Exact cloud account/drive/folder/new-object confirmation required".into())
    }
    let expected=multi_backup_core::cloud_drive::backup_digest(sha)?;
    let limits=ExecutionLimits{max_transfer_bytes_per_sec:rate,..Default::default()};limits.check_host()?;
    let data=multi_backup_core::cloud_drive::decrypt_pinned_raw(archive,identity,bytes,&expected)?;
    let client=Client::connect(&c)?;client.verify_target(&c)?;
    let id=create_object(&client,&c,new_id,name,data.as_slice(),&expected,&limits)?;
    let (pin,_)=metadata(&client,&c,&id)?;
    if pin.name!=name||pin.bytes!=bytes{return Err("Cloud created file mismatch".into())}
    let _=read_exact(&client,&c,&id,&pin.version,bytes,&expected,&limits,MAX,Phase::SourceReadback)?;
    Ok(json!({"plugin":c.provider,"direction":"r-out","principal_id":c.principal_id,"drive_id":c.drive_id,
        "parent_id":c.parent_id,"new_id":id,"version":pin.version,"name":name,"bytes":bytes,"sha256":expected,
        "create_only":true,"independent_remote_readback":true,"plaintext_spool":false,
        "unique_name_guarantee":c.provider!="google-drive","stage":"preview"}))
}

/// A version token is opaque and never interpolated into a URL except after
/// the provider-specific validator. Reject controls and oversized headers.
fn version_token(s:&str)->bool{!s.is_empty()&&s.len()<=256&&s.bytes().all(|b|b.is_ascii_graphic())}
fn file_id(c:&Config,id:&str)->bool{
    match c.provider.as_str(){"box"=>numeric(id),"dropbox"=>id.strip_prefix("id:").is_some_and(safe_id),_=>safe_id(id)}
}
#[derive(Clone,PartialEq,Eq)]
struct Pin{version:String,bytes:u64,name:String}
fn metadata(client:&Client,c:&Config,id:&str)->Result<(Pin,Value)>{
    if !file_id(c,id){return Err("Invalid exact file ID".into())}
    let v=match c.provider.as_str(){
        "google-drive"=>json_response(client.google("GET",&format!("/drive/v3/files/{id}?fields=id,name,parents,size,trashed,mimeType,version&supportsAllDrives=true")).call().map_err(|_|"Google exact metadata refused")?)?,
        "onedrive"=>json_response(client.graph("GET",&format!("/drives/{}/items/{id}?$select=id,name,size,parentReference,file,eTag,@microsoft.graph.downloadUrl",c.drive_id.as_deref().ok_or("Missing drive")?)).call().map_err(|_|"Graph exact metadata refused")?)?,
        "dropbox"=>client.dropbox_meta(id)?,
        "box"=>json_response(client.box_request("GET",&format!("/files/{id}?fields=id,type,name,size,parent,file_version,item_status")).call().map_err(|_|"Box exact metadata refused")?)?,
        _=>return Err("Unsupported native cloud provider".into())
    };
    if v["id"].as_str()!=Some(id){return Err("Cloud object ID mismatch".into())}
    let (version,bytes)=match c.provider.as_str(){
        "google-drive"=>{
            if v["trashed"]!=false||v["parents"].as_array().is_none_or(|a|a.len()!=1||a[0].as_str()!=Some(c.parent_id.as_str()))||
               v["mimeType"].as_str().is_none_or(|m|m.starts_with("application/vnd.google-apps.")){
                return Err("Google object must be an ordinary file in the exact folder".into())
            }
            (v["version"].as_str().filter(|s|numeric(s)),v["size"].as_str().and_then(|s|s.parse::<u64>().ok()))
        }
        "onedrive"=>{
            if !v["file"].is_object()||v["parentReference"]["id"].as_str()!=Some(c.parent_id.as_str())||
                v["parentReference"]["driveId"].as_str()!=c.drive_id.as_deref(){return Err("Graph file/parent/drive mismatch".into())}
            (v["eTag"].as_str().filter(|s|version_token(s)),v["size"].as_u64())
        }
        "dropbox"=>{
            let folder=client.dropbox_folder(c)?;
            if v[".tag"]!="file"||v["path_lower"].as_str().and_then(|s|s.rsplit_once('/').map(|(p,_)|p))!=Some(folder.as_str()){
                return Err("Dropbox file is outside the pinned folder".into())
            }
            (v["rev"].as_str().filter(|s|safe_id(s)),v["size"].as_u64())
        }
        "box"=>{
            if v["type"]!="file"||v["item_status"]!="active"||v["parent"]["id"].as_str()!=Some(c.parent_id.as_str()){
                return Err("Box file is outside the pinned active folder".into())
            }
            (v["file_version"]["id"].as_str().filter(|s|numeric(s)),v["size"].as_u64())
        }
        _=>return Err("Unknown cloud provider".into())
    };
    let p=Pin{version:version.ok_or("Missing provider version")?.into(),bytes:bytes.ok_or("Missing exact size")?,
        name:v["name"].as_str().filter(|s|!s.is_empty()&&s.len()<=768&&!s.chars().any(char::is_control)).ok_or("Invalid file name")?.into()};
    Ok((p,v))
}
// Read-only bounded explorer. Never expose an OAuth credential, signed
// download URL, raw provider response or untrusted continuation URL.
// This is a snapshot of the first page of one provisioned folder, not a
// full filesystem or a source of independent content hash authority.
fn browse_entry(c:&Config,v:&Value,dropbox_parent:Option<&str>)->Result<Option<Value>>{
    let id=v["id"].as_str().filter(|s|file_id(c,s)).ok_or("Invalid listed object ID")?;
    let name=v["name"].as_str().filter(|s|!s.is_empty()&&s.len()<=256&&
        !s.contains('/')&&!s.contains('\\')&&!s.chars().any(char::is_control)&&*s!="."&&*s!="..").ok_or("Invalid listed object name")?;
    let (folder,version,bytes)=match c.provider.as_str(){
        "google-drive"=>{
            if v["trashed"]!=false||v["parents"].as_array().is_none_or(|a|a.len()!=1||a[0].as_str()!=Some(c.parent_id.as_str())){
                return Err("Listed Google object outside exact folder".into());
            }
            let mime=v["mimeType"].as_str().ok_or("Missing Google object type")?;
            let folder=mime=="application/vnd.google-apps.folder";
            if !folder&&mime.starts_with("application/vnd.google-apps."){return Ok(None);}
            (folder,v["version"].as_str().filter(|s|numeric(s)),v["size"].as_str().and_then(|s|s.parse::<u64>().ok()))
        }
        "onedrive"=>{
            if v["parentReference"]["id"].as_str()!=Some(c.parent_id.as_str())||
                v["parentReference"]["driveId"].as_str()!=c.drive_id.as_deref(){return Err("Listed Graph object outside exact drive/folder".into());}
            if v.get("remoteItem").is_some()||v.get("package").is_some(){return Ok(None);}
            let folder=v["folder"].is_object();
            if folder==v["file"].is_object(){return Ok(None);}
            (folder,v["eTag"].as_str().filter(|s|version_token(s)),v["size"].as_u64())
        }
        "dropbox"=>{
            if dropbox_parent.is_none()||v["path_lower"].as_str().and_then(|s|s.rsplit_once('/').map(|(p,_)|p))!=dropbox_parent{
                return Err("Listed Dropbox object outside exact folder".into());
            }
            let folder=match v[".tag"].as_str(){Some("folder")=>true,Some("file")=>false,_=>return Ok(None)};
            (folder,v["rev"].as_str().filter(|s|safe_id(s)),v["size"].as_u64())
        }
        "box"=>{
            if v["parent"]["id"].as_str()!=Some(c.parent_id.as_str())||v["item_status"]!="active"{
                return Err("Listed Box object outside exact active folder".into());
            }
            let folder=match v["type"].as_str(){Some("folder")=>true,Some("file")=>false,_=>return Ok(None)};
            (folder,v["file_version"]["id"].as_str().filter(|s|numeric(s)),v["size"].as_u64())
        }
        _=>return Err("Unsupported cloud browse provider".into())
    };
    if folder{return Ok(Some(json!({"id":id,"name":name,"kind":"folder"})));}
    Ok(Some(json!({"id":id,"name":name,"kind":"file","version":version.ok_or("Listed file missing version")?,
        "bytes":bytes.ok_or("Listed file missing size")?})))
}
fn browse_page(client:&Client,c:&Config,limit:u32)->Result<Value>{
    let root=if c.provider=="dropbox"{Some(client.dropbox_folder(c)?)}else{None};
    let (raw,key,truncated)=match c.provider.as_str(){
        "google-drive"=>{
            let query=format!("'{}' in parents and trashed = false",c.parent_id);
            let v=json_response(client.google("GET","/drive/v3/files").query("q",&query)
                .query("pageSize",&limit.to_string()).query("orderBy","name")
                .query("supportsAllDrives","true").query("includeItemsFromAllDrives","true")
                .query("fields","nextPageToken,incompleteSearch,files(id,name,parents,size,trashed,mimeType,version)")
                .call().map_err(|_|"Google bounded folder listing refused")?)?;
            let more=v["nextPageToken"].as_str().is_some_and(|s|!s.is_empty())||v["incompleteSearch"]==true;(v,"files",more)
        }
        "onedrive"=>{
            let v=json_response(client.graph("GET",&format!("/drives/{}/items/{}/children",c.drive_id.as_deref().ok_or("Missing drive")?,c.parent_id))
                .query("$top",&limit.to_string()).query("$orderby","name")
                .query("$select","id,name,size,parentReference,file,folder,eTag,remoteItem,package")
                .call().map_err(|_|"Graph bounded folder listing refused")?)?;
            let more=v["@odata.nextLink"].as_str().is_some_and(|s|!s.is_empty());(v,"value",more)
        }
        "dropbox"=>{
            let v=json_response(client.dropbox("files/list_folder").send_json(json!({"path":c.parent_id,
                "recursive":false,"include_deleted":false,"limit":limit})).map_err(|_|"Dropbox bounded folder listing refused")?)?;
            let more=v["has_more"].as_bool().ok_or("Missing Dropbox continuation state")?;(v,"entries",more)
        }
        "box"=>{
            let v=json_response(client.box_request("GET",&format!("/folders/{}/items",c.parent_id))
                .query("limit",&limit.to_string()).query("usemarker","true")
                .query("fields","id,type,name,size,parent,file_version,item_status")
                .call().map_err(|_|"Box bounded folder listing refused")?)?;
            let more=v["next_marker"].as_str().is_some_and(|s|!s.is_empty());(v,"entries",more)
        }
        _=>return Err("Unsupported cloud browse provider".into())
    };
    let entries=raw[key].as_array().ok_or("Missing bounded folder listing")?;
    if entries.len()>limit as usize{return Err("Provider listing exceeds requested bound".into());}
    let mut items=Vec::new();let mut ids=std::collections::BTreeSet::new();
    for row in entries{
        if let Some(item)=browse_entry(c,row,root.as_deref())?{
            if !ids.insert(item["id"].as_str().ok_or("Missing listed ID")?.to_owned()){return Err("Duplicate object ID in listing".into());}
            items.push(item);
        }
    }
    items.sort_by(|a,b|a["name"].as_str().cmp(&b["name"].as_str()).then_with(||a["id"].as_str().cmp(&b["id"].as_str())));
    if root.is_some()&&Some(client.dropbox_folder(c)?)!=root{return Err("Dropbox folder moved during browse".into());}
    Ok(json!({"items":items,"truncated":truncated,"excluded_unsupported":entries.len()-items.len()}))
}
pub(crate) fn signed_browse(c:Config,limit:u32,confirm:&str)->Result<Value>{
    c.check()?;c.module_bound()?;
    if !(1..=40).contains(&limit)||confirm!=format!("BROWSE-CLOUD:{}:{}:{}:{}",c.provider,c.principal_id,c.drive_id.as_deref().unwrap_or("-"),c.parent_id){
        return Err("Exact cloud browse scope and bounded page required".into());
    }
    let first=Client::connect(&c)?;first.verify_folder(&c,false)?;
    let a=browse_page(&first,&c,limit)?;first.verify_folder(&c,false)?;
    let second=Client::connect(&c)?;second.verify_folder(&c,false)?;
    let b=browse_page(&second,&c,limit)?;second.verify_folder(&c,false)?;
    if a!=b{return Err("Cloud folder first page changed during independent browse".into());}
    let result=json!({"plugin":c.provider,"direction":"b-in","operation":"cloud-folder-browse-v1",
        "parent_id":c.parent_id,"principal_id":c.principal_id,"drive_id":c.drive_id,
        "items":a["items"],"truncated":a["truncated"],"excluded_unsupported":a["excluded_unsupported"],
        "independent_listing_match":true,"remote_modified":false,"content_hashes_verified":false});
    if serde_json::to_vec(&result)?.len()>48*1024{return Err("Browse receipt exceeds safe bound".into());}Ok(result)
}
#[cfg(test)]
mod browse_tests{
    use super::*;
    #[test]fn listing_normalizes_only_exact_folder_metadata(){
        let c=Config{provider:"google-drive".into(),principal_id:"account".into(),parent_id:"parent".into(),drive_id:None,token_file:"/missing".into()};
        let mut v=json!({"id":"object","name":"report.pdf","parents":["parent"],"size":"3","trashed":false,
            "mimeType":"application/pdf","version":"42","downloadUrl":"https://private.invalid/secret"});
        let out=browse_entry(&c,&v,None).unwrap().unwrap();
        assert_eq!(out,json!({"id":"object","name":"report.pdf","kind":"file","version":"42","bytes":3}));
        v["parents"]=json!(["other"]);assert!(browse_entry(&c,&v,None).is_err());
        v["parents"]=json!(["parent"]);v["mimeType"]=json!("application/vnd.google-apps.shortcut");
        assert!(browse_entry(&c,&v,None).unwrap().is_none());
        v["mimeType"]=json!("application/pdf");v["name"]=json!("../bad");assert!(browse_entry(&c,&v,None).is_err());
    }
}
fn box_download_url(s:&str)->Result<url::Url>{
    if s.len()>16384{return Err("Oversized Box signed URL".into())}
    let u=url::Url::parse(s).map_err(|_|"Invalid Box signed URL")?;
    let host=u.host_str().ok_or("Missing Box download host")?;
    if u.scheme()!="https"||u.port_or_known_default()!=Some(443)||!u.username().is_empty()||u.password().is_some()||u.fragment().is_some()||
        !(host=="dl.boxcloud.com"||host.ends_with(".boxcloud.com")&&host.len()>".boxcloud.com".len()){
        return Err("Unapproved Box signed download endpoint".into())
    }
    Ok(u)
}
fn download(client:&Client,c:&Config,id:&str,pin:&Pin,v:&Value)->Result<ureq::Response>{
    let r=match c.provider.as_str(){
        "google-drive"=>client.google("GET",&format!("/drive/v3/files/{id}?alt=media&supportsAllDrives=true"))
            .set("Accept-Encoding","identity").call().map_err(|_|"Google file download refused")?,
        "onedrive"=>{
            let u=signed_microsoft_url(v["@microsoft.graph.downloadUrl"].as_str().ok_or("Missing signed Graph download URL")?)?;
            client.agent.get(u.as_str()).set("Accept-Encoding","identity").call().map_err(|_|"Graph file download refused")?
        }
        "dropbox"=>{
            let arg=json!({"path":format!("rev:{}",pin.version)}).to_string();
            let r=client.agent.post("https://content.dropboxapi.com/2/files/download").set("Authorization",client.auth.as_str())
                .set("Dropbox-API-Arg",&arg).set("Accept-Encoding","identity").call().map_err(|_|"Dropbox pinned revision download refused")?;
            let proof:Value=serde_json::from_str(r.header("Dropbox-API-Result").filter(|s|s.len()<=32768).ok_or("Missing Dropbox download proof")?)?;
            if proof["id"].as_str()!=Some(id)||proof["rev"].as_str()!=Some(pin.version.as_str())||proof["size"].as_u64()!=Some(pin.bytes){
                return Err("Dropbox revision download proof mismatch".into())
            }r
        }
        "box"=>{
            let r=client.box_request("GET",&format!("/files/{id}/content?version={}",pin.version)).set("Accept-Encoding","identity")
                .call().map_err(|_|"Box pinned version download refused")?;
            if r.status()==302{
                let u=box_download_url(r.header("Location").ok_or("Missing Box signed download URL")?)?;
                // Never send OAuth to the pre-authorized content host.
                client.agent.get(u.as_str()).set("Accept-Encoding","identity").call().map_err(|_|"Box signed download refused")?
            }else{r}
        }
        _=>return Err("Unknown cloud provider".into())
    };
    if r.status()!=200||r.header("Content-Range").is_some()||r.header("Content-Encoding").is_some_and(|s|!s.eq_ignore_ascii_case("identity")){
        return Err("Expected complete unencoded cloud content".into())
    }
    Ok(r)
}
fn read_exact(client:&Client,c:&Config,id:&str,version:&str,bytes:u64,sha:&str,limits:&ExecutionLimits,cap:u64,phase:Phase)->Result<Zeroizing<Vec<u8>>>{
    if bytes==0||bytes>cap||!version_token(version){return Err("Invalid pinned native cloud object size/version".into())}
    let digest=multi_backup_core::cloud_drive::backup_digest(sha)?;
    client.verify_folder(c,false)?;
    let (pin,v)=metadata(client,c,id)?;
    if pin.version!=version||pin.bytes!=bytes{return Err("Cloud version/size mismatch".into())}
    let r=download(client,c,id,&pin,&v)?;
    let mut data=Zeroizing::new(Vec::with_capacity(bytes as usize));
    let (plan,mut parts)=ParallelPlan::new(phase,&[bytes])?;
    multi_backup_core::https_object::pinned_copy(parts.remove(0).reader(ThrottledReader::new(r.into_reader(),limits.clone())?),&mut *data,bytes,&digest)?;
    let (after,_)=metadata(client,c,id)?;
    if after!=pin{return Err("Cloud object identity changed during transfer".into())}
    client.verify_folder(c,false)?;
    plan.finalizing();
    Ok(data)
}
/// Stream one pinned encrypted portable-bundle member into an internal stage.
/// No raw explorer exposure, provider write, or unverified download.
pub(crate) fn portable_part(c:&Config,id:&str,version:&str,name:&str,bytes:u64,sha:&str,out:&Path,cap:u64,rate:Option<u64>)->Result<(u64,String)>{
    if bytes==0||bytes>cap||!version_token(version){return Err("Invalid portable object pin".into());}
    let digest=multi_backup_core::cloud_drive::backup_digest(sha)?;
    let limits=ExecutionLimits{max_transfer_bytes_per_sec:rate,..Default::default()};limits.check_host()?;
    let client=Client::connect(c)?;client.verify_folder(c,false)?;
    let (pin,v)=metadata(&client,c,id)?;
    if pin.version!=version||pin.bytes!=bytes||pin.name!=name{return Err("Portable member identity mismatch".into());}
    let response=download(&client,c,id,&pin,&v)?;
    let mut file=multi_backup_core::cloud_drive::create_private_cipher(out)?;
    multi_backup_core::https_object::pinned_copy(ThrottledReader::new(response.into_reader(),limits)?,&mut file,bytes,&digest)?;
    let (after,_)=metadata(&client,c,id)?;
    if after!=pin{return Err("Portable member changed during transfer".into());}
    client.verify_folder(c,false)?;file.sync_all()?;
    Ok((bytes,digest))
}
fn dropbox_create(client:&Client,c:&Config,name:&str,data:&[u8],expected:&str,limits:&ExecutionLimits)->Result<String>{
    client.dropbox_folder(c)?;
    let path=format!("{}/{name}",c.parent_id);
    let arg=json!({"path":path,"mode":"add","autorename":false,"strict_conflict":true,"mute":true}).to_string();
    let r=client.agent.post("https://content.dropboxapi.com/2/files/upload").set("Authorization",client.auth.as_str())
        .set("Dropbox-API-Arg",&arg).set("Content-Type","application/octet-stream").set("Content-Length",&data.len().to_string())
        .send(ThrottledReader::new(Cursor::new(data),limits.clone())?);
    let v=match r{Ok(r) if r.status()==200=>json_response(r)?,
        Err(ureq::Error::Status(409,_))=>return Err("Dropbox competing name refused; no overwrite".into()),
        _=>return Err("Dropbox create refused or uncertain; inspect destination".into())};
    let id=v["id"].as_str().filter(|s|file_id(c,s)).ok_or("Missing created Dropbox file ID")?;
    let version=v["rev"].as_str().filter(|s|version_token(s)).ok_or("Missing Dropbox created revision")?;
    let (pin,_)=metadata(client,c,id)?;
    if pin.name!=name||pin.version!=version||pin.bytes!=data.len() as u64{return Err("Dropbox created file mismatch".into())}
    // The common publication path performs the independent readback.
    let _=expected;
    Ok(id.into())
}
fn box_create(client:&Client,c:&Config,name:&str,data:&[u8],expected:&str,limits:&ExecutionLimits)->Result<String>{
    let mut nonce=[0u8;24];rand::thread_rng().fill_bytes(&mut nonce);
    let boundary=format!("mb-{}",hex::encode(nonce));
    if data.windows(boundary.len()).any(|x|x==boundary.as_bytes()){return Err("Multipart boundary collision".into())}
    let attributes=json!({"name":name,"parent":{"id":c.parent_id}});
    let mut body=Zeroizing::new(Vec::new());
    body.extend_from_slice(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"attributes\"\r\nContent-Type: application/json\r\n\r\n{attributes}\r\n--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\nContent-Type: application/octet-stream\r\n\r\n").as_bytes());
    body.extend_from_slice(data);body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    let r=client.agent.post("https://upload.box.com/api/2.0/files/content").set("Authorization",client.auth.as_str())
        .set("Content-Type",&format!("multipart/form-data; boundary={boundary}")).set("Content-Length",&body.len().to_string())
        .send(ThrottledReader::new(Cursor::new(body.as_slice()),limits.clone())?);
    let v=match r{Ok(r) if r.status()==201=>json_response(r)?,
        Err(ureq::Error::Status(409,_))=>return Err("Box competing name refused; no overwrite".into()),
        _=>return Err("Box create refused or uncertain; inspect destination".into())};
    let entries=v["entries"].as_array().filter(|a|a.len()==1).ok_or("Expected one new Box file")?;
    let id=entries[0]["id"].as_str().filter(|s|file_id(c,s)).ok_or("Missing created Box file ID")?;
    let (pin,_)=metadata(client,c,id)?;
    if pin.name!=name||pin.bytes!=data.len() as u64{return Err("Box created file identity mismatch".into())}
    // The common publication path performs the independent readback.
    let _=expected;
    Ok(id.into())
}
fn create_object(client:&Client,c:&Config,new_id:Option<&str>,name:&str,data:&[u8],expected:&str,limits:&ExecutionLimits)->Result<String>{
    match c.provider.as_str(){
        "google-drive"=>google_restore(client,c,new_id.ok_or("Missing reserved Google ID")?,name,data,expected,limits),
        "onedrive"=>graph_restore(client,c,name,data,expected,limits),
        "dropbox"=>dropbox_create(client,c,name,data,expected,limits),
        "box"=>box_create(client,c,name,data,expected,limits),
        _=>Err("Unknown native cloud provider".into())
    }
}
/// Signed exact file input or ciphertext recovery. No local plaintext spool;
/// verify the pinned provider version twice before publishing the local file.
pub fn signed_read(c:Config,id:&str,version:&str,bytes:u64,sha:&str,dest:&Path,recipient:Option<&str>,identity:Option<&Path>,rate:Option<u64>)->Result<Value>{
    let limits=ExecutionLimits{max_transfer_bytes_per_sec:rate,..Default::default()};limits.check_host()?;
    multi_backup_core::cloud_drive::private_new_target(dest)?;
    let client=Client::connect(&c)?;
    let digest=multi_backup_core::cloud_drive::backup_digest(sha)?;
    match (recipient,identity){
        (Some(recipient),None)=>{
            let data=read_exact(&client,&c,id,version,bytes,&digest,&limits,8*1024*1024,Phase::SourceTransfer)?;
            let (n,h)=multi_backup_core::https_object::encrypt_reader(Cursor::new(data.as_slice()),bytes,&digest,recipient,dest)?;
            Ok(json!({"plugin":c.provider,"direction":"b-in","encrypted":true,"source_id":id,"source_version":version,
                "source_bytes":bytes,"source_sha256":digest,"ciphertext_bytes":n,"ciphertext_sha256":h,"version_verified":true,
                "create_only_local":true}))
        }
        (None,Some(identity))=>{
            let data=read_exact(&client,&c,id,version,bytes,&digest,&limits,16*1024*1024,Phase::RestoreTransfer)?;
            multi_backup_core::https_object::recover_reader(Cursor::new(data.as_slice()),bytes,&digest,identity,dest)?;
            Ok(json!({"plugin":c.provider,"direction":"r-in","age_authenticated":true,"source_id":id,"source_version":version,
                "source_bytes":bytes,"source_sha256":digest,"ciphertext_bytes":bytes,"ciphertext_sha256":digest,"version_verified":true,
                "create_only_local":true}))
        }
        _=>Err("Exactly one input or recovery key role required".into())
    }
}
fn archive_name(s:&str)->bool{
    s.starts_with("archive-")&&s.ends_with(".age")&&s.len()>12&&s.len()<=150&&!s.contains("..")&&
        s.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'_'|b'-'|b'.'))
}
pub fn signed_archive_output(c:Config,archive:&Path,identity:&Path,bytes:u64,sha:&str,name:&str,new_id:Option<&str>,confirm:&str,rate:Option<u64>)->Result<Value>{
    c.check()?;
    if !archive_name(name)||bytes==0||bytes>16*1024*1024||
        archive.extension().and_then(|v|v.to_str())!=Some("age")||
        (c.provider=="google-drive"&&!new_id.is_some_and(safe_id))||(c.provider!="google-drive"&&new_id.is_some())||
        confirm!=c.confirmation(name,new_id){return Err("Exact cloud ciphertext target required".into())}
    let limits=ExecutionLimits{max_transfer_bytes_per_sec:rate,..Default::default()};limits.check_host()?;
    let expected=multi_backup_core::cloud_drive::backup_digest(sha)?;
    let mut data=Zeroizing::new(Vec::with_capacity(bytes as usize));
    multi_backup_core::https_object::pinned_copy(multi_backup_core::cloud_drive::private_cipher(archive)?,&mut *data,bytes,&expected)?;
    let temp=tempfile::tempdir()?;let sealed=temp.path().join("verified.age");
    use std::io::Write;
    let mut f=multi_backup_core::cloud_drive::create_private_cipher(&sealed)?;f.write_all(data.as_slice())?;f.sync_all()?;drop(f);
    multi_backup_core::cloud_drive::auth_age(&sealed,identity)?;
    let client=Client::connect(&c)?;client.verify_target(&c)?;
    let id=create_object(&client,&c,new_id,name,data.as_slice(),&expected,&limits)?;
    let (pin,_)=metadata(&client,&c,&id)?;
    if pin.name!=name||pin.bytes!=bytes{return Err("Cloud new archive metadata mismatch".into())}
    let _=read_exact(&client,&c,&id,&pin.version,bytes,&expected,&limits,16*1024*1024,Phase::SourceReadback)?;
    Ok(json!({"plugin":c.provider,"direction":"b-out","id":id,"version":pin.version,"ciphertext_bytes":bytes,"ciphertext_sha256":expected,"encrypted":true,"create_only":true,"readback_verified":true}))
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn exact_native_cloud_scope(){
        assert!(numeric("123"));assert!(!numeric("../123"));assert!(archive_name("archive-a.age"));assert!(!archive_name("restored-a.age"));
        assert!(box_download_url("https://dl.boxcloud.com/content?ticket=synthetic").is_ok());
        for u in ["http://dl.boxcloud.com/a","https://boxcloud.com.attacker.invalid/a","https://user@dl.boxcloud.com/a","https://dl.boxcloud.com:8443/a"]{assert!(box_download_url(u).is_err());}
        assert!(!version_token("bad\nheader"));
        let c=Config{provider:"dropbox".into(),principal_id:"dbid:account123".into(),parent_id:"id:folder123".into(),drive_id:None,token_file:"/private/token".into()};
        assert!(c.check().is_ok());assert!(file_id(&c,"id:file123"));assert!(!file_id(&c,"/some/path"));
    }
    #[test]fn compiled_module_identity_is_not_a_request_parameter(){
        for id in ["google-drive","onedrive","dropbox","box"]{
            let c=Config{provider:id.into(),principal_id:"fixture".into(),parent_id:"folder".into(),drive_id:None,token_file:"/private/token".into()};
            assert_eq!(c.module_bound().is_ok(),id==crate::PROVIDER);
        }
    }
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
