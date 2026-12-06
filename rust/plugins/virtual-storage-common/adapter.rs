//! Generic protected-path and atomic local publication guards for signed modules.
use std::{path::{Path,PathBuf},fs::{self,File,OpenOptions},ffi::CString,
 os::{fd::AsRawFd,unix::{ffi::OsStrExt,fs::{MetadataExt,OpenOptionsExt,PermissionsExt}}}};
use zeroize::Zeroizing;
use multi_backup_core::{protected_config,execution_policy::ExecutionLimits};
#[path="../database-snapshot-common/linux.rs"]pub(crate) mod common;
use common as c;
pub(crate) type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
pub(crate) fn secret(path:&Path)->Result<()>{c::parent(path)?;let _key=Zeroizing::new(protected_config::read_owner_only(path,65536)?);Ok(())}
pub(crate) fn disjoint(root:&Path,paths:&[&Path])->Result<()>{
        if paths.iter().any(|p|p.starts_with(root)||root.starts_with(p)){return Err("Protected paths must be disjoint".into());}Ok(())
    }
pub(crate) fn scope(root:&Path,key:&Path,profiles:&[&Path])->Result<()>{
        c::private_dir(root)?;secret(key)?;disjoint(root,&[key])?;
        for (i,p) in profiles.iter().enumerate(){c::parent(p)?;disjoint(root,&[p])?;if *p==key||profiles[..i].contains(p){return Err("Separate credential files required".into());}}
        Ok(())
    }
pub(crate) fn new_dest(path:&Path,key:&Path,confirm:&str,id:&str)->Result<()>{
        c::parent(path)?;c::absent(path)?;secret(key)?;
        if path.starts_with("/dev")||path.starts_with("/proc")||path.starts_with("/sys")||
           confirm!=format!("NEW-VIRTUAL-RECOVERY:{}:{}",id,path.display()){
            return Err("Exact new ordinary local recovery required".into());
        }disjoint(path,&[key])
    }
pub(crate) fn snap(id:&str)->Result<()>{
        if id.len()!=64||!id.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f')){return Err("Exact snapshot ID required".into());}Ok(())
    }
