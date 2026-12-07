//! Explicit, compiled plugin dispatcher for verified *local* filesystem jobs.
//! POSIX->POSIX and read-only mounted NFS/SMB/SSHFS/GPFS sources to POSIX
//! are enabled as development previews. Untested roles always fail closed.
//! This layer will be extended with native per-provider adapters.
use crate::{chunk_store::{BackupKind, LogicalBackup, Source, Store}, plugins::{self, Mode, GpfsAccess}, mount_probe};
use std::{fs, path::Path};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

fn regular_directory(path: &Path) -> Result<std::path::PathBuf> {
    let kind = fs::symlink_metadata(path)
        .map_err(|e|format!("Metadata of plugin source/destination {}: {e}",path.display()))?.file_type();
    if !kind.is_dir() || kind.is_symlink() {
        return Err("Plugin path must be an existing real directory (not a symlink)".into());
    }
    Ok(fs::canonicalize(path)
        .map_err(|e|format!("Canonicalize plugin path {}: {e}",path.display()))?)
}

fn regular_identity(identity: &Path) -> Result<std::path::PathBuf> {
    let kind = fs::symlink_metadata(identity)?.file_type();
    if !kind.is_file() || kind.is_symlink() {
        return Err("Plugin age identity must be an existing ordinary non-symlink file".into());
    }
    Ok(fs::canonicalize(identity)?)
}

