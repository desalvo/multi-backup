//! Historical iCloud API compatibility and pure validation only.
//! All data-plane execution belongs to the independently signed module.
use serde_json::Value;
use std::path::Path;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

fn denied(message: &'static str) -> Box<dyn std::error::Error + Send + Sync> {
    message.into()
}
// r348: descriptor-checked credential read, no ambiguous INI keys or
// sections. A dedicated config limits the credential scope to iCloud Drive.
/// Validate a dedicated owner-private iCloud Drive configuration.
pub fn config_guard(path: &Path) -> Result<()> {
    let raw = zeroize::Zeroizing::new(crate::protected_config::read_owner_only(path, 65536)?);
    let text = std::str::from_utf8(&raw).map_err(|_| denied("Invalid iCloud config encoding"))?;
    let mut section_seen = false;
    let mut keys = std::collections::HashSet::new();
    let mut remote_type = None;
    let mut service = None;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') {
            if section_seen || line != "[icloud]" {
                return Err(denied("Dedicated single [icloud] remote required"));
            }
            section_seen = true;
            continue;
        }
        if !section_seen {
            return Err(denied("Unexpected iCloud configuration outside remote"));
        }
        let (key, value) = line.split_once('=')
            .ok_or_else(|| denied("Invalid iCloud configuration entry"))?;
        let key = key.trim();
        let value = value.trim();
        if key.is_empty() || !key.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
            || !keys.insert(key) {
            return Err(denied("Ambiguous or duplicate iCloud configuration key"));
        }
        match key {
            "type" => remote_type = Some(value),
            "service" => service = Some(value),
            _ => {}
        }
    }
    if !section_seen || remote_type != Some("iclouddrive")
        || !matches!(service, None | Some("") | Some("drive")) {
        return Err(denied("Only an [icloud] type=iclouddrive service=drive remote is allowed"));
    }
    Ok(())
}
/// Validate an exact iCloud Drive object or directory path.
pub fn remote_path(value: &str, directory: bool) -> Result<()> {
    let rest = value.strip_prefix("icloud:")
        .ok_or_else(|| denied("Remote must use the explicitly configured icloud: remote"))?;
    if rest.is_empty() || rest.len()>768 || rest.starts_with('/') || rest.ends_with('/')
        || rest.contains('\\') || rest.chars().any(char::is_control) {
        return Err(denied("Unsafe iCloud Drive remote path"));
    }
    let segments: Vec<_> = rest.split('/').collect();
    if segments.iter().any(|s| s.is_empty() || *s=="." || *s==".." || s.contains(':')) {
        return Err(denied("Invalid or traversing remote path"));
    }
    if !directory && segments.last().map_or(true, |part| part.is_empty()) {
        return Err(denied("iCloud source must name an exact file"));
    }
    Ok(())
}
/// Retired compatibility entry point. Never opens credentials or storage.
pub fn import_file(_config:&Path, _remote:&str, _recipient:&str,
                   _expected_sha:&str, _dest:&Path, _limit:u64) -> Result<Value> {
    Err(denied("Static iCloud execution retired; signed read role required"))
}
/// Retired compatibility entry point. Signed write admission remains denied.
pub fn upload_ciphertext(_config:&Path, _remote_parent:&str, _archive:&Path,
                         _identity:&Path, _expected_sha:&str, _limit:u64) -> Result<Value> {
    Err(denied("Static iCloud execution retired; write roles not admitted"))
}

#[cfg(test)]
mod tests{
    use super::*;
    use std::fs;
    #[test]
    fn remote_must_be_explicit_icloud_drive_not_photos_or_traversal(){
        for bad in ["other:a","icloud:","icloud:/abs","icloud:../secret",
                    "icloud:a//b","icloud:a/./x","icloud:photo:\\x","icloud:a\\b",
                    "icloud:foo\nbar"] {
            assert!(remote_path(bad,false).is_err(),"{bad}");
        }
        assert!(remote_path("icloud:Multi Backup/Archivio.age",false).is_ok());
    }
    #[test]
    fn config_rejects_untrusted_other_backend_and_world_readable(){
        let tmp=tempfile::tempdir().unwrap();
        let path=tmp.path().join("rclone.conf");
        fs::write(&path,"[icloud]\ntype = local\nservice = drive\n").unwrap();
        #[cfg(unix)] {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path,fs::Permissions::from_mode(0o600)).unwrap();
        }
        assert!(config_guard(&path).is_err());
        fs::write(&path,"[fake]\ntype = iclouddrive\n[icloud]\ntype = iclouddrive\nservice = photos\n").unwrap();
        assert!(config_guard(&path).is_err());
        fs::write(&path,"[icloud]\ntype = iclouddrive\nservice = drive\n").unwrap();
        assert!(config_guard(&path).is_ok());
    }
    #[test]
    fn dedicated_config_rejects_duplicate_or_ambiguous_remote_keys() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("rclone.conf");
        fs::write(&path, "[icloud]\ntype = iclouddrive\nservice = drive\n").unwrap();
        #[cfg(unix)] {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        }
        assert!(config_guard(&path).is_ok());
        for body in [
            "[icloud]\ntype = iclouddrive\ntype = local\n",
            "[icloud]\ntype = local\ntype = iclouddrive\n",
            "[icloud]\ntype = iclouddrive\nservice = drive\nservice = photos\n",
            "[icloud]\ntype = iclouddrive\nType = local\n",
            "[icloud]\ntype = iclouddrive\n[icloud]\nservice = drive\n",
            "[icloud]\ntype = iclouddrive\n[other]\ntype = local\n",
            "type = iclouddrive\n[icloud]\ntype = iclouddrive\n",
        ] {
            fs::write(&path, body).unwrap();
            assert!(config_guard(&path).is_err());
        }
    }
    #[cfg(unix)]
    #[test]
    fn credential_file_rejects_symlink_hardlink_and_shared_permissions() {
        use std::os::unix::fs::{symlink, PermissionsExt};
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("rclone.conf");
        fs::write(&path, "[icloud]\ntype = iclouddrive\n").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
        assert!(config_guard(&path).is_err());
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        assert!(config_guard(&path).is_ok());
        let alias = tmp.path().join("alias");
        symlink(&path, &alias).unwrap();
        assert!(config_guard(&alias).is_err());
        fs::remove_file(&alias).unwrap();
        fs::hard_link(&path, &alias).unwrap();
        assert!(config_guard(&path).is_err());
    }
    #[test]
    fn legacy_execution_denied_before_paths_or_credentials(){
        let t=tempfile::tempdir().unwrap();
        let missing=t.path().join("never-config");
        let dest=t.path().join("never.age");
        let err=import_file(&missing,"icloud:source","invalid","invalid",&dest,0).unwrap_err();
        assert!(err.to_string().contains("Static iCloud execution retired"));
        let err=upload_ciphertext(&missing,"icloud:target",&dest,&missing,"invalid",0).unwrap_err();
        assert!(err.to_string().contains("Static iCloud execution retired"));
        assert!(!dest.exists());
    }
}
