//! Explicitly attached encrypted local storage (including removable volumes).
//! Caller must provide trusted OS volume identification and authorization.
//! No privileged operations, partitioning, auto-mounting or raw-device writes.
use crate::chunk_store::{BackupKind, LogicalBackup, Source, Store};
use std::{fs, path::{Path,PathBuf}};
type Res<T> = Result<T,Box<dyn std::error::Error+Send+Sync>>;

pub struct AttachedStore { root: PathBuf, expected_id: String }
fn directory(p:&Path)->Res<PathBuf>{
    if !p.is_absolute() || !fs::symlink_metadata(p)?.file_type().is_dir() {
        return Err("Explicit absolute ordinary directory required".into());
    }
    let canonical=fs::canonicalize(p)?;
    if canonical.parent().is_none(){return Err("Use a dedicated directory, not filesystem root".into());}
    Ok(canonical)
}
fn separate(a:&Path,b:&Path)->Res<()>{
    if a.starts_with(b)||b.starts_with(a){return Err("Storage and data paths must be disjoint".into());}
    Ok(())
}
impl AttachedStore {
    /// Only call with an authorized, already attached volume. No auto-create on
    /// missing media: that could otherwise write to the host filesystem.
    pub fn attach(root:&Path,identity:&Path,expected_id:&str)->Res<Self>{
        let root=directory(root)?;
        if !fs::symlink_metadata(identity)?.file_type().is_file(){return Err("Unsafe identity file".into());}
        separate(&root,&fs::canonicalize(identity)?)?;
        let store=Store::open(&root,identity)?;
        if store.storage_id()!=expected_id{return Err("Unexpected encrypted storage identity".into());}
        Ok(Self{root,expected_id:expected_id.into()})
    }
    fn checked(&self,identity:&Path)->Res<Store>{
        if directory(&self.root)?!=self.root{return Err("Storage location changed".into());}
        let current=Store::open(&self.root,identity)?;
        if current.storage_id()!=self.expected_id{return Err("Storage identity changed".into());}
        Ok(current)
    }
    /// The caller's live guard MUST verify actual OS media identity and job
    /// authorization; the encrypted ID alone cannot distinguish cloned media.
    pub fn backup(&self,identity:&Path,label:&str,namespace:&str,sources:&[Source],
                  kind:BackupKind,parent:Option<&str>,rate:Option<u64>,
                  live:&dyn Fn(bool)->Result<(),String>)->Res<LogicalBackup>{
        live(false)?;
        let store=self.checked(identity)?;
        let key=fs::canonicalize(identity)?;
        let mut canonical=Vec::new();
        for src in sources{
            let path=directory(&src.directory)?;
            separate(&path,&self.root)?;separate(&path,&key)?;
            canonical.push(Source{namespace:src.namespace.clone(),directory:path});
        }
        let guard=|publish:bool|->Result<(),String>{
            live(publish)?;
            if publish {self.checked(identity).map_err(|e|e.to_string())?;}
            Ok(())
        };
        let snapshot=store.backup_in_namespace_mode_guard_filtered_limited(identity,label,namespace,
            &canonical,kind,parent,false,&guard,rate)?;
        live(false)?;
        let reopened=self.checked(identity)?;
        if !reopened.verify(identity,&snapshot.id)?.healthy{return Err("Removable backup did not verify".into());}
        Ok(snapshot)
    }
    /// Local selective restore. Upstream job admission must authorize backup
    /// ID and each namespace. Existing destinations are refused.
    pub fn restore(&self,identity:&Path,id:&str,selections:&[String],destination:&Path,
                   rate:Option<u64>,live:&dyn Fn(bool)->Result<(),String>)->Res<usize>{
        live(false)?;
        let store=self.checked(identity)?;
        if !destination.is_absolute() || fs::symlink_metadata(destination).is_ok(){
            return Err("Restore requires a new absolute destination".into());
        }
        let parent=directory(destination.parent().ok_or("Missing restore parent")?)?;
        let name=destination.file_name().ok_or("Missing destination name")?;
        let dest=parent.join(name);
        separate(&dest,&self.root)?;
        separate(&dest,&fs::canonicalize(identity)?)?;
        live(false)?;
        // Restore engine may repair ciphertext on the source; require writable
        // trusted attachment for this scoped path. Read-only import is separate.
        let count=store.restore_many_limited(identity,id,selections,&dest,rate)?;
        live(false)?;
        self.checked(identity)?;
        Ok(count)
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn overlapping_paths_are_refused(){
        let d=tempfile::tempdir().unwrap();
        let base=fs::canonicalize(d.path()).unwrap();
        assert!(separate(&base,&base.join("child")).is_err());
        assert!(separate(&base.join("a"),&base.join("b")).is_ok());
        assert!(directory(&base.join("missing")).is_err());
    }
}
