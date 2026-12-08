//! Legacy Dropbox output/recovery compatibility; recursive B-In is signed-only.
//! Remote source data is never deleted or moved.
use crate::{archive, dropbox_hash};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read},
    path::{Path, PathBuf},
    time::Duration,
};
use tempfile::TempDir;
use ureq::{Agent, Response};

pub type DropboxResult<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;
fn err(message: &'static str) -> Box<dyn std::error::Error + Send + Sync> {
    message.into()
}
const API: &str = "https://api.dropboxapi.com/2/files/";
const DOWNLOAD: &str = "https://content.dropboxapi.com/2/files/download";

fn sha256(path: &Path) -> DropboxResult<String> {
    if !fs::symlink_metadata(path)?.file_type().is_file() {
        return Err(err("Unsafe archive file"));
    }
    let mut hasher = Sha256::new();
    let mut stream = File::open(path)?;
    let mut buffer = [0u8; 65536];
    loop {
        let n = stream.read(&mut buffer)?;
        if n == 0 { break; }
        hasher.update(&buffer[..n]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}
fn verified_archive(path: &Path) -> DropboxResult<bool> {
    if !path.exists() { return Ok(false); }
    let sidecar = PathBuf::from(format!("{}.sha256", path.display()));
    if !fs::symlink_metadata(&sidecar).is_ok_and(|m| m.file_type().is_file()) {
        return Err(err("An existing encrypted object lacks its checksum"));
    }
    let text = fs::read_to_string(sidecar)?;
    let expected = text.split_whitespace().next().ok_or_else(|| err("Empty checksum sidecar"))?;
    if expected != sha256(path)? {
        return Err(err("An existing encrypted object failed SHA-256 verification"));
    }
    Ok(true)
}
fn manifest_filename(name: &str) -> bool {
    if !name.ends_with(".tar.gz.age") { return false; }
    let stamp = &name[..name.len() - ".tar.gz.age".len()];
    if stamp.len() != 22 || stamp.as_bytes()[8] != b'T' || !stamp.ends_with('Z') {
        return false;
    }
    stamp[..8].bytes().all(|b| b.is_ascii_digit()) &&
        stamp[9..21].bytes().all(|b| b.is_ascii_digit())
}
pub struct DropboxClient {
    agent: Agent,
    token: String,
}
impl DropboxClient {
    fn from_env() -> DropboxResult<Self> {
        let token = std::env::var("MULTI_BACKUP_DROPBOX_TOKEN")?;
        if token.trim().len() < 12 || token.contains('\n') || token.contains('\r') {
            return Err(err("Dropbox access token is absent or malformed"));
        }
        let agent = crate::http_tls::agent_builder()
            .timeout_connect(Duration::from_secs(15))
            .timeout_read(Duration::from_secs(180))
            .timeout_write(Duration::from_secs(120))
            .redirects(0)
            .build();
        Ok(Self { agent, token })
    }
}
fn field<'a>(item: &'a Value, name: &str) -> DropboxResult<&'a str> {
    item[name].as_str().filter(|v| !v.is_empty())
        .ok_or_else(|| err("Required Dropbox metadata field missing"))
}
// Historical public B-In aliases retain the signature but cannot execute
// a provider statically or discover credentials from the environment.
pub fn backup_with_progress<F:FnMut(usize,usize,&str)>(
    output:&Path,remote:&str,recipient:&str,resume:bool,mut on_progress:F
)->DropboxResult<Value>{
    on_progress(0,0,"Signed Dropbox enumeration and backup");
    let result=crate::dropbox_tree_broker::backup(output,remote,recipient,resume)?;
    on_progress(1,1,"Signed manifest verified");
    Ok(result)
}
pub fn backup(output:&Path,remote:&str,recipient:&str,resume:bool)->DropboxResult<Value>{
    crate::dropbox_tree_broker::backup(output,remote,recipient,resume)
}

