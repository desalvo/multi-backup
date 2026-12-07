//! Retired compiled generic dispatcher. Public compatibility signatures
//! always deny; local storage is provider-neutral and plugins are signed.
use crate::{chunk_store::{BackupKind,LogicalBackup},plugins::{Mode,GpfsAccess}};
use std::path::Path;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

fn supported_pair(_mode:Mode,input:&str,output:&str)->Result<()>{
    if crate::dynamic_plugins::signed_only_mounted(input)||crate::dynamic_plugins::signed_only_mounted(output){
        return Err("Static mounted provider execution retired; use approved signed module or explicit local storage".into());
    }
    Err("Static generic plugin execution retired; use approved signed module".into())
}

/// Back up a local directory or an independently mounted, read-only snapshot.
/// External mounted sources require explicit operator attestation and exact
/// mount-type evidence; this does not itself prove a snapshot or ACL fidelity.
pub fn backup(input: &str, output: &str, source: &Path, root: &Path,
              identity: &Path, label: &str, namespace: &str,
              top_namespace: &str, snapshot_attested: bool,
              gpfs_access: Option<GpfsAccess>) -> Result<LogicalBackup> {
    backup_with_mode(input,output,source,root,identity,label,namespace,
        top_namespace,snapshot_attested,gpfs_access,BackupKind::Full,None)
}
pub fn backup_with_mode(input: &str, output: &str, source: &Path, root: &Path,
              identity: &Path, label: &str, namespace: &str,
              top_namespace: &str, snapshot_attested: bool,
              gpfs_access: Option<GpfsAccess>,kind:BackupKind,
              parent_id:Option<&str>) -> Result<LogicalBackup> {
    backup_with_mode_guard(input,output,source,root,identity,label,
        namespace,top_namespace,snapshot_attested,gpfs_access,
        kind,parent_id,&|_|Ok(()))
}
/// Distributed workers supply a lease guard. All source adapters that run
/// under the cluster must honor it; never fall back to an unguarded writer.
pub fn backup_with_mode_guard(input: &str, output: &str, source: &Path,
              root: &Path, identity: &Path, label: &str, namespace: &str,
              top_namespace: &str, snapshot_attested: bool,
              gpfs_access: Option<GpfsAccess>,kind:BackupKind,
              parent_id:Option<&str>,live:&dyn Fn(bool)->std::result::Result<(),String>)
              -> Result<LogicalBackup> {
    backup_with_mode_guard_filtered(input,output,source,root,identity,label,
        namespace,top_namespace,snapshot_attested,gpfs_access,kind,parent_id,
        false,live)
}
/// Explicit davfs2 backup-directory exception; usable only when the operator
/// separately attested the WebDAV remote has no corresponding lost+found.
/// Never automatically skip permission errors or arbitrary unreadable paths.
pub fn backup_with_mode_davfs_cache_attested(input: &str, output: &str, source: &Path,
              root: &Path, identity: &Path, label: &str, namespace: &str,
              top_namespace: &str, snapshot_attested: bool,
              gpfs_access: Option<GpfsAccess>,kind:BackupKind,
              parent_id:Option<&str>) -> Result<LogicalBackup> {
    backup_with_mode_guard_filtered(input,output,source,root,identity,label,
        namespace,top_namespace,snapshot_attested,gpfs_access,kind,parent_id,
        true,&|_|Ok(()))
}
fn backup_with_mode_guard_filtered(input: &str, output: &str, source: &Path,
              root: &Path, identity: &Path, label: &str, namespace: &str,
              top_namespace: &str, snapshot_attested: bool,
              gpfs_access: Option<GpfsAccess>,kind:BackupKind,
              parent_id:Option<&str>,exclude_attested_davfs_cache:bool,
              live:&dyn Fn(bool)->std::result::Result<(),String>)
              -> Result<LogicalBackup> {
    backup_limited(input,output,source,root,identity,label,namespace,top_namespace,snapshot_attested,
        gpfs_access,kind,parent_id,exclude_attested_davfs_cache,live,None)
}
pub fn backup_limited(input:&str,output:&str,source:&Path,root:&Path,identity:&Path,
        label:&str,namespace:&str,top_namespace:&str,snapshot_attested:bool,gpfs_access:Option<GpfsAccess>,
        kind:BackupKind,parent_id:Option<&str>,exclude_attested_davfs_cache:bool,
        live:&dyn Fn(bool)->std::result::Result<(),String>,source_bps:Option<u64>)->Result<LogicalBackup>{
    let _=(source,root,identity,label,namespace,top_namespace,snapshot_attested,gpfs_access,kind,parent_id,exclude_attested_davfs_cache,live,source_bps);
    supported_pair(Mode::Backup,input,output)?;
    Err("Static generic plugin execution retired".into())
}

