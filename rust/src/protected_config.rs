//! Open credential files via a bounded, non-following descriptor on Unix.
//! Path metadata checks alone are not safe against replacement races.
//! Never log the file content or include it in an error message.
use std::{error::Error,fs::{self,OpenOptions},io::Read,path::Path};
use zeroize::Zeroizing;
type Result<T>=std::result::Result<T,Box<dyn Error+Send+Sync>>;

/// Read one small credential configuration without following the final
/// symlink. An opened descriptor is checked again before any bytes are read.
/// The caller still validates the JSON structure and intended API origin.
pub fn read_owner_only(path:&Path,max_bytes:u64)->Result<Vec<u8>>{
    if max_bytes==0||max_bytes>16*1024*1024{
        return Err("Invalid credential config maximum length".into());
    }
    let before=fs::symlink_metadata(path)?;
    if !before.file_type().is_file()||before.len()==0||before.len()>max_bytes{
        return Err("Credential configuration must be a nonempty bounded regular file".into());
    }
    let mut options=OpenOptions::new();
    options.read(true);
    #[cfg(unix)]{
        use std::os::unix::fs::OpenOptionsExt;
        // O_NOFOLLOW closes the symlink-swap window between lstat and open.
        // O_NONBLOCK prevents a replaced FIFO/device from hanging the reader.
        options.custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK|libc::O_CLOEXEC);
    }
    let input=options.open(path)?;
    let opened=input.metadata()?;
    if !opened.is_file()||opened.len()==0||opened.len()>max_bytes{
        return Err("Credential config descriptor is not a bounded regular file".into());
    }
    #[cfg(unix)]{
        use std::os::unix::fs::MetadataExt;
        if before.dev()!=opened.dev()||before.ino()!=opened.ino(){
            return Err("Credential configuration was replaced while opening".into());
        }
        // SAFETY: geteuid has no arguments and returns the effective process UID.
        if opened.uid()!=unsafe { libc::geteuid() } {
            return Err("Credential config owner does not match effective user".into());
        }
        if opened.nlink()!=1 {
            return Err("Credential config must not have additional hard links".into());
        }
        if opened.mode()&0o077!=0{
            return Err("Credential config must be owner-only (0600 or stricter)".into());
        }
    }
    // The underlying file can grow after fstat. Never allocate unboundedly.
    let mut bytes=Zeroizing::new(Vec::new());
    (&input).take(max_bytes+1).read_to_end(&mut *bytes)?;
    if bytes.len() as u64>max_bytes{
        return Err("Credential configuration grew beyond maximum length".into());
    }
    if bytes.is_empty(){return Err("Credential configuration became empty".into());}
    let after=input.metadata()?;
    let current=fs::symlink_metadata(path)?;
    if !after.is_file()||!current.is_file()||after.len()!=bytes.len() as u64||
       opened.len()!=after.len()||current.len()!=after.len(){
        return Err("Credential configuration changed during read".into());
    }
    #[cfg(unix)]{
        use std::os::unix::fs::MetadataExt;
        let stable=|m:&fs::Metadata|m.dev()==opened.dev()&&m.ino()==opened.ino()&&
            m.uid()==opened.uid()&&m.nlink()==1&&m.mode()&0o077==0&&
            m.mtime()==opened.mtime()&&m.mtime_nsec()==opened.mtime_nsec()&&
            m.ctime()==opened.ctime()&&m.ctime_nsec()==opened.ctime_nsec();
        if !stable(&after)||!stable(&current){return Err("Credential configuration changed during read".into());}
    }
    Ok(std::mem::take(&mut *bytes))
}
/// Read an explicitly provisioned gateway token, including Kubernetes Secret
/// projections. Trust only root/service-owned, non-group/world-writable
/// directories and files. A projection rotation may fail closed; retry the
/// startup after the mount is stable. This is not a generic symlink exemption.
#[cfg(unix)]
pub fn read_projected_service_secret(path:&Path,max_bytes:u64)->Result<Vec<u8>>{
    use std::os::unix::fs::{MetadataExt,OpenOptionsExt};
    if max_bytes==0||max_bytes>4096{return Err("Invalid projected secret limit".into());}
    let uid=unsafe{libc::geteuid()};
    let trusted=|meta:&fs::Metadata| meta.uid()==0||meta.uid()==uid;
    let parent=path.parent().filter(|p|!p.as_os_str().is_empty())
        .ok_or("Expected explicit secret directory")?;
    let root=fs::canonicalize(parent)?;
    let resolved=fs::canonicalize(path)?;
    if !resolved.starts_with(&root)||resolved==root{
        return Err("Secret projection escapes trusted directory".into());
    }
    // Validate the canonical directory tree, not the projection symlink
    // names. This permits Kubernetes' atomic ..data rotation but refuses
    // writable intermediate directories inside the mounted secret root.
    let mut directory=resolved.parent().ok_or("Missing secret parent")?;
    loop{
        let meta=fs::symlink_metadata(directory)?;
        if !meta.is_dir()||!trusted(&meta)||meta.mode()&0o022!=0{
            return Err("Unsafe projected secret directory".into());
        }
        if directory==root{break;}
        directory=directory.parent().ok_or("Invalid secret directory chain")?;
    }
    let before=fs::symlink_metadata(&resolved)?;
    let safe=|m:&fs::Metadata|m.is_file()&&trusted(m)&&m.nlink()==1&&
        m.mode()&0o037==0&&m.len()>0&&m.len()<=max_bytes;
    if !safe(&before){return Err("Unsafe projected service secret file".into());}
    let input=OpenOptions::new().read(true)
        .custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK|libc::O_CLOEXEC)
        .open(&resolved)?;
    let opened=input.metadata()?;
    if !safe(&opened)||before.dev()!=opened.dev()||before.ino()!=opened.ino(){
        return Err("Projected secret changed while opening".into());
    }
    let mut bytes=Zeroizing::new(Vec::new());
    (&input).take(max_bytes+1).read_to_end(&mut *bytes)?;
    let after=input.metadata()?;
    let current=fs::symlink_metadata(&resolved)?;
    if bytes.is_empty()||bytes.len() as u64>max_bytes||
        bytes.len() as u64!=after.len()||!safe(&after)||!safe(&current)||
        current.dev()!=opened.dev()||current.ino()!=opened.ino()||
        after.mtime()!=opened.mtime()||after.mtime_nsec()!=opened.mtime_nsec()||
        after.ctime()!=opened.ctime()||after.ctime_nsec()!=opened.ctime_nsec()||
        fs::canonicalize(path)?!=resolved{
        return Err("Projected secret changed during bounded read".into());
    }
    Ok(std::mem::take(&mut *bytes))
}
#[cfg(not(unix))]
pub fn read_projected_service_secret(path:&Path,max_bytes:u64)->Result<Vec<u8>>{
    // Non-Unix deployments have no Kubernetes symlink-projection contract.
    // OS ACL provisioning remains an operator prerequisite.
    read_owner_only(path,max_bytes)
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn reads_regular_owner_only_config_and_rejects_empty_or_oversized(){
        let root=tempfile::tempdir().unwrap();
        let path=root.path().join("config");
        assert!(read_owner_only(&path,16_384).is_err());
        fs::write(&path,b"{}").unwrap();
        #[cfg(unix)]{
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path,fs::Permissions::from_mode(0o600)).unwrap();
        }
        assert_eq!(read_owner_only(&path,16_384).unwrap(),b"{}");
        assert!(read_owner_only(&path,1).is_err());
        fs::write(&path,vec![b'a';16_385]).unwrap();
        assert!(read_owner_only(&path,16_384).is_err());
    }
    #[cfg(unix)]
    #[test]
    fn projected_secret_allows_private_mount_and_denies_unsafe_links(){
        use std::os::unix::fs::{symlink,PermissionsExt};
        let root=tempfile::tempdir().unwrap();
        let data=root.path().join("..fixture");
        fs::create_dir(&data).unwrap();
        fs::set_permissions(&data,fs::Permissions::from_mode(0o750)).unwrap();
        let file=data.join("token");
        fs::write(&file,b"disposable-ci-token").unwrap();
        fs::set_permissions(&file,fs::Permissions::from_mode(0o440)).unwrap();
        symlink("..fixture",root.path().join("..data")).unwrap();
        let entry=root.path().join("token");
        symlink("..data/token",&entry).unwrap();
        assert_eq!(read_projected_service_secret(&entry,256).unwrap(),b"disposable-ci-token");
        fs::set_permissions(&file,fs::Permissions::from_mode(0o640)).unwrap();
        assert!(read_projected_service_secret(&entry,4).is_err());
        fs::set_permissions(&file,fs::Permissions::from_mode(0o660)).unwrap();
        assert!(read_projected_service_secret(&entry,256).is_err());
        fs::set_permissions(&file,fs::Permissions::from_mode(0o440)).unwrap();
        fs::set_permissions(&data,fs::Permissions::from_mode(0o770)).unwrap();
        assert!(read_projected_service_secret(&entry,256).is_err());
        fs::set_permissions(&data,fs::Permissions::from_mode(0o750)).unwrap();
        let outside=tempfile::tempdir().unwrap();
        let foreign=outside.path().join("token");
        fs::write(&foreign,b"outside").unwrap();
        fs::set_permissions(&foreign,fs::Permissions::from_mode(0o600)).unwrap();
        let escape=root.path().join("escape");
        symlink(foreign, &escape).unwrap();
        assert!(read_projected_service_secret(&escape,256).is_err());
        fs::hard_link(&file,root.path().join("extra")).unwrap();
        assert!(read_projected_service_secret(&entry,256).is_err());
    }
    #[cfg(unix)]
    #[test]
    fn refuses_permissions_and_final_component_symlinks(){
        use std::os::unix::fs::{symlink,PermissionsExt};
        let root=tempfile::tempdir().unwrap();
        let secret=root.path().join("actual");
        fs::write(&secret,b"{\"credential\":\"private\"}").unwrap();
        fs::set_permissions(&secret,fs::Permissions::from_mode(0o644)).unwrap();
        assert!(read_owner_only(&secret,16_384).is_err());
        fs::set_permissions(&secret,fs::Permissions::from_mode(0o600)).unwrap();
        assert!(read_owner_only(&secret,16_384).is_ok());
        let link=root.path().join("alias");
        symlink(&secret,&link).unwrap();
        assert!(read_owner_only(&link,16_384).is_err());
        assert!(read_owner_only(root.path(),16_384).is_err());
        let hard=root.path().join("hard-link");
        fs::hard_link(&secret,&hard).unwrap();
        assert!(read_owner_only(&secret,16_384).is_err());
        assert!(read_owner_only(&hard,16_384).is_err());
        fs::remove_file(hard).unwrap();
        assert!(read_owner_only(&secret,16_384).is_ok());
    }
}
