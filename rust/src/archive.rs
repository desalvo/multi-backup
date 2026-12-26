//! Rust-native, streaming and fail-closed reader/writer for the original
//! Python \`tarfile.open(w|gz)\` + age-recipient archive wire format.
//! No decrypted complete archive is ever staged on disk.
use flate2::{read::GzDecoder, write::GzEncoder, Compression};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Component, Path, PathBuf},
    process::{Child, Stdio},
};
use tar::{Archive, Builder, EntryType, Header};
use tempfile::{Builder as TempBuilder, NamedTempFile};
use walkdir::WalkDir;

pub type ArchiveResult<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;
const MAX_MEMBERS: usize = 500_000;
const MAX_UNCOMPRESSED: u64 = 100 * 1024 * 1024 * 1024;
const MAX_INPUT_FILES: usize = 500_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Member {
    pub path: String,
    pub bytes: u64,
    pub directory: bool,
}

fn err(message: impl Into<String>) -> Box<dyn std::error::Error + Send + Sync> {
    message.into().into()
}

/// Disallow platform-dependent separators, drive letters, absolute paths,
/// traversal, hidden path semantics, control characters and duplicate entries.
pub fn safe_path(name: &str) -> ArchiveResult<PathBuf> {
    if name.is_empty() || name.starts_with('/') || name.starts_with('\\')
        || name.contains('\\') || name.contains('\0')
        || name.chars().any(|c| c.is_control())
    {
        return Err(err("Unsafe archive member path"));
    }
    let normalized = name.trim_end_matches('/');
    if normalized.is_empty() || normalized.split('/').any(|p| p.is_empty() || p == "." || p == "..") {
        return Err(err("Unsafe archive member component"));
    }
    if normalized.contains(':') {
        return Err(err("Unsafe drive or alternate stream in archive path"));
    }
    let path = PathBuf::from(normalized);
    if path.components().any(|part| !matches!(part, Component::Normal(_))) {
        return Err(err("Unsafe native archive path component"));
    }
    Ok(path)
}

fn ensure_archive(path: &Path) -> ArchiveResult<()> {
    if !path.to_string_lossy().ends_with(".tar.gz.age") {
        return Err(err("Expected a .tar.gz.age encrypted archive"));
    }
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.file_type().is_file() || metadata.file_type().is_symlink() {
        return Err(err("Archive is not an ordinary file"));
    }
    Ok(())
}

fn verify_sidecar(path: &Path) -> ArchiveResult<()> {
    let sidecar = PathBuf::from(format!("{}.sha256", path.display()));
    if !sidecar.exists() {
        return Ok(());
    }
    if !fs::symlink_metadata(&sidecar)?.file_type().is_file() {
        return Err(err("Unsafe checksum sidecar"));
    }
    let value = fs::read_to_string(&sidecar)?;
    let digest = value.split_whitespace().next().unwrap_or("");
    if digest.len() != 64 || !digest.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err(err("Invalid SHA-256 sidecar"));
    }
    let mut hasher = Sha256::new();
    let mut stream = File::open(path)?;
    let mut buf = [0u8; 65_536];
    loop {
        let n = stream.read(&mut buf)?;
        if n == 0 { break; }
        hasher.update(&buf[..n]);
    }
    if format!("{:x}", hasher.finalize()) != digest.to_ascii_lowercase() {
        return Err(err("Encrypted archive SHA-256 mismatch"));
    }
    Ok(())
}

fn start_decrypt(archive: &Path, identity: &Path) -> ArchiveResult<Child> {
    ensure_archive(archive)?;
    verify_sidecar(archive)?;
    if !fs::symlink_metadata(identity)?.file_type().is_file() {
        return Err(err("Age identity must be a regular, non-symlinked file"));
    }
    let child = crate::age_runtime::command(crate::age_runtime::AgeTool::Encrypt)?.arg("--decrypt").arg("-i")
        .arg(identity).arg(archive)
        .stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
    Ok(child)
}

