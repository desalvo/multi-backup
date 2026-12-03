//! Genuine native cdylib test. No production key, path or credential.
#![cfg(target_os="linux")]
use multi_backup_core::dynamic_plugins::{self as dp,Approval,Manifest,Policy,lifecycle::Store,
    release_catalog::{Catalog,Release},restricted_worker};
use ring::{rand::SystemRandom,signature::{Ed25519KeyPair,KeyPair}};
use base64::{Engine,engine::general_purpose::STANDARD};
use sha2::{Digest,Sha256};
use std::{collections::{BTreeMap,BTreeSet},fs,path::Path,process::Command,os::unix::fs::PermissionsExt};
fn hash(data:&[u8])->String{hex::encode(Sha256::digest(data))}
fn private(path:&Path,bytes:&[u8]){
    fs::write(path,bytes).unwrap();fs::set_permissions(path,fs::Permissions::from_mode(0o600)).unwrap();
}
#[test]
#[ignore="requires explicit non-root Linux user namespace acceptance runner with bubblewrap"]
fn real_signed_task_has_no_host_files_or_network_namespace(){
    let root=tempfile::tempdir().unwrap();
    fs::set_permissions(root.path(),fs::Permissions::from_mode(0o700)).unwrap();
    let bundle=root.path().join("bundle");let state=root.path().join("store");
    for p in [&bundle,&state]{fs::create_dir(p).unwrap();fs::set_permissions(p,fs::Permissions::from_mode(0o700)).unwrap();}
    let sentinel=root.path().join("host-only");private(&sentinel,b"not accessible to plugin");
    let source=root.path().join("fixture.rs");
    // Fixture is a real library; failure if it can see host sentinel or /proc
    // or inherit environment, and return a bounded transformation otherwise.
    let code=format!(r#"
#[no_mangle] pub extern "C" fn multi_backup_plugin_abi()->u32{{1}}
#[no_mangle] pub extern "C" fn multi_backup_plugin_probe()->i32{{0}}
#[no_mangle] pub unsafe extern "C" fn multi_backup_plugin_task_v1(role:u32,input:*const u8,n:usize,out:*mut u8,cap:usize,len:*mut usize)->i32{{
    if role!=1||n>cap||std::path::Path::new({:?}).exists()||std::path::Path::new("/proc/self").exists()||
        std::env::var("MB_TEST_SECRET").is_ok()||std::net::TcpStream::connect_timeout(&"192.0.2.1:80".parse().unwrap(),std::time::Duration::from_millis(100)).is_ok(){{return 3}}
    for i in 0..n{{*out.add(i)=(*input.add(i)).to_ascii_uppercase();}}
    *len=n;0
}}
"#,sentinel.to_str().unwrap());
    fs::write(&source,code).unwrap();
    let binary=root.path().join("plugin.so");
    assert!(Command::new("rustc").args(["--crate-type","cdylib","--edition","2021","-o"]).arg(&binary).arg(&source).status().unwrap().success());
    let bytes=fs::read(&binary).unwrap();
    let key=Ed25519KeyPair::from_pkcs8(Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap().as_ref()).unwrap();
    let signer=hash(key.public_key().as_ref());let roles=vec!["b-in".to_owned()];
    let m=Manifest{id:"restricted-ci-fixture".into(),version:"0.1.1".into(),abi:dp::ABI,
        os:"linux".into(),arch:std::env::consts::ARCH.into(),library:"plugin.so".into(),sha256:hash(&bytes),roles:roles.clone()};
    let raw=serde_json::to_vec(&m).unwrap();
    let p=serde_json::to_vec(&serde_json::json!({"schema":1,"manifest":STANDARD.encode(&raw),
        "signature":STANDARD.encode(key.sign(&raw).as_ref()),"library":STANDARD.encode(&bytes)})).unwrap();
    let release=Release{id:m.id.clone(),version:m.version.clone(),abi:m.abi,core_min:"0.1.0".into(),
        core_max_exclusive:"0.2.0".into(),os:m.os,arch:m.arch,sha256:m.sha256.clone(),signer:signer.clone(),
        roles:roles.clone(),package_sha256:hash(&p),package_bytes:p.len() as u64,channel:"stable".into()};
    private(&bundle.join(format!("mbp-{}.json",release.package_sha256)),&p);
    let payload=serde_json::to_string(&Catalog{schema:1,sequence:1,issued_at:100,expires_at:200,releases:vec![release.clone()]}).unwrap();
    private(&bundle.join("catalog.json"),&serde_json::to_vec(&serde_json::json!({
        "signature":hex::encode(key.sign(payload.as_bytes()).as_ref()),"payload":payload})).unwrap());
    let policy_path=root.path().join("policy.json");
    let mut policy=Policy{schema:1,keys:vec![hex::encode(key.public_key().as_ref())],
        approved:BTreeMap::from([(m.id.clone(),Approval{version:m.version,sha256:m.sha256,signer,roles})]),
        revoked_signers:BTreeSet::new(),revoked_digests:BTreeSet::new()};
    private(&policy_path,&serde_json::to_vec(&policy).unwrap());
    let store=Store::new(state,policy_path.clone()).unwrap();
    assert_eq!(store.bootstrap(&bundle,"stable",150).unwrap(),1);
    let lease=store.admit(&m.id,"b-in","stable").unwrap();
    let host=Path::new(env!("CARGO_BIN_EXE_multi-backup-plugin-host"));
    assert_eq!(restricted_worker::run(&lease,host,b"encrypted-data-fixture").unwrap(),b"ENCRYPTED-DATA-FIXTURE");
    assert!(restricted_worker::run(&lease,host,&vec![0;restricted_worker::MAX_TASK_BYTES+1]).is_err());
    policy.revoked_digests.insert(release.package_sha256);
    private(&policy_path,&serde_json::to_vec(&policy).unwrap());
    assert!(restricted_worker::run(&lease,host,b"must not run").is_err());
}
