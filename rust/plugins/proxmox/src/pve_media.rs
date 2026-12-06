//! Native PVE vzdump media B-In and offline restore. NOT VM/CT restore.
//! Requires real remote TLS PVE API task+media evidence, real local pvesm
//! storage resolution on the correct node, and independent size/SHA256.
use multi_backup_core::{chunk_store::{BackupKind,LogicalBackup,Store},virtualization_inventory as pve};
use serde::Serialize;
use sha2::{Digest,Sha256};
use std::{cell::RefCell,fs,io::{self,Read},path::{Path,PathBuf},
          os::unix::fs::{MetadataExt,OpenOptionsExt},rc::Rc};
use multi_backup_core::execution_policy::{ExecutionLimits,ThrottledReader};
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[derive(Serialize)]
pub struct Receipt{
    pub provider:&'static str,pub id:String,pub guest_kind:String,
    pub vmid:u32,pub archive:String,pub bytes:u64,pub encrypted:bool,
    pub restore_new_guest_certified:bool
}
fn safe(s:&str)->bool{
    !s.is_empty()&&s.len()<=220&&!s.contains("..")&&!s.starts_with('.')&&
    s.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'.'|b'-'|b'_'))
}
fn archive(kind:&str,id:u32,name:&str)->bool{
    safe(name)&&name.starts_with(&format!("vzdump-{kind}-{id}-"))&&
    ((kind=="qemu"&&name.ends_with(".vma.zst"))||
     (kind=="lxc"&&name.ends_with(".tar.zst")))
}
fn command(args:&[&str])->Result<String>{
    let program=match args.first().copied(){
        Some("hostname")=>"/usr/bin/hostname",
        Some("pvesm")=>"/usr/sbin/pvesm",
        _=>return Err("Unknown native PVE helper".into()),
    };
    let mut cmd=std::process::Command::new(program);
    cmd.env_clear().env("PATH","/usr/sbin:/usr/bin:/sbin:/bin").args(&args[1..]);
    let output=crate::guards::common::run(cmd)?;
    if output.len()>16384{return Err("PVE host/storage identity command output exceeded bound".into());}
    Ok(String::from_utf8(output)?)
}
fn local_path(node:&str,volid:&str,kind:&str,vmid:u32)->Result<PathBuf>{
    if !safe(node)||command(&["hostname","-s"])?.trim()!=node{
        return Err("PVE media adapter must run on the selected node itself".into());
    }
    let resolved=command(&["pvesm","path",volid])?;
    let path=Path::new(resolved.trim());
    if !path.is_absolute()||!archive(kind,vmid,
        path.file_name().and_then(|s|s.to_str()).ok_or("Invalid PVE archive name")?){
        return Err("PVE resolver did not return the requested genuine vzdump archive".into());
    }
    let meta=fs::symlink_metadata(path)?;
    if !meta.file_type().is_file()||meta.file_type().is_symlink()||meta.len()==0{
        return Err("PVE backup media must be an ordinary nonempty file".into());
    }
    Ok(path.into())
}
fn same_media(a:&fs::Metadata,b:&fs::Metadata)->bool{
    a.is_file()&&b.is_file()&&a.nlink()==1&&b.nlink()==1&&a.dev()==b.dev()&&a.ino()==b.ino()&&
    a.len()==b.len()&&a.mtime()==b.mtime()&&a.mtime_nsec()==b.mtime_nsec()&&
    a.ctime()==b.ctime()&&a.ctime_nsec()==b.ctime_nsec()
}
struct Check{hash:Sha256,count:u64}
struct Reader<R:Read>{source:R,check:Rc<RefCell<Check>>,limit:u64,progress:multi_backup_core::task_progress::Reporter}
impl<R:Read> Read for Reader<R>{
    fn read(&mut self,buf:&mut [u8])->io::Result<usize>{
        let n=self.source.read(buf)?;
        let mut proof=self.check.borrow_mut();
        proof.count=proof.count.checked_add(n as u64)
            .ok_or_else(||io::Error::other("PVE media overflow"))?;
        if proof.count>self.limit{return Err(io::Error::other("PVE media exceeds expected size"));}
        proof.hash.update(&buf[..n]);self.progress.update(proof.count);if n==0&&proof.count==self.limit{self.progress.finalizing();}Ok(n)
    }
}
#[allow(clippy::too_many_arguments)]
pub fn backup(cfg:&pve::Config,node:&str,storage:&str,kind:&str,vmid:u32,
    upid:&str,volid:&str,sha:&str,bytes:u64,root:&Path,key:&Path,label:&str,rate:Option<u64>)
    ->Result<Receipt>{
    let prefix=format!("{storage}:backup/");
    if !safe(node)||!safe(storage)||!volid.starts_with(&prefix)||
       !archive(kind,vmid,volid.strip_prefix(&prefix).ok_or("Unsafe volid")?)||
       sha.len()!=64||!sha.bytes().all(|c|c.is_ascii_digit()||matches!(c,b'a'..=b'f'))||
       !(100..=999_999_999).contains(&vmid)||bytes==0||bytes>1_099_511_627_776||
       label.is_empty()||label.len()>256{
        return Err("PVE source requires exact guest, volume, size and SHA256".into());
    }
    let status=pve::pve_backup_task_status(cfg,node,upid)?;
    if !status.finished||!status.remote_task_ok{
        return Err("PVE vzdump task did not finish with OK".into());
    }
    let media=pve::pve_backup_media(cfg,node,storage,vmid)?;
    if !media.media.iter().any(|m|m.volid==volid&&m.size_bytes==Some(bytes)&&
       m.guest_kind.as_deref().is_none_or(|v|v==kind)){
        return Err("PVE API backup media inventory did not corroborate the snapshot".into());
    }
    let path=local_path(node,volid,kind,vmid)?;
    let before=fs::symlink_metadata(&path)?;
    if before.len()!=bytes||path.canonicalize()?!=path{return Err("PVE media size or canonical path mismatch".into());}
    let file=fs::OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK|libc::O_CLOEXEC).open(&path)?;
    if !same_media(&before,&file.metadata()?){return Err("PVE media descriptor identity changed".into());}
    let pinned=file.try_clone()?;
    let limits=ExecutionLimits{max_transfer_bytes_per_sec:rate,..Default::default()};
    let check=Rc::new(RefCell::new(Check{hash:Sha256::new(),count:0}));
    let finish=Rc::clone(&check);
    let mut input=ThrottledReader::new(Reader{source:file,check,limit:bytes,progress:multi_backup_core::task_progress::Reporter::new(multi_backup_core::task_progress::Phase::SourceTransfer,bytes)},limits)?;
    let name=path.file_name().and_then(|x|x.to_str()).ok_or("Invalid PVE file")?;
    let logical=format!("pve/{kind}/{vmid}/{name}");
    let expect=sha.to_owned();
    let store=Store::open(root,key)?;
    let backup=store.backup_stream(key,label,"",&logical,&mut input,
        BackupKind::Full,None,||{
            let proof=finish.borrow();
            if proof.count!=bytes||hex::encode(proof.hash.clone().finalize())!=expect {
                return Err("PVE media failed independently supplied SHA/length".into());
            }
            // Check the same open inode and the named path before publishing
            // the authenticated manifest, not only after the commit.
            let descriptor=pinned.metadata().map_err(|e|e.to_string())?;
            let named=fs::symlink_metadata(&path).map_err(|e|e.to_string())?;
            if !same_media(&before,&descriptor)||!same_media(&before,&named){
                return Err("PVE media identity changed before publication".into());
            }
            Ok(())
        })?;
    if !store.verify(key,&backup.id)?.healthy{
        return Err("PVE encrypted backup verification failed".into());
    }
    Ok(Receipt{provider:"proxmox",id:backup.id,guest_kind:kind.into(),
        vmid,archive:name.into(),bytes,encrypted:true,restore_new_guest_certified:false})
}
pub fn restore_offline(root:&Path,key:&Path,id:&str,dest:&Path,rate:Option<u64>)->Result<Receipt>{
    if !dest.is_absolute()||fs::symlink_metadata(dest).is_ok(){
        return Err("PVE restore destination must be a new absolute directory".into());
    }
    let store=Store::open(root,key)?;
    if !store.verify(key,id)?.healthy{return Err("Encrypted PVE backup is corrupt".into());}
    let snapshot:LogicalBackup=store.load(key,id)?;
    if snapshot.kind!=BackupKind::Full||snapshot.parent_id.is_some()||
       !snapshot.top_namespace.is_empty()||snapshot.entries.len()!=1{
        return Err("PVE offline restore requires one full backup archive".into());
    }
    let row=&snapshot.entries[0];
    let parts:Vec<_>=row.path.split('/').collect();
    if parts.len()!=4||parts[0]!="pve"{return Err("Wrong provider media".into());}
    let vmid:u32=parts[2].parse()?;
    if !archive(parts[1],vmid,parts[3]){
        return Err("PVE encrypted manifest contains incompatible guest archive".into());
    }
    if store.restore_many_limited(key,id,&[],dest,rate)?!=1{
        return Err("PVE recovered media count mismatch".into());
    }
    Ok(Receipt{provider:"proxmox",id:id.into(),guest_kind:parts[1].into(),
        vmid,archive:parts[3].into(),bytes:row.bytes,
        encrypted:true,restore_new_guest_certified:false})
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn media_descriptor_detects_replacement_and_hardlink(){
        let d=tempfile::tempdir().unwrap();
        let path=d.path().join("media");
        fs::write(&path,b"data").unwrap();
        let f=fs::File::open(&path).unwrap();
        let before=f.metadata().unwrap();
        assert!(same_media(&before,&fs::symlink_metadata(&path).unwrap()));
        let link=d.path().join("hard");
        fs::hard_link(&path,&link).unwrap();
        assert!(!same_media(&before,&f.metadata().unwrap()));
        fs::remove_file(&link).unwrap();
        fs::rename(&path,d.path().join("old")).unwrap();
        fs::write(&path,b"data").unwrap();
        assert!(!same_media(&before,&fs::symlink_metadata(&path).unwrap()));
    }
    #[test]fn reject_cross_guest_and_unsafe_archive_names(){
        assert!(archive("qemu",101,"vzdump-qemu-101-2026_11_17-00_00_01.vma.zst"));
        assert!(archive("lxc",101,"vzdump-lxc-101-2026_11_17-00_00_01.tar.zst"));
        assert!(!archive("qemu",101,"vzdump-lxc-101-2026_11_17-00_00_01.tar.zst"));
        assert!(!archive("qemu",101,"vzdump-qemu-102-2026_11_17-00_00_01.vma.zst"));
        assert!(!safe("../fake"));
    }
}
