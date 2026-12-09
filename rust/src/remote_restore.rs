//! Explicit, non-overwriting remote restoration from authentic age archives.
//! No remote operation occurs during preview/list/verification; all remote
//! writes are only reachable through dedicated user-requested CLI commands.
use serde_json::{json, Value};
use std::{path::Path,time::Duration};

pub type RestoreResult<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;
fn err(message: &'static str) -> Box<dyn std::error::Error + Send + Sync> {
    message.into()
}
pub fn github_slug(slug: &str) -> RestoreResult<(&str, &str)> {
    let parts: Vec<_> = slug.split('/').collect();
    if parts.len() != 2 || parts.iter().any(|p| {
        p.is_empty() || p.len() > 100 || *p == "." || *p == ".." ||
        !p.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    }) {
        return Err(err("Target must be a safe GitHub owner/new-repository slug"));
    }
    Ok((parts[0], parts[1]))
}
enum Identity<'a> {
    File(&'a Path),
    Memory(&'a [u8]),
}
/// Fixed private R-Out provision shared by native CLI and desktop.
/// No token is read by this broker and no decrypted key is written to disk.
fn signed_github_restore(archive_path:&Path,identity:Identity<'_>,target:&str,private:bool)->RestoreResult<String>{
    use crate::{dynamic_plugins,dynamic_task::Role,protected_config};
    use serde::Deserialize;
    use std::path::PathBuf;
    use zeroize::Zeroizing;
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Provision{module_root:PathBuf,policy:PathBuf,host:PathBuf,module_digest:String,profile:PathBuf,
        archive:PathBuf,archive_sha256:String,identity:PathBuf,source:String,target:String,user_id:u64,timeout_seconds:u64}
    let path=std::env::var_os("MULTI_BACKUP_GITHUB_RESTORE_SIGNED_CONFIG").ok_or("Signed GitHub restore provision required; no static fallback")?;
    let path=Path::new(&path);
    if !path.is_absolute()||path.canonicalize()?!=path{return Err(err("Canonical private GitHub restore provision required"));}
    let raw=Zeroizing::new(protected_config::read_owner_only(path,16384)?);
    let p:Provision=serde_json::from_slice(&raw)?;
    let (owner,name)=github_slug(target)?;github_slug(&p.source)?;
    if !private||target!=p.target||!name.starts_with("restored-")||archive_path!=p.archive||
        p.source==p.target||p.user_id==0||!(1..=1800).contains(&p.timeout_seconds)||
        crate::cloud_drive::backup_digest(&p.archive_sha256)?!=p.archive_sha256{
        return Err(err("GitHub restore differs from approved private new target"));
    }
    match identity{
        Identity::File(file) if file==p.identity=>{},
        Identity::Memory(secret)=>{
            let key=Zeroizing::new(protected_config::read_owner_only(&p.identity,65536)?);
            if key.as_slice()!=secret{return Err(err("Unlocked vault differs from provisioned recovery identity"));}
        }
        _=>return Err(err("Recovery identity differs from approved provision"))
    }
    let confirm=format!("NEW-GITHUB-PRIVATE:{owner}:{}:{name}",p.user_id);
    let request=json!({"profile":p.profile,"archive":archive_path,"archive_sha256":p.archive_sha256,
        "identity":p.identity,"source":p.source,"target":target,"confirm":confirm});
    let v=dynamic_plugins::execute_local_pinned(&p.module_root,&p.policy,"github",Role::RestoreOutput,&p.host,
        &serde_json::to_vec(&request)?,Duration::from_secs(p.timeout_seconds),&p.module_digest)?;
    if v["plugin"]!="github"||v["direction"]!="r-out"||v["target"]!=target||v["source"]!=p.source||
        v["archive_sha256"]!=p.archive_sha256||v["private"]!=true||v["actions_disabled"]!=true||
        v["create_only"]!=true||v["independent_ref_readback"]!=true||
        !v["repository_id"].as_u64().is_some_and(|id|id>0){
        return Err(err("Signed GitHub restore receipt mismatch; inspect uncertain target"));
    }
    Ok(format!("https://github.com/{target}"))
}
pub fn github_new_repository(archive_path:&Path,identity:&Path,target:&str,private:bool)->RestoreResult<String>{
    signed_github_restore(archive_path,Identity::File(identity),target,private)
}
pub fn github_new_repository_from_memory(archive_path:&Path,secret:&[u8],target:&str,private:bool)->RestoreResult<String>{
    signed_github_restore(archive_path,Identity::Memory(secret),target,private)
}
fn dropbox_target(path: &str) -> RestoreResult<()> {
    if !path.starts_with('/') || path.ends_with('/') || path.len() > 1024 ||
        path.contains('\n') || path.contains('\r') ||
        path.split('/').skip(1).any(|p| p.is_empty() || p == "." || p == "..") {
        return Err(err("Dropbox restore target must be a new absolute file path"));
    }
    Ok(())
}
pub fn dropbox_new_file(archive_path: &Path, identity: &Path,
                        target: &str) -> RestoreResult<Value> {
    dropbox_new_file_with(archive_path, Identity::File(identity), target,None)
}
pub fn dropbox_new_file_from_memory(archive_path: &Path, secret: &[u8],
                                    target: &str) -> RestoreResult<Value> {
    dropbox_new_file_with(archive_path, Identity::Memory(secret), target,None)
}
pub fn dropbox_new_file_for_account(archive_path:&Path,identity:&Path,
                                    target:&str,target_account:&str)->RestoreResult<Value>{
    dropbox_new_file_with(archive_path,Identity::File(identity),target,Some(target_account))
}
pub fn dropbox_new_file_for_account_from_memory(archive_path:&Path,secret:&[u8],
                                    target:&str,target_account:&str)->RestoreResult<Value>{
    dropbox_new_file_with(archive_path,Identity::Memory(secret),target,Some(target_account))
}
fn dropbox_new_file_with(archive_path:&Path,identity:Identity<'_>,target:&str,expected_account:Option<&str>)->RestoreResult<Value>{
    use crate::{dynamic_plugins,dynamic_task::Role,protected_config};
    use serde::Deserialize;
    use std::path::PathBuf;
    use zeroize::Zeroizing;
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Provision{module_root:PathBuf,policy:PathBuf,host:PathBuf,module_digest:String,profile:PathBuf,
        archive:PathBuf,archive_bytes:u64,archive_sha256:String,identity:PathBuf,remote_path:String,
        account_id:String,bytes:u64,sha256:String,rate:Option<u64>,timeout_seconds:u64}
    let path=std::env::var_os("MULTI_BACKUP_DROPBOX_PAYLOAD_RESTORE_SIGNED_CONFIG").ok_or("Signed Dropbox payload restore provision required; no static fallback")?;
    let path=Path::new(&path);if !path.is_absolute()||path.canonicalize()?!=path{return Err(err("Canonical private Dropbox provision required"));}
    let raw=Zeroizing::new(protected_config::read_owner_only(path,16384)?);
    let p:Provision=serde_json::from_slice(&raw)?;
    dropbox_target(target)?;
    if p.archive!=archive_path||p.remote_path!=target||expected_account.is_some_and(|s|s!=p.account_id)||
        !p.account_id.starts_with("dbid:")||!(1..=1800).contains(&p.timeout_seconds)||
        crate::cloud_drive::backup_digest(&p.archive_sha256)?!=p.archive_sha256||crate::cloud_drive::backup_digest(&p.sha256)?!=p.sha256{
        return Err(err("Dropbox restore differs from approved exact provision"));
    }
    match identity{
        Identity::File(file) if file==p.identity=>{},
        Identity::Memory(secret)=>{
            let key=Zeroizing::new(protected_config::read_owner_only(&p.identity,65536)?);
            if key.as_slice()!=secret{return Err(err("Unlocked vault differs from provisioned recovery identity"));}
        }
        _=>return Err(err("Recovery identity differs from approved provision"))
    }
    let confirm=format!("NEW-DROPBOX-PAYLOAD:{}:{}:{}:{}",p.account_id,target,p.archive_sha256,p.sha256);
    let req=json!({"operation":"dropbox-payload-restore-v1","profile":p.profile,"archive":archive_path,
        "archive_bytes":p.archive_bytes,"archive_sha256":p.archive_sha256,"identity":p.identity,
        "remote_path":target,"account_id":p.account_id,"bytes":p.bytes,"sha256":p.sha256,"rate":p.rate,"confirm":confirm});
    let v=dynamic_plugins::execute_local_pinned(&p.module_root,&p.policy,"dropbox",Role::RestoreOutput,&p.host,
        &serde_json::to_vec(&req)?,Duration::from_secs(p.timeout_seconds),&p.module_digest)?;
    if v["plugin"]!="dropbox"||v["direction"]!="r-out"||v["operation"]!="dropbox-payload-restore-v1"||
        v["account_id"]!=p.account_id||v["path"]!=target||v["archive_sha256"]!=p.archive_sha256||
        v["bytes"].as_u64()!=Some(p.bytes)||v["sha256"]!=p.sha256||v["create_only"]!=true||
        v["readback_verified"]!=true||v["plaintext_disk_spool"]!=false||
        !v["id"].as_str().is_some_and(|s|!s.is_empty())||!v["rev"].as_str().is_some_and(|s|!s.is_empty()){
        return Err(err("Signed Dropbox payload restore receipt mismatch; reconcile target"));
    }
    Ok(v)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn safe_remote_targets_only() {
        for bad in ["old","/","/foo/../bar","/a//b","/a/\nname"] {
            assert!(dropbox_target(bad).is_err());
        }
        assert!(dropbox_target("/newdir/restored.txt").is_ok());
        assert!(github_slug("org/next-repo").is_ok());
        assert!(github_slug("org/../../bad").is_err());
    }
}
