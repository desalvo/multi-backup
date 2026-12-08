//! Fixed signed recursive Dropbox broker for CLI and desktop.
use crate::{dynamic_plugins,dynamic_task::Role,protected_config};
use serde::Deserialize;
use serde_json::{json,Value};
use std::{path::{Path,PathBuf},time::Duration};
use zeroize::Zeroizing;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Provision{
    module_root:PathBuf,policy:PathBuf,host:PathBuf,module_digest:String,profile:PathBuf,
    output:PathBuf,remote_path:String,recipient:String,timeout_seconds:u64,
    max_entries:usize,max_file_bytes:u64,max_total_bytes:u64,rate:Option<u64>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Profile{provider:String,access:String,config:PathBuf,ram_stage:PathBuf}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Account{provider:String,principal_id:String,parent_id:String,token_file:PathBuf,drive_id:Option<String>}
fn read<T:serde::de::DeserializeOwned>(p:&Path)->Result<T>{
    if !p.is_absolute()||p.canonicalize()?!=p{return Err("Canonical private Dropbox provision required".into());}
    let bytes=Zeroizing::new(protected_config::read_owner_only(p,16384)?);
    Ok(serde_json::from_slice(&bytes)?)
}
pub fn backup(output:&Path,remote:&str,recipient:&str,resume:bool)->Result<Value>{
    let path=std::env::var_os("MULTI_BACKUP_DROPBOX_TREE_SIGNED_CONFIG")
        .ok_or("Signed recursive Dropbox provision required; no static fallback")?;
    if !cfg!(target_os="linux"){return Err("Signed recursive Dropbox backup requires Linux".into());}
    let p:Provision=read(Path::new(&path))?;
    if output!=p.output||remote!=p.remote_path||recipient!=p.recipient||
        !remote.starts_with('/')||remote=="/"||remote.ends_with('/')||
        remote.split('/').skip(1).any(|s|s.is_empty()||s=="."||s=="..")||
        !(1..=1800).contains(&p.timeout_seconds){
        return Err("Dropbox source, output, recipient or deadline differs from approved provision".into());
    }
    let profile:Profile=read(&p.profile)?;
    let account:Account=read(&profile.config)?;
    if profile.provider!="dropbox"||profile.access!="recursive-backup-read"||account.provider!="dropbox"||
        account.drive_id.is_some()||profile.config==p.profile||account.token_file==profile.config||
        account.token_file==p.profile||!profile.ram_stage.is_absolute()||
        !account.principal_id.starts_with("dbid:")||!account.parent_id.starts_with("id:"){
        return Err("Explicit recursive Dropbox account and role profile required".into());
    }
    let confirm=format!("DROPBOX-TREE:{}:{}:{}:{}:{}",account.principal_id,account.parent_id,remote,output.display(),recipient);
    let req=json!({"operation":"dropbox-tree-backup-v1","profile":p.profile,"output":output,
        "remote_path":remote,"recipient":recipient,"resume":resume,"max_entries":p.max_entries,
        "max_file_bytes":p.max_file_bytes,"max_total_bytes":p.max_total_bytes,"rate":p.rate,"confirm":confirm});
    let value=dynamic_plugins::execute_local_pinned(&p.module_root,&p.policy,"dropbox",Role::BackupInput,
        &p.host,&serde_json::to_vec(&req)?,Duration::from_secs(p.timeout_seconds),&p.module_digest)?;
    let manifest=value["manifest"].as_str().ok_or("Missing signed Dropbox manifest")?;
    let manifest=Path::new(manifest);
    if value["plugin"]!="dropbox"||value["direction"]!="b-in"||value["operation"]!="dropbox-tree-backup-v1"||
        value["encrypted"]!=true||value["remote_modified"]!=false||value["source_unchanged"]!=true||
        value["plaintext_disk_spool"]!=false||manifest.parent()!=Some(output.join("dropbox/manifests").as_path())||
        !value["manifest_sha256"].as_str().is_some_and(|s|crate::cloud_drive::backup_digest(s).is_ok()){
        return Err("Invalid recursive signed Dropbox receipt; inspect uncertain state".into());
    }
    Ok(value)
}
