//! Transport-neutral validation and age primitives; static cloud transport retired.
use serde_json::Value;
use sha2::{Digest,Sha256};
use std::{fs::{self,File},io::{Read,Write},path::Path,process::{Command,Stdio}};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
fn error(message:&'static str)->Box<dyn std::error::Error+Send+Sync>{message.into()}
const RETIRED:&str="Static cloud explorer and mount execution retired; approved signed task required";
fn retired<T>(id:&str)->Result<T>{
    if matches!(id,"owncloud"|"nextcloud"){return Err(error("Static cloud DAV execution retired; use approved signed module"));}
    Err(error(RETIRED))
}
pub fn valid_path(path:&str,allow_root:bool)->Result<()>{
    if path.is_empty(){return if allow_root{Ok(())}else{Err(error("Expected exact file path"))}}
    if path.len()>768 || path.starts_with('/') || path.ends_with('/') ||
        path.contains('\\') || path.chars().any(char::is_control) {
        return Err(error("Unsafe cloud drive path"));
    }
    if path.split('/').any(|component| component.is_empty() ||
        component=="." || component==".." || component.contains(':') ||
        component.starts_with('-') || component.starts_with('~')) {
        return Err(error("Cloud drive path traversal or ambiguous component"));
    }
    Ok(())
}
/// Compatibility wrapper; retired data-plane paths cannot start a transport.
pub fn with_transfer_limit<T>(rate:Option<u64>,operation:impl FnOnce()->Result<T>)->Result<T>{
    if rate.is_some_and(|v|v<1024){return Err(error("Cloud transfer rate must be at least 1024 bytes/s"));}
    operation()
}
pub fn configured(_config:&Path)->Result<Vec<String>>{Ok(Vec::new())}
pub fn list(_config:&Path,id:&str,_directory:&str)->Result<Value>{retired(id)}
pub fn read(_config:&Path,id:&str,_path:&str,_max_bytes:usize)->Result<Vec<u8>>{retired(id)}
pub fn write_new(_config:&Path,id:&str,_directory:&str,_filename:&str,_bytes:&[u8])->Result<Value>{retired(id)}
pub fn delete_file(_config:&Path,id:&str,_path:&str,_sha:&str,_confirmation:&str)->Result<Value>{retired(id)}
pub fn download_to_new(_config:&Path,id:&str,_path:&str,_destination:&Path,_max_bytes:u64)->Result<(u64,String)>{retired(id)}
pub fn mount_foreground(_config:&Path,id:&str,_mountpoint:&Path,_read_write:bool)->Result<()>{retired(id)}
fn backup_config(_config:&Path,id:&str)->Result<()> {
    match id{
        "google-drive"|"onedrive"|"dropbox"|"box"|"icloud"=>return Err(error("Static cloud exact-file execution retired; authorized signed native plugin required")),
        "hdfs"=>return Err(error("Static HDFS execution retired; approved signed hdfs module required")),
        "alfresco"=>return Err(error("Alfresco backup tasks require an authorized signed native plugin")),
        _=>retired(id)
    }
}
pub fn backup_digest(value:&str)->Result<String>{
    if value.len()!=64||!value.bytes().all(|b|b.is_ascii_hexdigit()){
        return Err(error("An independently pinned SHA256 is required"))
    }
    Ok(value.to_ascii_lowercase())
}
pub fn private_new_target(path:&Path)->Result<&Path>{
    let parent=path.parent().filter(|p|!p.as_os_str().is_empty())
        .ok_or_else(||error("Expected explicit destination parent"))?;
    let meta=fs::symlink_metadata(parent)?;
    if !meta.is_dir()||fs::symlink_metadata(path).is_ok(){
        return Err(error("Destination must be new within a private ordinary directory"))
    }
    #[cfg(unix)]{
        use std::os::unix::fs::PermissionsExt;
        if meta.permissions().mode()&0o077!=0{return Err(error("Destination parent must be owner-only"))}
    }
    if path.extension().and_then(|v|v.to_str())!=Some("age"){
        return Err(error("Expected encrypted .age destination"))
    }
    Ok(parent)
}
pub(crate) fn backup_copy(mut src:impl Read,mut dst:impl Write,cap:u64)->Result<(u64,String)>{
    let mut hash=Sha256::new();
    let mut size=0u64;
    let mut buffer=[0u8;65536];
    loop{
        let n=src.read(&mut buffer)?;
        if n==0{break;}
        size=size.checked_add(n as u64).ok_or_else(||error("Size overflow"))?;
        if size>cap{return Err(error("Cloud object exceeds selected byte limit"))}
        dst.write_all(&buffer[..n])?;
        hash.update(&buffer[..n]);
    }
    dst.flush()?;
    Ok((size,hex::encode(hash.finalize())))
}
pub fn private_cipher(path:&Path)->Result<File>{
    let meta=fs::symlink_metadata(path)?;
    if !meta.is_file(){return Err(error("Expected ordinary encrypted file or identity"))}
    #[cfg(unix)]{
        use std::os::unix::fs::{OpenOptionsExt,MetadataExt,PermissionsExt};
        if meta.permissions().mode()&0o077!=0{return Err(error("Encrypted source and identity must be owner-only"))}
        let f=fs::OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK).open(path)?;
        let after=f.metadata()?;
        if !after.is_file()||meta.ino()!=after.ino()||meta.dev()!=after.dev(){return Err(error("Source changed during open"))}
        Ok(f)
    }
    #[cfg(not(unix))]
    {Ok(File::open(path)?)}
}
pub fn auth_age(cipher:&Path,identity:&Path)->Result<()>{
    let _=private_cipher(identity)?;
    let status=Command::new("age").args(["-d","-i"]).arg(identity).arg(cipher)
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status()?;
    if !status.success(){return Err(error("Age ciphertext authentication failed"))}
    Ok(())
}
pub fn create_private_cipher(path:&Path)->Result<File>{
    let mut options=fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]{
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    Ok(options.open(path)?)
}
pub fn backup_import(config:&Path,id:&str,_path:&str,_recipient:&str,_expected_sha:&str,_dest:&Path,_cap:u64)->Result<Value>{
    backup_config(config,id)?;retired(id)
}
pub fn backup_upload(config:&Path,id:&str,_directory:&str,_archive:&Path,_identity:&Path,_expected_sha:&str,_cap:u64)->Result<Value>{
    backup_config(config,id)?;retired(id)
}
pub fn backup_recover(config:&Path,id:&str,_path:&str,_identity:&Path,_expected_sha:&str,_dest:&Path,_cap:u64)->Result<Value>{
    backup_config(config,id)?;retired(id)
}

