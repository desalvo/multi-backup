//! Fixed-provider signed service adapter.
use serde_json::Value;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[cfg(target_os="linux")]
mod linux{
 use super::*;
 use crate::guards::{common as c,profile,secret,disjoint};
 use crate::publication::publish_new;
 use serde::Deserialize;
 use serde_json::json;
 use std::path::{Path,PathBuf};
 use crate::github_native;
 use std::{fs,os::unix::fs::DirBuilderExt};
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct GitConfig{token_file:PathBuf,user_id:u64}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct GitImport{profile:PathBuf,output:PathBuf,identity:PathBuf,recipient:String,repository:String,repository_id:u64}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct GitRestore{profile:PathBuf,archive:PathBuf,identity:PathBuf,source:String,target:String,confirm:String}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct AccountImport{operation:String,profile:PathBuf,output:PathBuf,identity:PathBuf,recipient:String,resume:bool,max_runs:usize,confirm:String}
    fn account_import(body:&[u8])->Result<Value>{
        let r:AccountImport=serde_json::from_slice(body)?;
        if r.operation!="github-account-backup-v1"||r.max_runs>100_000{return Err("Invalid account backup scope".into());}
        c::private_dir(&r.output)?;secret(&r.identity)?;
        let p=profile("github",&r.profile,"account-backup-read",&[&r.identity,&r.output])?;
        let g=git_config(&p,&r.output,&r.identity,&r.profile)?;
        if r.confirm!=format!("GITHUB-ACCOUNT:{}:{}:{}:{}",g.user_id,r.output.display(),r.recipient,r.max_runs){return Err("Exact account backup confirmation required".into());}
        github_native::backup_account_scoped(&r.output,&r.recipient,&r.identity,r.resume,r.max_runs,g.user_id,&g.token_file)
    }
    fn git_config(p:&Path,root:&Path,key:&Path,profile:&Path)->Result<GitConfig>{
        let v:GitConfig=c::profile(p)?;secret(&v.token_file)?;
        disjoint(root,&[p,key,profile,&v.token_file])?;
        if v.user_id==0||v.token_file==key||v.token_file==p||v.token_file==profile{return Err("Separate GitHub authority required".into())}Ok(v)
    }
    pub fn run(id:&str,role:u32,body:&[u8])->Result<Value>{
        let envelope:Value=serde_json::from_slice(body)?;
        if envelope["operation"]=="github-account-backup-v1"{if id!="github"||role!=1{return Err("GitHub account backup requires B-In".into());}return account_import(body);}
        match (id,role){
            ("github",1)=>{
                let r:GitImport=serde_json::from_slice(body)?;
                c::parent(&r.output)?;c::absent(&r.output)?;secret(&r.identity)?;
                let p=profile(id,&r.profile,"backup-read",&[&r.identity,&r.output])?;
                let g=git_config(&p,&r.output,&r.identity,&r.profile)?;
                let b=publish_new(&r.output,|stage|{
                    fs::DirBuilder::new().mode(0o700).create(stage)?;
                    let path=stage.canonicalize()?;
                    github_native::backup_single_scoped(&path,&r.recipient,&r.identity,&r.repository,r.repository_id,g.user_id,&g.token_file)
                })?;
                Ok(json!({"plugin":id,"direction":"b-in","encrypted":true,"verified":b["verified"],"repository_id":r.repository_id,"git_members":b["git_members"],"metadata_members":b["metadata_members"],"remote_modified":false}))
            }
            ("github",4)=>{
                let r:GitRestore=serde_json::from_slice(body)?;
                c::parent(&r.archive)?;secret(&r.identity)?;
                if r.archive==r.identity{return Err("Separate archive and identity required".into())}
                let p=profile(id,&r.profile,"restore-write",&[&r.archive,&r.identity])?;
                let g=git_config(&p,&r.archive,&r.identity,&r.profile)?;
                let b=github_native::restore_single_scoped(&r.archive,&r.identity,&r.source,&r.target,g.user_id,&r.confirm,&g.token_file)?;
                Ok(json!({"plugin":id,"direction":"r-out","repository_id":b["repository_id"],"private":b["private"],"actions_disabled":b["actions_disabled"],"create_only":b["create_only"],"independent_ref_readback":b["independent_ref_readback"],"metadata_lfs_restored":false}))
            }
            _=>Err("Unknown signed service role".into())
        }
    }
}
pub fn execute(id:&str,role:u32,body:&[u8])->Result<Value>{
 if id!="github"{return Err("Wrong fixed provider".into());}
 #[cfg(target_os="linux")]{linux::run(id,role,body)}
 #[cfg(not(target_os="linux"))]{let _=(role,body);Err("Signed service task requires Linux".into())}
}