pub(crate) fn limits()->ExecutionLimits{ExecutionLimits::default()}
    fn directory(path:&Path)->Result<File>{
        Ok(OpenOptions::new().read(true).custom_flags(libc::O_DIRECTORY|libc::O_NOFOLLOW|libc::O_CLOEXEC).open(path)?)
    }
    fn mount_id(f:&File)->Result<u64>{
        let info=fs::read_to_string(format!("/proc/self/fdinfo/{}",f.as_raw_fd()))?;
        Ok(info.lines().find_map(|s|s.strip_prefix("mnt_id:")).ok_or("Missing descriptor mount ID")?.trim().parse()?)
    }
    fn same(a:&File,b:&File)->Result<bool>{
        let x=a.metadata()?;let y=b.metadata()?;
        Ok(x.dev()==y.dev()&&x.ino()==y.ino()&&mount_id(a)?==mount_id(b)?)
    }
    // Every member is synced before publishing the root. Reject symlinks,
    // hardlinks, special files and nested mount crossings, including bind
    // mounts on the same device. Do not silently publish an incomplete tree.
    fn sync_tree(dir:&File,id:u64,depth:usize,count:&mut usize)->Result<()>{
        if depth>256||mount_id(dir)?!=id{return Err("Recovery tree exceeds depth or crosses mount".into());}
        let before=dir.metadata()?;
        if !before.is_dir()||before.uid()!=unsafe{libc::geteuid()}{return Err("Unexpected recovery directory ownership".into());}
        for item in fs::read_dir(fd_path(dir))?{
            let entry=item?;let name=entry.file_name();let path=fd_path(dir).join(&name);
            *count=count.checked_add(1).ok_or("Recovery tree count overflow")?;
            if *count>1_000_000{return Err("Recovery tree exceeds bounded entry count".into());}
            let meta=fs::symlink_metadata(&path)?;
            if meta.is_dir(){
                let child=directory(&path)?;
                let checked=child.metadata()?;
                if checked.dev()!=meta.dev()||checked.ino()!=meta.ino(){return Err("Recovery member changed".into());}
                sync_tree(&child,id,depth+1,count)?;
                if !same(&child,&directory(&path)?)?{return Err("Recovery directory replaced".into());}
            }else if meta.is_file(){
                let f=OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK|libc::O_CLOEXEC).open(&path)?;
                let m=f.metadata()?;
                if !m.is_file()||m.uid()!=unsafe{libc::geteuid()}||m.nlink()!=1||mount_id(&f)?!=id||m.dev()!=meta.dev()||m.ino()!=meta.ino(){
                    return Err("Unsafe recovered file identity".into());
                }
                f.sync_all()?;
                let again=OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK|libc::O_CLOEXEC).open(&path)?;
                if !same(&f,&again)?||again.metadata()?.len()!=m.len()||again.metadata()?.nlink()!=1{return Err("Recovered file replaced during sync".into());}
            }else{return Err("Nonregular recovery member".into());}
        }
        dir.sync_all()?;Ok(())
    }
    fn fd_path(f:&File)->PathBuf{PathBuf::from(format!("/proc/self/fd/{}",f.as_raw_fd()))}
    /// Recover only inside a newly created private stage. The final new
    /// directory is committed by kernel no-replace semantics, never by
    /// ordinary rename or an earlier check-then-rename. This scope is
    /// an offline local recovery target; unsupported clients fail closed.
    pub(crate) fn publish_new<T,F:FnOnce(&Path)->Result<T>>(target:&Path,recover:F)->Result<T>{
        c::parent(target)?;c::absent(target)?;
        if target.starts_with("/dev")||target.starts_with("/proc")||target.starts_with("/sys"){return Err("Ordinary recovery directory required".into());}
        let parent=c::parent(target)?;let parent_fd=directory(parent)?;
        let parent_meta=parent_fd.metadata()?;let id=mount_id(&parent_fd)?;
        if parent_meta.uid()!=unsafe{libc::geteuid()}||parent_meta.mode()&0o077!=0{return Err("Pinned recovery parent must be private".into());}
        let name=target.file_name().ok_or("Missing recovery name")?;
        let root=fd_path(&parent_fd);
        let stage=tempfile::Builder::new().prefix(".mb-virtual-recovery-").tempdir_in(&root)?;
        let stage_fd=directory(stage.path())?;
        stage_fd.set_permissions(fs::Permissions::from_mode(0o700))?;
        let sm=stage_fd.metadata()?;
        if sm.uid()!=unsafe{libc::geteuid()}||sm.mode()&0o077!=0||sm.dev()!=parent_meta.dev()||mount_id(&stage_fd)?!=id{
            return Err("Private same-device recovery stage required".into());
        }
        let work=fd_path(&stage_fd).join("result");
        let value=recover(&work)?;
        let recovered=directory(&work)?;
        recovered.set_permissions(fs::Permissions::from_mode(0o700))?;
        if !same(&parent_fd,&directory(parent)?)?||recovered.metadata()?.dev()!=sm.dev()||mount_id(&recovered)?!=id{
            return Err("Offline recovery parent changed".into());
        }
        let mut count=0;
        if let Err(e)=sync_tree(&recovered,id,0,&mut count){
            // A foreign mount or suspicious tree may be present. Do not
            // recursively delete it. Retain the private stage for inspection.
            let _retained=stage.keep();
            return Err(e);
        }
        stage_fd.sync_all()?;
        if !same(&parent_fd,&directory(parent)?)?||!same(&recovered,&directory(&work)?)?{
            return Err("Recovery path changed before publication".into());
        }
        let from=CString::new("result")?;let to=CString::new(name.as_bytes())?;
        let rc=unsafe{libc::syscall(libc::SYS_renameat2,stage_fd.as_raw_fd(),from.as_ptr(),parent_fd.as_raw_fd(),to.as_ptr(),libc::RENAME_NOREPLACE)};
        if rc!=0{return Err("Exclusive local virtual-storage publication failed; no overwrite fallback".into());}
        parent_fd.sync_all()?;
        if !same(&parent_fd,&directory(parent)?)?||!same(&recovered,&directory(&root.join(name))?)?{
            return Err("Published recovery identity uncertain; inspect target, do not retry".into());
        }
        Ok(value)
    }

