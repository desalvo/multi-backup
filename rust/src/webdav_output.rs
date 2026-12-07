//! Direct HTTPS/WebDAV ciphertext B-Out and restore input. This avoids
//! davfs2 delayed writeback while preserving no-overwrite semantics.
//! Only age ciphertext is uploaded; no raw user files or passwords in logs.
use crate::{archive,execution_policy::{ExecutionLimits,ThrottledReader}};
use base64::Engine as _;
use serde::{Deserialize,Serialize};
use sha2::{Digest,Sha256};
use std::{fs::{self,File,OpenOptions},io::{Read,Write},
          path::{Path,PathBuf},time::Duration};
use tempfile::TempDir;
use ureq::{Agent};
use url::Url;
use zeroize::Zeroizing;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;

#[derive(Debug,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub endpoint:String,
    pub username:String,
}
#[derive(Debug,Serialize)]
pub struct Receipt{
    pub provider:&'static str,
    pub remote_file:String,
    pub bytes:u64,
    pub sha256:String,
    pub encrypted:bool,
    pub create_only:bool,
    pub independent_https_readback:bool,
    pub verified_members:usize,
}
fn basename(name:&str)->Result<()>{
    if !name.ends_with(".tar.gz.age") || name.len()<=11 || name.len()>200 ||
       name.starts_with('.') || name.contains("..") ||
       !name.bytes().all(|b|b.is_ascii_alphanumeric() ||
                          matches!(b,b'.'|b'-'|b'_')){
        return Err("Unsafe flat WebDAV ciphertext archive filename".into());
    }
    Ok(())
}
impl Config {
    pub fn load(path:&Path)->Result<Self>{
        let data=Zeroizing::new(crate::protected_config::read_owner_only(path,16_384)?);
        let c:Self=serde_json::from_slice(&data)?;
        c.check()?;
        Ok(c)
    }
    fn check(&self)->Result<()>{
        let url=Url::parse(&self.endpoint)?;
        if url.scheme()!="https" || url.host_str().is_none() ||
           !url.username().is_empty() || url.password().is_some() ||
           url.query().is_some() || url.fragment().is_some() ||
           !url.path().ends_with('/') ||
           url.path().contains("/../") || url.path().contains("/./") {
            return Err("WebDAV requires bare trusted HTTPS collection URL ending in /".into());
        }
        if self.username.is_empty() || self.username.len()>128 ||
           !self.username.bytes().all(|c|c.is_ascii_alphanumeric()||
             matches!(c,b'.'|b'_'|b'-'|b'@')) {
            return Err("Invalid WebDAV Basic username".into());
        }
        Ok(())
    }
    fn target(&self,name:&str)->Result<String>{
        if !name.ends_with(".tar.gz.age") && !name.ends_with(".tar.gz.age.sha256") {
            return Err("Only encrypted WebDAV archives and checksum markers allowed".into());
        }
        let mut url=Url::parse(&self.endpoint)?;
        let mut parts=url.path_segments_mut()
            .map_err(|_|"Cannot append safe filename to WebDAV collection")?;
        parts.pop_if_empty().push(name);
        drop(parts);
        Ok(url.to_string())
    }
}
struct Client{
    agent:Agent,
    config:Config,
    auth:Zeroizing<String>,
    limits:ExecutionLimits,
}
impl Client {
    fn new_explicit(config:Config,rate:Option<u64>,pass:&str)->Result<Self>{
        config.check()?;
        let limits=ExecutionLimits{max_transfer_bytes_per_sec:rate,..Default::default()};
        limits.check_host()?;
        if pass.is_empty() || pass.len()>4096 ||
           pass.bytes().any(|c|c.is_ascii_control()) {
            return Err("Missing or invalid WebDAV password".into());
        }
        let pair=Zeroizing::new(format!("{}:{}",config.username,pass));
        let token=Zeroizing::new(base64::engine::general_purpose::STANDARD.encode(pair.as_bytes()));
        Ok(Self{
            agent:crate::http_tls::agent_builder().timeout_connect(Duration::from_secs(20))
                .timeout_read(Duration::from_secs(180))
                .timeout_write(Duration::from_secs(180))
                .redirects(0).build(),
            config,auth:Zeroizing::new(format!("Basic {}",token.as_str())),limits
        })
    }
    fn request(&self,method:&str,name:&str)->Result<ureq::Request>{
        let url=self.config.target(name)?;
        if !["HEAD","GET","PUT"].contains(&method){
            return Err("Only preflight HEAD, verification GET and create-only PUT allowed".into());
        }
        Ok(self.agent.request(method,&url)
            .set("Authorization",self.auth.as_str()))
    }
    fn assert_absent(&self,name:&str)->Result<()>{
        match self.request("HEAD",name)?.call(){
            Err(ureq::Error::Status(404,_))=>Ok(()),
            Ok(_)=>Err("WebDAV remote ciphertext/marker already exists".into()),
            Err(ureq::Error::Status(status,_))=>Err(format!("WebDAV HEAD rejected with HTTP status {status}; no write attempted").into()),
            Err(ureq::Error::Transport(failure))=>Err(format!("WebDAV HEAD TLS/transport failure ({:?}: {}); no write attempted",failure.kind(),failure.message().unwrap_or("no detailed reason")).into())
        }
    }
    fn put_create_only(&self,name:&str,source:&Path)->Result<()>{
        self.assert_absent(name)?;
        let meta=fs::symlink_metadata(source)?;
        if !meta.file_type().is_file() || meta.file_type().is_symlink() ||
           meta.len()==0 {
            return Err("WebDAV only uploads pre-generated ciphertext files".into());
        }
        let size=meta.len();
        let response=self.request("PUT",name)?
            .set("Content-Type","application/octet-stream")
            .set("Content-Length",&size.to_string())
            .set("If-None-Match","*")
            .send(ThrottledReader::new(File::open(source)?,self.limits.clone())?);
        match response{
            Ok(r) if r.status()==201=>Ok(()),
            Ok(_)=>Err("WebDAV did not confirm creation of a NEW object; outcome requires inspection".into()),
            Err(ureq::Error::Status(412,_))=>Err("WebDAV precondition rejected overwrite".into()),
            Err(_)=>Err("WebDAV upload may have committed; inspect target before retry".into())
        }
    }
    fn readback_sha(&self,name:&str,expected_len:u64,expected_sha:&str)->Result<()>{
        let response=self.request("GET",name)?.call()
            .map_err(|_|"Independent HTTPS/WebDAV GET failed")?;
        if response.status()!=200 {
            return Err("Independent HTTPS/WebDAV GET did not return 200".into());
        }
        let mut reader=ThrottledReader::new(response.into_reader(),self.limits.clone())?;
        let mut hasher=Sha256::new();
        let mut buf=[0u8;65536];
        let mut total=0u64;
        loop{
            let n=reader.read(&mut buf)?;
            if n==0{break;}
            total=total.checked_add(n as u64).ok_or("WebDAV GET length overflow")?;
            if total>expected_len {
                return Err("Remote WebDAV ciphertext is larger than uploaded source".into());
            }
            hasher.update(&buf[..n]);
        }
        if total!=expected_len ||
           hex::encode(hasher.finalize())!=expected_sha{
            return Err("Remote WebDAV HTTPS ciphertext length/hash differ from source".into());
        }
        Ok(())
    }
    fn get_into(&self,name:&str,path:&Path,maximum:u64)->Result<()> {
        let response=self.request("GET",name)?.call()
            .map_err(|_|"WebDAV encrypted archive GET rejected")?;
        if response.status()!=200 {return Err("WebDAV GET must return HTTP 200".into());}
        let mut reader=ThrottledReader::new(response.into_reader(),self.limits.clone())?;
        let mut dest=OpenOptions::new().write(true).create_new(true).open(path)?;
        let bytes=std::io::copy(&mut reader.take(maximum+1),&mut dest)?;
        if bytes>maximum{return Err("WebDAV encrypted download exceeds limit".into());}
        dest.flush()?;
        dest.sync_all()?;
        Ok(())
    }
}
fn sha256_file(path:&Path)->Result<(u64,String)>{
    let mut file=File::open(path)?;
    let mut hash=Sha256::new();
    let mut len=0u64;
    let mut buf=[0u8;65536];
    loop{
        let n=file.read(&mut buf)?;
        if n==0{break;}
        len=len.checked_add(n as u64).ok_or("Encrypted file length overflow")?;
        hash.update(&buf[..n]);
    }
    Ok((len,hex::encode(hash.finalize())))
}
fn temp_archive(path:&Path)->Result<(TempDir,PathBuf)>{
    basename(path.to_str().ok_or("WebDAV filename is not UTF8")?)?;
    let temp=tempfile::Builder::new().prefix("mb-webdav-age-").tempdir()?;
    let local=temp.path().join(path);
    Ok((temp,local))
}
pub fn backup_directory(config:Config,source:&Path,filename:&str,
    recipient:&str,identity:&Path)->Result<Receipt>{
    backup_directory_limited(config,source,filename,recipient,identity,None)
}
pub fn backup_directory_limited(config:Config,source:&Path,filename:&str,
    recipient:&str,identity:&Path,rate:Option<u64>)->Result<Receipt>{
    let _=(config,source,filename,recipient,identity,rate);
    Err("Static WebDAV execution retired; use approved signed module".into())
}
// Provider-neutral transport primitive for independently authorized signed
// DAV modules: no environment credentials, no legacy CLI dispatch.
pub fn signed_backup_directory(config:Config,source:&Path,filename:&str,
    recipient:&str,identity:&Path,rate:Option<u64>,password:&str,generic:bool)->Result<Receipt>{
    let client=Client::new_explicit(config,rate,password)?;
    backup_directory_client(client,source,filename,recipient,identity,generic)
}
fn backup_directory_client(client:Client,source:&Path,filename:&str,
    recipient:&str,identity:&Path,generic:bool)->Result<Receipt>{
    basename(filename)?;
    // Fail early before locally encrypting sensitive sources.
    let side_name=format!("{filename}.sha256");
    client.assert_absent(filename)?;
    client.assert_absent(&side_name)?;
    let (_temporary,local)=temp_archive(Path::new(filename))?;
    let members=archive::create(source,&local,recipient,"multi-backup/webdav-native")?;
    if archive::verify(&local,identity)?!=members{
        return Err("Local WebDAV age ciphertext cannot be authenticated".into());
    }
    let side=PathBuf::from(format!("{}.sha256",local.display()));
    let (bytes,sha)=sha256_file(&local)?;
    let (side_bytes,side_sha)=sha256_file(&side)?;
    // Never upload the checksum marker before ciphertext is independently
    // readable via the origin's HTTPS endpoint (no davfs2 cache).
    if generic{
        let mode=generic_lock_mode(&client)?;
        publish_locked_ciphertext(&client,mode,filename,&local,bytes,&sha)?;
        publish_locked_ciphertext(&client,mode,&side_name,&side,side_bytes,&side_sha)?;
    }else{
        client.put_create_only(filename,&local)?;
        client.readback_sha(filename,bytes,&sha)?;
        client.put_create_only(&side_name,&side)?;
        client.readback_sha(&side_name,side_bytes,&side_sha)?;
    }
    Ok(Receipt{provider:"webdav",remote_file:filename.to_owned(),
        bytes,sha256:sha,encrypted:true,create_only:true,
        independent_https_readback:true,verified_members:members})
}
pub fn restore_archive(config:Config,filename:&str,identity:&Path,
    destination:&Path)->Result<usize>{
    restore_archive_limited(config,filename,identity,destination,None)
}
pub fn restore_archive_limited(config:Config,filename:&str,identity:&Path,
    destination:&Path,rate:Option<u64>)->Result<usize>{
    let _=(config,filename,identity,destination,rate);
    Err("Static WebDAV execution retired; use approved signed module".into())
}
/// Retrieve the archive and completion marker from the actual HTTPS origin.
/// Require independent ciphertext size/digest before age authentication.
/// The caller supplies a new path inside private staging, then publishes
/// using the platform's no-replace primitive.
pub fn signed_recover_directory(config:Config,filename:&str,identity:&Path,
    staged_destination:&Path,expected_bytes:u64,expected_sha:&str,
    rate:Option<u64>,password:&str)->Result<usize>{
    basename(filename)?;
    if expected_bytes==0||expected_bytes>1_099_511_627_776||
       crate::cloud_drive::backup_digest(expected_sha)?!=expected_sha{
        return Err("Independently pinned archive size and canonical SHA-256 required".into());
    }
    let client=Client::new_explicit(config,rate,password)?;
    let (_temp,local)=temp_archive(Path::new(filename))?;
    let side=PathBuf::from(format!("{}.sha256",local.display()));
    client.get_into(&format!("{filename}.sha256"),&side,4096)?;
    client.get_into(filename,&local,expected_bytes)?;
    let (bytes,sha)=sha256_file(&local)?;
    if bytes!=expected_bytes||sha!=expected_sha{
        return Err("Pinned DAV archive length or SHA-256 differs".into());
    }
    let count=archive::verify(&local,identity)?;
    if archive::extract(&local,identity,staged_destination)?.len()!=count{
        return Err("DAV archive recovered inventory differs".into());
    }
    Ok(count)
}
/// Read-only HTTPS transport for an authenticated portable bundle.
pub struct SignedBundleReader { client:Client }
impl SignedBundleReader {
    pub fn new(config:Config,rate:Option<u64>,password:&str)->Result<Self>{
        Ok(Self{client:Client::new_explicit(config,rate,password)?})
    }
    pub fn download(&self,path:&str,destination:&Path,max_bytes:u64)->Result<(u64,String)>{
        crate::cloud_drive::valid_path(path,false)?;
        if max_bytes==0||max_bytes>32*1024*1024*1024{return Err("Invalid portable DAV transfer cap".into());}
        let parts:Vec<_>=path.split('/').collect();
        if parts.len()<2||parts.len()>32||parts.iter().any(|v|!source_name(v)){
            return Err("Canonical DAV portable path required".into());
        }
        let name=parts.last().ok_or("Missing portable object")?;
        if *name!="bundle.index.age"&&!name.strip_prefix("part-").and_then(|n|n.strip_suffix(".zip")).is_some_and(|n|n.len()==6&&n.bytes().all(|b|b.is_ascii_digit())){
            return Err("Only portable encrypted index and ZIP volume reads allowed".into());
        }
        let mut url=Url::parse(&self.client.config.endpoint)?;
        {let mut p=url.path_segments_mut().map_err(|_|"Invalid DAV collection")?;p.pop_if_empty();for part in parts{p.push(part);}}
        let response=self.client.agent.get(url.as_str()).set("Authorization",self.client.auth.as_str())
            .set("Accept-Encoding","identity").call().map_err(|_|"Portable DAV GET refused")?;
        if response.status()!=200||response.header("Content-Range").is_some()||
           response.header("Content-Encoding").is_some_and(|v|!v.eq_ignore_ascii_case("identity"))||
           response.header("Content-Length").is_some_and(|v|v.parse::<u64>().map_or(true,|n|n>max_bytes)){
            return Err("Portable DAV response exceeds scope or cap".into());
        }
        let parent=destination.parent().ok_or("Missing portable staging parent")?;
        let mut stage=tempfile::NamedTempFile::new_in(parent)?;
        let reader=ThrottledReader::new(response.into_reader(),self.client.limits.clone())?;
        let bytes=std::io::copy(&mut reader.take(max_bytes+1),stage.as_file_mut())?;
        if bytes==0||bytes>max_bytes{return Err("Portable DAV transfer exceeds exact cap".into());}
        stage.as_file().sync_all()?;
        let (actual,sha)=sha256_file(stage.path())?;
        if actual!=bytes{return Err("Portable staging length differs".into());}
        stage.persist_noclobber(destination).map_err(|e|e.error)?;
        Ok((bytes,sha))
    }
}
// Read-only single-file source; unlike ciphertext target(), this accepts a
// narrow ordinary filename, never a URL, directory, escaped path or traversal.
fn source_name(name:&str)->bool{
    !name.is_empty() && name.len()<=200 && !name.starts_with('.') &&
    !name.contains("..") && name.bytes().all(|b|b.is_ascii_alphanumeric()||
        matches!(b,b'.'|b'-'|b'_'))
}
struct SourceProof {bytes:u64,hash:Sha256}
struct SourceReader<'a,R>{source:R,proof:&'a std::cell::RefCell<SourceProof>,limit:u64}
impl<R:Read> Read for SourceReader<'_,R>{
    fn read(&mut self,buf:&mut [u8])->std::io::Result<usize>{
        let n=self.source.read(buf)?;
        let mut p=self.proof.borrow_mut();
        p.bytes=p.bytes.checked_add(n as u64).ok_or_else(||std::io::Error::other("DAV source size overflow"))?;
        if p.bytes>self.limit{return Err(std::io::Error::other("DAV source exceeds independently pinned size"));}
        p.hash.update(&buf[..n]);Ok(n)
    }
}
/// Stream a product-attested account's single immutable file into the age
/// chunk store. The finish callback rejects mismatches before manifest commit.
/// The caller supplies independent content evidence, not the server's ETag.
/// Provider-neutral chunk-store primitive with explicit scoped credential.
pub fn signed_backup_pinned_file(config:Config,provider:&str,name:&str,
    expected_bytes:u64,expected_sha:&str,root:&Path,identity:&Path,label:&str,
    rate:Option<u64>,password:&str)->Result<crate::chunk_store::LogicalBackup>{
    let client=Client::new_explicit(config,rate,password)?;
    backup_source_client(client,provider,name,expected_bytes,expected_sha,root,identity,label)
}
fn backup_source_client(client:Client,provider:&str,name:&str,
    expected_bytes:u64,expected_sha:&str,root:&Path,identity:&Path,label:&str)->Result<crate::chunk_store::LogicalBackup>{
    use crate::chunk_store::{Store,BackupKind};
    if !matches!(provider,"owncloud"|"nextcloud"|"webdav") || !source_name(name) ||
        expected_bytes==0 || expected_bytes>1_099_511_627_776 ||
        expected_sha.len()!=64 || !expected_sha.bytes().all(|b|b.is_ascii_hexdigit()) {
        return Err("Invalid cloud DAV source filename, independent size or SHA256".into());
    }
    let store=Store::open(root,identity)?;
    let mut url=Url::parse(&client.config.endpoint)?;
    {let mut parts=url.path_segments_mut().map_err(|_|"Invalid DAV collection")?;
     parts.pop_if_empty().push(name);}
    let response=client.agent.get(url.as_str()).set("Authorization",client.auth.as_str())
        .set("Accept-Encoding","identity").call().map_err(|_|"Cloud DAV source GET rejected")?;
    if response.status()!=200 || response.header("Content-Encoding").is_some_and(|s|!s.eq_ignore_ascii_case("identity")){
        return Err("Expected complete unencoded HTTP 200 source".into());
    }
    if let Some(size)=response.header("Content-Length"){
        if size.parse::<u64>()?!=expected_bytes{return Err("DAV Content-Length differs from pinned size".into());}
    }
    let proof=std::cell::RefCell::new(SourceProof{bytes:0,hash:Sha256::new()});
    let guarded=SourceReader{source:response.into_reader(),proof:&proof,limit:expected_bytes};
    let mut reader=ThrottledReader::new(guarded,client.limits.clone())?;
    let logical=format!("cloud-dav/{provider}/{name}");
    let expected=expected_sha.to_ascii_lowercase();
    let result=store.backup_stream(identity,label,"",&logical,&mut reader,BackupKind::Full,None,||{
        let p=proof.borrow();
        if p.bytes!=expected_bytes || hex::encode(p.hash.clone().finalize())!=expected{
            return Err("DAV source size or SHA256 differs from independent evidence".into());
        }
        Ok(())
    })?;
    if !store.verify(identity,&result.id)?.healthy{return Err("Encrypted DAV source verification failed".into());}
    Ok(result)
}
// RFC 4918 section 7.3: LOCK an unmapped resource to reserve a name,
// then write only with that exclusive token. An existing resource yields
// 200, not 201: release our acquired lock and refuse without data mutation.
const DAV_LOCK_BODY:&str=r#"<?xml version="1.0" encoding="utf-8"?><D:lockinfo xmlns:D="DAV:"><D:lockscope><D:exclusive/></D:lockscope><D:locktype><D:write/></D:locktype><D:owner><D:href>urn:multi-backup:remote-recovery</D:href></D:owner></D:lockinfo>"#;
fn lock_token(value:&str)->Result<Zeroizing<String>>{
    let inner=value.strip_prefix('<').and_then(|v|v.strip_suffix('>'))
        .ok_or("Malformed DAV lock token")?;
    // Apache URI tokens and Go WebDAV's opaque decimal token are supported.
    // Never log tokens; restrict all characters before constructing headers.
    if inner.is_empty()||inner.len()>512||
       !inner.bytes().all(|c|c.is_ascii_alphanumeric()||matches!(c,b':'|b'-'|b'.'|b'_'|b'/'|b'~'|b'%')){
        return Err("Malformed or unsupported DAV lock token".into());
    }
    Ok(Zeroizing::new(value.to_owned()))
}
fn dav_lock_request(client:&Client,url:&str)->ureq::Request{
    client.agent.request("LOCK",url).set("Authorization",client.auth.as_str())
        .set("Depth","0").set("Timeout","Second-300")
        .set("Content-Type","application/xml; charset=utf-8")
}
fn dav_unlock(client:&Client,url:&str,token:&str)->Result<()>{
    match client.agent.request("UNLOCK",url).set("Authorization",client.auth.as_str())
        .set("Lock-Token",token).call(){
        Ok(r) if r.status()==204=>Ok(()),
        _=>Err("DAV lock release uncertain; inspect target, do not retry blindly".into()),
    }
}
fn dav_lock_new(client:&Client,url:&str)->Result<Zeroizing<String>>{
    match client.agent.request("HEAD",url).set("Authorization",client.auth.as_str()).call(){
        Err(ureq::Error::Status(404,_))=>{},
        _=>return Err("DAV target not proven absent before lock".into()),
    }
    let r=dav_lock_request(client,url).send_string(DAV_LOCK_BODY)
        .map_err(|_|"DAV exclusive lock rejected or outcome uncertain")?;
    let token=lock_token(r.header("Lock-Token").ok_or("DAV server did not return lock token")?)?;
    if r.status()!=201{
        dav_unlock(client,url,token.as_str())?;
        return Err("DAV lock did not create an unmapped resource; no data write".into());
    }
    // A created lock-null resource must contain no bytes. Some legacy DAV
    // implementations return 404 until materialized; fail closed on those.
    let empty=(||->Result<()>{
        let r=client.agent.get(url).set("Authorization",client.auth.as_str())
            .set("Accept-Encoding","identity").call().map_err(|_|"DAV locked resource GET failed")?;
        if !matches!(r.status(),200|204)||r.header("Content-Encoding").is_some_and(|s|!s.eq_ignore_ascii_case("identity")){
            return Err("DAV locked resource is not a readable empty object".into());
        }
        let mut one=[0u8;1];if r.into_reader().read(&mut one)?!=0{
            return Err("DAV locked resource unexpectedly contains data".into());
        }
        Ok(())
    })();
    if let Err(e)=empty{let _=dav_unlock(client,url,token.as_str());return Err(e);}
    Ok(token)
}
fn dav_locked_put_reader<R:Read>(client:&Client,url:&str,token:&str,data:R,bytes:u64,
    collection:bool)->Result<()>{
    let condition=Zeroizing::new(if collection{format!("<{}> ({token})",client.config.endpoint)}else{format!("({token})")});
    let mut request=client.agent.request("PUT",url).set("Authorization",client.auth.as_str())
        .set("If",condition.as_str()).set("Content-Type","application/octet-stream")
        .set("Content-Length",&bytes.to_string());
    if collection{request=request.set("If-None-Match","*");}
    let r=request.send(ThrottledReader::new(data,client.limits.clone())?);
    match r{
        Ok(r) if (collection&&r.status()==201)||(!collection&&matches!(r.status(),200|201|204))=>Ok(()),
        _=>Err("DAV locked write rejected or uncertain; inspect target, do not overwrite".into()),
    }
}
fn dav_locked_put(client:&Client,url:&str,token:&str,data:&[u8])->Result<()>{
    dav_locked_put_reader(client,url,token,std::io::Cursor::new(data),data.len() as u64,false)
}
fn dav_readback(client:&Client,url:&str,expected_bytes:u64,expected:&str)->Result<()>{
    let response=client.agent.get(url).set("Authorization",client.auth.as_str())
        .set("Accept-Encoding","identity").call().map_err(|_|"Remote restore GET verification failed; inspect target")?;
    if response.status()!=200||response.header("Content-Encoding").is_some_and(|s|!s.eq_ignore_ascii_case("identity")){
        return Err("Remote restore did not return complete unencoded bytes".into());
    }
    let proof=std::cell::RefCell::new(SourceProof{bytes:0,hash:Sha256::new()});
    let guarded=SourceReader{source:response.into_reader(),proof:&proof,limit:expected_bytes};
    let mut reader=ThrottledReader::new(guarded,client.limits.clone())?;
    std::io::copy(&mut reader,&mut std::io::sink())?;
    let p=proof.borrow();
    if p.bytes!=expected_bytes||hex::encode(p.hash.clone().finalize())!=expected{
        return Err("Remote restore readback differs; inspect target, do not overwrite".into());
    }
    Ok(())
}
/// Challenge the actual destination with an exclusive synthetic reservation.
/// The account needs create/read/delete for this disposable probe. Never
/// auto-delete a real recovery object, including incomplete lock-null data.
fn attest_exclusive_lock(client:&Client)->Result<()>{
    let name=format!("mb-lock-probe-{:032x}.txt",rand::random::<u128>());
    let mut url=Url::parse(&client.config.endpoint)?;
    {let mut p=url.path_segments_mut().map_err(|_|"Invalid DAV collection")?;
     p.pop_if_empty().push(&name);}
    let url=url.as_str();let token=dav_lock_new(client,url)?;
    const TEST:&[u8]=b"multi-backup synthetic lock capability proof";
    let outcome=(||->Result<()>{
        // A second exclusive LOCK and a PUT without the token must fail.
        match dav_lock_request(client,url).send_string(DAV_LOCK_BODY){
            Err(ureq::Error::Status(423,_))=>{},
            _=>return Err("DAV server did not deny competing exclusive lock".into()),
        }
        match client.agent.request("PUT",url).set("Authorization",client.auth.as_str()).send_bytes(b"forbidden"){
            Err(ureq::Error::Status(423|412,_))=>{},
            _=>return Err("DAV server did not deny write without lock token".into()),
        }
        dav_locked_put(client,url,token.as_str(),TEST)?;
        dav_readback(client,url,TEST.len() as u64,&hex::encode(Sha256::digest(TEST)))?;
        Ok(())
    })();
    dav_unlock(client,url,token.as_str())?;
    match client.agent.request("DELETE",url).set("Authorization",client.auth.as_str()).call(){
        Ok(r) if matches!(r.status(),200|204)=>{},
        _=>return Err("DAV synthetic lock probe cleanup uncertain; no restore attempted".into()),
    }
    match client.agent.request("HEAD",url).set("Authorization",client.auth.as_str()).call(){
        Err(ureq::Error::Status(404,_))=>{},
        _=>return Err("DAV synthetic probe cleanup not verified; no restore attempted".into()),
    }
    outcome
}

