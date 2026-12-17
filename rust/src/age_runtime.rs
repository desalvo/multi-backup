//! Shared age process selection for native archive, chunk and vault operations.
//! Explicit Linux private mode never consults PATH or downloads a helper.
//! The package administrator/root remains the trust boundary. The root-owned
//! receipt binds installed bytes to the upstream proof verified at packaging;
//! this is not a substitute for signed production packages.
use std::{io, process::Command};

#[derive(Clone, Copy)]
pub enum AgeTool { Encrypt, Keygen }
impl AgeTool {
    fn name(self) -> &'static str {
        match self { Self::Encrypt => "age", Self::Keygen => "age-keygen" }
    }
}

/// The existing bundled/system PATH mode remains unchanged when no policy is
/// selected. Unknown settings are errors, never implicit compatibility mode.
pub fn private_required() -> io::Result<bool> {
    match std::env::var("MULTI_BACKUP_AGE_MODE") {
        Err(std::env::VarError::NotPresent) => Ok(false),
        Ok(mode) if mode == "private-linux" => {
            if cfg!(target_os = "linux") { Ok(true) }
            else { Err(io::Error::new(io::ErrorKind::Unsupported, "Private age mode requires Linux")) }
        },
        _ => Err(io::Error::new(io::ErrorKind::InvalidInput, "Invalid MULTI_BACKUP_AGE_MODE")),
    }
}

pub fn command(tool: AgeTool) -> io::Result<Command> {
    if !private_required()? { return Ok(Command::new(tool.name())); }
    #[cfg(target_os = "linux")]
    { private_linux::command(tool) }
    #[cfg(not(target_os = "linux"))]
    { Err(io::Error::new(io::ErrorKind::Unsupported, "Private age mode requires Linux")) }
}

#[cfg(target_os = "linux")]
mod private_linux {
    use super::*;
    use serde::Deserialize;
    use sha2::{Digest, Sha256};
    use std::{fs::{self, File, Metadata, OpenOptions},
        io::Read, os::unix::fs::{MetadataExt, OpenOptionsExt},
        path::{Path, PathBuf}, process::Stdio, sync::{Mutex, OnceLock}};

    const BIN: &str = "/usr/lib/multi-backup/age/1.4.0/bin";
    const RECEIPT: &str = "/usr/lib/multi-backup/age/1.4.0/provenance.json";
    const UPSTREAM_KEYS_SHA256: &str = "ca60c0504ac65cc43ef180a34579ce6ed8f909b9136afef0ca42c88280f42cdc";
    const MAX_RECEIPT: u64 = 16 * 1024;
    const MAX_TOOL: u64 = 64 * 1024 * 1024;
    fn invalid(reason: &'static str) -> io::Error {
        // A bounded category only: never include receipt contents or secrets.
        io::Error::new(io::ErrorKind::InvalidData,
            format!("Private age 1.4.0 helper or provenance invalid ({reason}); reinstall the authorized package"))
    }

    // The full ancestor chain and both ordinary root-owned files must be safe.
    // Reject links, group/world writes, special mode bits, and missing execute
    // bits. Root is the trusted package administrator, not an attacker model.
    fn ordinary(path: &Path, uid: u32, dir: bool, executable: bool) -> io::Result<Metadata> {
        let m = fs::symlink_metadata(path).map_err(|_| invalid("path missing or inaccessible"))?;
        let mode = m.mode();
        if m.uid() != uid { return Err(invalid("path owner")); }
        if mode & 0o7022 != 0 { return Err(invalid("unsafe path mode")); }
        if (dir && !m.is_dir()) || (!dir && !m.is_file()) { return Err(invalid("path type")); }
        if executable && mode & 0o111 != 0o111 { return Err(invalid("path execute mode")); }
        Ok(m)
    }
    fn ancestors(path: &Path) -> io::Result<()> {
        for parent in path.ancestors().skip(1) { ordinary(parent, 0, true, true)?; }
        Ok(())
    }

    // Cache successful hash/version validation for the exact root-owned file
    // identities. Every call rechecks path trust and both file identities.
    #[derive(Clone, Debug, Eq, PartialEq)]
    struct Stamp(u64, u64, u64, i64, i64, i64, i64, u32);
    fn stamp(m: &Metadata) -> Stamp {
        Stamp(m.dev(), m.ino(), m.len(), m.mtime(), m.mtime_nsec(), m.ctime(), m.ctime_nsec(), m.mode())
    }
    fn open_checked(path: &Path, expected: &Stamp, max: u64) -> io::Result<File> {
        let f = OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(path).map_err(|_| invalid("no-follow file open"))?;
        let m = f.metadata()?;
        if !m.is_file() || m.uid() != 0 || stamp(&m) != *expected || m.len() == 0 || m.len() > max {
            return Err(invalid("opened file identity or size"));
        }
        Ok(f)
    }
    #[derive(Deserialize)]
    struct Pin { size: u64, sha256: String }
    #[derive(Deserialize)]
    struct Verifier { module: String, version: String, module_checksum: String }
    #[derive(Deserialize)]
    struct Receipt {
        schema: u32, upstream_commit: String, upstream_release: String, architecture: String,
        archive: Pin, proof: Pin, sigsum_policy: String, sigsum_verifier: Verifier,
        upstream_keys_sha256: String, scope: String,
        helpers: std::collections::BTreeMap<String, String>,
    }