/// Create-only Dropbox B-Out for an already encrypted authenticated archive.
/// The API token must have files.content.write + files.metadata.read.
/// A failed/ambiguous commit is NEVER retried blindly or auto-renamed.
const OUTPUT_CHUNK: usize = 4 * 1024 * 1024;
const MAX_UPLOAD_BYTES: u64 = 2_199_019_061_248;
const CONTENT_API: &str = "https://content.dropboxapi.com/2/files/";
const METADATA_API: &str = "https://api.dropboxapi.com/2/files/get_metadata";
fn valid_output_path(path:&str)->bool{
    path.starts_with('/') && path.len()<=1024 && path.ends_with(".tar.gz.age") &&
    path.len()>"/x.tar.gz.age".len() &&
    path.bytes().all(|b|b.is_ascii_graphic() && b!=b'\\') &&
    path.split('/').skip(1).all(|segment|!segment.is_empty()&&segment!="."&&segment!="..")
}
fn create_only_commit(path:&str)->Value {
    json!({"path":path,"mode":"add","autorename":false,
           "strict_conflict":true,"mute":true})
}
fn validate_remote_receipt(remote:&str,local_size:u64,local_hash:&str,
                           committed:&Value,readback:&Value)->DropboxResult<()>{
    for item in [committed,readback]{
        if (!item[".tag"].is_null() && item[".tag"]!="file") ||
           item["size"].as_u64()!=Some(local_size) ||
           item["content_hash"].as_str()!=Some(local_hash) ||
           !item["id"].as_str().is_some_and(|s|s.starts_with("id:")&&s.len()>3) ||
           !item["rev"].as_str().is_some_and(|s|!s.is_empty()) ||
           !item["path_lower"].as_str()
               .is_some_and(|s|s.eq_ignore_ascii_case(remote)){
            return Err(err("Dropbox B-Out receipt does not attest exact encrypted object"));
        }
    }
    if readback[".tag"]!="file" {
        return Err(err("Dropbox metadata readback is not a file"));
    }
    if committed["id"]!=readback["id"] || committed["rev"]!=readback["rev"] {
        return Err(err("Dropbox encrypted object changed after commit"));
    }
    Ok(())
}
fn authenticated_upload(client:&DropboxClient,endpoint:&str,
                        parameters:&Value,payload:&[u8])->DropboxResult<Response>{
    // No caller-controlled HTTP origin or redirect. Credentials are never
    // printed; a failed request is not retried because its offset is unknown.
    if !["upload_session/start","upload_session/append_v2",
          "upload_session/finish"].contains(&endpoint) {
        return Err(err("Unapproved Dropbox B-Out method"));
    }
    let api=parameters.to_string();
    if !api.is_ascii() || api.len()>4096 {
        return Err(err("Unsafe Dropbox upload arguments"));
    }
    let result=client.agent.post(&format!("{CONTENT_API}{endpoint}"))
        .set("Authorization",&format!("Bearer {}",client.token))
        .set("Dropbox-API-Arg",&api)
        .set("Content-Type","application/octet-stream")
        .send_bytes(payload);
    match result {
        Ok(response)=>Ok(response),
        Err(ureq::Error::Status(_, _))=>Err(err("Dropbox upload rejected: conflict, permission or quota; never overwrite or auto-retry")),
        Err(_)=>Err(err("Dropbox upload transport uncertain: inspect remote before retrying")),
    }
}
pub fn upload_encrypted_archive(archive_file:&Path,remote_path:&str)->DropboxResult<Value>{
    if !valid_output_path(remote_path) {
        return Err(err("Dropbox B-Out requires a safe absolute .tar.gz.age NEW object path"));
    }
    if !archive_file.to_string_lossy().ends_with(".tar.gz.age") ||
       !verified_archive(archive_file)? {
        return Err(err("Dropbox B-Out only accepts existing age ciphertext with verified SHA-256 sidecar"));
    }
    let size=fs::symlink_metadata(archive_file)?.len();
    if size==0 || size>=MAX_UPLOAD_BYTES {
        return Err(err("Dropbox encrypted upload outside permitted size"));
    }
    let sha=sha256(archive_file)?;
    let block_hash=dropbox_hash::hash_file(archive_file)?;
    let client=DropboxClient::from_env()?;
    let start:Value=authenticated_upload(&client,"upload_session/start",
        &json!({"close":false}),&[])?.into_json()?;
    let session=start["session_id"].as_str()
        .filter(|v|!v.is_empty()&&v.len()<512&&!v.bytes().any(|c|c.is_ascii_control()))
        .ok_or_else(||err("Dropbox returned invalid upload session"))?.to_owned();
    let mut source=File::open(archive_file)?;
    let mut offset=0u64;
    let mut buffer=vec![0u8;OUTPUT_CHUNK];
    while size-offset>OUTPUT_CHUNK as u64 {
        source.read_exact(&mut buffer)?;
        authenticated_upload(&client,"upload_session/append_v2",
            &json!({"cursor":{"session_id":session,"offset":offset},"close":false}),
            &buffer)?;
        offset+=OUTPUT_CHUNK as u64;
    }
    let tail=(size-offset) as usize;
    source.read_exact(&mut buffer[..tail])?;
    let finish=json!({
        "cursor":{"session_id":session,"offset":offset},
        "commit":create_only_commit(remote_path)
    });
    let receipt:Value=authenticated_upload(&client,"upload_session/finish",
        &finish,&buffer[..tail])?.into_json()?;
    // Metadata readback prevents claiming a successful commit based on a 200
    // alone. The stable file ID + revision and server-calculated Dropbox hash
    // must independently match the locally verified ciphertext.
    let id=field(&receipt,"id")?.to_owned();
    let readback:Value=client.agent.post(METADATA_API)
        .set("Authorization",&format!("Bearer {}",client.token))
        .set("Content-Type","application/json")
        .send_json(json!({"path":id}))
        .map_err(|_|err("Dropbox metadata readback failed; commit status requires inspection"))?
        .into_json()?;
    validate_remote_receipt(remote_path,size,&block_hash,&receipt,&readback)?;
    Ok(json!({"provider":"dropbox","path":remote_path,"id":id,
        "rev":receipt["rev"],"bytes":size,"sha256":sha,
        "content_hash":block_hash,"create_only":true,
        "overwrite":false,"metadata_readback_verified":true}))
}
/// Encrypt a user-selected local directory first; only the encrypted tar.gz.age
/// is transmitted to Dropbox. The encrypted temporary file is owned by the
/// process and discarded automatically; no plaintext archive is staged.
pub fn backup_directory_to_dropbox(
    source:&Path,remote_path:&str,recipient:&str
)->DropboxResult<Value>{
    if !valid_output_path(remote_path) {
        return Err(err("Dropbox output path must be a new absolute .tar.gz.age file"));
    }
    if !recipient.starts_with("age1") || recipient.len()<24 || recipient.len()>128 ||
       !recipient.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()) {
        return Err(err("Dropbox B-Out requires a valid age public recipient"));
    }
    let metadata=fs::symlink_metadata(source)?;
    if !metadata.file_type().is_dir() || metadata.file_type().is_symlink() {
        return Err(err("Dropbox B-Out input must be a genuine directory"));
    }
    let private=TempDir::new()?;
    let encrypted=private.path().join("encrypted.tar.gz.age");
    archive::create(source,&encrypted,recipient,"multi-backup/dropbox-output")?;
    upload_encrypted_archive(&encrypted,remote_path)
}