// Legacy lock-null servers (notably Apache mod_dav_fs) may return 200
// for a LOCK on an absent leaf. Never interpret that as creation. Instead
// reserve the existing recovery collection with an exclusive depth-infinity
// lock and recheck target absence UNDER that lock. All writers must honor
// the same lock authority; the collection must be dedicated to recovery.
fn dav_collection_lock(client:&Client)->Result<Zeroizing<String>>{
    let url=&client.config.endpoint;
    let r=dav_lock_request(client,url).set("Depth","infinity").send_string(DAV_LOCK_BODY)
        .map_err(|_|"DAV recovery collection exclusive lock rejected or busy")?;
    let token=lock_token(r.header("Lock-Token").ok_or("DAV collection lock token missing")?)?;
    if r.status()!=200{
        dav_unlock(client,url,token.as_str())?;
        return Err("DAV expected existing recovery collection lock HTTP 200".into());
    }
    Ok(token)
}
fn dav_absent_url(client:&Client,url:&str)->Result<()>{
    match client.agent.request("HEAD",url).set("Authorization",client.auth.as_str()).call(){
        Err(ureq::Error::Status(404,_))=>Ok(()),
        _=>Err("DAV target not proven absent under exclusive collection lock".into()),
    }
}
fn dav_collection_put(client:&Client,url:&str,token:&str,data:&[u8])->Result<()>{
    dav_locked_put_reader(client,url,token,std::io::Cursor::new(data),data.len() as u64,true)
}
fn attest_collection_lock(client:&Client,token:&str)->Result<()>{
    let mut url=Url::parse(&client.config.endpoint)?;
    {let mut p=url.path_segments_mut().map_err(|_|"Invalid DAV collection")?;
     p.pop_if_empty().push(&format!("mb-collection-probe-{:032x}.txt",rand::random::<u128>()));}
    let url=url.as_str();dav_absent_url(client,url)?;
    // Challenge inherited depth-infinity locking on a previously absent
    // child, not merely on the collection itself.
    match dav_lock_request(client,&client.config.endpoint).set("Depth","infinity").send_string(DAV_LOCK_BODY){
        Err(ureq::Error::Status(423,_))=>{},
        _=>return Err("DAV competing collection LOCK was not refused".into()),
    }
    match client.agent.request("PUT",url).set("Authorization",client.auth.as_str()).send_bytes(b"synthetic forbidden"){
        Err(ureq::Error::Status(423|412,_))=>{},
        // Apache DAV reports a 424 child plus 423 locked parent via
        // Multi-Status for an unmapped child. This is not a success.
        Ok(r) if r.status()==207=>{
            let mut raw=Vec::new();
            r.into_reader().take(16385).read_to_end(&mut raw)?;
            let xml=std::str::from_utf8(&raw)?;
            if raw.len()>16384||!xml.contains("<D:status>HTTP/1.1 423 Locked</D:status>")||
                !xml.contains("<D:status>HTTP/1.1 424 Failed Dependency</D:status>"){
                return Err("DAV unexpected tokenless child multistatus".into());
            }
        },
        _=>return Err("DAV inherited lock failed to deny tokenless child creation".into()),
    }
    dav_absent_url(client,url)?;
    const TEST:&[u8]=b"multi-backup inherited collection lock proof";
    dav_collection_put(client,url,token,TEST)?;
    let outcome=(||->Result<()>{
        match client.agent.request("PUT",url).set("Authorization",client.auth.as_str()).send_bytes(b"synthetic forbidden overwrite"){
            Err(ureq::Error::Status(423|412,_))=>{},
            _=>return Err("DAV inherited lock failed to deny tokenless child overwrite".into()),
        }
        let condition=Zeroizing::new(format!("<{}> ({token})",client.config.endpoint));
        match client.agent.request("PUT",url).set("Authorization",client.auth.as_str())
            .set("If",condition.as_str()).set("If-None-Match","*").send_bytes(b"synthetic duplicate"){
            Err(ureq::Error::Status(412,_))=>{},
            _=>return Err("DAV collection-locked conditional duplicate was not refused".into()),
        }
        dav_readback(client,url,TEST.len() as u64,&hex::encode(Sha256::digest(TEST)))
    })();
    let condition=Zeroizing::new(format!("<{}> ({token})",client.config.endpoint));
    match client.agent.request("DELETE",url).set("Authorization",client.auth.as_str())
        .set("If",condition.as_str()).call(){
        Ok(r) if matches!(r.status(),200|204)=>{},
        _=>return Err("DAV collection probe cleanup uncertain; no restore attempted".into()),
    }
    dav_absent_url(client,url)?;
    outcome
}
fn restore_with_collection_lock(client:&Client,url:&str,data:&[u8],expected_bytes:u64,expected:&str)->Result<()>{
    let token=dav_collection_lock(client)?;
    let outcome=(||->Result<()>{
        attest_collection_lock(client,token.as_str())?;
        dav_absent_url(client,url)?;
        dav_collection_put(client,url,token.as_str(),data)?;
        dav_readback(client,url,expected_bytes,expected)
    })();
    dav_unlock(client,&client.config.endpoint,token.as_str())?;
    outcome
}

