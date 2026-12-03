use multi_backup_core::dynamic_plugins::{self as dp,Approval,Manifest,Policy};
use ring::{rand::SystemRandom,signature::{Ed25519KeyPair,KeyPair}};
use sha2::{Digest,Sha256};
use std::{collections::{BTreeMap,BTreeSet},fs,path::{Path,PathBuf},process::Command};

fn private_write(path:&Path,bytes:&[u8]){
    fs::write(path,bytes).unwrap();
    #[cfg(unix)]{
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path,fs::Permissions::from_mode(0o600)).unwrap();
    }
}
fn fixture(root:&Path,abi:u32)->(Policy,PathBuf){
    named_fixture(root,abi,"external-ci-fixture",vec!["b-in".into()])
}
fn named_fixture(root:&Path,abi:u32,name:&str,roles:Vec<String>)->(Policy,PathBuf){
    let folder=root.join(name);fs::create_dir(&folder).unwrap();
    let source=root.parent().unwrap().join("fixture.rs");
    fs::write(&source,format!("#[no_mangle] pub extern \"C\" fn multi_backup_plugin_abi()->u32{{{abi}}}\n#[no_mangle] pub extern \"C\" fn multi_backup_plugin_probe()->i32{{0}}")).unwrap();
    // Real task ABI fixture. No network or provider data; deliberate signal
    // termination exercises parent-side crash reporting.
    {
        use std::io::Write;
        let mut f=fs::OpenOptions::new().append(true).open(&source).unwrap();
        f.write_all(br#"
#[no_mangle] pub unsafe extern "C" fn multi_backup_plugin_execute_v2(role:u32,p:*const u8,n:usize,out:*mut u8,cap:usize,out_len:*mut usize)->i32{
    if role!=1||p.is_null()||n>64{return 2;}
    let body=unsafe{std::slice::from_raw_parts(p,n)};
    #[cfg(target_os="linux")]
    if std::env::var_os("MB_INTERNAL_WORKER_DIAGNOSTICS_V1").is_some(){
        extern "C"{fn write(fd:i32,p:*const u8,n:usize)->isize;}
        let typed=[20u8,2,1,0,0,0,11,0xA7];
        let secret=b"synthetic-private-diagnostic-string";
        unsafe{write(198,typed.as_ptr(),typed.len());write(198,secret.as_ptr(),secret.len());}
    }
    #[cfg(target_os="linux")]
    if body==b"synthetic-crash"{
        extern "C"{fn raise(signal:i32)->i32;}
        unsafe{raise(9);}
        return 2;
    }
    #[cfg(target_os="linux")]
    {
        extern "C"{fn prctl(option:i32,...)->i32;}
        // PR_GET_NO_NEW_PRIVS=39, PR_GET_DUMPABLE=3
        if unsafe{prctl(39,0usize,0usize,0usize,0usize)}!=1||
           unsafe{prctl(3,0usize,0usize,0usize,0usize)}!=0{return 5;}
    }
    #[cfg(target_os="linux")]
    if body==b"synthetic-orphan"{
        extern "C"{fn fork()->i32;fn sleep(seconds:u32)->u32;fn _exit(status:i32)->!;}
        let pid=unsafe{fork()};
        if pid<0{return 6;}
        if pid==0{unsafe{sleep(30);_exit(0);}}
    }
    if body==b"ok"||body==b"{}"||body==b"synthetic-orphan"{
        let receipt=b"{\"success\":true}";
        if out.is_null()||out_len.is_null()||cap<receipt.len(){return 3;}
        unsafe{std::ptr::copy_nonoverlapping(receipt.as_ptr(),out,receipt.len());*out_len=receipt.len();}
        0
    }else if body==b"invalid-receipt"{
        if out.is_null()||out_len.is_null()||cap<2{return 3;}
        unsafe{*out=b'[';*out.add(1)=b']';*out_len=2;}
        0
    }else{3}
}
"#).unwrap();
    }
    let library=if cfg!(target_os="windows"){"plugin.dll"}else if cfg!(target_os="macos"){"plugin.dylib"}else{"plugin.so"};
    let binary=folder.join(library);
    assert!(Command::new("rustc").args(["--crate-type","cdylib","--edition","2021","-o"])
        .arg(&binary).arg(&source).status().unwrap().success());
    let bytes=fs::read(&binary).unwrap();private_write(&binary,&bytes);
    let pkcs8=Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
    let key=Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).unwrap();
    let sha256=hex::encode(Sha256::digest(&bytes));
    let signer=hex::encode(Sha256::digest(key.public_key().as_ref()));
    let m=Manifest{id:name.into(),version:"1.0.0".into(),abi:1,os:std::env::consts::OS.into(),
        arch:std::env::consts::ARCH.into(),library:library.into(),sha256:sha256.clone(),roles};
    let raw=serde_json::to_vec(&m).unwrap();
    private_write(&folder.join("manifest.json"),&raw);
    private_write(&folder.join("manifest.sig"),key.sign(&raw).as_ref());
    let policy=Policy{schema:1,keys:vec![hex::encode(key.public_key().as_ref())],
        approved:BTreeMap::from([(name.into(),Approval{version:m.version,sha256,signer,roles:m.roles})]),
        revoked_signers:BTreeSet::new(),revoked_digests:BTreeSet::new()};
    (policy,binary)
}
#[test]
fn signed_native_module_requires_local_approval_and_can_be_revoked_without_restart(){
    let temp=tempfile::tempdir().unwrap();
    let root=temp.path().join("modules");fs::create_dir(&root).unwrap();
    let (policy,binary)=fixture(&root,1);
    let host=Path::new(env!("CARGO_BIN_EXE_multi-backup-plugin-host"));
    let name="external-ci-fixture";
    let mut deny=policy.clone();deny.approved.clear();
    assert!(dp::verify(&root,name,&deny).is_err());
    let mut foreign=policy.clone();foreign.keys.clear();
    assert!(dp::verify(&root,name,&foreign).is_err());
    let mut rollback=policy.clone();rollback.approved.get_mut(name).unwrap().version="2.0.0".into();
    assert!(dp::verify(&root,name,&rollback).is_err());
    let mut role=policy.clone();role.approved.get_mut(name).unwrap().roles=vec!["r-out".into()];
    assert!(dp::verify(&root,name,&role).is_err());
    let verified=dp::verify(&root,name,&policy).unwrap();
    dp::probe(&verified,&policy,host).unwrap();
    let original=dp::scan(&root,&policy).unwrap();
    assert_eq!(original.modules.len(),1);
    let mut revoked=policy.clone();
    revoked.revoked_digests.insert(verified.installed().manifest.sha256.clone());
    assert!(dp::probe(&verified,&revoked,host).is_err());
    let after=dp::scan(&root,&revoked).unwrap();
    assert!(after.modules.is_empty());assert_eq!(after.rejected,1);
    assert!(dp::imbalanced(&BTreeMap::from([("a".into(),original),("b".into(),after)])));
    private_write(&binary,b"corrupt");
    assert!(dp::verify(&root,name,&policy).is_err());
    fs::remove_dir_all(root.join(name)).unwrap();
    assert!(dp::scan(&root,&policy).unwrap().modules.is_empty());
}
#[test]
fn authentic_library_with_wrong_exported_abi_is_rejected_by_host(){
    let temp=tempfile::tempdir().unwrap();
    let root=temp.path().join("modules");fs::create_dir(&root).unwrap();
    let (policy,_)=fixture(&root,2);
    let verified=dp::verify(&root,"external-ci-fixture",&policy).unwrap();
    assert!(dp::probe(&verified,&policy,Path::new(env!("CARGO_BIN_EXE_multi-backup-plugin-host"))).is_err());
}

