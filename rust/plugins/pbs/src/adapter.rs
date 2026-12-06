//! Fixed-provider signed execution, no static fallback.
use serde_json::Value;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[cfg(target_os="linux")]
mod linux{
 use super::*;
 use crate::guards::{common as c,secret,disjoint,scope,new_dest,snap,limits,publish_new};
 use serde::Deserialize;
 use serde_json::json;
 use std::path::PathBuf;
 use crate::pbs_native;
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Import{profile:PathBuf,root:PathBuf,identity:PathBuf,label:String,#[serde(default)]max_transfer_bps:Option<u64>}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct PbsExport{profile:PathBuf,recovery_profile:PathBuf,source:PathBuf,identity:PathBuf,recipient:String,confirm:String,#[serde(default)]max_transfer_bps:Option<u64>}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct PbsRecover{profile:PathBuf,pin:PathBuf,identity:PathBuf,destination:PathBuf,confirm:String,#[serde(default)]max_transfer_bps:Option<u64>}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Offline{root:PathBuf,identity:PathBuf,id:String,destination:PathBuf,confirm:String}
    fn transfer_limits(rate:Option<u64>)->Result<multi_backup_core::execution_policy::ExecutionLimits>{
        if rate==Some(0){return Err("Positive transfer rate required".into());}
        Ok(multi_backup_core::execution_policy::ExecutionLimits{max_transfer_bytes_per_sec:rate,..limits()})
    }
    pub fn run(id:&str,role:u32,body:&[u8])->Result<Value>{
        match (id,role){
            ("pbs",1)=>{
                let r:Import=serde_json::from_slice(body)?;scope(&r.root,&r.identity,&[&r.profile])?;
                let p=pbs_native::Source::load(&r.profile)?;secret(&p.password_file)?;disjoint(&r.root,&[&p.password_file])?;
                if p.password_file==r.identity||p.tls_fingerprint.is_none(){return Err("Separate PBS credentials and pinned TLS fingerprint required".into());}
                let b=pbs_native::backup_with_limits(&p,&r.root,&r.identity,&r.label,&transfer_limits(r.max_transfer_bps)?)?;
                Ok(json!({"plugin":id,"direction":"b-in","id":b.id,"bytes":b.bytes,"encrypted":b.encrypted,"verified":b.native_pbs_read_verified}))
            }
            ("pbs",2)=>{
                let r:PbsExport=serde_json::from_slice(body)?;scope(&r.source,&r.identity,&[&r.profile,&r.recovery_profile])?;
                let p=pbs_native::ArchiveConfig::load(&r.profile)?;let q=pbs_native::ArchiveConfig::load(&r.recovery_profile)?;
                secret(&p.password_file)?;secret(&q.password_file)?;disjoint(&r.source,&[&p.password_file,&q.password_file])?;
                if p.password_file==r.identity||q.password_file==r.identity{return Err("Separate PBS and age credentials required".into());}
                let b=pbs_native::backup_archive(&p,&q,&r.source,&r.recipient,&r.identity,&r.confirm,&transfer_limits(r.max_transfer_bps)?)?;
                Ok(json!({"plugin":id,"direction":"b-out","encrypted":true,"readback_verified":true,"pin":b}))
            }
            ("pbs",3)=>{
                let r:PbsRecover=serde_json::from_slice(body)?;new_dest(&r.destination,&r.identity,&r.confirm,id)?;
                c::parent(&r.profile)?;c::parent(&r.pin)?;let p=pbs_native::ArchiveConfig::load(&r.profile)?;
                secret(&p.password_file)?;disjoint(&r.destination,&[&r.profile,&r.pin,&p.password_file])?;
                if p.password_file==r.identity{return Err("Separate PBS and age credentials required".into());}
                let pin=pbs_native::ArchivePin::load(&r.pin)?;
                let n=publish_new(&r.destination,|stage|pbs_native::restore_archive(&p,&pin,&r.identity,stage,&transfer_limits(r.max_transfer_bps)?))?;
                Ok(json!({"plugin":id,"direction":"r-in","members":n,"verified":true,"create_only":true}))
            }
            ("pbs",4)=>{
                let r:Offline=serde_json::from_slice(body)?;
                scope(&r.root,&r.identity,&[])?;snap(&r.id)?;new_dest(&r.destination,&r.identity,&r.confirm,id)?;
                disjoint(&r.root,&[&r.destination])?;
                let bytes=publish_new(&r.destination,|stage|Ok(pbs_native::restore_offline(&r.root,&r.identity,&r.id,stage)?.bytes))?;
                Ok(json!({"plugin":id,"direction":"r-out","bytes":bytes,"verified":true,"create_only":true,"offline_only":true,"guest_boot_certified":false}))
            }
            _=>Err("Unknown virtual storage role".into())
        }
    }
}
pub fn execute(id:&str,role:u32,body:&[u8])->Result<Value>{
    if id!="pbs"{return Err("Wrong fixed provider".into());}
    #[cfg(target_os="linux")]{linux::run(id,role,body)}
    #[cfg(not(target_os="linux"))]{let _=(role,body);Err("Signed virtual storage task requires Linux".into())}
}
