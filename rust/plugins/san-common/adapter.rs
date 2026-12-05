//! Signed SAN provider implementations live in this module family.
//! No native provider dispatch through the legacy core.
//! R-Out is scoped to a new offline regular image, never raw device writes.
use serde_json::Value;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[cfg(target_os="linux")]
#[path="../database-snapshot-common/linux.rs"]mod common;
#[cfg(target_os="linux")]
mod linux{
    use super::*;
    use crate::adapter::common as c;
    use crate::{block_archive,fc_snapshot,iscsi_snapshot,lvm_snapshot,nvmeof_snapshot};
    use multi_backup_core::{execution_policy::ExecutionLimits,protected_config,chunk_store::{Store,BackupKind}};
    use serde::Deserialize;
    use serde_json::json;
    use std::{ffi::CString,fs::{self,File,OpenOptions},os::{fd::AsRawFd,unix::{ffi::OsStrExt,fs::{MetadataExt,OpenOptionsExt,PermissionsExt}}},path::{Path,PathBuf}};
    use zeroize::Zeroizing;
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Import{profile:PathBuf,root:PathBuf,identity:PathBuf,label:String}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Export{profile:PathBuf,source:PathBuf,identity:PathBuf,recipient:String,filename:String,confirm:String}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Recover{profile:PathBuf,identity:PathBuf,filename:String,destination:PathBuf,confirm:String}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Restore{root:PathBuf,identity:PathBuf,id:String,destination:PathBuf,confirm:String}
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
    fn limits()->ExecutionLimits{ExecutionLimits::default()}
    fn archive_profile(id:&str,path:&Path)->Result<block_archive::Config>{
        profile(path)?;let p=block_archive::Config::load(path)?;
        if p.provider()!=id{return Err("Signed provider and transport profile differ".into());}Ok(p)
    }
    fn new_dest(path:&Path)->Result<()>{
        c::parent(path)?;c::absent(path)?;
        if path.starts_with("/dev")||path.starts_with("/proc")||path.starts_with("/sys"){return Err("New offline regular directory required".into());}Ok(())
    }
    fn directory(path:&Path)->Result<File>{
        Ok(OpenOptions::new().read(true).custom_flags(libc::O_DIRECTORY|libc::O_NOFOLLOW|libc::O_CLOEXEC).open(path)?)
    }
    fn same(a:&File,b:&File)->Result<bool>{
        let x=a.metadata()?;let y=b.metadata()?;
        Ok(x.dev()==y.dev()&&x.ino()==y.ino())
    }
    fn fd_path(f:&File)->PathBuf{PathBuf::from(format!("/proc/self/fd/{}",f.as_raw_fd()))}
    /// Recover only inside a newly created private stage. The final new
    /// directory is committed by kernel no-replace semantics, never by
    /// ordinary rename or an earlier check-then-rename. This scope is
    /// an offline local recovery target; unsupported clients fail closed.
    fn publish_new<T,F:FnOnce(&Path)->Result<T>>(target:&Path,recover:F)->Result<T>{
        new_dest(target)?;
        let parent=c::parent(target)?;let parent_fd=directory(parent)?;
        let name=target.file_name().ok_or("Missing recovery name")?;
        let root=fd_path(&parent_fd);
        let stage=tempfile::Builder::new().prefix(".mb-san-recovery-").tempdir_in(&root)?;
        let stage_fd=directory(stage.path())?;
        stage_fd.set_permissions(fs::Permissions::from_mode(0o700))?;
        let sm=stage_fd.metadata()?;
        if sm.uid()!=unsafe{libc::geteuid()}||sm.mode()&0o077!=0||sm.dev()!=parent_fd.metadata()?.dev(){
            return Err("Private same-device recovery stage required".into());
        }
        let work=fd_path(&stage_fd).join("result");
        let value=recover(&work)?;
        let recovered=directory(&work)?;
        recovered.set_permissions(fs::Permissions::from_mode(0o700))?;
        if !same(&parent_fd,&directory(parent)?)?||recovered.metadata()?.dev()!=sm.dev(){
            return Err("Offline recovery parent changed".into());
        }
        recovered.sync_all()?;stage_fd.sync_all()?;
        let from=CString::new("result")?;let to=CString::new(name.as_bytes())?;
        let rc=unsafe{libc::syscall(libc::SYS_renameat2,stage_fd.as_raw_fd(),from.as_ptr(),parent_fd.as_raw_fd(),to.as_ptr(),libc::RENAME_NOREPLACE)};
        if rc!=0{return Err("Exclusive local SAN publication failed; no overwrite fallback".into());}
        parent_fd.sync_all()?;
        if !same(&parent_fd,&directory(parent)?)?||!same(&recovered,&directory(&root.join(name))?)?{
            return Err("Published recovery identity uncertain; inspect target, do not retry".into());
        }
        Ok(value)
    }
    pub fn run(id:&str,role:u32,body:&[u8])->Result<Value>{
        match role{
            1=>{
                let r:Import=serde_json::from_slice(body)?;
                profile(&r.profile)?;c::private_dir(&r.root)?;secret(&r.identity)?;
                separate(&r.root,&[&r.profile,&r.identity])?;
                let (backup_id,bytes)=match id{
                    "iscsi"=>{let p=iscsi_snapshot::Snapshot::load(&r.profile)?;let v=iscsi_snapshot::backup(&p,&r.root,&r.identity,&r.label)?;(v.backup_id,v.bytes)},
                    "fc"=>{let p=fc_snapshot::Snapshot::load(&r.profile)?;let v=fc_snapshot::backup(&p,&r.root,&r.identity,&r.label)?;(v.backup_id,v.bytes)},
                    "nvmeof"=>{let p=nvmeof_snapshot::Snapshot::load(&r.profile)?;let v=nvmeof_snapshot::backup(&p,&r.root,&r.identity,&r.label)?;(v.backup_id,v.bytes)},
                    "lvm"=>{let p=lvm_snapshot::Snapshot::load(&r.profile)?;let v=lvm_snapshot::backup(&p,&r.root,&r.identity,&r.label,&limits())?;(v.backup_id,v.bytes)},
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
                let v=block_archive::backup(&p,&r.source,&r.filename,&r.recipient,&r.identity,&limits())?;
                Ok(json!({"plugin":id,"direction":"b-out","bytes":v.bytes,"sha256":v.sha256,"members":v.members,"encrypted":v.encrypted,"verified":v.verified,"create_only":true}))
            }
            3=>{
                let r:Recover=serde_json::from_slice(body)?;let p=archive_profile(id,&r.profile)?;
                secret(&r.identity)?;new_dest(&r.destination)?;
                separate(&p.mountpoint,&[&r.profile,&r.identity,&r.destination])?;
                if r.confirm!=format!("NEW-BLOCK-RECOVERY:{}:{}",id,r.destination.display()){return Err("Exact new local recovery confirmation required".into());}
                let v=publish_new(&r.destination,|stage|block_archive::restore(&p,&r.filename,&r.identity,stage,&limits()))?;
                Ok(json!({"plugin":id,"direction":"r-in","bytes":v.bytes,"members":v.members,"verified":v.verified,"create_only":true}))
            }
            4=>{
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
        #[test]fn publish_never_replaces_empty_target_created_during_recovery(){
            let d=tempfile::tempdir().unwrap();
            fs::set_permissions(d.path(),fs::Permissions::from_mode(0o700)).unwrap();
            let target=d.path().join("final");
            let mut identity=0;
            let denied=publish_new(&target,|stage|{
                fs::create_dir(stage)?;
                fs::write(stage.join("proof"),b"new data")?;
                fs::create_dir(&target)?;
                identity=fs::metadata(&target)?.ino();
                Ok(())
            });
            assert!(denied.is_err());
            assert_eq!(fs::metadata(&target).unwrap().ino(),identity);
            assert_eq!(fs::read_dir(&target).unwrap().count(),0);
            fs::remove_dir(&target).unwrap();
            publish_new(&target,|stage|{
                fs::create_dir(stage)?;
                fs::write(stage.join("proof"),b"verified data")?;
                Ok(())
            }).unwrap();
            assert_eq!(fs::read(target.join("proof")).unwrap(),b"verified data");
            assert!(publish_new(&target,|_|->Result<()>{panic!("existing destination must be denied")}).is_err());
            assert_eq!(fs::read_dir(d.path()).unwrap().count(),1);
        }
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
