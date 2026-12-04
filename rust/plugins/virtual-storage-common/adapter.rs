//! Signed Ceph and virtualization bridges. Explicit profiles and create-only
//! destinations; no implicit dispatch, inventory-only success or raw writes.
use serde_json::Value;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[cfg(target_os="linux")]
#[path="../database-snapshot-common/linux.rs"]mod common;
#[cfg(target_os="linux")]
mod linux{
    use super::*;
    use crate::adapter::common as c;
    use multi_backup_core::{rbd_native,pve_media,pve_archive,pbs_native,vmware_ovf,ovirt_imageio,
        virtualization_inventory,protected_config,execution_policy::ExecutionLimits,chunk_store::{Store,BackupKind}};
    use serde::Deserialize;
    use serde_json::json;
    use std::{fs,path::{Path,PathBuf}};
    use zeroize::Zeroizing;
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Import{profile:PathBuf,root:PathBuf,identity:PathBuf,label:String}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct RbdImport{access:PathBuf,snapshot:PathBuf,root:PathBuf,identity:PathBuf,label:String}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct RbdRestore{access:PathBuf,root:PathBuf,identity:PathBuf,id:String,pool:String,image:String,confirm:String}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct RbdExport{access:PathBuf,recovery_access:PathBuf,source:PathBuf,identity:PathBuf,recipient:String,pool:String,image:String,confirm:String}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct RbdRecover{access:PathBuf,pin:PathBuf,identity:PathBuf,destination:PathBuf,confirm:String}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct PveImport{profile:PathBuf,root:PathBuf,identity:PathBuf,label:String,node:String,storage:String,kind:String,vmid:u32,upid:String,volid:String,bytes:u64,sha256:String}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct PveExport{profile:PathBuf,source:PathBuf,identity:PathBuf,recipient:String,filename:String,confirm:String}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct PveRecover{profile:PathBuf,identity:PathBuf,filename:String,bytes:u64,sha256:String,destination:PathBuf,confirm:String}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct PbsExport{profile:PathBuf,recovery_profile:PathBuf,source:PathBuf,identity:PathBuf,recipient:String,confirm:String}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct PbsRecover{profile:PathBuf,pin:PathBuf,identity:PathBuf,destination:PathBuf,confirm:String}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct VmwareImport{profile:PathBuf,root:PathBuf,identity:PathBuf,label:String,stage_root:PathBuf}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct VmwareRestore{profile:PathBuf,root:PathBuf,identity:PathBuf,id:String,stage_root:PathBuf,new_name:String,confirm:String}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Offline{root:PathBuf,identity:PathBuf,id:String,destination:PathBuf,confirm:String}
    fn secret(path:&Path)->Result<()>{c::parent(path)?;let _key=Zeroizing::new(protected_config::read_owner_only(path,65536)?);Ok(())}
    fn disjoint(root:&Path,paths:&[&Path])->Result<()>{
        if paths.iter().any(|p|p.starts_with(root)||root.starts_with(p)){return Err("Protected paths must be disjoint".into());}Ok(())
    }
    fn scope(root:&Path,key:&Path,profiles:&[&Path])->Result<()>{
        c::private_dir(root)?;secret(key)?;disjoint(root,&[key])?;
        for p in profiles{c::parent(p)?;disjoint(root,&[p])?;if *p==key{return Err("Separate credential files required".into());}}
        Ok(())
    }
    fn new_dest(path:&Path,key:&Path,confirm:&str,id:&str)->Result<()>{
        c::parent(path)?;c::absent(path)?;secret(key)?;
        if path.starts_with("/dev")||path.starts_with("/proc")||path.starts_with("/sys")||
           confirm!=format!("NEW-VIRTUAL-RECOVERY:{}:{}",id,path.display()){
            return Err("Exact new ordinary local recovery required".into());
        }disjoint(path,&[key])
    }
    fn snap(id:&str)->Result<()>{
        if id.len()!=64||!id.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f')){return Err("Exact snapshot ID required".into());}Ok(())
    }
    fn ceph(path:&Path,root:&Path,key:&Path)->Result<rbd_native::CephAccess>{
        c::parent(path)?;let a=rbd_native::CephAccess::load(path)?;
        secret(&a.conf)?;secret(&a.keyring)?;
        disjoint(root,&[path,&a.conf,&a.keyring,key])?;
        if a.keyring==key||a.conf==key||a.keyring==path||a.conf==path{return Err("Separate Ceph and encryption credentials required".into());}Ok(a)
    }
    fn limits()->ExecutionLimits{ExecutionLimits::default()}
    fn offline(id:&str,r:Offline)->Result<Value>{
        scope(&r.root,&r.identity,&[])?;snap(&r.id)?;new_dest(&r.destination,&r.identity,&r.confirm,id)?;
        disjoint(&r.root,&[&r.destination])?;
        let bytes=match id{
            "proxmox"=>pve_media::restore_offline(&r.root,&r.identity,&r.id,&r.destination)?.bytes,
            "pbs"=>pbs_native::restore_offline(&r.root,&r.identity,&r.id,&r.destination)?.bytes,
            "ovirt"=>{
                let store=Store::open(&r.root,&r.identity)?;
                if !store.verify(&r.identity,&r.id)?.healthy{return Err("Invalid encrypted oVirt backup".into());}
                let b=store.load(&r.identity,&r.id)?;
                if b.kind!=BackupKind::Full||b.parent_id.is_some()||!b.top_namespace.is_empty()||b.entries.len()!=1{return Err("Expected standalone oVirt disk".into());}
                let e=&b.entries[0];let parts:Vec<_>=e.path.split('/').collect();
                let uuid=|s:&str|s.len()==36&&s.bytes().enumerate().all(|(i,b)|if [8,13,18,23].contains(&i){b==b'-'}else{b.is_ascii_digit()||matches!(b,b'a'..=b'f')});
                if parts.len()!=6||parts[0]!="ovirt"||parts[1]!="vm"||!uuid(parts[2])||parts[3]!="backup"||!uuid(parts[4])||
                   !parts[5].rsplit_once('.').is_some_and(|(disk,ext)|uuid(disk)&&matches!(ext,"raw"|"qcow2"))||e.bytes==0{
                    return Err("Wrong provider disk manifest".into());
                }
                if store.restore(&r.identity,&r.id,None,&r.destination)?!=1{return Err("Incomplete offline oVirt restore".into());}e.bytes
            }
            _=>return Err("Unknown offline provider".into())
        };
        if !fs::symlink_metadata(&r.destination)?.is_dir(){return Err("Missing offline directory".into());}
        Ok(json!({"plugin":id,"direction":"r-out","bytes":bytes,"verified":true,"create_only":true,"offline_only":true,"guest_boot_certified":false}))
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
                let p=rbd_native::backup_archive_scoped(&r.source,&r.pool,&r.image,&r.confirm,&r.recipient,&r.identity,&limits(),&a,&b)?;
                Ok(json!({"plugin":id,"direction":"b-out","encrypted":true,"create_only":true,"readback_verified":true,"pin":p}))
            }
            ("rbd",3)=>{
                let r:RbdRecover=serde_json::from_slice(body)?;new_dest(&r.destination,&r.identity,&r.confirm,id)?;
                let a=ceph(&r.access,&r.destination,&r.identity)?;c::parent(&r.pin)?;disjoint(&r.destination,&[&r.pin])?;
                let p=rbd_native::ArchivePin::load(&r.pin)?;
                let n=rbd_native::restore_archive_scoped(&p,&r.identity,&r.destination,&limits(),&a)?;
                Ok(json!({"plugin":id,"direction":"r-in","members":n,"verified":true,"create_only":true}))
            }
            ("rbd",4)=>{
                let r:RbdRestore=serde_json::from_slice(body)?;scope(&r.root,&r.identity,&[&r.access])?;snap(&r.id)?;
                let a=ceph(&r.access,&r.root,&r.identity)?;
                let b=rbd_native::restore_new_scoped(&r.root,&r.identity,&r.id,&r.pool,&r.image,&r.confirm,&a)?;
                Ok(json!({"plugin":id,"direction":"r-out","bytes":b.bytes,"sha256":b.sha256,"create_only":b.created_new_image,"readback_verified":true,"guest_boot_certified":false}))
            }
            ("proxmox",1)=>{
                let r:PveImport=serde_json::from_slice(body)?;scope(&r.root,&r.identity,&[&r.profile])?;
                let p=virtualization_inventory::Config::load(&r.profile)?;
                if p.provider!="proxmox"{return Err("PVE profile required".into());}
                let b=pve_media::backup(&p,&r.node,&r.storage,&r.kind,r.vmid,&r.upid,&r.volid,&r.sha256,r.bytes,&r.root,&r.identity,&r.label)?;
                Ok(json!({"plugin":id,"direction":"b-in","id":b.id,"bytes":b.bytes,"encrypted":b.encrypted,"verified":true}))
            }
            ("proxmox",2)=>{
                let r:PveExport=serde_json::from_slice(body)?;scope(&r.source,&r.identity,&[&r.profile])?;
                let p=pve_archive::Profile::load(&r.profile)?;
                disjoint(&r.source,&[&p.storage_path])?;disjoint(&p.storage_path,&[&r.identity,&r.profile])?;
                let b=pve_archive::backup(p,&r.source,&r.filename,&r.recipient,&r.identity,&r.confirm,None)?;
                Ok(json!({"plugin":id,"direction":"b-out","verified":true,"encrypted":true,"receipt":b}))
            }
            ("proxmox",3)=>{
                let r:PveRecover=serde_json::from_slice(body)?;new_dest(&r.destination,&r.identity,&r.confirm,id)?;
                c::parent(&r.profile)?;let p=pve_archive::Profile::load(&r.profile)?;
                disjoint(&p.storage_path,&[&r.destination,&r.identity,&r.profile])?;
                pve_archive::recover(p,&r.filename,&r.identity,r.bytes,&r.sha256,&r.destination)?;
                Ok(json!({"plugin":id,"direction":"r-in","verified":true,"create_only":true}))
            }
            ("pbs",1)=>{
                let r:Import=serde_json::from_slice(body)?;scope(&r.root,&r.identity,&[&r.profile])?;
                let p=pbs_native::Source::load(&r.profile)?;secret(&p.password_file)?;disjoint(&r.root,&[&p.password_file])?;
                if p.password_file==r.identity||p.tls_fingerprint.is_none(){return Err("Separate PBS credentials and pinned TLS fingerprint required".into());}
                let b=pbs_native::backup(&p,&r.root,&r.identity,&r.label)?;
                Ok(json!({"plugin":id,"direction":"b-in","id":b.id,"bytes":b.bytes,"encrypted":b.encrypted,"verified":b.native_pbs_read_verified}))
            }
            ("pbs",2)=>{
                let r:PbsExport=serde_json::from_slice(body)?;scope(&r.source,&r.identity,&[&r.profile,&r.recovery_profile])?;
                let p=pbs_native::ArchiveConfig::load(&r.profile)?;let q=pbs_native::ArchiveConfig::load(&r.recovery_profile)?;
                secret(&p.password_file)?;secret(&q.password_file)?;disjoint(&r.source,&[&p.password_file,&q.password_file])?;
                if p.password_file==r.identity||q.password_file==r.identity{return Err("Separate PBS and age credentials required".into());}
                let b=pbs_native::backup_archive(&p,&q,&r.source,&r.recipient,&r.identity,&r.confirm,&limits())?;
                Ok(json!({"plugin":id,"direction":"b-out","encrypted":true,"readback_verified":true,"pin":b}))
            }
            ("pbs",3)=>{
                let r:PbsRecover=serde_json::from_slice(body)?;new_dest(&r.destination,&r.identity,&r.confirm,id)?;
                c::parent(&r.profile)?;c::parent(&r.pin)?;let p=pbs_native::ArchiveConfig::load(&r.profile)?;
                secret(&p.password_file)?;disjoint(&r.destination,&[&r.profile,&r.pin,&p.password_file])?;
                if p.password_file==r.identity{return Err("Separate PBS and age credentials required".into());}
                let pin=pbs_native::ArchivePin::load(&r.pin)?;
                let n=pbs_native::restore_archive(&p,&pin,&r.identity,&r.destination,&limits())?;
                Ok(json!({"plugin":id,"direction":"r-in","members":n,"verified":true,"create_only":true}))
            }
            ("vmware",1)=>{
                let r:VmwareImport=serde_json::from_slice(body)?;scope(&r.root,&r.identity,&[&r.profile])?;
                c::private_dir(&r.stage_root)?;disjoint(&r.stage_root,&[&r.root,&r.identity,&r.profile])?;
                let p=vmware_ovf::Profile::load(&r.profile)?;
                let b=vmware_ovf::backup(&p,&r.root,&r.identity,&r.label,&r.stage_root)?;
                Ok(json!({"plugin":id,"direction":"b-in","id":b.id,"encrypted":b.encrypted,"offline_only":b.offline_only,"verified":b.source_provenance_attested}))
            }
            ("vmware",4)=>{
                let r:VmwareRestore=serde_json::from_slice(body)?;scope(&r.root,&r.identity,&[&r.profile])?;snap(&r.id)?;
                c::private_dir(&r.stage_root)?;disjoint(&r.stage_root,&[&r.root,&r.identity,&r.profile])?;
                let p=vmware_ovf::Profile::load(&r.profile)?;
                let b=vmware_ovf::restore_new(&p,&r.root,&r.identity,&r.id,&r.stage_root,&r.new_name,&r.confirm)?;
                Ok(json!({"plugin":id,"direction":"r-out","create_only":b.imported_new_vm,"boot_verified":b.boot_verified,"guest_data_verified":b.guest_data_verified}))
            }
            ("ovirt",1)=>{
                let r:Import=serde_json::from_slice(body)?;scope(&r.root,&r.identity,&[&r.profile])?;
                let p=ovirt_imageio::Config::load(&r.profile)?;
                let b=ovirt_imageio::backup(&p,&r.root,&r.identity,&r.label)?;
                Ok(json!({"plugin":id,"direction":"b-in","id":b.id,"encrypted":true,"verified":true}))
            }
            ("proxmox"|"pbs"|"ovirt",4)=>offline(id,serde_json::from_slice(body)?),
            _=>Err("Unknown virtual storage role".into())
        }
    }
}
pub fn execute(id:&str,role:u32,body:&[u8])->Result<Value>{
    #[cfg(target_os="linux")]{linux::run(id,role,body)}
    #[cfg(not(target_os="linux"))]{let _=(id,role,body);Err("Signed virtual storage task requires Linux".into())}
}