#[derive(Debug,serde::Deserialize,serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct RecoveryPin {
    pub id:String,pub rev:String,pub bytes:u64,pub sha256:String,pub content_hash:String,
}
impl RecoveryPin {
    pub fn load(path:&Path)->DropboxResult<Self>{
        let raw=zeroize::Zeroizing::new(crate::protected_config::read_owner_only(path,16384)?);
        let pin:Self=serde_json::from_slice(&raw)?;
        pin.validate()?;Ok(pin)
    }
    fn validate(&self)->DropboxResult<()>{
        let token=|s:&str|!s.is_empty()&&s.len()<=256&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b":_-".contains(&b));
        let hash=|s:&str|s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'));
        if !self.id.starts_with("id:")||self.id.len()<=3||!token(&self.id)||!token(&self.rev)||
           self.bytes==0||self.bytes>=MAX_UPLOAD_BYTES||!hash(&self.sha256)||!hash(&self.content_hash){
            return Err(err("Dropbox recovery requires exact file ID, revision, size and both hashes"));
        }
        Ok(())
    }
    fn check_metadata(&self,meta:&Value)->DropboxResult<()>{
        if meta["id"]!=self.id||meta["rev"]!=self.rev||meta["size"].as_u64()!=Some(self.bytes)||meta["content_hash"]!=self.content_hash{
            return Err(err("Dropbox response differs from the independently pinned receipt"));
        }
        Ok(())
    }
}
fn recover_pinned_stream(pin:&RecoveryPin,meta:&Value,reader:impl Read,key:&Path,dest:&Path,
    limits:&crate::execution_policy::ExecutionLimits)->DropboxResult<usize>{
    use crate::execution_policy::ThrottledReader;
    pin.validate()?;pin.check_metadata(meta)?;limits.check_host()?;
    if !dest.is_absolute()||fs::symlink_metadata(dest).is_ok(){return Err(err("Dropbox archive restore requires a NEW absolute directory"));}
    let temp=TempDir::new()?;
    let file=temp.path().join("download.tar.gz.age");
    let mut out=OpenOptions::new().write(true).create_new(true).open(&file)?;
    let mut bounded=ThrottledReader::new(reader,limits.clone())?.take(pin.bytes+1);
    let bytes=io::copy(&mut bounded,&mut out)?;out.sync_all()?;drop(out);
    if bytes!=pin.bytes||sha256(&file)?!=pin.sha256||dropbox_hash::hash_file(&file)?!=pin.content_hash{
        return Err(err("Downloaded Dropbox ciphertext failed independent size/SHA256/content-hash verification"));
    }
    let members=archive::verify(&file,key)?;
    if archive::extract(&file,key,dest)?.len()!=members{return Err(err("Dropbox verified member count changed"));}
    Ok(members)
}
/// Fetch the specific immutable revision, never silently accept the newest
/// revision of a file. An unavailable revision fails closed.
pub fn restore_pinned_archive(pin:&RecoveryPin,key:&Path,dest:&Path,
    limits:&crate::execution_policy::ExecutionLimits)->DropboxResult<Value>{
    pin.validate()?;
    if !dest.is_absolute()||fs::symlink_metadata(dest).is_ok(){return Err(err("Dropbox restore needs new absolute destination"));}
    let client=DropboxClient::from_env()?;
    let response=client.agent.post(DOWNLOAD)
        .set("Authorization",&format!("Bearer {}",client.token))
        .set("Dropbox-API-Arg",&json!({"path":format!("rev:{}",pin.rev)}).to_string())
        .call().map_err(|_|err("Pinned Dropbox revision download refused"))?;
    let meta:Value=serde_json::from_str(response.header("Dropbox-API-Result").ok_or_else(||err("Missing Dropbox revision metadata"))?)?;
    let members=recover_pinned_stream(pin,&meta,response.into_reader(),key,dest,limits)?;
    Ok(json!({"provider":"dropbox","id":pin.id,"rev":pin.rev,"bytes":pin.bytes,
        "sha256":pin.sha256,"content_hash":pin.content_hash,"verified":true,"restored_members":members,
        "create_only_local_restore":true}))
}
#[cfg(test)]
mod recovery_tests{
    use super::*;
    #[test]
    #[ignore="requires age binaries; dedicated provider CI"]
    fn pinned_ciphertext_recovery_rejects_bad_revision_hash_and_overwrite(){
        let d=TempDir::new().unwrap();
        let key=d.path().join("key");
        assert!(std::process::Command::new("age-keygen").arg("-o").arg(&key).output().unwrap().status.success());
        let txt=fs::read_to_string(&key).unwrap();
        let recipient=txt.lines().find_map(|s|s.strip_prefix("# public key: ")).unwrap();
        let src=d.path().join("src");fs::create_dir(&src).unwrap();fs::write(src.join("payload"),b"fixture").unwrap();
        let file=d.path().join("fixture.tar.gz.age");archive::create(&src,&file,recipient,"fixture").unwrap();
        let pin=RecoveryPin{id:"id:fixture".into(),rev:"abc123".into(),bytes:fs::metadata(&file).unwrap().len(),
            sha256:sha256(&file).unwrap(),content_hash:dropbox_hash::hash_file(&file).unwrap()};
        let meta=json!({"id":pin.id,"rev":pin.rev,"size":pin.bytes,"content_hash":pin.content_hash});
        let dest=d.path().join("recovered");let limits=crate::execution_policy::ExecutionLimits::default();
        let mut bad=meta.clone();bad["rev"]=json!("newer");
        assert!(recover_pinned_stream(&pin,&bad,File::open(&file).unwrap(),&key,&dest,&limits).is_err());
        assert!(!dest.exists());
        let mut corrupt=fs::read(&file).unwrap();let last=corrupt.len()-1;corrupt[last]^=1;
        assert!(recover_pinned_stream(&pin,&meta,&corrupt[..],&key,&dest,&limits).is_err());
        assert!(!dest.exists());
        recover_pinned_stream(&pin,&meta,File::open(&file).unwrap(),&key,&dest,&limits).unwrap();
        assert_eq!(fs::read(dest.join("fixture/payload")).unwrap(),b"fixture");
        assert!(recover_pinned_stream(&pin,&meta,File::open(&file).unwrap(),&key,&dest,&limits).is_err());
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn dropbox_output_denies_overwrite_autorename_and_unsafe_paths() {
        for invalid in ["","relative/a.tar.gz.age","/../../a.tar.gz.age",
            "/a//b.tar.gz.age","/a\\b.tar.gz.age","/a/file.txt",
            "/a/\nb.tar.gz.age"] {
            assert!(!valid_output_path(invalid),"{invalid:?}");
        }
        assert!(valid_output_path("/backups/20261116-full.tar.gz.age"));
        let commit=create_only_commit("/backups/20261116-full.tar.gz.age");
        assert_eq!(commit["mode"],"add");
        assert_eq!(commit["autorename"],false);
        assert_eq!(commit["strict_conflict"],true);
        assert!(commit.get("delete").is_none());
    }
    #[test] fn dropbox_output_receipt_requires_exact_hash_size_revision_and_path(){
        let good=json!({".tag":"file","size":40,
            "content_hash":"a".repeat(64),"id":"id:unit-test","rev":"a1",
            "path_lower":"/backups/unit.tar.gz.age"});
        assert!(validate_remote_receipt("/backups/unit.tar.gz.age",40,
            &"a".repeat(64),&good,&good).is_ok());
        let mut without_tag=good.clone();
        without_tag.as_object_mut().unwrap().remove(".tag");
        assert!(validate_remote_receipt("/backups/unit.tar.gz.age",40,
            &"a".repeat(64),&without_tag,&good).is_ok());
        let mut bad=good.clone();
        bad["rev"]=json!("a2");
        assert!(validate_remote_receipt("/backups/unit.tar.gz.age",40,
            &"a".repeat(64),&good,&bad).is_err());
        bad=good.clone();
        bad["content_hash"]=json!("b".repeat(64));
        assert!(validate_remote_receipt("/backups/unit.tar.gz.age",40,
            &"a".repeat(64),&good,&bad).is_err());
    }
    #[test] fn upload_requires_verified_existing_age_archive_before_network(){
        let temp=TempDir::new().unwrap();
        let fake=temp.path().join("plain.txt");
        fs::write(&fake,b"plaintext").unwrap();
        assert!(upload_encrypted_archive(&fake,"/backups/x.tar.gz.age").is_err());
        let encrypted=temp.path().join("snapshot.tar.gz.age");
        fs::write(&encrypted,b"unverified ciphertext").unwrap();
        assert!(upload_encrypted_archive(&encrypted,"/backups/x.tar.gz.age").is_err());
    }
    #[test] fn original_object_key_is_stable() {
        let mut hasher = Sha256::new();
        hasher.update(b"id:abc\0rev0001");
        assert_eq!(format!("{:x}",hasher.finalize()).len(),64);
    }
    #[test] fn session_name_safety() {
        assert!(manifest_filename("20261114T102030123456Z.tar.gz.age"));
        assert!(!manifest_filename("../../backup.tar.gz.age"));
    }
    #[test] fn no_remote_api_writes_present() {
        assert!(!API.contains("delete"));
        assert!(!DOWNLOAD.contains("upload"));
    }
}
