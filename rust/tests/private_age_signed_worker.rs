//! Signed worker isolation, real AFS package lifecycle and agent admission.
//! Live reads require the separate, explicitly selected disposable cell test.
#![cfg(target_os = "linux")]
use multi_backup_core::{dynamic_plugins as dp, dynamic_task::Role};
use ring::{rand::SystemRandom, signature::{Ed25519KeyPair, KeyPair}};
use sha2::{Digest, Sha256};
use std::{fs, path::Path, process::Command, time::Duration};
use std::os::unix::fs::PermissionsExt;
use serde_json::{json, Value};

fn owner_write(p:&Path, data:&[u8]) {
    fs::write(p,data).unwrap();
    fs::set_permissions(p,fs::Permissions::from_mode(0o600)).unwrap();
}

#[test]
fn signed_pinned_candidate_enforces_exact_private_age_policy() {
    if std::env::var("MULTI_BACKUP_TEST_PRIVATE_AGE").as_deref()!=Ok("installed") {return;}
    assert_eq!(std::env::var("MULTI_BACKUP_AGE_MODE").as_deref(),Ok("private-linux"));
    let temp=tempfile::tempdir().unwrap();
    let root=temp.path().join("modules");
    let folder=root.join("afs");
    fs::create_dir_all(&folder).unwrap();
    fs::set_permissions(&root,fs::Permissions::from_mode(0o700)).unwrap();
    fs::set_permissions(&folder,fs::Permissions::from_mode(0o700)).unwrap();
    let library=folder.join("plugin.so");
    let source=temp.path().join("fixture.rs");
    // This tiny fixture proves actual ABI worker launch and only the fixed
    // nonsecret policy survives env_clear. No provider or credentials.
    fs::write(&source,br#"
#[no_mangle] pub extern "C" fn multi_backup_plugin_abi()->u32{1}
#[no_mangle] pub extern "C" fn multi_backup_plugin_probe()->i32{0}
#[no_mangle] pub unsafe extern "C" fn multi_backup_plugin_execute_v2(role:u32,p:*const u8,n:usize,out:*mut u8,cap:usize,out_len:*mut usize)->i32{
    if role!=1||p.is_null()||n>128||out.is_null()||out_len.is_null(){return 2;}
    if std::env::var("MULTI_BACKUP_AGE_MODE").as_deref()!=Ok("private-linux")||
       std::env::var("PATH").as_deref()!=Ok("/usr/sbin:/usr/bin:/sbin:/bin")||
       std::env::var_os("MB_AGE_PATH_TRAP").is_some()||
       std::env::var_os("MULTI_BACKUP_TEST_PRIVATE_AGE").is_some(){return 3;}
    let body=unsafe{std::slice::from_raw_parts(p,n)};
    if body!=b"{\"operation\":\"afs-agent-dump-v1\"}"{return 4;}
    let receipt=b"{\"private_policy_forwarded\":true}";
    if cap<receipt.len(){return 5;}
    unsafe{std::ptr::copy_nonoverlapping(receipt.as_ptr(),out,receipt.len());*out_len=receipt.len();}
    0
}
"#).unwrap();
    assert!(Command::new("rustc").args(["--crate-type","cdylib","--edition","2021","-o"])
        .arg(&library).arg(&source).status().unwrap().success());
    let bytes=fs::read(&library).unwrap();
    owner_write(&library,&bytes);
    let digest=hex::encode(Sha256::digest(&bytes));
    let pkcs8=Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
    let key=Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).unwrap();
    let signer=hex::encode(Sha256::digest(key.public_key().as_ref()));
    let mut manifest=json!({"id":"afs","version":"1.0.570","abi":1,"os":"linux",
        "arch":std::env::consts::ARCH,"library":"plugin.so","sha256":digest,
        "roles":["b-in"],"private_age":dp::PRIVATE_AGE_AFS_CANDIDATE});
    let sign=|value:&Value|{
        let raw=serde_json::to_vec(value).unwrap();
        owner_write(&folder.join("manifest.json"),&raw);
        owner_write(&folder.join("manifest.sig"),key.sign(&raw).as_ref());
    };
    let policy_path=temp.path().join("policy.json");
    let mut policy=json!({"schema":1,"keys":[hex::encode(key.public_key().as_ref())],
        "approved":{"afs":{"version":"1.0.570","sha256":digest,"signer":signer,
            "roles":["b-in",dp::PRIVATE_AGE_AFS_CANDIDATE]}},"revoked_signers":[],"revoked_digests":[]});
    let save=|value:&Value|owner_write(&policy_path,&serde_json::to_vec(value).unwrap());
    let host=Path::new(env!("CARGO_BIN_EXE_multi-backup-plugin-host"));
    let request=br#"{"operation":"afs-agent-dump-v1"}"#;
    let task=|role,body:&[u8],hash:&str|dp::execute_local_pinned(&root,&policy_path,"afs",role,host,body,Duration::from_secs(15),hash);
    sign(&manifest);save(&policy);
    assert!(dp::execute_local(&root,&policy_path,"afs",Role::BackupInput,host,request,Duration::from_secs(15)).is_err());
    assert!(task(Role::RestoreInput,request,&digest).is_err());
    assert!(task(Role::BackupInput,b"{}",&digest).is_err());
    assert!(task(Role::BackupInput,request,&"0".repeat(64)).is_err());

    // The exact signed bytes must include the capability; local approval is
    // not an override for a legacy or partially upgraded module.
    let signed=manifest.clone();
    manifest.as_object_mut().unwrap().remove("private_age");
    sign(&manifest);
    assert!(task(Role::BackupInput,request,&digest).unwrap_err().to_string().contains("signed private age capability"));
    sign(&signed);
    policy["approved"]["afs"]["roles"]=json!(["b-in"]);
    save(&policy);
    assert!(task(Role::BackupInput,request,&digest).unwrap_err().to_string().contains("signed private age capability"));
    policy["approved"]["afs"]["roles"]=json!(["b-in",dp::PRIVATE_AGE_AFS_CANDIDATE]);save(&policy);
    let mut wrong=signed.clone();wrong["private_age"]=json!("unknown");
    sign(&wrong);
    assert!(task(Role::BackupInput,request,&digest).is_err());
    sign(&signed);
    // Changing signed JSON without resigning must be rejected.
    owner_write(&folder.join("manifest.json"),&serde_json::to_vec(&manifest).unwrap());
    assert!(task(Role::BackupInput,request,&digest).is_err());
    sign(&signed);
    assert_eq!(task(Role::BackupInput,request,&digest).unwrap(),json!({"private_policy_forwarded":true}));
    policy["revoked_digests"]=json!([digest]);save(&policy);
    assert!(task(Role::BackupInput,request,&digest).is_err());
    println!("PRIVATE_AGE_SIGNED_WORKER=PASS_EXACT_PIN_AND_ISOLATION");
}

