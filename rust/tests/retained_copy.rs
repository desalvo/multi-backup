//! Run the real CLI and age on disposable files. Never consult a configured agent.
#![cfg(any(unix, windows))]
use multi_backup_core::agent_protocol::copy;
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

#[cfg(unix)]
fn permissions(path: &Path, shared: bool) {
    use std::os::unix::fs::PermissionsExt;
    let private = if path.is_dir() { 0o700 } else { 0o600 };
    fs::set_permissions(
        path,
        fs::Permissions::from_mode(private | if shared { 0o040 } else { 0 }),
    )
    .unwrap();
}

#[cfg(windows)]
fn permissions(path: &Path, shared: bool) {
    // Only the test fixture edits permissions. Never interpolate a path in code.
    let script = r#"
$ErrorActionPreference='Stop'
$user=[Security.Principal.WindowsIdentity]::GetCurrent().User
# Use Windows PowerShell's built-in .NET Framework types. A parent pwsh
# module path may point at incompatible versions of the Set-Acl cmdlet.
$folder=[IO.Directory]::Exists($env:FIXTURE)
if ($folder) {
    $item=[IO.DirectoryInfo]::new($env:FIXTURE)
    $acl=[Security.AccessControl.DirectorySecurity]::new()
    $flags=[Security.AccessControl.InheritanceFlags]'ContainerInherit, ObjectInherit'
} else {
    $item=[IO.FileInfo]::new($env:FIXTURE)
    $acl=[Security.AccessControl.FileSecurity]::new()
    $flags=[Security.AccessControl.InheritanceFlags]::None
}
$acl.SetOwner($user)
$acl.SetAccessRuleProtection($true,$false)
$acl.AddAccessRule([Security.AccessControl.FileSystemAccessRule]::new($user,'FullControl',$flags,'None','Allow'))
if ($env:SHARED -eq 'yes') {
    $other=[Security.Principal.SecurityIdentifier]::new('S-1-1-0')
    $acl.AddAccessRule([Security.AccessControl.FileSystemAccessRule]::new($other,'Read','Allow'))
}
$item.SetAccessControl($acl)
$readback=$item.GetAccessControl()
$sidType=[Security.Principal.SecurityIdentifier]
if (-not $readback.GetOwner($sidType).Equals($user)) { throw 'Fixture owner mismatch' }
$rules=$readback.GetAccessRules($true,$true,$sidType)
$expected=if ($env:SHARED -eq 'yes') { 2 } else { 1 }
if (-not $readback.AreAccessRulesProtected -or $rules.Count -ne $expected) {
    throw 'Fixture ACL mismatch'
}
$matched=0
foreach ($rule in $rules) {
    if ($rule.AccessControlType -ne 'Allow') { throw 'Unexpected fixture rule' }
    if ($rule.IdentityReference.Equals($user)) { $matched++ }
    elseif ($expected -ne 2 -or -not $rule.IdentityReference.Equals($other)) {
        throw 'Unexpected fixture principal'
    }
}
if ($matched -ne 1) { throw 'Fixture owner rule missing' }
"#;
    let result = Command::new("powershell.exe")
        .env_remove("PSModulePath")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .env("FIXTURE", path)
        .env("SHARED", if shared { "yes" } else { "no" })
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "Could not set disposable ACL: {}",
        String::from_utf8_lossy(&result.stderr)
    );
}