#[test]
fn mixed_cpu_cluster_accepts_same_logical_release_but_warns_on_real_drift(){
    let temp=tempfile::tempdir().unwrap();
    let root=temp.path().join("modules");fs::create_dir(&root).unwrap();
    let (policy,_)=fixture(&root,1);
    let name="external-ci-fixture";
    let x86=dp::scan(&root,&policy).unwrap();
    let mut arm=x86.clone();
    let original=&x86.modules[name].manifest;
    let m=&mut arm.modules.get_mut(name).unwrap().manifest;
    m.arch=if original.arch=="x86_64"{"aarch64".into()}else{"x86_64".into()};
    m.sha256="a".repeat(64);
    assert!(!dp::imbalanced(&BTreeMap::from([("a".into(),x86.clone()),("b".into(),arm.clone())])));
    let mut drift=arm.clone();
    drift.modules.get_mut(name).unwrap().manifest.version="1.0.1".into();
    assert!(dp::imbalanced(&BTreeMap::from([("a".into(),x86.clone()),("b".into(),drift)])));
    let mut duplicate=arm.clone();
    duplicate.modules.get_mut(name).unwrap().manifest.sha256="b".repeat(64);
    assert!(dp::imbalanced(&BTreeMap::from([("a".into(),x86.clone()),("b".into(),arm),("c".into(),duplicate)])));
    let mut missing=x86.clone();
    missing.modules.clear();
    assert!(dp::imbalanced(&BTreeMap::from([("a".into(),x86),("b".into(),missing)])));
}

