//! Fixed-provider signed execution, no static fallback.
use serde_json::Value;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[cfg(target_os="linux")]
mod linux{
 use super::*;
 use crate::guards::{common as c,secret,disjoint,scope,new_dest,snap,limits,publish_new};
 use serde::Deserialize;
 use serde_json::json;
 use std::path::{Path,PathBuf};
 use crate::rbd_native;
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct RbdImport{access:PathBuf,snapshot:PathBuf,root:PathBuf,identity:PathBuf,label:String}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct RbdRestore{access:PathBuf,root:PathBuf,identity:PathBuf,id:String,pool:String,image:String,confirm:String}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct RbdExport{access:PathBuf,recovery_access:PathBuf,source:PathBuf,identity:PathBuf,recipient:String,pool:String,image:String,confirm:String,#[serde(default)]max_transfer_bps:Option<u64>}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct RbdRecover{access:PathBuf,pin:PathBuf,identity:PathBuf,destination:PathBuf,confirm:String,#[serde(default)]max_transfer_bps:Option<u64>}
    fn transfer_limits(rate:Option<u64>)->Result<multi_backup_core::execution_policy::ExecutionLimits>{
        if rate==Some(0){return Err("Positive transfer rate required".into());}
        Ok(multi_backup_core::execution_policy::ExecutionLimits{max_transfer_bytes_per_sec:rate,..limits()})
    }
    fn ceph(path:&Path,root:&Path,key:&Path)->Result<rbd_native::CephAccess>{
        c::parent(path)?;let a=rbd_native::CephAccess::load(path)?;
        secret(&a.conf)?;secret(&a.keyring)?;
        disjoint(root,&[path,&a.conf,&a.keyring,key])?;
        if a.keyring==key||a.conf==key||a.keyring==path||a.conf==path{return Err("Separate Ceph and encryption credentials required".into());}Ok(a)
    }
    pub fn run(id:&str,role:u32,body:&[u8])->Result<Value>{
        match (id,role){
            ("rbd",1)=>{
                let r:RbdImport=serde_json::from_slice(body)?;scope(&r.root,&r.identity,&[&r.access,&r.snapshot])?;
                let a=ceph(&r.access,&r.root,&r.identity)?;let s=rbd_native::Snapshot::load(&r.snapshot)?;
                let b=rbd_native::backup_scoped(&s,&r.root,&r.identity,&r.label,&a)?;
                Ok(json!({"plugin":id,"direction":"b-in","id":b.backup_id,"bytes":b.bytes,"sha256":b.sha256,"verified":true,"guest_consistency_certified":false}))
            }
            ("rbd",2)=>{
                let r:RbdExport=serde_json::from_slice(body)?;scope(&r.source,&r.identity,&[&r.access,&r.recovery_access])?;
                let a=ceph(&r.access,&r.source,&r.identity)?;let b=ceph(&r.recovery_access,&r.source,&r.identity)?;
                let p=rbd_native::backup_archive_scoped(&r.source,&r.pool,&r.image,&r.confirm,&r.recipient,&r.identity,&transfer_limits(r.max_transfer_bps)?,&a,&b)?;
                Ok(json!({"plugin":id,"direction":"b-out","encrypted":true,"create_only":true,"readback_verified":true,"pin":p}))
            }
            ("rbd",3)=>{
                let r:RbdRecover=serde_json::from_slice(body)?;new_dest(&r.destination,&r.identity,&r.confirm,id)?;
                let a=ceph(&r.access,&r.destination,&r.identity)?;c::parent(&r.pin)?;disjoint(&r.destination,&[&r.pin])?;
                let p=rbd_native::ArchivePin::load(&r.pin)?;
                let n=publish_new(&r.destination,|stage|rbd_native::restore_archive_scoped(&p,&r.identity,stage,&transfer_limits(r.max_transfer_bps)?,&a))?;
                Ok(json!({"plugin":id,"direction":"r-in","members":n,"verified":true,"create_only":true}))
            }
            ("rbd",4)=>{
                let r:RbdRestore=serde_json::from_slice(body)?;scope(&r.root,&r.identity,&[&r.access])?;snap(&r.id)?;
                let a=ceph(&r.access,&r.root,&r.identity)?;
                let b=rbd_native::restore_new_scoped(&r.root,&r.identity,&r.id,&r.pool,&r.image,&r.confirm,&a)?;
                Ok(json!({"plugin":id,"direction":"r-out","bytes":b.bytes,"sha256":b.sha256,"create_only":b.created_new_image,"readback_verified":true,"guest_boot_certified":false}))
            }
            _=>Err("Unknown virtual storage role".into())
        }
    }
}
pub fn execute(id:&str,role:u32,body:&[u8])->Result<Value>{
    if id!="rbd"{return Err("Wrong fixed provider".into());}
    #[cfg(target_os="linux")]{linux::run(id,role,body)}
    #[cfg(not(target_os="linux"))]{let _=(role,body);Err("Signed virtual storage task requires Linux".into())}
}