#[cfg(test)]mod tests{
 use super::*;
 #[test]fn no_replace_even_if_empty_target_appears(){
  let d=tempfile::tempdir().unwrap();
  fs::set_permissions(d.path(),fs::Permissions::from_mode(0o700)).unwrap();
  let target=d.path().join("final");
  let mut inode=0;
  let result=publish_new(&target,|work|{
   fs::create_dir(work)?;fs::write(work.join("bytes"),b"new")?;
   fs::create_dir(&target)?;inode=fs::metadata(&target)?.ino();Ok(())
  });
  assert!(result.is_err());assert_eq!(fs::metadata(&target).unwrap().ino(),inode);
  assert_eq!(fs::read_dir(&target).unwrap().count(),0);
  fs::remove_dir(&target).unwrap();
  publish_new(&target,|work|{fs::create_dir(work)?;fs::write(work.join("bytes"),b"new")?;Ok(())}).unwrap();
  assert_eq!(fs::read(target.join("bytes")).unwrap(),b"new");
  assert!(publish_new(&target,|_|->Result<()>{panic!("must not touch existing target")}).is_err());
  assert_eq!(fs::read_dir(d.path()).unwrap().count(),1);
 }
}

#[cfg(test)]mod durable_tree_tests{
 use super::*;
 #[test]fn nested_tree_and_links_are_checked(){
  use std::os::unix::fs::symlink;
  let d=tempfile::tempdir().unwrap();
  fs::set_permissions(d.path(),fs::Permissions::from_mode(0o700)).unwrap();
  let target=d.path().join("final");
  publish_new(&target,|work|{
   fs::create_dir(work)?;fs::create_dir(work.join("nested"))?;
   fs::write(work.join("nested/data"),b"nested durable result")?;Ok(())
  }).unwrap();
  assert_eq!(fs::read(target.join("nested/data")).unwrap(),b"nested durable result");
  let outside=d.path().join("outside");fs::write(&outside,b"unchanged").unwrap();
  let bad=d.path().join("bad");
  assert!(publish_new(&bad,|work|{fs::create_dir(work)?;symlink(&outside,work.join("link"))?;Ok(())}).is_err());
  assert!(!bad.exists());assert_eq!(fs::read(&outside).unwrap(),b"unchanged");
  let hard=d.path().join("hard");
  assert!(publish_new(&hard,|work|{fs::create_dir(work)?;fs::hard_link(&outside,work.join("alias"))?;Ok(())}).is_err());
  assert!(!hard.exists());assert_eq!(fs::read(&outside).unwrap(),b"unchanged");
 }
 #[test]fn renamed_parent_cannot_publish_into_replacement(){
  let d=tempfile::tempdir().unwrap();
  fs::set_permissions(d.path(),fs::Permissions::from_mode(0o700)).unwrap();
  let parent=d.path().join("parent");let moved=d.path().join("moved");
  fs::create_dir(&parent).unwrap();fs::set_permissions(&parent,fs::Permissions::from_mode(0o700)).unwrap();
  let target=parent.join("new");
  assert!(publish_new(&target,|work|{
   fs::create_dir(work)?;fs::write(work.join("data"),b"proof")?;
   fs::rename(&parent,&moved)?;fs::create_dir(&parent)?;
   fs::set_permissions(&parent,fs::Permissions::from_mode(0o700))?;Ok(())
  }).is_err());
  assert!(!target.exists());assert!(!moved.join("new").exists());
 }
}