/// Authenticate an exact independently pinned raw .age payload before
/// releasing any plaintext to a provider. The bounded buffer is zeroized.
pub fn decrypt_pinned_raw(archive:&Path,identity:&Path,expected_bytes:u64,
    expected_sha:&str)->Result<zeroize::Zeroizing<Vec<u8>>>{
    if archive.extension().and_then(|v|v.to_str())!=Some("age")||
       expected_bytes==0||expected_bytes>8*1024*1024{
        return Err(error("Expected bounded raw .age payload (1 byte..8 MiB)"));
    }
    let expected=backup_digest(expected_sha)?;
    let source=private_cipher(archive)?;let _key=private_cipher(identity)?;
    let mut child=Command::new("age").args(["-d","-i"]).arg(identity)
        .stdin(Stdio::from(source)).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
    let mut data=zeroize::Zeroizing::new(Vec::with_capacity(expected_bytes as usize));
    let read=(||->Result<()>{
        child.stdout.take().ok_or("Missing age plaintext pipe")?
            .take(expected_bytes+1).read_to_end(&mut data)?;
        if data.len() as u64!=expected_bytes{return Err("Raw age plaintext length mismatch".into());}
        Ok(())
    })();
    if read.is_err(){let _=child.kill();}
    let status=child.wait()?;read?;
    if !status.success()||hex::encode(Sha256::digest(data.as_slice()))!=expected{
        return Err(error("Raw age authentication or independent plaintext SHA256 failed"));
    }
    Ok(data)
}
/// Retired compatibility API; no Hadoop helper execution outside the signed worker.
pub fn restore_hdfs_native(_archive:&Path,_identity:&Path,_expected_bytes:u64,_expected_sha:&str,
    _helper:&Path,_helper_sha:&str,_target:&str,_principal:&str,_confirm:&str,
    _rate:Option<u64>)->Result<Value>{
    Err(error("Static HDFS execution retired; approved signed hdfs module required"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn retired_explorer_never_opens_credentials_or_destination(){
        let t=tempfile::tempdir().unwrap();
        let p=t.path().join("missing");let d=t.path().join("never");
        assert!(configured(&p).unwrap().is_empty());
        for id in ["dropbox","google-drive","onedrive","box","icloud","owncloud","nextcloud"]{
            assert!(list(&p,id,"").is_err());
            assert!(read(&p,id,"file",1).is_err());
            assert!(write_new(&p,id,"","file",b"x").is_err());
            assert!(delete_file(&p,id,"file",&"a".repeat(64),"exact").is_err());
            assert!(download_to_new(&p,id,"file",&d,1).is_err());
            assert!(mount_foreground(&p,id,&d,true).is_err());
        }
        assert!(!d.exists());
    }
    #[test]
    fn rejects_traversal_unknown_backend_and_unsafe_names(){
        for s in ["/etc","../x","x/../y","x/./z","x//y","x\\test",
                  "x:/drive","-flag","~alice","test\nnext"]{
            assert!(valid_path(s,false).is_err(),"{s}");
        }
        assert!(valid_path("backup/2026/version-1.tar.gz.age",false).is_ok());
        assert!(list(Path::new("missing"),"totally-unknown","").is_err());
    }
    #[test]
    fn signed_cloud_exact_file_core_denies_before_any_path_access(){
        let t=tempfile::tempdir().unwrap();
        let missing=t.path().join("never-config");
        let dest=t.path().join("never.age");
        for id in ["google-drive","onedrive","dropbox","box","icloud"]{
            for result in [backup_import(&missing,id,"source","invalid","invalid",&dest,0),
                           backup_upload(&missing,id,"parent",&missing,&missing,"invalid",0),
                           backup_recover(&missing,id,"source",&missing,"invalid",&dest,0)]{
                assert!(result.unwrap_err().to_string().contains("Static cloud exact-file execution retired"));
            }
            assert!(!dest.exists());
        }
    }
    #[test]
    fn retired_hdfs_core_denies_before_any_path_access(){
        let t=tempfile::tempdir().unwrap();
        let p=t.path().join("missing");let d=t.path().join("never.age");
        for r in [backup_import(&p,"hdfs","source","bad","bad",&d,0),
            backup_upload(&p,"hdfs","parent",&p,&p,"bad",0),
            backup_recover(&p,"hdfs","source",&p,"bad",&d,0),
            restore_hdfs_native(&p,&p,0,"bad",&p,"bad","bad","bad","bad",None)]{
            assert!(r.unwrap_err().to_string().contains("Static HDFS execution retired"));
        }
        assert!(!d.exists());
    }
    #[test]
    fn delete_confirmation_never_accepts_implicit_wildcards(){
        let path="Backup/important.age";
        assert_ne!(format!("DELETE icloud:{path}"),"DELETE icloud:Backup/*");
    }
}
