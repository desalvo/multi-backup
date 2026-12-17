//! Actual signed worker launch and environment isolation with an offline test
//! module, not an OpenAFS cell or provider qualification.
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
