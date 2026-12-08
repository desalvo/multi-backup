//! Client of the signed local append-only vault; no static provider execution.
use crate::{dynamic_plugins,dynamic_task::Role,protected_config};
use serde::Deserialize;
use serde_json::{json,Value};
use std::{path::{Path,PathBuf},time::Duration};
use zeroize::Zeroizing;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
const MODULE:&str="anti-ransomware-vault";
#[derive(Clone,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocalVault{
    root:PathBuf,module_root:PathBuf,policy:PathBuf,host:PathBuf,module_digest:String,
    writer_profile:PathBuf,recovery_profile:PathBuf,timeout_seconds:u64,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Profile{provider:String,access:String,root:PathBuf}
fn read<T:serde::de::DeserializeOwned>(p:&Path)->Result<T>{
    if !p.is_absolute()||p.canonicalize()?!=p{return Err("Canonical private local vault provision required".into());}
    let bytes=Zeroizing::new(protected_config::read_owner_only(p,16384)?);
    Ok(serde_json::from_slice(&bytes)?)
}
impl LocalVault{
    pub fn from_env()->Result<Option<Self>>{
        let Some(p)=std::env::var_os("MULTI_BACKUP_LOCAL_VAULT_SIGNED_CONFIG") else{return Ok(None)};
        let config:Self=read(Path::new(&p))?;
        config.check()?;
        Ok(Some(config))
    }
    pub fn require(root:&Path)->Result<Self>{
        let p=Self::from_env()?.ok_or("Signed local vault provision required; no static fallback")?;
        if root!=p.root{return Err("Local vault root differs from approved provision".into());}
        Ok(p)
    }
    pub fn root(&self)->&Path{&self.root}
    fn check(&self)->Result<()>{
        if !cfg!(target_os="linux"){return Err("Signed local vault requires Linux".into());}
        if !(1..=1800).contains(&self.timeout_seconds)||self.module_digest.len()!=64||
            !self.module_digest.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))||
            ![&self.root,&self.module_root,&self.policy,&self.host].iter().all(|p|p.is_absolute())||
            self.root.canonicalize()?!=self.root||self.writer_profile==self.recovery_profile{
            return Err("Invalid exact signed local vault provision".into());
        }
        for (path,access) in [(&self.writer_profile,"local-archive-write"),(&self.recovery_profile,"local-recovery-read")]{
            let p:Profile=read(path)?;
            if p.provider!=MODULE||p.access!=access||p.root!=self.root||
                path.starts_with(&self.root)||self.root.starts_with(path){
                return Err("Distinct private local vault profile with exact root required".into());
            }
        }
        Ok(())
    }
    fn task(&self,op:&str,role:Role,confirm:String,extra:Value)->Result<Value>{
        self.check()?;
        let profile=if role==Role::BackupOutput{&self.writer_profile}else{&self.recovery_profile};
        let mut req=json!({"operation":op,"profile":profile,"confirm":confirm});
        if let Some(fields)=extra.as_object(){for(k,v)in fields{req[k]=v.clone();}}
        let result=dynamic_plugins::execute_local_pinned(&self.module_root,&self.policy,MODULE,role,
            &self.host,&serde_json::to_vec(&req)?,Duration::from_secs(self.timeout_seconds),&self.module_digest)?;
        if result["plugin"]!=MODULE||result["direction"]!=role.as_str()||result["operation"]!=op||
            result["local_append_only_preview"]!=true||result["external_worm_verified"]!=false||
            result["root_compromise_certified"]!=false||!result["result"].is_object(){
            return Err("Invalid signed local preview receipt".into());
        }
        Ok(result["result"].clone())
    }
    pub fn init(&self,recipient:&str)->Result<Value>{
        self.task("local-vault-init-v1",Role::BackupOutput,format!("LOCAL-INIT:{}:{recipient}",self.root.display()),json!({"recipient":recipient}))
    }
    pub fn status(&self)->Result<Value>{
        self.task("local-vault-status-v1",Role::RestoreInput,format!("LOCAL-STATUS:{}",self.root.display()),json!({}))
    }
    pub fn list(&self)->Result<Value>{
        let v=self.task("local-vault-list-v1",Role::RestoreInput,format!("LOCAL-LIST:{}",self.root.display()),json!({}))?;
        if !v["snapshots"].is_array(){return Err("Invalid local vault inventory".into());}
        Ok(v["snapshots"].clone())
    }
    pub fn backup(&self,source:&Path)->Result<Value>{
        self.task("local-vault-backup-v1",Role::BackupOutput,format!("LOCAL-BACKUP:{}:{}",self.root.display(),source.display()),json!({"source":source}))
    }
    pub fn verify(&self,id:&str,key:&Path)->Result<Value>{
        self.task("local-vault-verify-v1",Role::RestoreInput,format!("LOCAL-VERIFY:{}:{id}:{}",self.root.display(),key.display()),json!({"id":id,"identity":key}))
    }
    pub fn restore(&self,id:&str,key:&Path,target:&Path)->Result<Value>{
        self.task("local-vault-restore-v1",Role::RestoreInput,format!("LOCAL-RESTORE:{}:{id}:{}:{}",self.root.display(),key.display(),target.display()),json!({"id":id,"identity":key,"destination":target}))
    }
}