#[test]
fn live_registry_reloads_approval_without_restart_and_clears_failed_policy(){
    let temp=tempfile::tempdir().unwrap();
    let root=temp.path().join("modules");fs::create_dir(&root).unwrap();
    let policy_file=temp.path().join("policy.json");
    let (mut policy,_)=fixture(&root,1);
    private_write(&policy_file,&serde_json::to_vec(&policy).unwrap());
    let registry=dp::Registry::new(root,policy_file.clone()).unwrap();
    assert!(registry.snapshot().unwrap().modules.is_empty());
    assert_eq!(registry.rescan().unwrap().modules.len(),1);
    policy.approved.clear();
    private_write(&policy_file,&serde_json::to_vec(&policy).unwrap());
    assert!(registry.rescan().unwrap().modules.is_empty());
    assert_eq!(registry.snapshot().unwrap().rejected,1);
    private_write(&policy_file,b"invalid JSON");
    assert!(registry.rescan().is_err());
    assert!(registry.snapshot().unwrap().modules.is_empty());
}

#[cfg(target_os="linux")]
#[test]
fn signed_task_execution_requires_fresh_policy_and_exact_role(){
    use multi_backup_core::dynamic_task::Role;
    use std::time::Duration;
    let temp=tempfile::tempdir().unwrap();
    let root=temp.path().join("modules");fs::create_dir(&root).unwrap();
    let (policy,binary)=fixture(&root,1);
    let name="external-ci-fixture";
    let host=Path::new(env!("CARGO_BIN_EXE_multi-backup-plugin-host"));
    let policy_path=temp.path().join("policy.json");
    private_write(&policy_path,&serde_json::to_vec(&policy).unwrap());
    let run=|role,request:&[u8]|dp::execute_local(&root,&policy_path,name,role,host,request,Duration::from_secs(5));
    assert_eq!(run(Role::BackupInput,b"{}").unwrap(),serde_json::json!({"success":true}));
    assert!(run(Role::BackupInput,b"invalid-receipt").is_err());
    let start=std::time::Instant::now();
    assert!(run(Role::BackupInput,b"synthetic-orphan").is_err());
    assert!(start.elapsed()<Duration::from_secs(5));
    assert!(run(Role::RestoreOutput,b"{}").is_err());
    assert!(run(Role::BackupInput,b"bad").is_err());
    let mut revoked=policy.clone();
    revoked.revoked_digests.insert(policy.approved[name].sha256.clone());
    private_write(&policy_path,&serde_json::to_vec(&revoked).unwrap());
    assert!(run(Role::BackupInput,b"{}").is_err());
    private_write(&policy_path,&serde_json::to_vec(&policy).unwrap());
    private_write(&binary,b"corrupt");
    assert!(run(Role::BackupInput,b"{}").is_err());
}