/// Accept an age private identity through a pipe, never a plaintext file.
/// age -i - reads stdin while decrypting the separately named archive.
fn start_decrypt_from_memory(path: &Path, identity: &[u8]) -> ArchiveResult<Child> {
    ensure_archive(path)?;
    verify_sidecar(path)?;
    if identity.is_empty() || identity.len() > 16_384 {
        return Err(err("Invalid in-memory private identity length"));
    }
    let mut child = crate::age_runtime::command(crate::age_runtime::AgeTool::Encrypt)?.arg("--decrypt").arg("-i")
        .arg("-").arg(path)
        .stdin(Stdio::piped()).stdout(Stdio::piped())
        .stderr(Stdio::null()).spawn()?;
    let written = (|| -> io::Result<()> {
        let mut pipe = child.stdin.take().ok_or_else(|| {
            io::Error::new(io::ErrorKind::BrokenPipe, "Missing age identity pipe")
        })?;
        pipe.write_all(identity)?;
        Ok(())
    })();
    if let Err(error) = written {
        let _ = child.kill();
        let _ = child.wait();
        return Err(Box::new(error));
    }
    Ok(child)
}

fn with_child<T>(
    mut child: Child,
    visitor: impl FnOnce(&mut Archive<GzDecoder<std::process::ChildStdout>>) -> ArchiveResult<T>,
) -> ArchiveResult<T> {
    let result = (|| -> ArchiveResult<T> {
        let stdout = child.stdout.take().ok_or_else(|| err("Missing age output stream"))?;
        let mut archive = Archive::new(GzDecoder::new(stdout));
        let output = visitor(&mut archive)?;
        // tar can stop on the end-of-archive marker before age has authenticated
        // its final chunk. Drain *all* bytes to make age verify its whole stream.
        let mut remaining = archive.into_inner().into_inner();
        io::copy(&mut remaining, &mut io::sink())?;
        drop(remaining);
        let status = child.wait()?;
        if !status.success() {
            return Err(err("age decryption failed"));
        }
        Ok(output)
    })();
    if result.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    }
    result
}