/// Real exact-source AFS cdylib install, signature preservation, ABI probe,
/// denied malformed operation, revocation and removal. No cell or credentials.
#[test]
fn signed_real_afs_package_preserves_private_capability() {
    let Ok(path) = std::env::var("MULTI_BACKUP_TEST_REAL_AFS_LIB") else { return; };
    real_afs_package(&path, None);
}

#[test]
#[ignore = "owner-reviewed disposable OpenAFS cell with dedicated PAG only"]
fn private_agent_disposable_cell() {
    assert_eq!(std::env::var("RUNNER_ENVIRONMENT").as_deref(), Ok("self-hosted"));
    assert_eq!(std::env::var("GITHUB_ACTOR").as_deref(), Ok("desalvo"));
    assert_eq!(std::env::var("GITHUB_REPOSITORY").as_deref(), Ok("desalvo/multi-backup"));
    assert_eq!(std::env::var("MB_AFS_PRIVATE_AGENT").as_deref(), Ok("true"));
    let mount = std::env::var("MB_AFS_PRIVATE_MOUNT").unwrap();
    let lib = std::env::var("MULTI_BACKUP_TEST_REAL_AFS_LIB").unwrap();
    real_afs_package(&lib, Some(Path::new(&mount)));
    println!("PRIVATE_AGE_AFS_FIELD=PASS_AUTHENTICATED_AGENT_DUMP");
}