#[cfg(target_os="linux")]
#[test]
fn signed_task_crash_and_role_denial_are_anonymous_and_recoverable(){
    use std::{io::Read,time::Duration,os::unix::fs::PermissionsExt};
    use multi_backup_core::{dynamic_task::Role,plugin_diagnostics::Session};
    let temp=tempfile::tempdir().unwrap();
    let root=temp.path().join("modules");fs::create_dir(&root).unwrap();
    let (policy,_)=fixture(&root,1);
    let policy_file=temp.path().join("policy.json");
    private_write(&policy_file,&serde_json::to_vec(&policy).unwrap());
    let host=Path::new(env!("CARGO_BIN_EXE_multi-backup-plugin-host"));
    let diag=temp.path().join("diagnostics");fs::create_dir(&diag).unwrap();
    fs::set_permissions(&diag,fs::Permissions::from_mode(0o700)).unwrap();
    let session=Session::start(true,&diag).unwrap().unwrap();
    let run=|role,request:&[u8]|dp::execute_local(&root,&policy_file,"external-ci-fixture",role,host,request,Duration::from_secs(5));
    session.scope(||{
        assert!(run(Role::BackupInput,b"ok").is_ok());
        assert!(run(Role::RestoreOutput,b"ok").is_err());
        assert!(run(Role::BackupInput,b"synthetic-crash").is_err());
    });
    session.finish(false);
    let bytes=session.export().unwrap();
    let mut archive=tar::Archive::new(flate2::read::GzDecoder::new(bytes.as_slice()));
    let mut journal=String::new();
    for item in archive.entries().unwrap(){
        let mut item=item.unwrap();
        if item.path().unwrap()==Path::new("events.jsonl"){item.read_to_string(&mut journal).unwrap();}
    }
    assert!(journal.contains("worker_crash")&&journal.contains("interrupted"));
    let rows:Vec<serde_json::Value>=journal.lines().map(|l|serde_json::from_str(l).unwrap()).collect();
    assert!(rows.iter().any(|r|r["origin"]=="worker"&&r["phase"]=="integrity"&&r["byte_count"]==512));
    assert!(rows.iter().any(|r|r["phase"]=="worker_telemetry"&&r["outcome"]=="interrupted"));
    assert!(!journal.contains("synthetic-private-diagnostic-string"));
    assert!(!journal.contains("synthetic-crash")&&!journal.contains("external-ci-fixture")&&!journal.contains(session.id()));
    let mut revoked=policy.clone();
    revoked.revoked_digests.insert(policy.approved["external-ci-fixture"].sha256.clone());
    private_write(&policy_file,&serde_json::to_vec(&revoked).unwrap());
    assert!(run(Role::BackupInput,b"ok").is_err());
}

#[test]
fn migrated_catalog_id_accepts_only_its_removed_roles_and_other_ids_remain_reserved(){
    let temp=tempfile::tempdir().unwrap();
    let root=temp.path().join("modules");fs::create_dir(&root).unwrap();
    let (policy,_)=named_fixture(&root,1,"mail-server",vec!["b-in".into(),"r-out".into()]);
    assert!(dp::verify(&root,"mail-server",&policy).is_ok());
    fs::remove_dir_all(root.join("mail-server")).unwrap();
    let (policy,_)=named_fixture(&root,1,"mail-server",vec!["b-out".into()]);
    assert!(dp::verify(&root,"mail-server",&policy).is_err());
    let (policy,_)=named_fixture(&root,1,"ssh",vec!["b-in".into()]);
    assert!(dp::verify(&root,"ssh",&policy).is_err());
}