fn scan<R: Read>(
    archive: &mut Archive<R>,
    mut on_member: impl FnMut(&mut tar::Entry<'_, R>, &Member, &Path) -> ArchiveResult<()>,
) -> ArchiveResult<Vec<Member>> {
    let mut names = HashSet::new();
    let mut total = 0u64;
    let mut all = Vec::new();
    for item in archive.entries()? {
        let mut entry = item?;
        if all.len() >= MAX_MEMBERS { return Err(err("Archive member limit exceeded")); }
        let name = std::str::from_utf8(&entry.path_bytes())
            .map_err(|_| err("Archive member path is not valid UTF-8"))?
            .to_string();
        let path = safe_path(&name)?;
        let key = path.to_string_lossy().to_string();
        if !names.insert(key) { return Err(err("Duplicate archive member")); }
        let kind = entry.header().entry_type();
        if !kind.is_file() && !kind.is_dir() {
            return Err(err("Unsupported link, device or special archive member"));
        }
        let size = entry.size();
        total = total.checked_add(size).ok_or_else(|| err("Archive byte count overflow"))?;
        if total > MAX_UNCOMPRESSED { return Err(err("Archive extraction byte limit exceeded")); }
        let member = Member { path: name, bytes: size, directory: kind.is_dir() };
        on_member(&mut entry, &member, &path)?;
        all.push(member);
    }
    Ok(all)
}

fn list_from_child(child: Child) -> ArchiveResult<Vec<Member>> {
    with_child(child, |archive| scan(archive, |entry, member, _| {
        if !member.directory {
            let actual = io::copy(entry, &mut io::sink())?;
            if actual != member.bytes { return Err(err("Short archive member")); }
        }
        Ok(())
    }))
}

pub fn list(path: &Path, identity: &Path) -> ArchiveResult<Vec<Member>> {
    list_from_child(start_decrypt(path, identity)?)
}
pub fn list_from_memory(path: &Path, identity: &[u8]) -> ArchiveResult<Vec<Member>> {
    list_from_child(start_decrypt_from_memory(path, identity)?)
}
pub fn verify(path: &Path, identity: &Path) -> ArchiveResult<usize> {
    Ok(list(path, identity)?.len())
}
pub fn verify_from_memory(path: &Path, identity: &[u8]) -> ArchiveResult<usize> {
    Ok(list_from_memory(path, identity)?.len())
}

fn assert_safe_parent(root: &Path, path: &Path) -> ArchiveResult<()> {
    let relative = path.strip_prefix(root)?;
    let mut parent = root.to_path_buf();
    for component in relative.components() {
        parent.push(component);
        if let Ok(meta) = fs::symlink_metadata(&parent) {
            if meta.file_type().is_symlink() || !meta.is_dir() {
                return Err(err("Archive would cross a symlink or non-directory"));
            }
        } else {
            fs::create_dir(&parent)?;
        }
    }
    Ok(())
}

// Check at the point of publication. A racing creator must retain even an
// empty directory. Unsupported filesystems must leave staging unpublished.
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn publish_restore(from: &Path, to: &Path) -> ArchiveResult<()> {
    use std::{ffi::CString, os::unix::ffi::OsStrExt};
    let from = CString::new(from.as_os_str().as_bytes())?;
    let to = CString::new(to.as_os_str().as_bytes())?;
    // SAFETY: both paths are live, NUL-terminated strings. Neither call
    // stores their pointers. Both flags require a new destination.
    #[cfg(target_os = "linux")]
    let status = unsafe {
        libc::syscall(libc::SYS_renameat2, libc::AT_FDCWD, from.as_ptr(),
                      libc::AT_FDCWD, to.as_ptr(), libc::RENAME_NOREPLACE)
    };
    #[cfg(target_os = "macos")]
    let status = unsafe { libc::renamex_np(from.as_ptr(), to.as_ptr(), libc::RENAME_EXCL) };
    if status != 0 { return Err(io::Error::last_os_error().into()); }
    Ok(())
}

#[cfg(windows)]
fn publish_restore(from: &Path, to: &Path) -> ArchiveResult<()> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    extern "system" { fn MoveFileW(existing: *const u16, new: *const u16) -> i32; }
    fn wide(p: &Path) -> ArchiveResult<Vec<u16>> {
        let mut v: Vec<_> = p.as_os_str().encode_wide().collect();
        if v.contains(&0) { return Err(err("Invalid restore path")); }
        v.push(0);
        Ok(v)
    }
    let from = wide(from)?;
    let to = wide(to)?;
    // SAFETY: live, terminated UTF-16 paths. MoveFileW refuses replacement.
    if unsafe { MoveFileW(from.as_ptr(), to.as_ptr()) } == 0 {
        return Err(io::Error::last_os_error().into());
    }
    Ok(())
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
fn publish_restore(_: &Path, _: &Path) -> ArchiveResult<()> {
    Err(err("Exclusive directory publication unavailable"))
}

fn extract_from_child(start: impl FnOnce() -> ArchiveResult<Child>, destination: &Path) -> ArchiveResult<Vec<Member>> {
    // Never touch an existing restore destination, even an empty directory.
    if fs::symlink_metadata(destination).is_ok() {
        return Err(err("Restore destination already exists"));
    }
    let parent = destination.parent().filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;
    let canonical_parent = parent.canonicalize()?;
    let name = destination.file_name().ok_or_else(|| err("Invalid restore destination"))?;
    if name.to_string_lossy().contains(':') || name == "." || name == ".." {
        return Err(err("Invalid restore destination name"));
    }
    let final_path = canonical_parent.join(name);
    if fs::symlink_metadata(&final_path).is_ok() {
        return Err(err("Restore destination already exists"));
    }
    let staging = TempBuilder::new().prefix(".multi-backup-rust-restore-")
        .tempdir_in(&canonical_parent)?;
    let result = with_child(start()?, |archive| {
        scan(archive, |entry, member, relative| {
            let dest = staging.path().join(relative);
            let parent = dest.parent().ok_or_else(|| err("Invalid archive member parent"))?;
            assert_safe_parent(staging.path(), parent)?;
            if member.directory {
                if dest.exists() {
                    if !fs::symlink_metadata(&dest)?.is_dir() {
                        return Err(err("File/directory collision"));
                    }
                } else {
                    fs::create_dir(&dest)?;
                }
            } else {
                let mut file = OpenOptions::new().write(true).create_new(true).open(&dest)?;
                let actual = io::copy(entry, &mut file)?;
                if actual != member.bytes {
                    return Err(err("Truncated archive member"));
                }
                file.sync_all()?;
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    fs::set_permissions(&dest, fs::Permissions::from_mode(0o600))?;
                }
            }
            Ok(())
        })
    })?;
    // Publish the fully decrypted and checked restore atomically.
    publish_restore(staging.path(), &final_path)?;
    let _ = staging.keep();
    Ok(result)
}
pub fn extract(archive: &Path, identity: &Path, destination: &Path) -> ArchiveResult<Vec<Member>> {
    extract_from_child(|| start_decrypt(archive, identity), destination)
}
pub fn extract_from_memory(archive: &Path, identity: &[u8], destination: &Path)
    -> ArchiveResult<Vec<Member>>
{
    extract_from_child(|| start_decrypt_from_memory(archive, identity), destination)
}

