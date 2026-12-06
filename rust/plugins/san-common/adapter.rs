//! Signed SAN provider implementations live in this module family.
//! No native provider dispatch through the legacy core.
//! Ordinary R-Out is offline only. Explicit locally authorized raw recovery
//! is separately scoped to pinned FC/NVMe blank targets or fresh local LVs.
use serde_json::Value;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[cfg(target_os="linux")]
#[path="../database-snapshot-common/linux.rs"]mod common;
#[cfg(target_os="linux")]
#[path="../virtual-storage-common/adapter.rs"]mod publication;
#[cfg(target_os="linux")]
#[path="iscsi_new_lun.rs"]mod iscsi_new_lun;
#[cfg(target_os="linux")]
mod linux{
    use super::*;
    use crate::adapter::common as c;
    use super::publication::publish_new;
    use crate::{block_archive,fc_snapshot,iscsi_snapshot,lvm_snapshot,nvmeof_snapshot};
    use multi_backup_core::{execution_policy::ExecutionLimits,protected_config,chunk_store::{Store,BackupKind}};
    use serde::Deserialize;
    use serde_json::json;
    use std::{fs,path::{Path,PathBuf}};
    use zeroize::Zeroizing;
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Import{profile:PathBuf,root:PathBuf,identity:PathBuf,label:String,#[serde(default)]max_transfer_bps:Option<u64>}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Export{profile:PathBuf,source:PathBuf,identity:PathBuf,recipient:String,filename:String,confirm:String,#[serde(default)]max_transfer_bps:Option<u64>}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Recover{profile:PathBuf,identity:PathBuf,filename:String,destination:PathBuf,confirm:String,#[serde(default)]max_transfer_bps:Option<u64>}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Restore{root:PathBuf,identity:PathBuf,id:String,destination:PathBuf,confirm:String}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct RawRestore{operation:String,root:PathBuf,identity:PathBuf,id:String,profile:PathBuf,confirm:String,#[serde(default)]max_transfer_bps:Option<u64>}
    fn raw_restore(id:&str,body:&[u8])->Result<Value>{
        let r:RawRestore=serde_json::from_slice(body)?;
        if r.operation!="raw-restore-v1"||unsafe{libc::geteuid()}!=0{return Err("Explicit root raw restore required".into());}
        c::private_dir(&r.root)?;secret(&r.identity)?;profile(&r.profile)?;
        separate(&r.root,&[&r.identity,&r.profile])?;validate_id(&r.id)?;
        let limit=limits(r.max_transfer_bps)?;limit.validate()?;
        let receipt=match id{
            "iscsi"=>{
                let target=super::iscsi_new_lun::Profile::load(&r.profile)?;
                c::private_dir(&target.backing_dir)?;
                separate(&target.backing_dir,&[&r.root,&r.identity,&r.profile])?;
                serde_json::to_value(super::iscsi_new_lun::create_and_restore(&r.root,&r.identity,&r.id,&target,&r.confirm,&limit)?)?
            },
            "fc"=>serde_json::to_value(fc_snapshot::restore_blank_lun(&r.root,&r.identity,&r.id,&fc_snapshot::FcDevice::load(&r.profile)?,&r.confirm,&limit)?)?,
            "nvmeof"=>serde_json::to_value(nvmeof_snapshot::restore_blank_namespace(&r.root,&r.identity,&r.id,&nvmeof_snapshot::NvmeDevice::load(&r.profile)?,&r.confirm,&limit)?)?,
            "lvm"=>serde_json::to_value(lvm_snapshot::restore_new_lv(&r.root,&r.identity,&r.id,&lvm_snapshot::NewLv::load(&r.profile)?,&r.confirm,&limit)?)?,
            _=>return Err("Raw restore unavailable for signed provider".into())
        };
        Ok(json!({"plugin":id,"direction":"r-out","operation":"raw-restore-v1","verified":true,"block_device_written":true,"receipt":receipt}))
    }
    fn secret(path:&Path)->Result<()>{
        c::parent(path)?;let _key=Zeroizing::new(protected_config::read_owner_only(path,65536)?);Ok(())
    }
    fn separate(root:&Path,paths:&[&Path])->Result<()>{
        if paths.iter().any(|p|p.starts_with(root)||root.starts_with(p)){return Err("Protected paths must be disjoint".into());}Ok(())
    }
    fn profile(path:&Path)->Result<()>{c::parent(path)?;Ok(())}
    fn validate_id(id:&str)->Result<()>{
        if id.len()!=64||!id.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f')){return Err("Exact snapshot ID required".into());}Ok(())
    }
    fn limits(rate:Option<u64>)->Result<ExecutionLimits>{
        if rate==Some(0){return Err("Positive transfer rate required".into());}
        Ok(ExecutionLimits{max_transfer_bytes_per_sec:rate,..Default::default()})
    }
    fn archive_profile(id:&str,path:&Path)->Result<block_archive::Config>{
        profile(path)?;let p=block_archive::Config::load(path)?;
        if p.provider()!=id{return Err("Signed provider and transport profile differ".into());}Ok(p)
    }
    fn new_dest(path:&Path)->Result<()>{
        c::parent(path)?;c::absent(path)?;
        if path.starts_with("/dev")||path.starts_with("/proc")||path.starts_with("/sys"){return Err("New offline regular directory required".into());}Ok(())
    }
    pub fn run(id:&str,role:u32,body:&[u8])->Result<Value>{
        match role{
            1=>{
                let r:Import=serde_json::from_slice(body)?;
                profile(&r.profile)?;c::private_dir(&r.root)?;secret(&r.identity)?;
                separate(&r.root,&[&r.profile,&r.identity])?;
                let (backup_id,bytes)=match id{
                    "iscsi"=>{let p=iscsi_snapshot::Snapshot::load(&r.profile)?;let v=iscsi_snapshot::backup_limited(&p,&r.root,&r.identity,&r.label,&limits(r.max_transfer_bps)?)?;(v.backup_id,v.bytes)},
                    "fc"=>{let p=fc_snapshot::Snapshot::load(&r.profile)?;let v=fc_snapshot::backup_limited(&p,&r.root,&r.identity,&r.label,&limits(r.max_transfer_bps)?)?;(v.backup_id,v.bytes)},
                    "nvmeof"=>{let p=nvmeof_snapshot::Snapshot::load(&r.profile)?;let v=nvmeof_snapshot::backup_limited(&p,&r.root,&r.identity,&r.label,&limits(r.max_transfer_bps)?)?;(v.backup_id,v.bytes)},
                    "lvm"=>{let p=lvm_snapshot::Snapshot::load(&r.profile)?;let v=lvm_snapshot::backup(&p,&r.root,&r.identity,&r.label,&limits(r.max_transfer_bps)?)?;(v.backup_id,v.bytes)},
                    _=>return Err("Unknown SAN provider".into())
                };
                Ok(json!({"plugin":id,"direction":"b-in","id":backup_id,"bytes":bytes,"encrypted":true,"verified":true}))
            }
            2=>{
                let r:Export=serde_json::from_slice(body)?;
                let p=archive_profile(id,&r.profile)?;c::private_dir(&r.source)?;secret(&r.identity)?;
                separate(&r.source,&[&r.profile,&r.identity,&p.mountpoint])?;
                separate(&p.mountpoint,&[&r.profile,&r.identity])?;
                if r.confirm!=format!("NEW-BLOCK-ARCHIVE:{}:{}/{}",id,p.mountpoint.display(),r.filename){return Err("Exact archive publication confirmation required".into());}
                let v=block_archive::backup(&p,&r.source,&r.filename,&r.recipient,&r.identity,&limits(r.max_transfer_bps)?)?;
                Ok(json!({"plugin":id,"direction":"b-out","bytes":v.bytes,"sha256":v.sha256,"members":v.members,"encrypted":v.encrypted,"verified":v.verified,"create_only":true}))
            }
            3=>{
                let r:Recover=serde_json::from_slice(body)?;let p=archive_profile(id,&r.profile)?;
                secret(&r.identity)?;new_dest(&r.destination)?;
                separate(&p.mountpoint,&[&r.profile,&r.identity,&r.destination])?;
                if r.confirm!=format!("NEW-BLOCK-RECOVERY:{}:{}",id,r.destination.display()){return Err("Exact new local recovery confirmation required".into());}
                let v=publish_new(&r.destination,|stage|block_archive::restore(&p,&r.filename,&r.identity,stage,&limits(r.max_transfer_bps)?))?;
                Ok(json!({"plugin":id,"direction":"r-in","bytes":v.bytes,"members":v.members,"verified":v.verified,"create_only":true}))
            }
            4=>{
                // Only this exact operation may enter raw recovery; ordinary
                // R-Out keeps its previous offline-only shape and semantics.
                let envelope:Value=serde_json::from_slice(body)?;
                if envelope.get("operation").and_then(Value::as_str)==Some("raw-restore-v1"){
                    return raw_restore(id,body);
                }
                let r:Restore=serde_json::from_slice(body)?;
                c::private_dir(&r.root)?;secret(&r.identity)?;new_dest(&r.destination)?;
                separate(&r.root,&[&r.identity,&r.destination])?;validate_id(&r.id)?;
                if r.confirm!=format!("NEW-BLOCK-IMAGE:{}:{}",id,r.destination.display()){return Err("Exact new offline image confirmation required".into());}
                // Prove the snapshot belongs to the provider and has one typed
                // image before invoking its create-only offline restore.
                let store=Store::open(&r.root,&r.identity)?;
                let manifest=store.load(&r.identity,&r.id)?;
                if manifest.kind!=BackupKind::Full||manifest.parent_id.is_some()||
                   !manifest.top_namespace.is_empty()||manifest.entries.len()!=1||
                   !manifest.entries[0].path.starts_with(&format!("{id}/")){
                    return Err("Snapshot does not belong to selected SAN provider".into());
                }
                let bytes=publish_new(&r.destination,|stage|match id{
                    "iscsi"=>Ok(iscsi_snapshot::restore_new_local(&r.root,&r.identity,&r.id,stage)?.bytes),
                    "fc"=>Ok(fc_snapshot::restore_new_local(&r.root,&r.identity,&r.id,stage)?.bytes),
                    "nvmeof"=>Ok(nvmeof_snapshot::restore_new_local(&r.root,&r.identity,&r.id,stage)?.bytes),
                    "lvm"=>Ok(lvm_snapshot::restore_image(&r.root,&r.identity,&r.id,stage)?.bytes),
                    _=>Err("Unknown SAN provider".into())
                })?;
                if !fs::symlink_metadata(&r.destination)?.is_dir(){return Err("Expected new ordinary recovery directory".into());}
                Ok(json!({"plugin":id,"direction":"r-out","bytes":bytes,"verified":true,"create_only":true,"offline_image_only":true,"block_device_written":false}))
            }
            _=>Err("Unknown SAN role".into())
        }
    }
    #[cfg(test)]
    mod tests{
        use super::*;
        #[test]fn rejects_bad_id_and_overlapping_private_paths(){
            assert!(validate_id("abc").is_err());
            assert!(validate_id(&"a".repeat(64)).is_ok());
            assert!(separate(Path::new("/private/store"),&[Path::new("/private/store/key")]).is_err());
            assert!(separate(Path::new("/private/store"),&[Path::new("/private")]).is_err());
            assert!(new_dest(Path::new("/dev/null")).is_err());
        }
    }
}
pub fn execute(id:&str,role:u32,body:&[u8])->Result<Value>{
    #[cfg(target_os="linux")]{linux::run(id,role,body)}
    #[cfg(not(target_os="linux"))]{let _=(id,role,body);Err("Signed SAN task requires Linux".into())}
}