fn supported_pair(mode: Mode, input: &str, output: &str) -> Result<()> {
    if crate::dynamic_plugins::signed_only_mounted(input)||crate::dynamic_plugins::signed_only_mounted(output){return Err("Static mounted provider execution retired; use approved signed module".into());}
    // Verify registry roles before granting the narrow preview implementation.
    plugins::plan(mode, input, output)?;
    let supported = match mode {
        Mode::Backup => output == "posix" && matches!(input,
            "posix" | "sshfs" | "webdav" | "cephfs" | "lustre"),
        Mode::Restore => input == "posix" && matches!(output,
            "posix"|"sshfs"|"cephfs"|"lustre"),
    };
    if !supported {
        return Err(format!("No native generic executor for {input} -> {output}; operation denied").into());
    }
    Ok(())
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
    use crate::plugin_diagnostics::{observe,Phase};
    observe(Phase::BackupInput,Some(input),||observe(Phase::BackupOutput,Some(output),||{
    crate::execution_policy::StreamBudget::new(source_bps)?;
    live(false)?;
    if exclude_attested_davfs_cache && input!="webdav" {
        return Err("Davfs2 cache exclusion is only valid for a verified WebDAV input".into());
    }
    supported_pair(Mode::Backup, input, output)?;
    let source = regular_directory(source)?;
    if input == "posix" {
        if gpfs_access.is_some() || snapshot_attested {
            return Err("POSIX source does not accept remote mount/snapshot claims".into());
        }
    } else {
        if !snapshot_attested {
            return Err("Mounted source requires explicit --source-snapshot-attested".into());
        }
        let mount = mount_probe::probe(input, &source, gpfs_access)?;
        if mount.rw_mount_option {
            return Err("Mounted input must be read-only for native preview backup".into());
        }
    }
    let root = regular_directory(root)?;
    let identity = regular_identity(identity)?;
    if source.starts_with(&root) || root.starts_with(&source) {
        return Err("Source and encrypted store cannot contain one another".into());
    }
    if identity.starts_with(&source) {
        return Err("Refusing to back up age private identity from source tree".into());
    }
    if label.trim().is_empty() {
        return Err("Backup requires a nonempty label".into());
    }
    let store = Store::open(&root, &identity)?;
    let snapshot = store.backup_in_namespace_mode_guard_filtered_limited(&identity,label,top_namespace,
        &[Source { namespace: namespace.to_owned(), directory: source }],
        kind,parent_id,exclude_attested_davfs_cache,live,source_bps)?;
    if !store.verify(&identity, &snapshot.id)?.healthy {
        return Err("Created backup did not pass encrypted integrity verification".into());
    }
    Ok(snapshot)
    }))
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
    use crate::plugin_diagnostics::{observe,Phase};
    observe(Phase::RestoreInput,Some(input),||observe(Phase::RestoreOutput,Some(output),||{
    crate::execution_policy::StreamBudget::new(output_bps)?;
    supported_pair(Mode::Restore, input, output)?;
    if gpfs_access.is_some(){
        return Err("GPFS signed module required; other destinations reject it".into());
    }
    let root = regular_directory(root)?;
    let identity = regular_identity(identity)?;
    if fs::symlink_metadata(destination).is_ok() {
        return Err("Refusing to overwrite an existing plugin restore destination".into());
    }
    let parent = destination.parent().filter(|p| !p.as_os_str().is_empty())
        .ok_or("Restore must specify an explicit destination parent")?;
    let parent = regular_directory(parent)?;
    // Remote targets must be NEW immediate children of an exact RW mount.
    // An ancestor mount or a matching prefix is not sufficient.
    if output != "posix" {
        let evidence=mount_probe::probe(output,&parent,gpfs_access)?;
        if !evidence.rw_mount_option {
            return Err("Remote restore target must be an exact read-write mount".into());
        }
    }
    let name = destination.file_name().ok_or("Invalid restore directory name")?;
    if name == "." || name == ".." {
        return Err("Invalid restore directory name".into());
    }
    let full_destination = parent.join(name);
    if full_destination.starts_with(&root) || root.starts_with(&full_destination) {
        return Err("Restore destination and encrypted store may not overlap".into());
    }
    if fs::symlink_metadata(&full_destination).is_ok() {
        return Err("Refusing to overwrite an existing plugin restore destination".into());
    }
    let store = Store::open(&root, &identity)?;
    // A single damaged shard may be recoverable from 8+2 parity. Attempt
    // authenticated parity repair *before* rejecting the restore, and verify
    // again. Never publish the destination when recovery is incomplete.
    if !store.verify(&identity, id)?.healthy {
        store.repair(&identity, id)?;
        if !store.verify(&identity, id)?.healthy {
            return Err("Refusing to restore a backup with unrecoverable integrity errors".into());
        }
    }
    let selected:Vec<String>=selection.iter().map(|s|s.to_string()).collect();
    store.restore_many_limited(&identity,id,&selected,&full_destination,output_bps)
    }))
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
        assert!(fail.unwrap_err().to_string().contains("expired_lease"));
    }
    #[test]
    fn unimplemented_providers_refuse_execution() {
        assert!(supported_pair(Mode::Backup, "github", "posix").is_err());
        for plugin in crate::dynamic_plugins::SIGNED_ONLY_MOUNTED_IDS {
            assert!(supported_pair(Mode::Backup, plugin, "posix").unwrap_err().to_string().contains("Static mounted provider execution retired"));
            assert!(supported_pair(Mode::Restore, "posix", plugin).unwrap_err().to_string().contains("Static mounted provider execution retired"));
        }
        assert!(supported_pair(Mode::Backup, "sshfs", "posix").is_ok());
        assert!(supported_pair(Mode::Backup, "webdav", "posix").is_ok());
        assert!(supported_pair(Mode::Restore, "posix", "webdav").is_err());
        for plugin in ["cephfs","lustre"] {
            assert!(supported_pair(Mode::Backup,plugin,"posix").is_ok());
        }
        assert!(supported_pair(Mode::Backup, "posix", "anti-ransomware-vault").is_err());
        assert!(supported_pair(Mode::Restore, "posix", "github").is_err());
        for plugin in ["sshfs","cephfs","lustre"] {
            assert!(supported_pair(Mode::Restore,"posix",plugin).is_ok());
        }
        assert!(supported_pair(Mode::Restore,"posix","smb").is_err());
        assert!(supported_pair(Mode::Restore,"posix","gpfs").is_err());
        // The legacy generic restore must still fail closed for GPFS until
        // a verified NFS or SMB protocol mode is selected explicitly.
        let result=restore("posix","gpfs",Path::new("/store"),
            Path::new("/key"),"id",Path::new("/mnt/out"),None);
        assert!(result.unwrap_err().to_string().contains("Static mounted provider execution retired"));
        let explicit=restore_with_gpfs_access("posix","gpfs",Path::new("/store"),Path::new("/key"),"id",Path::new("/mnt/out"),None,Some(GpfsAccess::CesSmb));
        assert!(explicit.unwrap_err().to_string().contains("Static mounted provider execution retired"));
        let bad=restore_with_gpfs_access("posix","sshfs",Path::new("/store"),
            Path::new("/key"),"id",Path::new("/mnt/out"),None,
            Some(GpfsAccess::CesSmb));
        assert!(bad.unwrap_err().to_string().contains("other destinations reject it"));
        assert!(supported_pair(Mode::Backup, "posix", "posix").is_ok());
    }
}