fn checked_sources(source: &Path) -> ArchiveResult<Vec<(PathBuf, PathBuf, bool, u64)>> {
    let meta = fs::symlink_metadata(source)?;
    if !meta.is_dir() || meta.file_type().is_symlink() {
        return Err(err("Source must be an ordinary directory"));
    }
    let mut all = Vec::new();
    let mut bytes = 0u64;
    for item in WalkDir::new(source).follow_links(false).sort_by_file_name() {
        let entry = item?;
        if entry.path() == source { continue; }
        let kind = entry.file_type();
        if kind.is_symlink() || (!kind.is_file() && !kind.is_dir()) {
            return Err(err("Symlinks, sockets and special source files are forbidden"));
        }
        let size = if kind.is_file() { entry.metadata()?.len() } else { 0 };
        bytes = bytes.checked_add(size).ok_or_else(|| err("Source size overflow"))?;
        if bytes > MAX_UNCOMPRESSED || all.len() >= MAX_INPUT_FILES {
            return Err(err("Source exceeds archive limits"));
        }
        let relative = entry.path().strip_prefix(source)?.to_path_buf();
        safe_path(&relative.to_string_lossy().replace('\\', "/"))?;
        all.push((entry.path().to_path_buf(), relative, kind.is_dir(), size));
    }
    Ok(all)
}