#[derive(Clone,Copy)]
enum GenericLockMode{Resource,Collection}
fn generic_lock_mode(client:&Client)->Result<GenericLockMode>{
    match attest_exclusive_lock(client){
        Ok(())=>Ok(GenericLockMode::Resource),
        Err(e) if e.to_string()=="DAV lock did not create an unmapped resource; no data write"=>
            Ok(GenericLockMode::Collection),
        Err(e)=>Err(e),
    }
}
fn publish_locked_ciphertext(client:&Client,mode:GenericLockMode,name:&str,source:&Path,
    bytes:u64,expected:&str)->Result<()>{
    // Archive and marker are verified owner-created temporary ordinary files.
    // Stream from disk; never stage plaintext. Lock is held through readback.
    // Fail before upload if the configured throttle alone exceeds the
    // requested 300-second lease budget. Larger/slow transfer renewal is not
    // yet qualified; an interrupted target is never blindly deleted.
    if let Some(rate)=client.limits.max_transfer_bytes_per_sec{
        if bytes.saturating_mul(2)>rate.saturating_mul(180){
            return Err("DAV transfer exceeds bounded lock lease at configured rate".into());
        }
    }
    let file=File::open(source)?;
    if !file.metadata()?.is_file()||file.metadata()?.len()!=bytes||bytes==0{
        return Err("DAV ciphertext source changed before locked publication".into());
    }
    let url=client.config.target(name)?;
    let collection=matches!(mode,GenericLockMode::Collection);
    let token=if collection{dav_collection_lock(client)?}else{dav_lock_new(client,&url)?};
    let outcome=(||->Result<()>{
        if collection{
            attest_collection_lock(client,token.as_str())?;
            dav_absent_url(client,&url)?;
        }
        dav_locked_put_reader(client,&url,token.as_str(),file,bytes,collection)?;
        dav_readback(client,&url,bytes,expected)
    })();
    let lock_url=if collection{client.config.endpoint.as_str()}else{url.as_str()};
    dav_unlock(client,lock_url,token.as_str())?;
    outcome
}

