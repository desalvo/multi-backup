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
    struct Offline{root:PathBuf,identity:PathBuf,id:String,destination:PathBuf,confirm:String,#[serde(default)]max_transfer_bps:Option<u64>}
    fn transfer_limits(rate:Option<u64>)->Result<multi_backup_core::execution_policy::ExecutionLimits>{
        let effective=multi_backup_core::execution_policy::ExecutionLimits{max_transfer_bytes_per_sec:rate,..limits()};
        effective.validate()?;
        Ok(effective)
    }
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct GuestRestore{operation:String,source_storage:String,kind:String,source_vmid:u32,snapshot_time:String,new_vmid:u32,destination_storage:String,confirm:String,#[serde(default="guest_timeout")]operation_timeout_seconds:u64}
    fn guest_timeout()->u64{300}
    fn guest_restore(body:&[u8])->Result<Value>{
        let r:GuestRestore=serde_json::from_slice(body)?;
        if r.operation!="guest-restore-v1"{return Err("Invalid guest restore operation".into());}
        let result=crate::guest_restore::restore(&r.source_storage,&r.kind,r.source_vmid,&r.snapshot_time,r.new_vmid,&r.destination_storage,&r.confirm,r.operation_timeout_seconds)?;
        Ok(json!({"plugin":"pbs","direction":"r-out","operation":"guest-restore-v1","native_guest_created":true,"guest_boot_certified":false,"receipt":result}))
    }
    pub fn run(id:&str,role:u32,body:&[u8])->Result<Value>{
        let envelope:Value=serde_json::from_slice(body)?;
        if envelope.get("operation").and_then(Value::as_str)==Some("guest-restore-v1"){
            if id!="pbs"||role!=4{return Err("Guest creation requires fixed provider R-Out".into());}
            return guest_restore(body);
        }
        match (id,role){
            ("pbs",1)=>{
                let r:Import=serde_json::from_slice(body)?;let transfer=transfer_limits(r.max_transfer_bps)?;scope(&r.root,&r.identity,&[&r.profile])?;
                let p=pbs_native::Source::load(&r.profile)?;secret(&p.password_file)?;disjoint(&r.root,&[&p.password_file])?;
                if p.password_file==r.identity||p.tls_fingerprint.is_none(){return Err("Separate PBS credentials and pinned TLS fingerprint required".into());}
                let b=pbs_native::backup_with_limits(&p,&r.root,&r.identity,&r.label,&transfer)?;
                Ok(json!({"plugin":id,"direction":"b-in","id":b.id,"bytes":b.bytes,"encrypted":b.encrypted,"verified":b.native_pbs_read_verified}))
            }
            ("pbs",2)=>{
                let r:PbsExport=serde_json::from_slice(body)?;let transfer=transfer_limits(r.max_transfer_bps)?;scope(&r.source,&r.identity,&[&r.profile,&r.recovery_profile])?;
                let p=pbs_native::ArchiveConfig::load(&r.profile)?;let q=pbs_native::ArchiveConfig::load(&r.recovery_profile)?;
                secret(&p.password_file)?;secret(&q.password_file)?;disjoint(&r.source,&[&p.password_file,&q.password_file])?;
                if p.password_file==r.identity||q.password_file==r.identity{return Err("Separate PBS and age credentials required".into());}
                let b=pbs_native::backup_archive(&p,&q,&r.source,&r.recipient,&r.identity,&r.confirm,&transfer)?;
                Ok(json!({"plugin":id,"direction":"b-out","encrypted":true,"readback_verified":true,"pin":b}))
            }
            ("pbs",3)=>{
                let r:PbsRecover=serde_json::from_slice(body)?;let transfer=transfer_limits(r.max_transfer_bps)?;new_dest(&r.destination,&r.identity,&r.confirm,id)?;
                c::parent(&r.profile)?;c::parent(&r.pin)?;let p=pbs_native::ArchiveConfig::load(&r.profile)?;
                secret(&p.password_file)?;disjoint(&r.destination,&[&r.profile,&r.pin,&p.password_file])?;
                if p.password_file==r.identity{return Err("Separate PBS and age credentials required".into());}
                let pin=pbs_native::ArchivePin::load(&r.pin)?;
                let n=publish_new(&r.destination,|stage|pbs_native::restore_archive(&p,&pin,&r.identity,stage,&transfer))?;
                Ok(json!({"plugin":id,"direction":"r-in","members":n,"verified":true,"create_only":true}))
            }
            ("pbs",4)=>{
                let r:Offline=serde_json::from_slice(body)?;transfer_limits(r.max_transfer_bps)?;
                scope(&r.root,&r.identity,&[])?;snap(&r.id)?;new_dest(&r.destination,&r.identity,&r.confirm,id)?;
                disjoint(&r.root,&[&r.destination])?;
                let bytes=publish_new(&r.destination,|stage|Ok(pbs_native::restore_offline(&r.root,&r.identity,&r.id,stage,r.max_transfer_bps)?.bytes))?;
                Ok(json!({"plugin":id,"direction":"r-out","bytes":bytes,"verified":true,"create_only":true,"offline_only":true,"max_transfer_bps":r.max_transfer_bps,"guest_boot_certified":false}))
            }
            _=>Err("Unknown virtual storage role".into())
        }
    }
    #[cfg(test)]
    mod tests {
        use super::*;
        #[test]
        fn reject_invalid_rate_before_any_provider_io() {
            for rate in [0,1,1023] {
                assert!(transfer_limits(Some(rate)).is_err());
                let r=json!({"root":"/missing/store","identity":"/missing/key","id":"a".repeat(64),
                    "destination":"/missing/new","confirm":"unused","max_transfer_bps":rate});
                assert!(run("pbs",4,&serde_json::to_vec(&r).unwrap()).unwrap_err().to_string().contains("Transfer cap"));
            }
            assert!(transfer_limits(None).is_ok());
            assert!(transfer_limits(Some(1024)).is_ok());
        }
    }
}
pub fn execute(id:&str,role:u32,body:&[u8])->Result<Value>{
    if id!="pbs"{return Err("Wrong fixed provider".into());}
    #[cfg(target_os="linux")]{linux::run(id,role,body)}
    #[cfg(not(target_os="linux"))]{let _=(role,body);Err("Signed virtual storage task requires Linux".into())}
}