    fn validate_receipt(r: &Receipt) -> io::Result<()> {
        let (arch, asize, ahash, psize, phash) = match std::env::consts::ARCH {
            "x86_64" => ("amd64", 19429511, "63d2f666efd5456eff86c956449ecb322f2b6eb6c5a5af4714ebb318650867cd",
                1996, "ceca6514c1e74e3e17de97e17736b0b1cfc59deab9a11bb9ac12ef4b2477f865"),
            "aarch64" => ("arm64", 17791351, "2d6f8a8c3eb30f365103993601a71fce71e57eeccf6a4c43c42192f899eab436",
                1921, "a44288eeefa0fa2a03dcd2bab72ad44224964c9511aabbe02c56f64fce43df2e"),
            _ => return Err(invalid("unsupported architecture")),
        };
        if r.schema != 1 || r.architecture != arch { return Err(invalid("receipt schema or architecture")); }
        if r.upstream_release != "v1.4.0" || r.upstream_commit != "27282b6f4feedd127d810e21e119d1ca61fcbadb" {
            return Err(invalid("receipt upstream release or commit"));
        }
        if r.archive.size != asize || r.archive.sha256 != ahash {
            return Err(invalid("receipt archive pin"));
        }
        if r.proof.size != psize || r.proof.sha256 != phash {
            return Err(invalid("receipt proof pin"));
        }
        if r.sigsum_policy != "sigsum-generic-2025-1" ||
            r.sigsum_verifier.module != "sigsum.org/sigsum-go" || r.sigsum_verifier.version != "v0.13.1" ||
            !r.sigsum_verifier.module_checksum.starts_with("h1:") {
            return Err(invalid("receipt Sigsum policy or verifier"));
        }
        // Bind to the exact checked-in public keys used by the package builder,
        // avoiding a second manually copied digest.
        let key_digest = format!("{:x}", Sha256::digest(include_bytes!("../../packaging/linux/age-helper/age-sigsum-key.pub")));
        if key_digest != UPSTREAM_KEYS_SHA256 {
            return Err(invalid("compiled public key pin"));
        }
        if r.upstream_keys_sha256 != key_digest {
            return Err(invalid("receipt upstream key digest"));
        }
        if r.scope != "verified upstream bytes; unsigned local candidate package" {
            return Err(invalid("receipt candidate scope"));
        }
        if r.helpers.len() != 2 || !["age", "age-keygen"].iter().all(|n| r.helpers.get(*n)
                .is_some_and(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))) {
            return Err(invalid("receipt helper digests"));
        }
        Ok(())
    }
    fn verify_bytes(path: &Path, expected: &Stamp, digest: &str) -> io::Result<()> {
        let mut f = open_checked(path, expected, MAX_TOOL)?;
        let mut sha = Sha256::new();
        let mut buf = [0u8; 65536];
        let mut remaining = expected.2;
        while remaining != 0 {
            let count = remaining.min(buf.len() as u64) as usize;
            f.read_exact(&mut buf[..count])?;
            sha.update(&buf[..count]);
            remaining -= count as u64;
        }
        if f.read(&mut buf[..1])? != 0 || stamp(&f.metadata()?) != *expected ||
            format!("{:x}", sha.finalize()) != digest {
            return Err(invalid("helper bytes or identity"));
        }
        Ok(())
    }

    static VALIDATED: OnceLock<Mutex<Option<[Stamp; 3]>>> = OnceLock::new();
    pub(super) fn command(tool: AgeTool) -> io::Result<Command> {
        let paths = [PathBuf::from(BIN).join("age"), PathBuf::from(BIN).join("age-keygen"),
            PathBuf::from(RECEIPT)];
        for path in &paths { ancestors(path)?; }
        let current = [stamp(&ordinary(&paths[0], 0, false, true)?),
                       stamp(&ordinary(&paths[1], 0, false, true)?),
                       stamp(&ordinary(&paths[2], 0, false, false)?)];
        let mut cached = VALIDATED.get_or_init(|| Mutex::new(None)).lock().map_err(|_| invalid("validation cache lock"))?;
        if cached.as_ref() != Some(&current) {
            *cached = None;
            let mut receipt = open_checked(&paths[2], &current[2], MAX_RECEIPT)?;
            let mut bytes = Vec::new();
            (&mut receipt).take(MAX_RECEIPT + 1).read_to_end(&mut bytes)?;
            if bytes.len() as u64 != current[2].2 || stamp(&receipt.metadata()?) != current[2] {
                return Err(invalid("receipt changed while reading"));
            }
            let r: Receipt = serde_json::from_slice(&bytes).map_err(|_| invalid("receipt format"))?;
            validate_receipt(&r)?;
            for (i, name) in ["age", "age-keygen"].iter().enumerate() {
                verify_bytes(&paths[i], &current[i], r.helpers.get(*name).ok_or_else(|| invalid("missing helper receipt digest"))?)?;
            }
            for path in &paths[..2] {
                let out = Command::new(path).arg("--version").stdin(Stdio::null())
                    .stderr(Stdio::null()).output()?;
                if !out.status.success() || std::str::from_utf8(&out.stdout)
                    .map_err(|_| invalid("helper version encoding"))?.trim() != "v1.4.0" { return Err(invalid("helper version")); }
            }
            *cached = Some(current);
        }
        Ok(Command::new(Path::new(BIN).join(tool.name())))
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        #[test]
        fn receipt_schema_matches_builder_and_rejects_mutation() {
            let (arch, asize, ahash, psize, phash) = match std::env::consts::ARCH {
                "x86_64" => ("amd64", 19429511, "63d2f666efd5456eff86c956449ecb322f2b6eb6c5a5af4714ebb318650867cd",
                    1996, "ceca6514c1e74e3e17de97e17736b0b1cfc59deab9a11bb9ac12ef4b2477f865"),
                "aarch64" => ("arm64", 17791351, "2d6f8a8c3eb30f365103993601a71fce71e57eeccf6a4c43c42192f899eab436",
                    1921, "a44288eeefa0fa2a03dcd2bab72ad44224964c9511aabbe02c56f64fce43df2e"),
                _ => return,
            };
            let mut v = serde_json::json!({"schema":1,"architecture":arch,
                "upstream_release":"v1.4.0","upstream_commit":"27282b6f4feedd127d810e21e119d1ca61fcbadb",
                "archive":{"size":asize,"sha256":ahash},"proof":{"size":psize,"sha256":phash},
                "sigsum_policy":"sigsum-generic-2025-1",
                "sigsum_verifier":{"module":"sigsum.org/sigsum-go","version":"v0.13.1","module_checksum":"h1:fixture"},
                "upstream_keys_sha256":format!("{:x}",Sha256::digest(include_bytes!("../../packaging/linux/age-helper/age-sigsum-key.pub"))),
                "scope":"verified upstream bytes; unsigned local candidate package",
                "helpers":{"age":"a".repeat(64),"age-keygen":"b".repeat(64)}});
            assert!(validate_receipt(&serde_json::from_value(v.clone()).unwrap()).is_ok());
            v["upstream_keys_sha256"] = serde_json::json!("0".repeat(64));
            assert!(validate_receipt(&serde_json::from_value(v).unwrap()).unwrap_err().to_string().contains("upstream key digest"));
        }
        #[test]
        fn private_receipt_directory_rejects_writable_ancestors() {
            use std::os::unix::fs::PermissionsExt;
            let t = tempfile::tempdir().unwrap();
            let dir = t.path().join("version");
            fs::create_dir(&dir).unwrap();
            let uid = fs::metadata(&dir).unwrap().uid();
            fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
            assert!(ordinary(&dir, uid, true, true).is_ok());
            for mode in [0o775, 0o757, 0o777] {
                fs::set_permissions(&dir, fs::Permissions::from_mode(mode)).unwrap();
                assert!(ordinary(&dir, uid, true, true).is_err());
            }
            assert_eq!(Path::new(RECEIPT).parent(), Path::new(BIN).parent());
        }
        #[test]
        fn rejects_unsafe_modes_and_redirects() {
            use std::os::unix::fs::{symlink, PermissionsExt};
            let t = tempfile::tempdir().unwrap();
            let uid = fs::metadata(t.path()).unwrap().uid();
            let path = t.path().join("age");
            fs::write(&path, b"fixture").unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
            assert!(ordinary(&path, uid, false, true).is_ok());
            assert!(ordinary(&path, uid.wrapping_add(1), false, true).is_err());
            for mode in [0o775, 0o757, 0o4755, 0o644] {
                fs::set_permissions(&path, fs::Permissions::from_mode(mode)).unwrap();
                assert!(ordinary(&path, uid, false, true).is_err(), "mode {mode:o}");
            }
            let link = t.path().join("redirect");
            symlink(&path, &link).unwrap();
            assert!(ordinary(&link, uid, false, true).is_err());
            assert!(ordinary(t.path(), uid, false, true).is_err());
        }
    }
}