/// Explicit, bounded plaintext R-Out to a distinct new account object.
/// Authenticated chunk recovery and guarded create-only plaintext publication.
pub fn signed_restore_pinned_file(config:Config,provider:&str,source_name_arg:&str,
    new_name:&str,expected_bytes:u64,expected_sha:&str,root:&Path,identity:&Path,
    id:&str,rate:Option<u64>,password:&str)->Result<serde_json::Value>{
    let client=Client::new_explicit(config,rate,password)?;
    restore_source_client(client,provider,source_name_arg,new_name,expected_bytes,expected_sha,root,identity,id)
}
fn restore_source_client(client:Client,provider:&str,source_name_arg:&str,
    new_name:&str,expected_bytes:u64,expected_sha:&str,root:&Path,identity:&Path,id:&str)->Result<serde_json::Value>{
    if !matches!(provider,"owncloud"|"nextcloud"|"webdav") || !source_name(source_name_arg) ||
        !source_name(new_name) || new_name==source_name_arg || expected_bytes==0 ||
        expected_bytes>8*1024*1024 || expected_sha.len()!=64 ||
        !expected_sha.bytes().all(|b|b.is_ascii_hexdigit()){
        return Err("Invalid remote single-file restore or 8 MiB cap".into());
    }
    let store=crate::chunk_store::Store::open(root,identity)?;
    let logical=format!("cloud-dav/{provider}/{source_name_arg}");
    let data=store.read_single_memory(identity,id,&logical,expected_bytes)?;
    let expected=expected_sha.to_ascii_lowercase();
    if hex::encode(Sha256::digest(data.as_slice()))!=expected{
        return Err("Recovered source differs from independent SHA256".into());
    }
    let mut url=Url::parse(&client.config.endpoint)?;
    {let mut parts=url.path_segments_mut().map_err(|_|"Invalid DAV collection")?;
     parts.pop_if_empty().push(new_name);}
    match client.agent.request("HEAD",url.as_str()).set("Authorization",client.auth.as_str()).call(){
        Err(ureq::Error::Status(404,_))=>{},
        _=>return Err("Remote restore target is not proven absent; no PUT".into()),
    }
    let mut lock_scope="none";
    if provider=="webdav"{
        // Only negotiate legacy behavior during the synthetic probe. Never
        // fall back or retry after an actual target operation has begun.
        match attest_exclusive_lock(&client){
            Err(e) if e.to_string()=="DAV lock did not create an unmapped resource; no data write"=>{
                restore_with_collection_lock(&client,url.as_str(),data.as_slice(),expected_bytes,&expected)?;
                lock_scope="collection-infinity";
            },
            Err(e)=>return Err(e),
            Ok(())=>{
        let token=dav_lock_new(&client,url.as_str())?;
        let outcome=(||->Result<()>{
            dav_locked_put(&client,url.as_str(),token.as_str(),data.as_slice())?;
            dav_readback(&client,url.as_str(),expected_bytes,&expected)?;
            Ok(())
        })();
        dav_unlock(&client,url.as_str(),token.as_str())?;
        outcome?;
        lock_scope="resource";
            }
        }
    }else{
        let response=client.agent.request("PUT",url.as_str())
            .set("Authorization",client.auth.as_str()).set("If-None-Match","*")
            .set("Content-Type","application/octet-stream")
            .set("Content-Length",&expected_bytes.to_string())
            .send(ThrottledReader::new(std::io::Cursor::new(data.as_slice()),client.limits.clone())?);
        match response{
            Ok(r) if r.status()==201=>{},
            Err(ureq::Error::Status(412,_))=>return Err("Remote restore refused overwrite".into()),
            _=>return Err("Remote restore outcome not confirmed; inspect target before retry".into()),
        }
        dav_readback(&client,url.as_str(),expected_bytes,&expected)?;
    }
    Ok(serde_json::json!({"provider":provider,"remote_file":new_name,"bytes":expected_bytes,
        "sha256":expected,"create_only":true,"independent_https_readback":true,
        "plaintext_remote_restore":true,"plaintext_spool":false,
        "exclusive_lock_probed":provider=="webdav","lock_scope":lock_scope}))
}
/// Dedicated generic HTTPS DAV source profile; no vendor-specific claims.
pub fn backup_pinned_file(config:Config,name:&str,expected_bytes:u64,expected_sha:&str,
    root:&Path,identity:&Path,label:&str,rate:Option<u64>)->Result<crate::chunk_store::LogicalBackup>{
    let _=(config,name,expected_bytes,expected_sha,root,identity,label,rate);
    Err("Static WebDAV execution retired; use approved signed module".into())
}
/// The exact collection URL and account are included in operator confirmation.
/// A deployment must enforce one shared exclusive lock authority; unqualified DAV backends
/// must not be used for this preview path.
pub fn restore_pinned_file(config:Config,name:&str,new_name:&str,expected_bytes:u64,
    expected_sha:&str,root:&Path,identity:&Path,id:&str,confirm:&str,
    rate:Option<u64>)->Result<serde_json::Value>{
    let _=(config,name,new_name,expected_bytes,expected_sha,root,identity,id,confirm,rate);
    Err("Static WebDAV execution retired; use approved signed module".into())
}
#[cfg(test)]
mod tests{
    #[test] fn pinned_source_rejects_unsafe_names_and_oversize_streams(){
        use super::*;
        for name in ["","../secret","a/b","a%2fb","https://host/file",".secret","a..b","a\\b","a?x","a#x"]{
            assert!(!source_name(name),"{name:?}");
        }
        assert!(source_name("payload-01.bin"));
        let proof=std::cell::RefCell::new(SourceProof{bytes:0,hash:Sha256::new()});
        let mut reader=SourceReader{source:&b"abcdef"[..],proof:&proof,limit:5};
        assert!(reader.read_to_end(&mut Vec::new()).is_err());
    }

    use super::*;
    #[test] fn reject_unsafe_destinations_and_cleartext(){
        for name in ["","/etc/passwd","../x.tar.gz.age","a//b.tar.gz.age",
            ".hidden.tar.gz.age","a.b.tar","a\\b.tar.gz.age",
            "bad\n.tar.gz.age","a..b.tar.gz.age"]{
            assert!(basename(name).is_err(),"{name:?}");
        }
        assert!(basename("ceph-2026_11.tar.gz.age").is_ok());
        let c=Config{endpoint:"https://backup.example.test/webdav/".into(),
            username:"ci-user".into()};
        assert!(c.check().is_ok());
        assert_eq!(c.target("backup.tar.gz.age").unwrap(),
                   "https://backup.example.test/webdav/backup.tar.gz.age");
    }
    #[test] fn reject_http_credentials_redirect_and_url_injection(){
        for endpoint in ["http://x.test/","https://user:pass@x.test/",
            "https://x.test/?token=123","https://x.test/no-trailing",
            "https://x.test/#fragment"]{
            assert!(Config{endpoint:endpoint.into(),username:"ci".into()}
              .check().is_err(),"{endpoint}");
        }
        assert!(Config{endpoint:"https://x.test/".into(),
            username:"ci:evil".into()}.check().is_err());
    }
}

