//! Compare two existing ciphertexts after an ambiguous upload. The result is
//! deliberately a different type and status from a live upload receipt.
use super::{valid_id, AgentProof};
use crate::execution_policy::ExecutionLimits;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, Metadata},
    io::Read,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::{Pinned, reserve_sequence};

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
#[cfg(unix)]
fn root_identity(path: &Path) -> Result<Metadata> {
    use std::os::unix::fs::MetadataExt;
    let meta = fs::symlink_metadata(path).map_err(|_| "Missing private spool")?;
    // SAFETY: geteuid has no arguments and returns the effective process UID.
    let uid = unsafe { libc::geteuid() };
    if !path.is_absolute() || fs::canonicalize(path).ok().as_deref() != Some(path)
        || !meta.is_dir() || meta.uid() != uid || meta.mode() & 0o077 != 0
    {
        return Err("Unsafe private spool");
    }
    Ok(meta)
}

#[cfg(unix)]
pub fn private_root(path: &Path) -> Result<()> {
    root_identity(path).map(|_| ())
}

#[cfg(not(unix))]
pub fn private_root(_: &Path) -> Result<()> {
    Err("Ciphertext comparison requires Unix file identity checks")
}

#[cfg(unix)]
fn check_directory(directory: &File, expected: &Metadata) -> Result<()> {
    use std::os::unix::fs::MetadataExt;
    let held = directory.metadata().map_err(|_| "Missing private spool")?;
    // Other jobs can add siblings. Directory timestamps are not identity.
    if !held.is_dir() || held.dev() != expected.dev() || held.ino() != expected.ino()
        || held.uid() != expected.uid() || held.mode() & 0o077 != 0
    {
        return Err("Private spool identity changed");
    }
    Ok(())
}

#[cfg(unix)]
fn open_pair(path: &Path) -> Result<(File, File)> {
    use std::os::fd::{AsRawFd, FromRawFd};
    use std::os::unix::{ffi::OsStrExt, fs::{MetadataExt, OpenOptionsExt}};
    let root = path.parent().ok_or("Missing spool")?;
    let expected = root_identity(root)?;
    let directory = fs::OpenOptions::new().read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(root).map_err(|_| "Unable to open private spool")?;
    check_directory(&directory, &expected)?;
    let leaf = path.file_name().ok_or("Invalid ciphertext name")?;
    let name = std::ffi::CString::new(leaf.as_bytes()).map_err(|_| "Invalid ciphertext name")?;
    let before = fs::symlink_metadata(path).map_err(|_| "Unsafe ciphertext")?;
    if !before.is_file() || before.nlink() != 1 || before.uid() != expected.uid()
        || before.mode() & 0o077 != 0
    {
        return Err("Unsafe ciphertext");
    }
    // SAFETY: the live directory descriptor and NUL-terminated single component
    // outlive openat. No creation flags, so no mode argument is required.
    let fd = unsafe {
        libc::openat(directory.as_raw_fd(), name.as_ptr(),
            libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC)
    };
    if fd < 0 { return Err("Unsafe ciphertext"); }
    // SAFETY: successful openat returned a new descriptor owned only by this File.
    let file = unsafe { File::from_raw_fd(fd) };
    let opened = file.metadata().map_err(|_| "Unreadable ciphertext")?;
    if before.dev() != opened.dev() || before.ino() != opened.ino() {
        return Err("Ciphertext identity changed");
    }
    Ok((directory, file))
}

#[cfg(not(any(unix,windows)))]
fn open_pair(_: &Path) -> Result<(File, File)> {
    Err("Ciphertext comparison requires Unix file identity checks")
}

pub struct Snapshot {
    path: PathBuf,
    #[cfg(not(windows))]
    directory: File,
    #[cfg(windows)]
    directory: windows::Guard,
    file: File,
    original: Metadata,
    pub sha256: String,
}

impl Snapshot {
    pub fn len_bytes(&self) -> u64 { self.original.len() }

