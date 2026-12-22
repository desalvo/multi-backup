//! Compare two existing ciphertexts after an ambiguous upload. The result is
//! deliberately a different type and status from a live upload receipt.
use super::{valid_id, AgentProof};
use crate::{cloud_drive, execution_policy::ExecutionLimits};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, Metadata},
    io::Read,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

pub const ROUTE: &str = "/api/agents/reconcile";
pub const MAX_BYTES: u64 = 200 * 1024 * 1024 * 1024;
pub const DEFAULT_SECONDS: u64 = 240;
pub const MAX_SECONDS: u64 = 3600;

fn default_seconds() -> u64 { DEFAULT_SECONDS }
fn is_default(value: &u64) -> bool { *value == DEFAULT_SECONDS }

/// Only an explicit operator setting can extend the normal comparison window.
pub fn seconds(setting: Option<&str>) -> Result<u64> {
    let Some(s) = setting else { return Ok(DEFAULT_SECONDS); };
    if s.len() <= 4 && !s.starts_with('0') && s.bytes().all(|b| b.is_ascii_digit()) {
        if let Ok(n @ DEFAULT_SECONDS..=MAX_SECONDS) = s.parse::<u64>() {
            return Ok(n);
        }
    }
    Err("Comparison window must be 240..3600 seconds")
}

/// The rate limiter admits at most one initial bucket and one per elapsed
/// second. Refuse impossible reads before reading any ciphertext.
pub fn fits_window(bytes: u64, rate: Option<u64>, seconds: u64) -> bool {
    (1..=MAX_BYTES).contains(&bytes) && (DEFAULT_SECONDS..=MAX_SECONDS).contains(&seconds)
        && rate.is_none_or(|bps| bytes <= bps.saturating_mul(seconds))
}

type Result<T> = std::result::Result<T, &'static str>;