// Signed task bridge: exact file transport, credentials never in environment.
// This is separate from the legacy full-directory/chunk scheduler.
pub struct SignedFileClient { client:Client, provider:String, write:bool }
impl SignedFileClient {
    pub fn new(config:Config,provider:&str,password:&str,write:bool,rate:Option<u64>)->Result<Self>{
        if !matches!(provider,"webdav"|"owncloud"|"nextcloud"){return Err("Unsupported signed DAV provider".into());}
        Self::new_locked_transport(config,provider,password,write,rate)
    }
    /// Provider-neutral DAV transport for an independently authenticated
    /// signed plugin. Non-legacy provider IDs always require generic locks.
    pub fn new_locked_transport(config:Config,provider:&str,password:&str,write:bool,rate:Option<u64>)->Result<Self>{
        if provider.is_empty()||provider.len()>64||!provider.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||b==b'-'){
            return Err("Invalid signed DAV provider identity".into());
        }
        Ok(Self{client:Client::new_explicit(config,rate,password)?,provider:provider.into(),write})
    }
    fn url(&self,name:&str)->Result<String>{
        if !source_name(name){return Err("Unsafe exact DAV filename".into());}
        let mut u=Url::parse(&self.client.config.endpoint)?;
        {let mut p=u.path_segments_mut().map_err(|_|"Invalid DAV collection")?;p.pop_if_empty().push(name);}
        Ok(u.to_string())
    }
    pub fn confirm(&self,name:&str)->String{
        format!("NEW-DAV:{}:{}:{}:{}",self.provider,self.client.config.endpoint,self.client.config.username,name)
    }
    pub fn get(&self,name:&str,version:&str,bytes:u64)->Result<ureq::Response>{
        if self.write||bytes==0||bytes>16*1024*1024||version.len()<3||version.len()>256||
           !version.starts_with('"')||!version.ends_with('"')||
           !version[1..version.len()-1].bytes().all(|b|b.is_ascii_graphic()&&b!=b'"'){
            return Err("Read-only strong ETag and bounded DAV object required".into());
        }
        let response=self.client.agent.get(&self.url(name)?).set("Authorization",self.client.auth.as_str())
            .set("If-Match",version).set("Accept-Encoding","identity").call()
            .map_err(|_|"Pinned DAV GET refused")?;
        if response.status()!=200||response.header("ETag")!=Some(version)||response.header("Content-Range").is_some()||
           response.header("Content-Encoding").is_some_and(|s|!s.eq_ignore_ascii_case("identity"))||
           response.header("Content-Length").is_some_and(|v|v.parse::<u64>().ok()!=Some(bytes)){
            return Err("DAV response does not match exact object evidence".into());
        }
        Ok(response)
    }
    pub fn put(&self,name:&str,data:&[u8],sha:&str)->Result<()>{
        if !self.write||data.is_empty()||data.len()>16*1024*1024||
           hex::encode(Sha256::digest(data))!=sha{return Err("Invalid bounded DAV publication".into());}
        let url=self.url(name)?;
        let c=&self.client;let bytes=data.len() as u64;
        dav_absent_url(c,&url)?;
        if let Some(rate)=c.limits.max_transfer_bytes_per_sec{
            if bytes.saturating_mul(2)>rate.saturating_mul(180){return Err("DAV transfer exceeds bounded lease".into());}
        }
        if !matches!(self.provider.as_str(),"owncloud"|"nextcloud"){
            match generic_lock_mode(c)?{
                GenericLockMode::Collection=>restore_with_collection_lock(c,&url,data,bytes,sha)?,
                GenericLockMode::Resource=>{
                    let token=dav_lock_new(c,&url)?;
                    let outcome=(||->Result<()>{dav_locked_put(c,&url,token.as_str(),data)?;dav_readback(c,&url,bytes,sha)})();
                    dav_unlock(c,&url,token.as_str())?;outcome?;
                }
            }
        }else{
            let response=c.agent.request("PUT",&url).set("Authorization",c.auth.as_str())
                .set("If-None-Match","*").set("Content-Type","application/octet-stream")
                .set("Content-Length",&bytes.to_string())
                .send(ThrottledReader::new(std::io::Cursor::new(data),c.limits.clone())?);
            match response{Ok(r) if r.status()==201=>{},_=>return Err("DAV conditional create not confirmed; inspect target".into())}
            dav_readback(c,&url,bytes,sha)?;
        }
        Ok(())
    }
}