pub fn create(source: &Path, destination: &Path, recipient: &str, prefix: &str)
    -> ArchiveResult<usize>
{
    if !crate::age_format::recipient_with_legacy(recipient, recipient.starts_with("age1") && recipient.len() >= 24 &&
        recipient.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())) {
        return Err(err("Invalid age recipient"));
    }
    if !destination.to_string_lossy().ends_with(".tar.gz.age") {
        return Err(err("Output name must end in .tar.gz.age"));
    }
    if fs::symlink_metadata(destination).is_ok() {
        return Err(err("Refusing to overwrite existing backup"));
    }
    let prefix = safe_path(prefix)?;
    let sources = checked_sources(source)?;
    let parent = destination.parent().filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;
    let temporary = NamedTempFile::new_in(parent)?;
    let mut child = crate::age_runtime::command(crate::age_runtime::AgeTool::Encrypt)?.arg("-r").arg(recipient)
        .stdin(Stdio::piped()).stdout(Stdio::from(temporary.reopen()?))
        .stderr(Stdio::null()).spawn()?;
    let result = (|| -> ArchiveResult<()> {
        let stdin = child.stdin.take().ok_or_else(|| err("Cannot create encrypted stream"))?;
        let gzip = GzEncoder::new(stdin, Compression::default());
        let mut tar = Builder::new(gzip);
        for (path, relative, is_dir, size) in &sources {
            // Revalidate after scanning: do not follow a replaced symlink.
            let metadata = fs::symlink_metadata(path)?;
            if metadata.file_type().is_symlink() ||
               (if *is_dir { !metadata.is_dir() } else { !metadata.is_file() }) ||
               (!*is_dir && metadata.len() != *size) {
                return Err(err("Source mutated while archiving"));
            }
            let member = prefix.join(relative);
            let mut header = Header::new_gnu();
            header.set_entry_type(if *is_dir { EntryType::Directory } else { EntryType::Regular });
            header.set_size(*size);
            header.set_mode(if *is_dir { 0o700 } else { 0o600 });
            header.set_uid(0);
            header.set_gid(0);
            header.set_mtime(0);
            header.set_cksum();
            if *is_dir {
                tar.append_data(&mut header, &member, io::empty())?;
            } else {
                tar.append_data(&mut header, &member, File::open(path)?)?;
            }
        }
        let encoder = tar.into_inner()?;
        let stdin = encoder.finish()?;
        drop(stdin);
        Ok(())
    })();
    if result.is_err() {
        let _ = child.kill();
        let _ = child.wait();
        return result.map(|_| sources.len());
    }
    if !child.wait()?.success() {
        return Err(err("age encryption failed"));
    }
    let mut hasher = Sha256::new();
    let mut file = File::open(temporary.path())?;
    let mut buf = [0u8; 65_536];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 { break; }
        hasher.update(&buf[..n]);
    }
    let digest = format!("{:x}", hasher.finalize());
    temporary.persist_noclobber(destination).map_err(|e| e.error)?;
    let mut sidecar = NamedTempFile::new_in(parent)?;
    writeln!(sidecar, "{}  {}", digest, destination.file_name()
        .unwrap_or_default().to_string_lossy())?;
    sidecar.as_file().sync_all()?;
    let sidecar_path = PathBuf::from(format!("{}.sha256", destination.display()));
    sidecar.persist_noclobber(&sidecar_path).map_err(|e| e.error)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(destination, fs::Permissions::from_mode(0o600))?;
        fs::set_permissions(&sidecar_path, fs::Permissions::from_mode(0o600))?;
    }
    Ok(sources.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn traversal_and_links_have_no_safe_member_path() {
        for s in ["nested/file:stream", "nested/C:/file", "", "/", "/etc/passwd", "../x", "a/../../b", "a//b",
                  "./x", "a/./b", "C:/windows/system32", "a\\..\\x",
                  "\\\\server\\share", "x\0y"] {
            assert!(safe_path(s).is_err(), "{s:?} was accepted");
        }
        assert_eq!(safe_path("multi-backup/repositories/foo.git/HEAD").unwrap(),
                   PathBuf::from("multi-backup/repositories/foo.git/HEAD"));
    }
    #[test]
    fn restore_never_replaces_concurrent_directory() {
        let root = tempfile::tempdir().unwrap();
        let stage = root.path().join("stage");
        let target = root.path().join("new");
        fs::create_dir(&stage).unwrap();
        fs::write(stage.join("sentinel"), b"verified").unwrap();
        fs::create_dir(&target).unwrap();
        assert!(publish_restore(&stage, &target).is_err());
        assert_eq!(fs::read_dir(&target).unwrap().count(), 0);
        assert!(stage.join("sentinel").is_file());
        assert!(extract_from_child(|| panic!("must not launch"), &target).is_err());
        fs::remove_dir(&target).unwrap();
        publish_restore(&stage, &target).unwrap();
        assert_eq!(fs::read(target.join("sentinel")).unwrap(), b"verified");
    }
    #[test]
    fn directory_member_trailing_slash_accepted() {
        assert!(safe_path("multi-backup/some/repo/").is_ok());
    }
    #[test]
    fn output_names_are_encrypted_and_no_overwrite() {
        let tmp = tempfile::tempdir().unwrap();
        let source = tmp.path().join("src");
        fs::create_dir(&source).unwrap();
        let dest = tmp.path().join("bad.tar.gz");
        assert!(create(&source, &dest, "age1xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx", "multi-backup").is_err());
    }
}

/// Stream verified legacy tar.gz.age members to a visitor without ever
/// writing unencrypted content to staging. The entire age stream must
/// authenticate successfully before this function returns Ok.
pub fn visit_files(path:&Path,identity:&Path,
    mut visitor:impl FnMut(&mut dyn Read,&Member)->ArchiveResult<()>)
    ->ArchiveResult<usize>{
    with_child(start_decrypt(path,identity)?,|archive|{
        let members=scan(archive,|entry,member,_|{
            if !member.directory {visitor(entry,member)?;}
            Ok(())
        })?;
        Ok(members.into_iter().filter(|m|!m.directory).count())
    })
}