/// Restore into a new local directory only, after verifying the encrypted
/// store. The restore parent must exist and cannot be part of the store.
pub fn restore(input: &str, output: &str, root: &Path, identity: &Path,
               id: &str, destination: &Path, selection: Option<&str>) -> Result<usize> {
    restore_with_gpfs_access(input,output,root,identity,id,destination,selection,None)
}
/// Strict create-only restore to an independently mounted NFS/SMB client.
/// GPFS-CES protocol access has NO native IBM GPFS filesystem requirement,
/// and must explicitly match the real Linux mount type at the destination.
pub fn restore_with_gpfs_access(input: &str, output: &str, root: &Path, identity: &Path,
               id: &str, destination: &Path, selection: Option<&str>,
               gpfs_access: Option<GpfsAccess>) -> Result<usize> {
    restore_limited(input,output,root,identity,id,destination,selection,gpfs_access,None)
}
pub fn restore_limited(input:&str,output:&str,root:&Path,identity:&Path,id:&str,
    destination:&Path,selection:Option<&str>,gpfs_access:Option<GpfsAccess>,output_bps:Option<u64>)->Result<usize>{
    let _=(root,identity,id,destination,selection,gpfs_access,output_bps);
    supported_pair(Mode::Restore,input,output)?;
    Err("Static generic plugin execution retired".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cluster_worker_denies_expired_lease_before_scanning() {
        let fail=backup_with_mode_guard("posix","posix",
            Path::new("/source"),Path::new("/storage"),
            Path::new("/identity"),"label","files","",false,
            None,BackupKind::Full,None,&|_|Err("expired_lease".into()));
        assert!(fail.is_err());
        assert!(fail.unwrap_err().to_string().contains("Static mounted provider execution retired"));
    }
    #[test]
    fn unimplemented_providers_refuse_execution() {
        assert!(supported_pair(Mode::Backup, "github", "posix").is_err());
        for plugin in crate::dynamic_plugins::SIGNED_ONLY_MOUNTED_IDS {
            assert!(supported_pair(Mode::Backup, plugin, "posix").unwrap_err().to_string().contains("Static mounted provider execution retired"));
            assert!(supported_pair(Mode::Restore, "posix", plugin).unwrap_err().to_string().contains("Static mounted provider execution retired"));
        }
        assert!(supported_pair(Mode::Backup, "sshfs", "posix").is_err());
        assert!(supported_pair(Mode::Backup, "webdav", "posix").is_err());
        assert!(supported_pair(Mode::Restore, "posix", "webdav").is_err());

        assert!(supported_pair(Mode::Backup, "posix", "anti-ransomware-vault").is_err());
        assert!(supported_pair(Mode::Restore, "posix", "github").is_err());

        assert!(supported_pair(Mode::Restore,"posix","smb").is_err());
        assert!(supported_pair(Mode::Restore,"posix","gpfs").is_err());
        // The legacy generic restore must still fail closed for GPFS until
        // a verified NFS or SMB protocol mode is selected explicitly.
        let result=restore("posix","gpfs",Path::new("/store"),
            Path::new("/key"),"id",Path::new("/mnt/out"),None);
        assert!(result.unwrap_err().to_string().contains("Static mounted provider execution retired"));
        let explicit=restore_with_gpfs_access("posix","gpfs",Path::new("/store"),Path::new("/key"),"id",Path::new("/mnt/out"),None,Some(GpfsAccess::CesSmb));
        assert!(explicit.unwrap_err().to_string().contains("Static mounted provider execution retired"));
        let bad=restore_with_gpfs_access("posix","posix",Path::new("/store"),
            Path::new("/key"),"id",Path::new("/mnt/out"),None,
            Some(GpfsAccess::CesSmb));
        assert!(bad.unwrap_err().to_string().contains("Static mounted provider execution retired"));
        assert!(supported_pair(Mode::Backup, "posix", "posix").is_err());
        assert!(supported_pair(Mode::Restore, "posix", "posix").is_err());
    }
}
