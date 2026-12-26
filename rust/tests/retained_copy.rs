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

// A disposable TLS peer checks the real CLI proof, independent of server/PG
// acceptance. No trusted roots are installed on the developer or runner.
fn tls_fixture(dir: &Path) -> rustls::ServerConfig {
    use rustls::pki_types::{pem::PemObject, CertificateDer, PrivateKeyDer};
    let openssl = |args: &[&str]| {
        let out = Command::new("openssl")
            .current_dir(dir)
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "Ephemeral certificate generation failed"
        );
    };
    fs::write(dir.join("test.cnf"), "[req]\nprompt=no\ndistinguished_name=dn\n[dn]\nCN=temporary\n[ca_ext]\nbasicConstraints=critical,CA:TRUE\nkeyUsage=critical,keyCertSign,cRLSign\n[leaf_ext]\nbasicConstraints=critical,CA:FALSE\nkeyUsage=critical,digitalSignature\nextendedKeyUsage=serverAuth\nsubjectAltName=IP:127.0.0.1\n").unwrap();
    openssl(&[
        "req",
        "-new",
        "-x509",
        "-config",
        "test.cnf",
        "-extensions",
        "ca_ext",
        "-newkey",
        "rsa:2048",
        "-nodes",
        "-days",
        "1",
        "-keyout",
        "ca.key",
        "-out",
        "ca.pem",
    ]);
    openssl(&[
        "req",
        "-new",
        "-config",
        "test.cnf",
        "-subj",
        "/CN=loopback",
        "-newkey",
        "rsa:2048",
        "-nodes",
        "-keyout",
        "peer.key",
        "-out",
        "peer.csr",
    ]);
    openssl(&[
        "x509",
        "-req",
        "-in",
        "peer.csr",
        "-CA",
        "ca.pem",
        "-CAkey",
        "ca.key",
        "-set_serial",
        "17",
        "-days",
        "1",
        "-extfile",
        "test.cnf",
        "-extensions",
        "leaf_ext",
        "-out",
        "peer.pem",
    ]);
    let cert = CertificateDer::from_pem_file(dir.join("peer.pem")).unwrap();
    let key = PrivateKeyDer::from_pem_file(dir.join("peer.key")).unwrap();
    rustls::ServerConfig::builder_with_provider(std::sync::Arc::new(
        rustls::crypto::ring::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .unwrap()
    .with_no_client_auth()
    .with_single_cert(vec![cert], key)
    .unwrap()
}

#[test]
fn signed_recovery_requires_private_inputs_and_exact_https_confirmation() {
    use base64::{engine::general_purpose::STANDARD as b64, Engine};
    use multi_backup_core::agent_protocol as wire;
    use serde_json::json;
    use std::{
        io::{Read, Write},
        net::TcpListener,
        process::Stdio,
        time::{Duration, Instant},
    };
    #[cfg(unix)]
    let tmp = tempfile::tempdir().unwrap();
    #[cfg(windows)]
    let tmp = tempfile::tempdir_in(std::env::var_os("LOCALAPPDATA").unwrap()).unwrap();
    let root = base(&tmp);
    permissions(&root, false);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let tls = std::sync::Arc::new(tls_fixture(&root));
    let (device, public) = wire::device_keypair();
    let token = wire::hex_sha(&rand::random::<[u8; 32]>());
    let id = "c".repeat(64);
    let private = |name: &str, bytes: &[u8]| {
        let path = root.join(name);
        fs::write(&path, bytes).unwrap();
        permissions(&path, false);
        path
    };
    let key = private("device", &device);
    let bearer = private("bearer", token.as_bytes());
    let seq = private("seq.txt", b"9");
    let lock = private("seq.lock", b"");
    let slot = private(".backup-slot-000.lock", b"");
    let payload = rand::random::<[u8; 32]>();
    let local = private(&format!("pending-afs-{id}.age"), &payload);
    let profile = serde_json::to_vec(&json!({"id":"daily","recipient":"age1abcdefghijklmnopqrstuvwxyz",
        "job":{"id":"daily","cell":"example.com","volume":"test",
            "auth":{"type":"existing_token"},"execution":{"type":"managed_agent","agent_id":"test-one"},
            "mode":{"kind":"full"}}})).unwrap();
    let job = private("daily.json", &profile);
    let cfg = private("config.json",&serde_json::to_vec(&json!({
        "agent_id":"test-one","user":"operator","server_url":format!("https://{}/",listener.local_addr().unwrap()),
        "signing_key":key.canonicalize().unwrap(),"token_file":bearer,"sequence_file":seq,
        "profiles_dir":root,"spool_dir":root
    })).unwrap());
    let run = || {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_multi-backup-agent"));
        cmd.args(["reconcile", "--config"])
            .arg(&cfg)
            .args(["--profile", "daily", "--backup-id", &id])
            .env("SSL_CERT_FILE", root.join("ca.pem"))
            .env_remove("SSL_CERT_DIR")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        cmd
    };
    // Interrupt a real paced client while its worker lease is held. Do not
    // rely on a sleeping process alone as proof that the read has started.
    let original_cfg = fs::read(&cfg).unwrap();
    let mut slow_cfg: serde_json::Value = serde_json::from_slice(&original_cfg).unwrap();
    slow_cfg["limits"] = json!({"max_concurrent_jobs":1,"max_transfer_bytes_per_sec":1024});
    fs::write(&cfg, serde_json::to_vec(&slow_cfg).unwrap()).unwrap();
    let slow = vec![17u8; 128 * 1024];
    fs::write(&local, &slow).unwrap();
    let mut child = run().spawn().unwrap();
    let deadline = Instant::now() + Duration::from_secs(15);
    std::thread::sleep(Duration::from_millis(200));
    loop {
        assert!(
            child.try_wait().unwrap().is_none(),
            "Agent quit before pacing"
        );
        if Instant::now() > deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!("Never observed the agent lease");
        }
        let probe = fs::File::open(&slot).unwrap();
        if let Err(error) = fs2::FileExt::try_lock_exclusive(&probe) {
            assert_eq!(
                error.raw_os_error(),
                fs2::lock_contended_error().raw_os_error()
            );
            break;
        }
        drop(probe);
        std::thread::sleep(Duration::from_millis(50));
    }
    std::thread::sleep(Duration::from_millis(150));
    child.kill().unwrap();
    let interrupted = child.wait_with_output().unwrap();
    assert!(!interrupted.status.success() && interrupted.stdout.is_empty());
    assert!(listener.accept().is_err());
    assert_eq!(fs::read(&local).unwrap(), slow);
    assert_eq!(fs::read(&seq).unwrap(), b"9");
    let probe = fs::File::open(&slot).unwrap();
    fs2::FileExt::try_lock_exclusive(&probe).unwrap();
    drop(probe);
    fs::write(&cfg, original_cfg).unwrap();
    fs::write(&local, payload).unwrap();

    let denied = || {
        let mut child = run().spawn().unwrap();
        let start = Instant::now();
        while child.try_wait().unwrap().is_none() {
            if listener.accept().is_ok() || start.elapsed() > Duration::from_secs(10) {
                let _ = child.kill();
                let _ = child.wait();
                panic!("Invalid local state must abort before connection");
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let out = child.wait_with_output().unwrap();
        assert!(!out.status.success() && out.stdout.is_empty());
        assert!(!String::from_utf8_lossy(&out.stderr).contains(&token));
        assert!(listener.accept().is_err());
        assert_eq!(fs::read(&local).unwrap(), payload);
    };
    for file in [&cfg, &job, &key, &bearer, &local] {
        permissions(file, true);
        denied();
        permissions(file, false);
        assert_eq!(fs::read(&seq).unwrap(), b"9");
    }
    #[cfg(windows)]
    {
        // An independent validated reader denies delete sharing, forcing
        // same-volume replacement to fail after staging and before signing.
        let blocker = copy::Pinned::input(&seq).unwrap();
        let names = || {
            fs::read_dir(&root)
                .unwrap()
                .map(|e| e.unwrap().file_name())
                .collect::<std::collections::BTreeSet<_>>()
        };
        let before = names();
        assert!(copy::reserve_sequence(&seq).is_err());
        assert_eq!(names(), before);
        blocker.check().unwrap();
        assert_eq!(fs::read(&seq).unwrap(), b"9");
        drop(blocker);
        for file in [&lock, &slot, &seq] {
            permissions(file, true);
            denied();
            permissions(file, false);
            assert_eq!(fs::read(&seq).unwrap(), b"9");
        }
        for file in [&slot, &lock] {
            let busy = fs::File::open(file).unwrap();
            fs2::FileExt::try_lock_exclusive(&busy).unwrap();
            denied();
            drop(busy);
            assert_eq!(fs::read(&seq).unwrap(), b"9");
        }
        let alias = root.join("other");
        fs::hard_link(&key, &alias).unwrap();
        denied();
        fs::remove_file(alias).unwrap();
        for bad in [
            "",
            "0",
            "01",
            "-1",
            "9\n",
            "18446744073709551615",
            "18446744073709551616",
        ] {
            fs::write(&seq, bad).unwrap();
            denied();
            assert_eq!(fs::read(&seq).unwrap(), bad.as_bytes());
        }
        fs::remove_file(&seq).unwrap();
        denied();
        assert!(!seq.exists());
        private("seq.txt", b"9");
    }
    assert!(slot.exists() && lock.exists());
    for sequence in [10, 11] {
        let mut child = run().spawn().unwrap();
        let start = Instant::now();
        let socket = loop {
            if let Ok((socket, _)) = listener.accept() {
                break socket;
            }
            if child.try_wait().unwrap().is_some() || start.elapsed() > Duration::from_secs(15) {
                let _ = child.kill();
                let output = child.wait_with_output().unwrap();
                assert!(!String::from_utf8_lossy(&output.stderr).contains(&token));
                panic!(
                    "No signed connection: {}",
                    String::from_utf8_lossy(&output.stderr)
                );
            }
            std::thread::sleep(Duration::from_millis(10));
        };
        socket.set_nonblocking(false).unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(15)))
            .unwrap();
        let mut peer =
            rustls::StreamOwned::new(rustls::ServerConnection::new(tls.clone()).unwrap(), socket);
        let mut request = Vec::new();
        while !request.ends_with(b"\r\n\r\n") {
            assert!(request.len() < 16384);
            let mut byte = [0];
            peer.read_exact(&mut byte).unwrap();
            request.push(byte[0]);
        }
        let request = String::from_utf8(request).unwrap();
        assert!(request.starts_with("POST /api/agents/reconcile HTTP/1.1\r\n"));
        let header = |name: &str| {
            request
                .lines()
                .filter_map(|s| s.split_once(':'))
                .find(|(k, _)| k.eq_ignore_ascii_case(name))
                .map(|(_, v)| v.trim())
        };
        assert!(header("authorization") == Some(format!("Bearer {token}").as_str()));
        assert!(header("transfer-encoding").is_none());
        assert_eq!(header("content-length").unwrap_or("0"), "0");
        let meta = b64.decode(header("x-mb-agent-metadata").unwrap()).unwrap();
        let proof: wire::AgentProof =
            serde_json::from_slice(&b64.decode(header("x-mb-agent-proof").unwrap()).unwrap())
                .unwrap();
        wire::verify(
            &public,
            &proof,
            "POST",
            copy::ROUTE,
            &meta,
            sequence - 1,
            wire::now(),
        )
        .unwrap();
        assert_eq!(proof.sequence, sequence);
        assert_eq!(proof.body_sha256, wire::hex_sha(b""));
        let query: copy::Query = serde_json::from_slice(&meta).unwrap();
        assert!(
            query.valid()
                && query.backup_id == id
                && query.profile_sha256 == wire::hex_sha(&profile)
                && query.ciphertext_sha256 == wire::hex_sha(&payload)
                && query.encrypted_bytes == 32
        );
        assert_eq!(fs::read_to_string(&seq).unwrap(), sequence.to_string());
        #[cfg(windows)]
        {
            assert!(fs::OpenOptions::new().write(true).open(&key).is_err());
            assert!(fs::OpenOptions::new().write(true).open(&local).is_err());
        }
        let mut response = serde_json::to_value(copy::Match::for_query(&proof)).unwrap();
        if sequence == 10 {
            response["sequence"] = json!(9);
        }
        let bytes = serde_json::to_vec(&response).unwrap();
        write!(peer,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",bytes.len()).unwrap();
        peer.write_all(&bytes).unwrap();
        peer.flush().unwrap();
        drop(peer);
        let result = child.wait_with_output().unwrap();
        if sequence == 10 {
            assert!(!result.status.success() && result.stdout.is_empty());
        } else {
            assert!(result.status.success(), "Exact match was refused");
            assert_eq!(
                serde_json::from_slice::<serde_json::Value>(&result.stdout).unwrap(),
                json!({"registered_copy_matches":true,"local_retained":true,"backup_id":id,"encrypted_bytes":32})
            );
        }
        assert_eq!(fs::read(&local).unwrap(), payload);
    }
}