pub fn valid_digest(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

// Length prefixes prevent boundary ambiguity. The check request does not
// need the volume, cell or age recipient in cleartext.
pub fn source_hash(cell: &str, volume: &str, recipient: &str) -> String {
    let mut sha = Sha256::new();
    sha.update(b"multi-backup-agent-source-v1");
    for field in [cell, volume, recipient] {
        sha.update((field.len() as u64).to_be_bytes());
        sha.update(field.as_bytes());
    }
    hex::encode(sha.finalize())
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Query {
    pub schema: u32,
    #[serde(default = "default_seconds", skip_serializing_if = "is_default")]
    pub server_seconds: u64,
    pub backup_id: String,
    pub profile_id: String,
    pub profile_sha256: String,
    pub source_sha256: String,
    pub encrypted_bytes: u64,
    pub ciphertext_sha256: String,
}

impl Query {
    pub fn valid(&self) -> bool {
        self.schema == 1 && (DEFAULT_SECONDS..=MAX_SECONDS).contains(&self.server_seconds)
            && valid_id(&self.profile_id)
            && (1..=MAX_BYTES).contains(&self.encrypted_bytes)
            && valid_digest(&self.backup_id) && valid_digest(&self.profile_sha256)
            && valid_digest(&self.source_sha256) && valid_digest(&self.ciphertext_sha256)
    }
}

#[derive(Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Match {
    schema: u32,
    registered_copy_matches: bool,
    agent_id: String,
    sequence: u64,
    query_sha256: String,
}

impl Match {
    pub fn for_query(proof: &AgentProof) -> Self {
        Self {
            schema: 1,
            registered_copy_matches: true,
            agent_id: proof.agent_id.clone(),
            sequence: proof.sequence,
            query_sha256: proof.metadata_sha256.clone(),
        }
    }
}

// Both peers use their own configured root. Never follow a client-supplied
// path or a path read from a database row. Do not create a missing root.
pub fn private_root(path: &Path) -> Result<()> {
    #[cfg(not(unix))]
    {
        let _ = path;
        Err("Ciphertext comparison requires Unix file identity checks")
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let meta = fs::symlink_metadata(path).map_err(|_| "Missing private spool")?;
        // SAFETY: geteuid has no arguments and returns the effective process UID.
        let uid = unsafe { libc::geteuid() };
        if !path.is_absolute() || fs::canonicalize(path).ok().as_deref() != Some(path)
            || !meta.is_dir() || meta.uid() != uid || meta.mode() & 0o077 != 0
        {
            return Err("Unsafe private spool");
        }
        Ok(())
    }
}

pub struct Snapshot {
    path: PathBuf,
    file: File,
    original: Metadata,
    pub sha256: String,
}

impl Snapshot {
    pub fn len_bytes(&self) -> u64 { self.original.len() }

    pub fn check(&self) -> Result<()> {
        #[cfg(not(unix))]
        { Err("Ciphertext comparison requires Unix file identity checks") }
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let root = self.path.parent().ok_or("Missing spool")?;
            private_root(root)?;
            let original = &self.original;
            // SAFETY: geteuid has no arguments and returns the effective process UID.
            let uid = unsafe { libc::geteuid() };
            for meta in [self.file.metadata(), fs::symlink_metadata(&self.path)] {
                let m = meta.map_err(|_| "Ciphertext unavailable")?;
                if !m.is_file() || m.dev() != original.dev() || m.ino() != original.ino()
                    || m.uid() != uid || m.nlink() != 1 || m.mode() & 0o077 != 0
                    || m.len() != original.len() || m.ctime() != original.ctime()
                    || m.ctime_nsec() != original.ctime_nsec() || m.mtime() != original.mtime()
                    || m.mtime_nsec() != original.mtime_nsec()
                {
                    return Err("Ciphertext identity changed");
                }
            }
            Ok(())
        }
    }

    /// The caller holds its worker slot or endpoint reservation throughout.
    /// Check cancellation while pacing even if the configured rate is tiny.
    pub fn read(path: PathBuf, expected: Option<u64>, limits: &ExecutionLimits,
                rate: Option<u64>, cancelled: impl Fn() -> bool) -> Result<Self> {
        private_root(path.parent().ok_or("Missing spool")?)?;
        limits.check_host().map_err(|_| "Host limits exceeded")?;
        let file = cloud_drive::private_cipher(&path).map_err(|_| "Unsafe ciphertext")?;
        let original = file.metadata().map_err(|_| "Unreadable ciphertext")?;
        let bytes = original.len();
        if !(1..=MAX_BYTES).contains(&bytes) || expected.is_some_and(|n| n != bytes)
            || rate == Some(0) {
            return Err("Invalid ciphertext size or rate");
        }
        let mut item = Self { path, file, original, sha256: String::new() };
        item.check()?;
        let mut remaining = bytes;
        let mut digest = Sha256::new();
        let mut block = [0u8; 65536];
        let mut last_check = Instant::now();
        let mut start = Instant::now();
        let mut used = 0u64;
        while remaining != 0 {
            if cancelled() { return Err("Ciphertext comparison interrupted"); }
            if last_check.elapsed() >= Duration::from_secs(1) {
                limits.check_host().map_err(|_| "Host limits exceeded")?;
                last_check = Instant::now();
            }
            let mut count = remaining.min(block.len() as u64);
            if let Some(bps) = rate {
                if start.elapsed() >= Duration::from_secs(1) {
                    start = Instant::now();
                    used = 0;
                }
                if used >= bps {
                    std::thread::sleep(Duration::from_millis(50));
                    continue;
                }
                count = count.min(bps - used);
            }
            let part = &mut block[..count as usize];
            item.file.read_exact(part).map_err(|_| "Incomplete ciphertext")?;
            digest.update(&*part);
            remaining -= count;
            used += count;
        }
        if cancelled() { return Err("Ciphertext comparison interrupted"); }
        item.sha256 = hex::encode(digest.finalize());
        item.check()?;
        Ok(item)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selectors_are_bounded_and_source_fields_are_separate() {
        let q = Query {
            schema: 1, server_seconds: DEFAULT_SECONDS, backup_id: "1".repeat(64), profile_id: "daily".into(),
            profile_sha256: "2".repeat(64), source_sha256: source_hash("ab","c","d"),
            encrypted_bytes: MAX_BYTES, ciphertext_sha256: "a".repeat(64),
        };
        assert!(q.valid());
        let mut old = serde_json::to_value(&q).unwrap();
        assert!(old.get("server_seconds").is_none());
        assert_eq!(serde_json::from_value::<Query>(old.clone()).unwrap().server_seconds, 240);
        old["server_seconds"] = serde_json::json!(3600);
        let extended = serde_json::from_value::<Query>(old.clone()).unwrap();
        assert!(extended.valid());
        assert_eq!(serde_json::to_value(&extended).unwrap(), old);
        assert_ne!(q.source_sha256, source_hash("a","bc","d"));
        assert_ne!(q.source_sha256, source_hash("ab","c","e"));
        for bad in ["../bad", &"f".repeat(63), &"f".repeat(65), &"A".repeat(64),
                    &"z".repeat(64), &format!("/{}", "0".repeat(63))] {
            assert!(!valid_digest(bad));
        }
        for (field, wrong) in [
            ("server_seconds", serde_json::json!(239)), ("server_seconds", serde_json::json!(3601)),
            ("server_seconds", serde_json::json!(null)), ("server_seconds", serde_json::json!("3600")),
            ("schema", serde_json::json!(0)), ("encrypted_bytes", serde_json::json!(0)),
            ("encrypted_bytes", serde_json::json!(MAX_BYTES + 1)), ("profile_id", serde_json::json!("a/b")),
            ("source_sha256", serde_json::json!("")), ("backup_id", serde_json::json!("..")),
            ("profile_sha256", serde_json::json!("z".repeat(64))),
            ("ciphertext_sha256", serde_json::json!("1".repeat(63))),
            ("path", serde_json::json!("local.age")),
        ] {
            let mut item = serde_json::to_value(&q).unwrap();
            item[field] = wrong;
            assert!(!serde_json::from_value::<Query>(item).is_ok_and(|v| v.valid()));
        }
    }

    #[test]
    fn bounded_windows_and_rate_feasibility_for_large_copies() {
        assert_eq!(seconds(None), Ok(240));
        for n in [240, 241, 900, 3600] {
            assert_eq!(seconds(Some(&n.to_string())), Ok(n));
        }
        for bad in ["", "+240", "0240", " 240", "239", "3601", "300s", "99999999999999999999"] {
            assert!(seconds(Some(bad)).is_err());
        }
        let rate = Some(64 * 1024 * 1024);
        assert!(!fits_window(MAX_BYTES, rate, 240));
        assert!(fits_window(MAX_BYTES, rate, 3600));
        assert!(fits_window(240 * 1024, Some(1024), 240));
        assert!(!fits_window(240 * 1024 + 1, Some(1024), 240));
        assert!(!fits_window(1, Some(0), 3600));
        assert!(fits_window(MAX_BYTES, Some(u64::MAX), 240));
        assert!(!fits_window(MAX_BYTES + 1, None, 3600));
    }

    #[cfg(unix)]
    #[test]
    fn keep_both_copies_and_refuse_changed_links_modes_lengths_or_cancellation() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
        let a = root.join("a.age");
        let b = root.join("b.age");
        let data = vec![2u8; 131_075];
        fs::write(&a, &data).unwrap();
        fs::set_permissions(&a, fs::Permissions::from_mode(0o600)).unwrap();
        let limits = ExecutionLimits::default();
        let read = || Snapshot::read(a.clone(), Some(data.len() as u64), &limits, None, || false);
        let snap = read().unwrap();
        assert_eq!(snap.sha256, crate::agent_protocol::hex_sha(&data));
        assert!(Snapshot::read(a.clone(), Some(1), &limits, None, || false).is_err());
        assert!(Snapshot::read(a.clone(), None, &limits, None, || true).is_err());
        let calls = std::cell::Cell::new(0);
        assert!(Snapshot::read(a.clone(), None, &limits, None, || {
            calls.set(calls.get() + 1);
            calls.get() == 4 // cancellation immediately after the final short block
        }).is_err());
        fs::rename(&a, &b).unwrap();
        symlink(&b, &a).unwrap();
        assert!(read().is_err());
        fs::remove_file(&a).unwrap();
        fs::hard_link(&b, &a).unwrap();
        assert!(read().is_err());
        fs::remove_file(&a).unwrap();
        fs::write(&a, &data).unwrap();
        fs::set_permissions(&a, fs::Permissions::from_mode(0o600)).unwrap();
        assert!(snap.check().is_err());
        assert!(read().is_ok());
        fs::set_permissions(&a, fs::Permissions::from_mode(0o644)).unwrap();
        assert!(read().is_err());
        fs::set_permissions(&a, fs::Permissions::from_mode(0o600)).unwrap();
        fs::set_permissions(&root, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(read().is_err());
        assert_eq!(fs::read(&a).unwrap(), data);
        assert_eq!(fs::read(&b).unwrap(), data);
    }
}
