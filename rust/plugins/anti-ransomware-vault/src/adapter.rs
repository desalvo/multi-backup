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
 use multi_backup_core::s3_vault;
 use zeroize::Zeroize;
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct WormProfile{config:PathBuf,credential:PathBuf}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct WormCredential{access_key:String,secret_key:String,session_token:Option<String>}
    impl Drop for WormCredential{fn drop(&mut self){self.access_key.zeroize();self.secret_key.zeroize();if let Some(v)=self.session_token.as_mut(){v.zeroize();}}}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct WormBackup{profile:PathBuf,source:PathBuf,confirm:String}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct WormRecover{profile:PathBuf,receipt:PathBuf,identity:PathBuf,destination:PathBuf,confirm:String}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct WormVerify{operation:String,profile:PathBuf,receipt:PathBuf,identity:PathBuf,confirm:String}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct WormPreflight{operation:String,profile:PathBuf,confirm:String}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct WormAdopt{operation:String,profile:PathBuf,identity:PathBuf,backup_id:String,manifest_version:String,confirm:String}
    fn worm(p:&Path,outer:&Path,scope:Option<&Path>,role:s3_vault::CredentialRole,other:&[&Path])->Result<(s3_vault::Config,s3_vault::ScopedWormClient)>{
        let w:WormProfile=c::profile(p)?;
        if w.config==w.credential||w.config==outer||w.credential==outer||w.config==p||w.credential==p||
           other.iter().any(|v|*v==w.config||*v==w.credential){return Err("Separate WORM policy and principal required".into())}
        if let Some(scope)=scope{disjoint(scope,&[p,outer,&w.config,&w.credential])?;}
        let cfg:s3_vault::Config=c::profile(&w.config)?;let k:WormCredential=c::profile(&w.credential)?;
        let client=s3_vault::ScopedWormClient::new(&cfg,&k.access_key,&k.secret_key,k.session_token.as_deref(),role)?;
        Ok((cfg,client))
    }
    pub fn run(id:&str,role:u32,body:&[u8])->Result<Value>{
        let value:Value=serde_json::from_slice(body)?;
        if value["operation"].as_str().is_some_and(|op|op.starts_with("local-vault-")){
            return crate::local_preview::run(role,body);
        }
        if value["operation"]=="worm-adopt-receipt-v1"{
            if id!="anti-ransomware-vault"||role!=3{return Err("WORM receipt adoption requires recovery-only role".into());}
            let r:WormAdopt=serde_json::from_slice(body)?;
            if r.operation!="worm-adopt-receipt-v1"||r.confirm!=format!("ADOPT-WORM:{}:{}",r.backup_id,r.manifest_version){
                return Err("Exact historical WORM manifest confirmation required".into());
            }
            secret(&r.identity)?;
            let p=profile(id,&r.profile,"recovery-read",&[&r.identity])?;
            let (_,client)=worm(&p,&r.profile,Some(&r.identity),s3_vault::CredentialRole::WormRecovery,&[&r.identity])?;
            let record=client.adopt_pinned_receipt(&r.backup_id,&r.manifest_version,&r.identity)?;
            return Ok(json!({"plugin":id,"direction":"r-in","operation":r.operation,
                "record":record,"verified":true,"compliance_locked":true,"plaintext_published":false,
                "root_compromise_certified":false}));
        }
        if value["operation"]=="worm-preflight-v1"{
            if id!="anti-ransomware-vault"||!matches!(role,2|3){return Err("WORM preflight requires exact writer or recovery role".into());}
            let r:WormPreflight=serde_json::from_slice(body)?;
            if r.operation!="worm-preflight-v1"{return Err("Invalid WORM preflight".into());}
            let (access,direction,principal)=if role==2{
                ("archive-write","b-out",s3_vault::CredentialRole::WormWriter)
            }else{("recovery-read","r-in",s3_vault::CredentialRole::WormRecovery)};
            let p=profile(id,&r.profile,access,&[])?;
            let (cfg,client)=worm(&p,&r.profile,None,principal,&[])?;
            if r.confirm!=format!("PREFLIGHT-WORM:{}:{}:{}:{}",cfg.endpoint,cfg.bucket,cfg.prefix,direction){
                return Err("Exact WORM preflight scope required".into());
            }
            client.preflight()?;
            return Ok(json!({"plugin":id,"direction":direction,"operation":r.operation,
                "versioning_enabled":true,"default_compliance_lock":true,
                "read_only":true,"iam_denials_independently_certified":false}));
        }
        if value.get("operation").is_some(){
            if id!="anti-ransomware-vault"||role!=3||value["operation"]!="worm-verify-v1"{return Err("Unknown signed WORM operation or role".into());}
            let r:WormVerify=serde_json::from_slice(body)?;
            if r.operation!="worm-verify-v1"||r.receipt==r.identity{return Err("Distinct signed WORM receipt and identity required".into());}
            secret(&r.identity)?;
            let p=profile(id,&r.profile,"recovery-read",&[&r.receipt,&r.identity])?;
            let (_,client)=worm(&p,&r.profile,Some(&r.receipt),s3_vault::CredentialRole::WormRecovery,&[&r.receipt,&r.identity])?;
            let pin:s3_vault::Record=c::profile(&r.receipt)?;
            if r.confirm!=format!("VERIFY-WORM:{}:{}",pin.id,pin.manifest_version.as_deref().unwrap_or("")){
                return Err("Exact pinned WORM verification confirmation required".into());
            }
            let b=client.verify(&pin,&r.identity)?;
            return Ok(json!({"plugin":id,"direction":"r-in","operation":r.operation,"id":b.id,
                "bytes":b.bytes,"sha256":b.sha256,"verified":true,"compliance_locked":true,
                "plaintext_published":false,"root_compromise_certified":false}));
        }
        match (id,role){
            ("anti-ransomware-vault",2)=>{
                let r:WormBackup=serde_json::from_slice(body)?;
                c::private_dir(&r.source)?;
                let p=profile(id,&r.profile,"archive-write",&[])?;
                let (cfg,client)=worm(&p,&r.profile,Some(&r.source),s3_vault::CredentialRole::WormWriter,&[])?;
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
                let (_,client)=worm(&p,&r.profile,Some(&r.destination),s3_vault::CredentialRole::WormRecovery,&[&r.receipt,&r.identity])?;
                let pin:s3_vault::Record=c::profile(&r.receipt)?;
                if r.confirm!=format!("RECOVER-WORM:{}:{}",pin.id,r.destination.display()){return Err("Exact new WORM recovery confirmation required".into())}
                let b=publish_new(&r.destination,|stage|client.recover(&pin,&r.identity,stage))?;
                Ok(json!({"plugin":id,"direction":"r-in","id":b.id,"bytes":b.bytes,"sha256":b.sha256,"verified":true,"create_only":true,"compliance_locked":true,"root_compromise_certified":false}))
            }
            _=>Err("Unknown signed service role".into())
        }
    }
}
pub fn execute(id:&str,role:u32,body:&[u8])->Result<Value>{
 if id!="anti-ransomware-vault"{return Err("Wrong fixed provider".into());}
 #[cfg(target_os="linux")]{linux::run(id,role,body)}
 #[cfg(not(target_os="linux"))]{let _=(role,body);Err("Signed service task requires Linux".into())}
}
