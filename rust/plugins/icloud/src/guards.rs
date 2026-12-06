//! Module-local iCloud credential and remote path validation.
use std::path::Path;
use crate::Result;
fn denied(message:&'static str)->Box<dyn std::error::Error+Send+Sync>{message.into()}
pub fn config_guard(path: &Path) -> Result<()> {
    let raw = zeroize::Zeroizing::new(multi_backup_core::protected_config::read_owner_only(path, 65536)?);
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

#[cfg(test)]mod tests{
 use super::*;
 use std::os::unix::fs::PermissionsExt;
 #[test]fn exact_remote_and_single_private_section(){
  let d=tempfile::tempdir().unwrap();let conf=d.path().join("rclone.conf");
  std::fs::write(&conf,b"[icloud]\ntype=iclouddrive\nservice=drive\n").unwrap();
  std::fs::set_permissions(&conf,std::fs::Permissions::from_mode(0o600)).unwrap();
  assert!(config_guard(&conf).is_ok());
  for text in ["[icloud]\ntype=iclouddrive\ntype=local\n","[icloud]\ntype=local\n","[icloud]\ntype=iclouddrive\n[other]\ntype=local\n"]{
   std::fs::write(&conf,text).unwrap();assert!(config_guard(&conf).is_err());
  }
  assert!(remote_path("icloud:backup/file.age",false).is_ok());
  for path in ["other:backup/file","icloud:../file","icloud:/file","icloud:dir//file"]{assert!(remote_path(path,false).is_err());}
 }
}
