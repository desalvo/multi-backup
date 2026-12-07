//! Fixed-provider signed execution, no static fallback.
use serde_json::Value;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[cfg(target_os="linux")]
mod linux{
 use super::*;
 use crate::guards::{common as c,disjoint,scope,new_dest,snap,publish_new};
 use serde::Deserialize;
 use serde_json::json;
 use std::path::PathBuf;
 use crate::{pve_media,pve_archive};
 use multi_backup_core::virtualization_inventory;
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct PveImport{profile:PathBuf,root:PathBuf,identity:PathBuf,label:String,node:String,storage:String,kind:String,vmid:u32,upid:String,volid:String,bytes:u64,sha256:String,#[serde(default)]max_transfer_bps:Option<u64>}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct PveExport{profile:PathBuf,source:PathBuf,identity:PathBuf,recipient:String,filename:String,confirm:String,#[serde(default)]max_transfer_bps:Option<u64>}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct PveRecover{profile:PathBuf,identity:PathBuf,filename:String,bytes:u64,sha256:String,destination:PathBuf,confirm:String,#[serde(default)]max_transfer_bps:Option<u64>}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Offline{root:PathBuf,identity:PathBuf,id:String,destination:PathBuf,confirm:String,#[serde(default)]max_transfer_bps:Option<u64>}
    fn rate(v:Option<u64>)->Result<Option<u64>>{
        multi_backup_core::execution_policy::StreamBudget::new(v)?;Ok(v)
    }
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct GuestRestore{operation:String,root:PathBuf,identity:PathBuf,id:String,new_guest_id:u32,storage:String,stage_root:PathBuf,confirm:String,#[serde(default="guest_timeout")]operation_timeout_seconds:u64}
    fn guest_timeout()->u64{300}
    fn guest_restore(body:&[u8])->Result<Value>{
        let r:GuestRestore=serde_json::from_slice(body)?;
        if r.operation!="guest-restore-v1"{return Err("Invalid guest restore operation".into());}
        multi_backup_core::operation_timeout::validate(r.operation_timeout_seconds)?;
        scope(&r.root,&r.identity,&[])?;snap(&r.id)?;disjoint(&r.root,&[&r.stage_root])?;
        let result=crate::guest_restore::restore_new_guest(&r.root,&r.identity,&r.id,r.new_guest_id,&r.storage,&r.stage_root,&r.confirm,r.operation_timeout_seconds)?;
        Ok(json!({"plugin":"proxmox","direction":"r-out","operation":"guest-restore-v1","native_guest_created":true,"guest_boot_certified":false,"receipt":result}))
    }
    pub fn run(id:&str,role:u32,body:&[u8])->Result<Value>{
        let envelope:Value=serde_json::from_slice(body)?;
        if envelope.get("operation").and_then(Value::as_str)==Some("vzdump-start-v1"){
            if id!="proxmox"||role!=1{return Err("Vzdump launch requires fixed provider B-In".into());}
            return crate::vzdump_start::execute(body);
        }
        if envelope.get("operation").and_then(Value::as_str)==Some("guest-restore-v1"){
            if id!="proxmox"||role!=4{return Err("Guest creation requires fixed provider R-Out".into());}
            return guest_restore(body);
        }
        match (id,role){
            ("proxmox",1)=>{
                let r:PveImport=serde_json::from_slice(body)?;let limit=rate(r.max_transfer_bps)?;scope(&r.root,&r.identity,&[&r.profile])?;
                let p=virtualization_inventory::Config::load(&r.profile)?;
                if p.provider!="proxmox"{return Err("PVE profile required".into());}
                let b=pve_media::backup(&p,&r.node,&r.storage,&r.kind,r.vmid,&r.upid,&r.volid,&r.sha256,r.bytes,&r.root,&r.identity,&r.label,limit)?;
                Ok(json!({"plugin":id,"direction":"b-in","id":b.id,"bytes":b.bytes,"encrypted":b.encrypted,"verified":true,"receipt":b}))
            }
            ("proxmox",2)=>{
                let r:PveExport=serde_json::from_slice(body)?;let limit=rate(r.max_transfer_bps)?;scope(&r.source,&r.identity,&[&r.profile])?;
                let p=pve_archive::Profile::load(&r.profile)?;
                disjoint(&r.source,&[&p.storage_path])?;disjoint(&p.storage_path,&[&r.identity,&r.profile])?;
                let b=pve_archive::backup(p,&r.source,&r.filename,&r.recipient,&r.identity,&r.confirm,limit)?;
                Ok(json!({"plugin":id,"direction":"b-out","verified":true,"encrypted":true,"receipt":b}))
            }
            ("proxmox",3)=>{
                let r:PveRecover=serde_json::from_slice(body)?;let limit=rate(r.max_transfer_bps)?;new_dest(&r.destination,&r.identity,&r.confirm,id)?;
                c::parent(&r.profile)?;let p=pve_archive::Profile::load(&r.profile)?;
                disjoint(&p.storage_path,&[&r.destination,&r.identity,&r.profile])?;
                let receipt=publish_new(&r.destination,|stage|pve_archive::recover(p,&r.filename,&r.identity,r.bytes,&r.sha256,stage,limit))?;
                Ok(json!({"plugin":id,"direction":"r-in","verified":true,"create_only":true,"receipt":receipt}))
            }
            ("proxmox",4)=>{
                let r:Offline=serde_json::from_slice(body)?;let limit=rate(r.max_transfer_bps)?;
                scope(&r.root,&r.identity,&[])?;snap(&r.id)?;new_dest(&r.destination,&r.identity,&r.confirm,id)?;
                disjoint(&r.root,&[&r.destination])?;
                let receipt=publish_new(&r.destination,|stage|pve_media::restore_offline(&r.root,&r.identity,&r.id,stage,limit))?;
                Ok(json!({"plugin":id,"direction":"r-out","bytes":receipt.bytes,"verified":true,"create_only":true,"offline_only":true,"guest_boot_certified":false,"receipt":receipt}))
            }
            _=>Err("Unknown virtual storage role".into())
        }
    }
    #[cfg(test)]
    mod tests {
        use super::*;
        #[test]
        fn invalid_rate_is_rejected_before_profile_or_target_access() {
            for v in [0,1,1023] { assert!(rate(Some(v)).is_err()); }
            assert!(rate(None).is_ok());
            assert!(rate(Some(1024)).is_ok());
            let r=json!({"root":"/missing/store","identity":"/missing/key","id":"a".repeat(64),
                "destination":"/missing/new","confirm":"unused","max_transfer_bps":1});
            assert!(run("proxmox",4,&serde_json::to_vec(&r).unwrap()).unwrap_err().to_string().contains("Transfer cap"));
        }
    }
}
pub fn execute(id:&str,role:u32,body:&[u8])->Result<Value>{
    if id!="proxmox"{return Err("Wrong fixed provider".into());}
    #[cfg(target_os="linux")]{linux::run(id,role,body)}
    #[cfg(not(target_os="linux"))]{let _=(role,body);Err("Signed virtual storage task requires Linux".into())}
}