    pub fn check(&self) -> Result<()> {
        #[cfg(windows)]
        { self.directory.check(&self.path, &self.file) }
        #[cfg(not(any(unix, windows)))]
        { Err("Ciphertext comparison requires Unix file identity checks") }
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let root = self.path.parent().ok_or("Missing spool")?;
            check_directory(&self.directory, &root_identity(root)?)?;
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
        // A local comparison must never implicitly enable authenticated
        // reconciliation on platforms without a qualified credential path.
        #[cfg(not(unix))]
        private_root(path.parent().ok_or("Missing spool")?)?;
        Self::read_inner(path, expected, limits, rate, cancelled)
    }

    /// Windows agent only. The server still requires Unix identity checks.
    #[cfg(windows)]
    pub fn read_for_agent(path: PathBuf, limits: &ExecutionLimits) -> Result<Self> {
        Self::read_inner(path, None, limits, limits.max_transfer_bytes_per_sec, || false)
    }

    fn read_inner(path: PathBuf, expected: Option<u64>, limits: &ExecutionLimits,
                  rate: Option<u64>, cancelled: impl Fn() -> bool) -> Result<Self> {
        limits.check_host().map_err(|_| "Host limits exceeded")?;
        #[cfg(windows)]
        let (directory, file) = windows::Guard::acquire(&path)?;
        #[cfg(not(windows))]
        let (directory, file) = open_pair(&path)?;
        let original = file.metadata().map_err(|_| "Unreadable ciphertext")?;
        let bytes = original.len();
        if !(1..=MAX_BYTES).contains(&bytes) || expected.is_some_and(|n| n != bytes)
            || rate == Some(0) {
            return Err("Invalid ciphertext size or rate");
        }
        let mut item = Self { path, directory, file, original, sha256: String::new() };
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
                item.check()?;
                last_check = Instant::now();
            }
            let mut count = remaining.min(block.len() as u64);
            if let Some(bps) = rate {
                if start.elapsed() >= Duration::from_secs(1) {
                    start = Instant::now();
                    used = 0;
                }
                if used >= bps {
                    // Do not bill another full polling interval when only a
                    // fraction remains. Never borrow bytes from the next bucket.
                    let wait = Duration::from_secs(1).saturating_sub(start.elapsed());
                    std::thread::sleep(wait.min(Duration::from_millis(50)));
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

/// Compare two retained local files without loading any agent config, changing
/// the registry or authorizing cleanup. An ID is never used as a path directly.
pub fn compare_retained(spool: &Path, exported: &Path, id: &str,
                        cancelled: impl Fn() -> bool) -> Result<u64> {
    if !valid_digest(id) || spool == exported {
        return Err("Expected separate private directories and a valid backup ID");
    }
    let limits = ExecutionLimits::default();
    let local = Snapshot::read_inner(spool.join(format!("pending-afs-{id}.age")),
        None, &limits, None, &cancelled)?;
    let other = Snapshot::read_inner(exported.join(format!("{id}.age")),
        Some(local.len_bytes()), &limits, None, &cancelled)?;
    #[cfg(unix)]
    let same = {
        use std::os::unix::fs::MetadataExt;
        let a = local.directory.metadata().map_err(|_| "Missing spool")?;
        let b = other.directory.metadata().map_err(|_| "Missing export")?;
        (a.dev(), a.ino()) == (b.dev(), b.ino())
            || (local.original.dev(), local.original.ino()) == (other.original.dev(), other.original.ino())
    };
    #[cfg(windows)]
    let same = local.directory.same(&other.directory);
    #[cfg(not(any(unix, windows)))]
    let same = true;
    local.check()?;
    other.check()?;
    if same || local.sha256 != other.sha256 || cancelled() {
        return Err("Retained copies unconfirmed");
    }
    Ok(local.len_bytes())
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

    #[cfg(not(unix))]
    #[test]
    fn unsupported_identity_fails_before_reading_any_ciphertext() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("pending.age");
        fs::write(&path, b"preserve").unwrap();
        assert!(private_root(tmp.path()).is_err());
        let result = Snapshot::read(path.clone(), None, &ExecutionLimits::default(), None,
            || panic!("unsupported platform entered the read loop"));
        assert_eq!(result.err(), Some("Ciphertext comparison requires Unix file identity checks"));
        assert_eq!(fs::read(path).unwrap(), b"preserve");
    }

    #[cfg(unix)]
    fn fixture(bytes: usize) -> (tempfile::TempDir, PathBuf) {
        use std::os::unix::fs::PermissionsExt;
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap().join("private");
        fs::create_dir(&root).unwrap();
        fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
        let path = root.join("pending.age");
        fs::write(&path, vec![17u8; bytes]).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        (temp, path)
    }

    #[cfg(unix)]
    #[test]
    fn spool_identity_is_pinned_but_sibling_jobs_are_allowed() {
        use std::os::unix::fs::PermissionsExt;
        let (_temp, path) = fixture(1024);
        let root = path.parent().unwrap();
        let snap = Snapshot::read(path.clone(), None, &ExecutionLimits::default(), None, || false).unwrap();
        fs::write(root.join("another-job"), b"unrelated").unwrap();
        snap.check().unwrap();
        let moved = root.with_file_name("previous");
        fs::rename(root, &moved).unwrap();
        fs::create_dir(root).unwrap();
        fs::set_permissions(root, fs::Permissions::from_mode(0o700)).unwrap();
        fs::rename(moved.join("pending.age"), &path).unwrap();
        assert_eq!(snap.check(), Err("Private spool identity changed"));
        assert_eq!(fs::read(&path).unwrap(), vec![17u8; 1024]);
    }

    #[cfg(unix)]
    #[test]
    fn private_spool_aliases_and_non_regular_entries_are_rejected() {
        use std::os::unix::fs::symlink;
        let (_temp, path) = fixture(64);
        let root = path.parent().unwrap();
        let alias = root.with_file_name("alias");
        symlink(root, &alias).unwrap();
        let nested = root.join("nested");
        fs::create_dir(&nested).unwrap();
        for bad in [alias.join("pending.age"), root.to_owned(), nested, root.join("missing")] {
            assert!(Snapshot::read(bad, None, &ExecutionLimits::default(), None,
                || panic!("unsafe entry reached read loop")).is_err());
        }
        assert_eq!(fs::read(path).unwrap(), vec![17u8; 64]);
    }

    #[cfg(unix)]
    #[test]
    fn changed_permissions_interrupt_paced_reads_before_another_bucket() {
        use std::os::unix::fs::PermissionsExt;
        let (_temp, path) = fixture(8192);
        let calls = std::cell::Cell::new(0);
        let start = Instant::now();
        let outcome = Snapshot::read(path.clone(), None, &ExecutionLimits::default(), Some(1024), || {
            calls.set(calls.get() + 1);
            if calls.get() == 2 {
                fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
            }
            start.elapsed() >= Duration::from_secs(5)
        });
        assert_eq!(outcome.err(), Some("Ciphertext identity changed"));
        assert_eq!(fs::read(path).unwrap(), vec![17u8; 8192]);
    }

    #[cfg(unix)]
    #[test]
    fn paced_read_can_be_cancelled_before_the_next_bucket() {
        let (_temp, path) = fixture(4096);
        let calls = std::cell::Cell::new(0);
        let result = Snapshot::read(path.clone(), None, &ExecutionLimits::default(), Some(1024), || {
            calls.set(calls.get() + 1);
            calls.get() == 3
        });
        assert_eq!(result.err(), Some("Ciphertext comparison interrupted"));
        assert_eq!(fs::read(path).unwrap(), vec![17u8; 4096]);
    }

    #[cfg(unix)]
    #[test]
    #[ignore = "real elapsed time over four minutes, synthetic local spool only"]
    fn extended_read_crosses_default_window_and_retains_source() {
        let rate = Some(1024);
        let bytes = (DEFAULT_SECONDS + 2) * 1024;
        let (_temp, path) = fixture(bytes as usize);
        assert!(!fits_window(bytes, rate, DEFAULT_SECONDS));
        assert!(fits_window(bytes, rate, 900));
        let start = Instant::now();
        let snapshot = Snapshot::read(path.clone(), Some(bytes), &ExecutionLimits::default(),
            rate, || start.elapsed() >= Duration::from_secs(900)).unwrap();
        assert!(start.elapsed() > Duration::from_secs(DEFAULT_SECONDS));
        snapshot.check().unwrap();
        let original = vec![17u8; bytes as usize];
        assert_eq!(snapshot.sha256, crate::agent_protocol::hex_sha(&original));
        assert_eq!(fs::read(path).unwrap(), original);
    }
}
