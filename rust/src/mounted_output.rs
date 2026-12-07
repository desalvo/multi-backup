//! Native B-Out encrypted-archive transport to *existing exact* mounted
//! NFS/SMB/WebDAV/CephFS/GlusterFS/Lustre/GPFS-CES/SSHFS endpoints.
//! This does NOT mount remote storage, grant a WORM guarantee or overwrite.
use crate::{archive,mount_probe,plugins::{self,GpfsAccess,Mode}};
use serde::Serialize;
use std::{fs::{self,File,OpenOptions},io::{Read,Write},path::{Path,PathBuf}};
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;

const MOUNTED: &[&str]=&[
    "webdav","cephfs","lustre","sshfs"
];

#[derive(Debug,Clone,Serialize)]
pub struct ArchiveReceipt {
    pub provider:String,
    pub archive:String,
    pub encrypted:bool,
    pub create_only:bool,
    pub source_members:usize,
    pub verified_members:usize,
    pub restore_input_supported:bool,
}
fn validate_filename(name:&str)->Result<()> {
    if !name.ends_with(".tar.gz.age") || name.len()<=(".tar.gz.age".len()) ||
       name.len()>200 || !name.is_ascii() ||
       !name.bytes().all(|b|b.is_ascii_alphanumeric()||
                            matches!(b,b'.'|b'-'|b'_')) ||
       name.starts_with('.') || name.contains("..") {
        return Err("Mounted output requires a flat safe *.tar.gz.age filename".into());
    }
    Ok(())
}
fn exact_mount(plugin:&str, root:&Path,access:Option<GpfsAccess>,write:bool)->Result<PathBuf>{
    if crate::dynamic_plugins::signed_only_mounted(plugin){return Err("Static mounted provider execution retired; use approved signed module".into());}
    if !MOUNTED.contains(&plugin) {return Err("No mounted-output adapter for this provider".into());}
    let meta=fs::symlink_metadata(root)?;
    if !meta.is_dir() || meta.file_type().is_symlink() {
        return Err("A real existing exact mountpoint is required".into());
    }
    let evidence=mount_probe::probe(plugin,root,access)?;
    if write && !evidence.rw_mount_option {
        return Err("Encrypted B-Out destination must be a writable exact mountpoint".into());
    }
    Ok(fs::canonicalize(root)?)
}
/// Some standards-compliant WebDAV clients (davfs2) do not implement POSIX
/// hard-link/rename-noreplace used by tempfile::persist_noclobber. Stage only
/// already-encrypted bytes LOCALLY, then write the new remote ciphertext
/// through O_EXCL. The sidecar is always created LAST, so incomplete objects
/// cannot be read as finished archives. On any error leave the unverified
/// remote object for explicit operator reconciliation; never delete data.
/// This mode is NOT an atomic multi-object publish or a WORM guarantee.
#[cfg(test)]
fn copy_ciphertext_create_only(source:&Path,destination:&Path)->Result<()>{
    let mut budget=crate::execution_policy::StreamBudget::new(None)?;
    copy_ciphertext_limited(source,destination,&mut budget)
}
fn copy_ciphertext_limited(source:&Path,destination:&Path,
    budget:&mut crate::execution_policy::StreamBudget)->Result<()>{
    let src=fs::symlink_metadata(source)?;
    if !src.file_type().is_file()||src.file_type().is_symlink() {
        return Err("Only verified ordinary age ciphertext files can be copied to DAV".into());
    }
    if fs::symlink_metadata(destination).is_ok() {
        return Err("Remote encrypted object already exists".into());
    }
    let mut input=File::open(source)?;
    let mut output=OpenOptions::new().write(true).create_new(true).open(destination)?;
    let mut copied=0u64;
    let mut buf=[0u8;65536];
    loop {
        let n=input.read(&mut buf)?;
        if n==0 {break;}
        budget.write_all(&mut output,&buf[..n])?;
        copied=copied.checked_add(n as u64).ok_or("Ciphertext size overflow")?;
    }
    if copied!=src.len(){
        return Err("Remote ciphertext copy stopped before full source length".into());
    }
    output.flush()?;
    output.sync_all()?;
    drop(output);
    Ok(())
}
fn staged_archive_create_only(
    source:&Path,destination:&Path,recipient:&str,output_bps:Option<u64>
)->Result<usize>{
    let mut budget=crate::execution_policy::StreamBudget::new(output_bps)?;
    let staging=tempfile::Builder::new().prefix("mb-encrypted-dav-")
        .tempdir()?;
    let staging_root=fs::canonicalize(staging.path())?;
    if staging_root.starts_with(source) {
        return Err("Encrypted staging must be outside the source tree".into());
    }
    let name=destination.file_name()
        .ok_or("Missing ciphertext filename")?;
    let local=staging.path().join(name);
    // archive::create publishes age ciphertext and SHA256 only after encryption
    // has completed. Never stage raw source files in the clear.
    let members=archive::create(source,&local,recipient,"multi-backup/mounted-output")?;
    let local_sidecar=PathBuf::from(format!("{}.sha256",local.display()));
    let remote_sidecar=PathBuf::from(format!("{}.sha256",destination.display()));
    if fs::symlink_metadata(destination).is_ok() ||
       fs::symlink_metadata(&remote_sidecar).is_ok() {
        return Err("Refusing existing WebDAV ciphertext or checksum marker".into());
    }
    copy_ciphertext_limited(&local,destination,&mut budget)?;
    // Manifest-last commit marker. Existing failed uploads are intentionally
    // never overwritten or silently removed in case a different writer owns them.
    copy_ciphertext_limited(&local_sidecar,&remote_sidecar,&mut budget)?;
    Ok(members)
}
/// One full encrypted backup archive into the exact writable mountpoint.
/// Age encryption finishes and SHA256 sidecar publishes before an authenticated
/// readback decrypt+tar verification. Root writer is never given file deletion.
pub fn backup_to_mount(plugin:&str,source:&Path,root:&Path,
    name:&str,recipient:&str,identity:&Path,access:Option<GpfsAccess>)
    ->Result<ArchiveReceipt> {
    backup_to_mount_limited(plugin,source,root,name,recipient,identity,access,None)
}
/// Opt-in job-wide ciphertext write cap, including the completion sidecar.
/// Verification reads, metadata and OS writeback are not network QoS.
pub fn backup_to_mount_limited(plugin:&str,source:&Path,root:&Path,
    name:&str,recipient:&str,identity:&Path,access:Option<GpfsAccess>,
    output_bps:Option<u64>)->Result<ArchiveReceipt> {
    crate::execution_policy::StreamBudget::new(output_bps)?;
    plugins::plan(Mode::Backup,"posix",plugin)?;
    validate_filename(name)?;
    let destroot=exact_mount(plugin,root,access,true)?;
    let srctype=fs::symlink_metadata(source)?;
    if !srctype.file_type().is_dir()||srctype.file_type().is_symlink(){
        return Err("Mounted B-Out requires an ordinary local source directory".into());
    }
    let source=fs::canonicalize(source)?;
    if source.starts_with(&destroot)||destroot.starts_with(&source) {
        return Err("Source and remote encrypted mount must not overlap".into());
    }
    let key=fs::symlink_metadata(identity)?;
    if !key.file_type().is_file()||key.file_type().is_symlink(){
        return Err("Age private identity must be an ordinary file".into());
    }
    let key_path=fs::canonicalize(identity)?;
    if key_path.starts_with(&source)||key_path.starts_with(&destroot) {
        return Err("Age private key must remain outside source and remote destination".into());
    }
    let archive_path=destroot.join(name);
    let sidecar=PathBuf::from(format!("{}.sha256",archive_path.display()));
    if fs::symlink_metadata(&archive_path).is_ok() ||
       fs::symlink_metadata(&sidecar).is_ok(){
        return Err("Mounted encrypted output already exists; no overwrite".into());
    }
    let created=if plugin=="webdav" || output_bps.is_some() {
        staged_archive_create_only(&source,&archive_path,recipient,output_bps)?
    }else{
        archive::create(&source,&archive_path,recipient,"multi-backup/mounted-output")?
    };
    // The remote filesystem must return the ciphertext and attest the
    // decryptable member count; a successful write syscall is not enough.
    let verified=archive::verify(&archive_path,identity)?;
    if verified!=created {
        return Err("Mounted target encrypted readback or member count mismatched".into());
    }
    Ok(ArchiveReceipt{provider:plugin.into(),
        archive:archive_path.display().to_string(),encrypted:true,
        create_only:true,source_members:created,verified_members:verified,
        restore_input_supported:true})
}
pub fn restore_from_mount(plugin:&str,root:&Path,name:&str,
    identity:&Path,destination:&Path,access:Option<GpfsAccess>)->Result<usize>{
    plugins::plan(Mode::Restore,plugin,"posix")?;
    validate_filename(name)?;
    let mount=exact_mount(plugin,root,access,false)?;
    if fs::symlink_metadata(destination).is_ok() {
        return Err("Mounted recovery must create a new nonexisting destination".into());
    }
    let target=mount.join(name);
    let sidecar=PathBuf::from(format!("{}.sha256",target.display()));
    let side=fs::symlink_metadata(sidecar)?;
    if !side.file_type().is_file()||side.file_type().is_symlink(){
        return Err("Mounted recovery requires a verified SHA256 sidecar".into());
    }
    let files=archive::verify(&target,identity)?;
    let restored=archive::extract(&target,identity,destination)?;
    if files!=restored.len() {
        return Err("Mounted recovered member count does not match verified inventory".into());
    }
    Ok(files)
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn mounted_name_denies_path_injection_and_overwrite_like_names(){
        for bad in ["","../x.tar.gz.age","/x.tar.gz.age","x/y.tar.gz.age",
            "x\\y.tar.gz.age","a..b.tar.gz.age",".hidden.tar.gz.age","x.tar",
            "a\n.tar.gz.age"]{assert!(validate_filename(bad).is_err(),"{bad}");}
        assert!(validate_filename("backup-2026_11_17.tar.gz.age").is_ok());
    }
    #[test] fn plain_local_directory_cannot_impersonate_any_remote_mount(){
        let tmp=tempfile::tempdir().unwrap();
        for plugin in MOUNTED {
            let mode=if *plugin=="gpfs"{Some(GpfsAccess::CesNfs)}else{None};
            assert!(exact_mount(plugin,tmp.path(),mode,true).is_err());
            assert!(exact_mount(plugin,tmp.path(),mode,false).is_err());
        }
        assert!(exact_mount("posix",tmp.path(),None,true).is_err());
    }
    #[test] fn webdav_encrypted_transfer_is_create_only_and_never_follows_links(){
        let d=tempfile::tempdir().unwrap();
        let src=d.path().join("source.tar.gz.age");
        let dst=d.path().join("dest.tar.gz.age");
        fs::write(&src,b"ciphertext-only-unit-fixture").unwrap();
        copy_ciphertext_create_only(&src,&dst).unwrap();
        assert_eq!(fs::read(&src).unwrap(),fs::read(&dst).unwrap());
        assert!(copy_ciphertext_create_only(&src,&dst).is_err());
        assert_eq!(fs::read(&dst).unwrap(),b"ciphertext-only-unit-fixture");
        #[cfg(unix)] {
            use std::os::unix::fs::symlink;
            let link=d.path().join("link.tar.gz.age");
            symlink(&src,&link).unwrap();
            assert!(copy_ciphertext_create_only(&link,&d.path().join("unsafe")).is_err());
            assert!(copy_ciphertext_create_only(&src,&link).is_err());
        }
    }
    #[test] fn limited_copy_preserves_ciphertext_and_refuses_overwrite(){
        let d=tempfile::tempdir().unwrap();
        let src=d.path().join("source");
        let dst=d.path().join("dest");
        fs::write(&src,vec![42u8;2048]).unwrap();
        let mut budget=crate::execution_policy::StreamBudget::new(Some(1024)).unwrap();
        let start=std::time::Instant::now();
        copy_ciphertext_limited(&src,&dst,&mut budget).unwrap();
        assert!(start.elapsed()>=std::time::Duration::from_millis(900));
        assert_eq!(fs::read(&dst).unwrap(),fs::read(&src).unwrap());
        assert!(copy_ciphertext_limited(&src,&dst,&mut budget).is_err());
    }
    #[test] fn fake_mounted_archive_does_not_write_any_backup(){
        let d=tempfile::tempdir().unwrap();
        let input=d.path().join("input");
        let output=d.path().join("not-actually-nfs");
        fs::create_dir(&input).unwrap();
        fs::create_dir(&output).unwrap();
        let key=d.path().join("key.age");
        fs::write(&key,b"not-needed-to-reject").unwrap();
        for plugin in ["nfs","smb","webdav","cephfs","glusterfs","lustre","gpfs","sshfs"]{
            let mode=if plugin=="gpfs"{Some(GpfsAccess::CesSmb)}else{None};
            assert!(backup_to_mount(plugin,&input,&output,"safe.tar.gz.age",
                "age1qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqq",&key,mode).is_err());
        }
        assert_eq!(fs::read_dir(&output).unwrap().count(),0);
    }
}
