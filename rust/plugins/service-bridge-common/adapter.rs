//! Signed GitHub, Kubernetes and independent WORM storage tasks.
use serde_json::Value;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[cfg(target_os="linux")]
#[path="../database-snapshot-common/linux.rs"]mod common;
#[cfg(target_os="linux")]
mod linux{
    use super::*;
    use crate::adapter::common as c;
    use multi_backup_core::{github_client,cluster_resources,s3_vault,protected_config};
    use serde::Deserialize;
    use serde_json::json;
    use std::{fs,path::{Path,PathBuf},os::unix::fs::DirBuilderExt};
    use zeroize::{Zeroize,Zeroizing};
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Profile{provider:String,access:String,config:PathBuf}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct GitConfig{token_file:PathBuf,user_id:u64}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct GitImport{profile:PathBuf,output:PathBuf,identity:PathBuf,recipient:String,repository:String,repository_id:u64}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct GitRestore{profile:PathBuf,archive:PathBuf,identity:PathBuf,source:String,target:String,confirm:String}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct KubeImport{profile:PathBuf,root:PathBuf,identity:PathBuf,label:String}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct KubeRestore{profile:PathBuf,root:PathBuf,identity:PathBuf,id:String,confirm:String}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct WormProfile{config:PathBuf,credential:PathBuf}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct WormCredential{access_key:String,secret_key:String,session_token:Option<String>}
    impl Drop for WormCredential{fn drop(&mut self){self.access_key.zeroize();self.secret_key.zeroize();if let Some(v)=self.session_token.as_mut(){v.zeroize();}}}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct WormBackup{profile:PathBuf,source:PathBuf,confirm:String}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct WormRecover{profile:PathBuf,receipt:PathBuf,identity:PathBuf,destination:PathBuf,confirm:String}
    fn secret(path:&Path)->Result<()>{c::parent(path)?;let _raw=Zeroizing::new(protected_config::read_owner_only(path,65536)?);Ok(())}
    fn disjoint(root:&Path,paths:&[&Path])->Result<()>{
        if paths.iter().any(|p|p.starts_with(root)||root.starts_with(p)){return Err("Protected paths must be disjoint".into())}Ok(())
    }
    fn profile(id:&str,path:&Path,role:&str,others:&[&Path])->Result<PathBuf>{
        let p:Profile=c::profile(path)?;
        if p.provider!=id||p.access!=role||p.config==path||others.iter().any(|v|*v==path||*v==p.config){
            return Err("Distinct role-specific profile required".into());
        }
        c::parent(&p.config)?;Ok(p.config)
    }
    fn git_config(p:&Path,root:&Path,key:&Path,profile:&Path)->Result<GitConfig>{
        let v:GitConfig=c::profile(p)?;secret(&v.token_file)?;
        disjoint(root,&[p,key,profile,&v.token_file])?;
        if v.user_id==0||v.token_file==key||v.token_file==p||v.token_file==profile{return Err("Separate GitHub authority required".into())}Ok(v)
    }
    fn worm(p:&Path,outer:&Path,scope:&Path,role:s3_vault::CredentialRole,other:&[&Path])->Result<(s3_vault::Config,s3_vault::ScopedWormClient)>{
        let w:WormProfile=c::profile(p)?;
        if w.config==w.credential||w.config==outer||w.credential==outer||w.config==p||w.credential==p||
           other.iter().any(|v|*v==w.config||*v==w.credential){return Err("Separate WORM policy and principal required".into())}
        disjoint(scope,&[p,outer,&w.config,&w.credential])?;
        let cfg:s3_vault::Config=c::profile(&w.config)?;let k:WormCredential=c::profile(&w.credential)?;
        let client=s3_vault::ScopedWormClient::new(&cfg,&k.access_key,&k.secret_key,k.session_token.as_deref(),role)?;
        Ok((cfg,client))
    }
    pub fn run(id:&str,role:u32,body:&[u8])->Result<Value>{
        match (id,role){
            ("github",1)=>{
                let r:GitImport=serde_json::from_slice(body)?;
                c::parent(&r.output)?;c::absent(&r.output)?;secret(&r.identity)?;
                let p=profile(id,&r.profile,"backup-read",&[&r.identity,&r.output])?;
                let g=git_config(&p,&r.output,&r.identity,&r.profile)?;
                fs::DirBuilder::new().mode(0o700).create(&r.output)?;
                let b=github_client::backup_single_scoped(&r.output,&r.recipient,&r.identity,&r.repository,r.repository_id,g.user_id,&g.token_file)?;
                Ok(json!({"plugin":id,"direction":"b-in","encrypted":true,"verified":b["verified"],"repository_id":r.repository_id,"git_members":b["git_members"],"metadata_members":b["metadata_members"],"remote_modified":false}))
            }
            ("github",4)=>{
                let r:GitRestore=serde_json::from_slice(body)?;
                c::parent(&r.archive)?;secret(&r.identity)?;
                if r.archive==r.identity{return Err("Separate archive and identity required".into())}
                let p=profile(id,&r.profile,"restore-write",&[&r.archive,&r.identity])?;
                let g=git_config(&p,&r.archive,&r.identity,&r.profile)?;
                let b=github_client::restore_single_scoped(&r.archive,&r.identity,&r.source,&r.target,g.user_id,&r.confirm,&g.token_file)?;
                Ok(json!({"plugin":id,"direction":"r-out","repository_id":b["repository_id"],"private":b["private"],"actions_disabled":b["actions_disabled"],"create_only":b["create_only"],"independent_ref_readback":b["independent_ref_readback"],"metadata_lfs_restored":false}))
            }
            ("kubernetes",1)=>{
                let r:KubeImport=serde_json::from_slice(body)?;
                c::private_dir(&r.root)?;secret(&r.identity)?;
                let p=profile(id,&r.profile,"backup-read",&[&r.identity])?;
                let cfg=cluster_resources::Config::load(&p)?;secret(&cfg.token_file)?;
                disjoint(&r.root,&[&r.profile,&p,&cfg.token_file,&r.identity])?;
                if cfg.token_file==r.identity||cfg.token_file==p||cfg.token_file==r.profile||
                   cfg.resources!=vec!["services".to_owned()]{return Err("Signed scope requires Service-only export and separate RBAC token".into())}
                let b=cluster_resources::backup(&cfg,&r.root,&r.identity,&r.label)?;
                Ok(json!({"plugin":id,"direction":"b-in","id":b.id,"encrypted":true,"services_only":true,"secrets_read":false}))
            }
            ("kubernetes",4)=>{
                let r:KubeRestore=serde_json::from_slice(body)?;
                c::private_dir(&r.root)?;secret(&r.identity)?;
                if r.id.len()!=64||!r.id.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f')){return Err("Exact snapshot ID required".into())}
                let p=profile(id,&r.profile,"restore-write",&[&r.identity])?;
                let cfg=cluster_resources::RestoreConfig::load(&p)?;secret(&cfg.token_file)?;
                disjoint(&r.root,&[&r.profile,&p,&cfg.token_file,&r.identity])?;
                if cfg.token_file==r.identity||cfg.token_file==p||cfg.token_file==r.profile{return Err("Separate Kubernetes RBAC token required".into())}
                let b=cluster_resources::restore_services_scoped(&cfg,&r.root,&r.identity,&r.id,&r.confirm)?;
                Ok(json!({"plugin":id,"direction":"r-out","create_only":b["create_only"],"independent_readback":b["independent_readback"],"services_created":b["services_created"].as_array().map(|a|a.len()),"workloads_started":false,"pvc_data_restored":false}))
            }
            ("anti-ransomware-vault",2)=>{
                let r:WormBackup=serde_json::from_slice(body)?;
                c::private_dir(&r.source)?;
                let p=profile(id,&r.profile,"archive-write",&[])?;
                let (cfg,client)=worm(&p,&r.profile,&r.source,s3_vault::CredentialRole::WormWriter,&[])?;
                if r.confirm!=format!("NEW-WORM:{}:{}:{}",cfg.endpoint,cfg.bucket,cfg.prefix){return Err("Exact WORM destination confirmation required".into())}
                let b=client.backup(&r.source)?;
                Ok(json!({"plugin":id,"direction":"b-out","record":b,"compliance_locked":true,"writer_received_age_identity":false,"recovery_verified":false}))
            }
            ("anti-ransomware-vault",3)=>{
                let r:WormRecover=serde_json::from_slice(body)?;
                c::parent(&r.destination)?;c::absent(&r.destination)?;secret(&r.identity)?;
                if r.destination.starts_with("/dev")||r.destination.starts_with("/proc")||r.destination.starts_with("/sys"){return Err("Ordinary recovery directory required".into())}
                let p=profile(id,&r.profile,"recovery-read",&[&r.receipt,&r.identity])?;
                disjoint(&r.destination,&[&r.identity,&r.receipt])?;
                let (_,client)=worm(&p,&r.profile,&r.destination,s3_vault::CredentialRole::WormRecovery,&[&r.receipt,&r.identity])?;
                let pin:s3_vault::Record=c::profile(&r.receipt)?;
                if r.confirm!=format!("RECOVER-WORM:{}:{}",pin.id,r.destination.display()){return Err("Exact new WORM recovery confirmation required".into())}
                let b=client.recover(&pin,&r.identity,&r.destination)?;
                Ok(json!({"plugin":id,"direction":"r-in","id":b.id,"bytes":b.bytes,"sha256":b.sha256,"verified":true,"create_only":true,"compliance_locked":true,"root_compromise_certified":false}))
            }
            _=>Err("Unknown signed service role".into())
        }
    }
}
pub fn execute(id:&str,role:u32,body:&[u8])->Result<Value>{
    #[cfg(target_os="linux")]{linux::run(id,role,body)}
    #[cfg(not(target_os="linux"))]{let _=(id,role,body);Err("Signed service task requires Linux".into())}
}