fn real_afs_package(path: &str, mount: Option<&Path>) {
    assert_eq!(std::env::var("MULTI_BACKUP_TEST_PRIVATE_AGE").as_deref(), Ok("installed"));
    assert_eq!(std::env::var("MULTI_BACKUP_AGE_MODE").as_deref(), Ok("private-linux"));
    let bytes = fs::read(path).unwrap();
    let digest = hex::encode(Sha256::digest(&bytes));
    let temp = tempfile::tempdir().unwrap();
    let base = temp.path().canonicalize().unwrap();
    let root = base.join("installed");
    let source = base.join("source");
    let folder = source.join("afs");
    for dir in [&root, &source, &folder] {
        fs::create_dir(dir).unwrap();
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700)).unwrap();
    }
    owner_write(&folder.join("plugin.so"), &bytes);
    let pkcs8 = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
    let key = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).unwrap();
    let signer = hex::encode(Sha256::digest(key.public_key().as_ref()));
    let manifest = serde_json::to_vec(&json!({
        "id":"afs","version":"1.0.571","abi":1,"os":"linux",
        "arch":std::env::consts::ARCH,"library":"plugin.so","sha256":digest,
        "roles":["b-in"],"private_age":dp::PRIVATE_AGE_AFS_CANDIDATE
    })).unwrap();
    let sig = key.sign(&manifest);
    owner_write(&folder.join("manifest.json"), &manifest);
    owner_write(&folder.join("manifest.sig"), sig.as_ref());
    let policy_path = base.join("policy.json");
    let mut policy = json!({"schema":1,"keys":[hex::encode(key.public_key().as_ref())],
        "approved":{"afs":{"version":"1.0.571","sha256":digest,"signer":signer,
            "roles":["b-in",dp::PRIVATE_AGE_AFS_CANDIDATE]}},"revoked_signers":[],"revoked_digests":[]});
    let policy_bytes = serde_json::to_vec(&policy).unwrap();
    owner_write(&policy_path, &policy_bytes);
    let host = Path::new(env!("CARGO_BIN_EXE_multi-backup-plugin-host"));
    let install = format!("INSTALL:afs:{digest}");
    let change = dp::lifecycle::install(&root, &policy_path, &source, host, "afs", &digest, None, &install).unwrap();
    assert_eq!(change.new_digest.as_deref(), Some(digest.as_str()));
    assert!(change.requires_rescan);
    let installed = root.join("afs");
    assert_eq!(fs::read(installed.join("manifest.json")).unwrap(), manifest);
    assert_eq!(fs::read(installed.join("manifest.sig")).unwrap().as_slice(), sig.as_ref());
    assert_eq!(fs::read(installed.join("plugin.so")).unwrap(), bytes);
    assert_eq!(fs::read(&policy_path).unwrap(), policy_bytes);
    let p = dp::Policy::load(&policy_path).unwrap();
    let verified = dp::verify(&root, "afs", &p).unwrap();
    dp::probe(&verified, &p, host).unwrap();

    // With the exact authenticated module admitted this incomplete request
    // must reach the real ABI worker and fail deserialization, not access AFS.
    let task = || dp::execute_local_pinned(&root, &policy_path, "afs", Role::BackupInput,
        host, br#"{"operation":"afs-agent-dump-v1"}"#, Duration::from_secs(15), &digest);
    assert_eq!(task().unwrap_err().to_string(), "Dynamic plugin task failed or interrupted");
    agent_checks(&base, &root, &policy_path, host, &digest, mount);
    let remove = format!("REMOVE:afs:{digest}");
    assert!(dp::lifecycle::remove(&root, &policy_path, "afs", &digest, &remove).is_err());
    assert!(installed.is_dir());
    policy["revoked_digests"] = json!([digest]);
    let revoked = serde_json::to_vec(&policy).unwrap();
    owner_write(&policy_path, &revoked);
    assert!(task().is_err());
    let change = dp::lifecycle::remove(&root, &policy_path, "afs", &digest, &remove).unwrap();
    assert_eq!(change.old_digest.as_deref(), Some(digest.as_str()));
    assert!(!installed.exists());
    assert!(folder.is_dir());
    assert_eq!(fs::read(&policy_path).unwrap(), revoked);
    if mount.is_none() {
        println!("PRIVATE_AGE_REAL_AFS_PACKAGE=PASS_SIGNED_LIFECYCLE_OFFLINE");
    }
}