fn base(temp: &tempfile::TempDir) -> PathBuf {
    let path = temp.path().canonicalize().unwrap();
    #[cfg(windows)]
    let path = PathBuf::from(path.to_str().unwrap().trim_start_matches(r"\\?\"));
    path
}

fn cli(a: &Path, b: &Path, id: &str, extra: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_multi-backup-agent"))
        .args(["compare-retained", "--spool-dir"])
        .arg(a)
        .arg("--export-dir")
        .arg(b)
        .args(["--backup-id", id])
        .args(extra)
        .output()
        .unwrap()
}

fn refused(output: Output) {
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert_eq!(
        String::from_utf8_lossy(&output.stderr).trim(),
        "Agent error: Local copies unconfirmed. Keep both files."
    );
}

#[test]
fn encrypted_copies_require_private_distinct_files_and_no_credentials() {
    #[cfg(unix)]
    let temp = tempfile::tempdir().unwrap();
    // Windows builds may use a ReFS development drive for their workspace.
    // The local profile volume is the scope exercised by this NTFS fixture.
    #[cfg(windows)]
    let temp = tempfile::tempdir_in(std::env::var_os("LOCALAPPDATA").unwrap()).unwrap();
    let root = base(&temp);
    let id = "e".repeat(64);
    let a = root.join("agent");
    let b = root.join("export");
    for dir in [&a, &b] {
        fs::create_dir(dir).unwrap();
        permissions(dir, false);
    }
    let left = a.join(format!("pending-afs-{id}.age"));
    let right = b.join(format!("{id}.age"));
    let plain = root.join("sample");
    fs::write(&plain, vec![77u8; 131_075]).unwrap();
    let key = root.join("identity");
    assert!(Command::new("age-keygen")
        .arg("-o")
        .arg(&key)
        .output()
        .unwrap()
        .status
        .success());
    let recipient = Command::new("age-keygen")
        .arg("-y")
        .arg(&key)
        .output()
        .unwrap();
    assert!(recipient.status.success());
    assert!(Command::new("age")
        .arg("-r")
        .arg(String::from_utf8(recipient.stdout).unwrap().trim())
        .arg("-o")
        .arg(&left)
        .arg(&plain)
        .output()
        .unwrap()
        .status
        .success());
    fs::remove_file(key).unwrap();
    permissions(&left, false);
    let saved = fs::read(&left).unwrap();
    refused(cli(&a, &b, &id, &[]));
    fs::write(&right, &saved).unwrap();
    permissions(&right, false);
    // Distinguish reader failures from CLI formatting without printing paths.
    assert_eq!(
        copy::compare_retained(&a, &b, &id, || false),
        Ok(saved.len() as u64)
    );
    let ok = cli(&a, &b, &id, &[]);
    assert!(
        ok.status.success(),
        "{}",
        String::from_utf8_lossy(&ok.stderr)
    );
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&ok.stdout).unwrap(),
        serde_json::json!({
            "local_bytes_match":true, "encrypted_bytes":saved.len(),
            "both_retained":true, "registry_checked":false
        })
    );
    assert!(ok.stderr.is_empty());
    let extra = cli(&a, &b, &id, &["--config", "missing"]);
    assert!(!extra.status.success() && extra.stdout.is_empty());
    refused(cli(&a, &a, &id, &[]));
    refused(cli(&a, &b, "../other", &[]));
    let mut altered = saved.clone();
    *altered.last_mut().unwrap() ^= 1;
    fs::write(&right, &altered).unwrap();
    refused(cli(&a, &b, &id, &[]));
    assert_eq!(fs::read(&right).unwrap(), altered);
    fs::write(&right, &saved[..saved.len() - 1]).unwrap();
    refused(cli(&a, &b, &id, &[]));
    fs::write(&right, &saved).unwrap();
    let alias = root.join("alias");
    fs::hard_link(&right, &alias).unwrap();
    refused(cli(&a, &b, &id, &[]));
    fs::remove_file(&alias).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(&b, &alias).unwrap();
    #[cfg(windows)]
    assert!(Command::new("powershell.exe").env_remove("PSModulePath").args(["-NoProfile","-NonInteractive","-Command",
        "$ErrorActionPreference='Stop'; New-Item -ItemType Junction -Path $env:LINK -Target $env:REAL | Out-Null"])
        .env("LINK",&alias).env("REAL",&b).output().unwrap().status.success());
    refused(cli(&a, &alias, &id, &[]));
    #[cfg(windows)]
    fs::remove_dir(&alias).unwrap();
    #[cfg(unix)]
    fs::remove_file(&alias).unwrap();
    permissions(&right, true);
    refused(cli(&a, &b, &id, &[]));
    permissions(&right, false);
    permissions(&a, true);
    refused(cli(&a, &b, &id, &[]));
    permissions(&a, false);
    assert!(cli(&a, &b, &id, &[]).status.success());
    assert!(copy::compare_retained(&a, &b, &id, || true).is_err());
    assert_eq!(fs::read(&left).unwrap(), saved);
    assert_eq!(fs::read(&right).unwrap(), saved);
}
