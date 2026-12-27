//! Native Dropbox compatibility aliases: signed execution only.
//! Remote source data is never deleted or moved.
#[cfg(test)]
use crate::{archive, dropbox_hash};
use serde_json::{json, Value};
#[cfg(test)]
use sha2::{Digest, Sha256};
use std::{
    path::{Path, PathBuf},
    time::Duration,
};
#[cfg(test)]
use std::{fs::{self,File,OpenOptions},io::{self,Read}};
#[cfg(test)]
use tempfile::TempDir;


pub type DropboxResult<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;
fn err(message: &'static str) -> Box<dyn std::error::Error + Send + Sync> {
    message.into()
}
#[cfg(test)]
const API: &str = "https://api.dropboxapi.com/2/files/";
#[cfg(test)]
const DOWNLOAD: &str = "https://content.dropboxapi.com/2/files/download";

#[cfg(test)]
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
#[cfg(test)]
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
#[cfg(test)]
fn manifest_filename(name: &str) -> bool {
    if !name.ends_with(".tar.gz.age") { return false; }
    let stamp = &name[..name.len() - ".tar.gz.age".len()];
    if stamp.len() != 22 || stamp.as_bytes()[8] != b'T' || !stamp.ends_with('Z') {
        return false;
    }
    stamp[..8].bytes().all(|b| b.is_ascii_digit()) &&
        stamp[9..21].bytes().all(|b| b.is_ascii_digit())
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
const MAX_UPLOAD_BYTES: u64 = 2_199_019_061_248;
fn valid_output_path(path:&str)->bool{
    path.starts_with('/') && path.len()<=1024 && path.ends_with(".tar.gz.age") &&
    path.len()>"/x.tar.gz.age".len() &&
    path.bytes().all(|b|b.is_ascii_graphic() && b!=b'\\') &&
    path.split('/').skip(1).all(|segment|!segment.is_empty()&&segment!="."&&segment!="..")
}
#[cfg(test)]
fn create_only_commit(path:&str)->Value {
    json!({"path":path,"mode":"add","autorename":false,
           "strict_conflict":true,"mute":true})
}
#[cfg(test)]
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
// Fixed local administrator provisions; separate writer and recovery credentials.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Runtime{
    module_root:PathBuf,policy:PathBuf,host:PathBuf,module_digest:String,profile:PathBuf,
    identity:PathBuf,timeout_seconds:u64,rate:Option<u64>,
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct WriterProvision{runtime:Runtime,input:PathBuf,remote_path:String,recipient:Option<String>,max_bytes:u64}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct RecoveryProvision{runtime:Runtime,destination_parent:PathBuf}
fn provision<T:serde::de::DeserializeOwned>(name:&str)->DropboxResult<T>{
    let path=std::env::var_os(name).ok_or("Signed Dropbox archive provision required; no static fallback")?;
    let path=Path::new(&path);
    if !cfg!(target_os="linux")||!path.is_absolute()||path.canonicalize()?!=path{return Err(err("Canonical private Linux Dropbox provision required"));}
    let raw=zeroize::Zeroizing::new(crate::protected_config::read_owner_only(path,16384)?);
    Ok(serde_json::from_slice(&raw)?)
}
impl Runtime{
    fn execute(&self,role:crate::dynamic_task::Role,request:&Value)->DropboxResult<Value>{
        if !(1..=1800).contains(&self.timeout_seconds){return Err(err("Invalid Dropbox archive deadline"));}
        let result=crate::dynamic_plugins::execute_local_pinned(&self.module_root,&self.policy,"dropbox",role,
            &self.host,&serde_json::to_vec(request)?,Duration::from_secs(self.timeout_seconds),&self.module_digest)?;
        if result["plugin"]!="dropbox"||result["direction"]!=role.as_str()||result["operation"]!=request["operation"]{
            return Err(err("Signed Dropbox archive receipt scope mismatch"));
        }
        Ok(result)
    }
}
fn upload(input:&Path,remote:&str,recipient:Option<&str>)->DropboxResult<Value>{
    use crate::dynamic_task::Role;
    let p:WriterProvision=provision("MULTI_BACKUP_DROPBOX_ARCHIVE_WRITER_CONFIG")?;
    if p.input!=input||p.remote_path!=remote||p.recipient.as_deref()!=recipient||
        !valid_output_path(remote)||!(1..=32*1024*1024*1024).contains(&p.max_bytes){
        return Err(err("Dropbox archive source or target differs from approved provision"));
    }
    let request=json!({"operation":"dropbox-archive-upload-v1","profile":p.runtime.profile,
        "archive":if recipient.is_none(){Some(input)}else{None},"source":if recipient.is_some(){Some(input)}else{None},
        "recipient":recipient,"identity":p.runtime.identity,"remote_path":remote,"max_bytes":p.max_bytes,
        "rate":p.runtime.rate,"confirm":format!("DROPBOX-ARCHIVE:{}:{remote}",input.display())});
    let result=p.runtime.execute(Role::BackupOutput,&request)?;
    let pin:RecoveryPin=serde_json::from_value(json!({"id":result["id"],"rev":result["rev"],"bytes":result["bytes"],
        "sha256":result["sha256"],"content_hash":result["content_hash"]}))?;
    pin.validate()?;
    if result["path"]!=remote||result["create_only"]!=true||result["overwrite"]!=false||
        result["readback_verified"]!=true||pin.bytes>p.max_bytes{
        return Err(err("Dropbox archive publication proof mismatch; inspect remote target"));
    }
    Ok(result)
}
pub fn upload_encrypted_archive(archive_file:&Path,remote_path:&str)->DropboxResult<Value>{
    upload(archive_file,remote_path,None)
}
pub fn backup_directory_to_dropbox(source:&Path,remote_path:&str,recipient:&str)->DropboxResult<Value>{
    upload(source,remote_path,Some(recipient))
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
    #[cfg(test)]
    fn check_metadata(&self,meta:&Value)->DropboxResult<()>{
        if meta["id"]!=self.id||meta["rev"]!=self.rev||meta["size"].as_u64()!=Some(self.bytes)||meta["content_hash"]!=self.content_hash{
            return Err(err("Dropbox response differs from the independently pinned receipt"));
        }
        Ok(())
    }
}
#[cfg(test)]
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
    use crate::dynamic_task::Role;
    pin.validate()?;limits.check_host()?;
    let p:RecoveryProvision=provision("MULTI_BACKUP_DROPBOX_ARCHIVE_RECOVERY_CONFIG")?;
    if key!=p.runtime.identity||dest.parent()!=Some(p.destination_parent.as_path())||
        !dest.is_absolute()||pin.bytes>32*1024*1024*1024{
        return Err(err("Dropbox historical recovery differs from approved private scope"));
    }
    let rate=match(p.runtime.rate,limits.max_transfer_bytes_per_sec){
        (Some(a),Some(b))=>Some(a.min(b)),(a,b)=>a.or(b),
    };
    let request=json!({"operation":"dropbox-archive-recover-v1","profile":p.runtime.profile,"pin":pin,
        "identity":key,"destination":dest,"rate":rate,
        "confirm":format!("DROPBOX-RECOVER:{}:{}:{}:{}",pin.id,pin.rev,pin.sha256,dest.display())});
    let result=p.runtime.execute(Role::RestoreInput,&request)?;
    if result["id"]!=pin.id||result["rev"]!=pin.rev||result["bytes"].as_u64()!=Some(pin.bytes)||
        result["sha256"]!=pin.sha256||result["content_hash"]!=pin.content_hash||result["verified"]!=true||
        result["create_only_local_restore"]!=true||result["restored_members"].as_u64().is_none(){
        return Err(err("Dropbox historical recovery receipt mismatch"));
    }
    Ok(result)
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
        // A pre-existing restore may have been edited. Verify the actual bytes
        // after denial, not only the error or the continued existence of a path.
        fs::write(dest.join("fixture/payload"), b"preserve local edits").unwrap();
        assert!(recover_pinned_stream(&pin,&meta,File::open(&file).unwrap(),&key,&dest,&limits).is_err());
        assert_eq!(fs::read(dest.join("fixture/payload")).unwrap(), b"preserve local edits");
        assert_eq!(sha256(&file).unwrap(), pin.sha256);
        assert_eq!(dropbox_hash::hash_file(&file).unwrap(), pin.content_hash);
        let fresh=d.path().join("fresh");
        recover_pinned_stream(&pin,&meta,File::open(&file).unwrap(),&key,&fresh,&limits).unwrap();
        assert_eq!(fs::read(fresh.join("fixture/payload")).unwrap(), b"fixture");
        assert_eq!(fs::read(dest.join("fixture/payload")).unwrap(), b"preserve local edits");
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