fn agent_checks(base: &Path, root: &Path, policy: &Path, host: &Path, digest: &str,
                field_mount: Option<&Path>) {
    use multi_backup_core::{age_format, age_runtime::{self, AgeTool}, protected_config};
    use std::{io::Read, process::Stdio};
    let config = base.join("agent.json");
    let provision = base.join("provision.json");
    let profiles = base.join("signed-profiles");
    let spool = base.join("encrypted-spool");
    fs::create_dir(&profiles).unwrap();
    fs::set_permissions(&profiles, fs::Permissions::from_mode(0o700)).unwrap();
    let agent = |verb: &str| {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_multi-backup-agent"));
        cmd.env_clear().env("PATH", "/usr/bin:/bin").env("LC_ALL", "C")
            .env("MULTI_BACKUP_AGE_MODE", "private-linux")
            .env("MULTI_BACKUP_AFS_AGENT_SIGNED_CONFIG", &provision)
            .arg(verb).arg("--config").arg(&config);
        cmd
    };
    fs::set_permissions(base, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(agent("init").args(["--id","lab-agent","--user","operator",
        "--server","https://backup.example.org/"]).output().unwrap().status.success());
    let identity = base.join("lab.key");
    let generate = |path: &Path| {
        let status = age_runtime::command(AgeTool::Keygen).unwrap().arg("-o").arg(path)
            .stdout(Stdio::null()).stderr(Stdio::null()).status().unwrap();
        assert!(status.success());
    };
    generate(&identity);
    let derived = age_runtime::command(AgeTool::Keygen).unwrap().arg("-y").arg(&identity).output().unwrap();
    assert!(derived.status.success());
    let recipient = String::from_utf8(derived.stdout).unwrap().trim().to_owned();
    assert!(age_format::is_hybrid_recipient(&recipient));

    // The automatic case stops at an intentionally invalid mount profile.
    // Only the explicitly selected field test can supply actual mount evidence.
    let denied = base.join("unprovisioned.json");
    owner_write(&denied, b"{}");
    let mount = field_mount.unwrap_or(&denied);
    let evidence: Value = if field_mount.is_some() {
        let raw = protected_config::read_owner_only(mount, 16_384).unwrap();
        let data: Value = serde_json::from_slice(&raw).unwrap();
        assert_eq!(data["cell"], "example.com");
        assert_eq!(data["access"], "backup-read");
        assert!(data["volume_id"].as_u64().is_some_and(|id| id > 0));
        data
    } else {
        json!({"cell":"example.com","volume":"unprovisioned"})
    };
    let job = json!({"id":"read-lab","cell":evidence["cell"],"volume":evidence["volume"],
        "auth":{"type":"existing_token"},"execution":{"type":"managed_agent","agent_id":"lab-agent"},
        "mode":{"kind":"full"}});
    let raw = serde_json::to_vec(&json!({"id":"read-lab","recipient":recipient,
        "job":job,"enable_push":false})).unwrap();
    let profile = base.join("profiles/read-lab.json");
    owner_write(&profile, &raw);
    let pinned = hex::encode(Sha256::digest(&raw));
    let preview = agent("preview").args(["--profile","read-lab"]).output().unwrap();
    assert!(preview.status.success());
    let receipt: Value = serde_json::from_slice(&preview.stdout).unwrap();
    assert_eq!(receipt["profile_sha256"], pinned);
    let provision_for = |sha: &str| {
        owner_write(&provision, &serde_json::to_vec(&json!({"module_root":root,"policy":policy,
            "host":host,"module_digest":sha,"profiles_dir":profiles,"timeout_seconds":1200})).unwrap());
    };
    let local = json!({"provider":"afs","access":"agent-volume-backup-read",
        "mount_profile":mount,"agent_id":"lab-agent","job":job,"spool":spool,
        "recipient":recipient,"max_bytes":34359738368_u64,"limits":{}});
    owner_write(&profiles.join("read-lab.json"), &serde_json::to_vec(&local).unwrap());
    let run = || agent("run").args(["--profile","read-lab","--json","true"]).output().unwrap();
    let sealed = || fs::read_dir(&spool).unwrap().map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "age")).collect::<Vec<_>>();
    provision_for(&"0".repeat(64));
    let rejected = run();
    assert!(!rejected.status.success());
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("differs from pinned task digest"));
    assert!(sealed().is_empty());
    provision_for(digest);
    let result = run();
    if field_mount.is_none() {
        assert!(!result.status.success());
        assert!(String::from_utf8_lossy(&result.stderr).contains("Dynamic plugin task failed or interrupted"));
        assert!(sealed().is_empty());
        println!("PRIVATE_AGE_AGENT=PASS_EXACT_PROFILE_AND_OFFLINE_DENIAL");
        return;
    }
    assert!(result.status.success(), "signed agent field dump failed");
    let summary: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(summary["profile_sha256"], pinned);
    assert_eq!(summary["volume_id"], evidence["volume_id"]);
    assert_eq!(summary["encrypted"], true);
    assert_eq!(summary["uploaded"], false);
    let expected = summary["plaintext_bytes"].as_u64().unwrap();
    assert!((1..=34_359_738_368).contains(&expected));
    let files = sealed();
    assert_eq!(files.len(), 1);
    let path = &files[0];
    assert_eq!(summary["ciphertext_bytes"], fs::metadata(path).unwrap().len());
    // Authenticate the full stream without leaving a plaintext volume on disk.
    let mut child = age_runtime::command(AgeTool::Encrypt).unwrap().args(["-d","-i"]).arg(&identity)
        .arg(path).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap();
    let copied = std::io::copy(&mut child.stdout.take().unwrap().take(expected + 1), &mut std::io::sink());
    let success = child.wait().unwrap().success();
    assert!(success);
    assert_eq!(copied.unwrap(), expected);
    let wrong = base.join("wrong.key");
    generate(&wrong);
    assert!(!age_runtime::command(AgeTool::Encrypt).unwrap().args(["-d","-i"]).arg(&wrong)
        .arg(path).stdout(Stdio::null()).stderr(Stdio::null()).status().unwrap().success());
}
