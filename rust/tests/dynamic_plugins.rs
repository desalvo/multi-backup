use multi_backup_core::dynamic_plugins::{self as dp,Approval,Manifest,Policy};
use ring::{rand::SystemRandom,signature::{Ed25519KeyPair,KeyPair}};
use sha2::{Digest,Sha256};
use std::{collections::{BTreeMap,BTreeSet},fs,path::{Path,PathBuf},process::Command};

// The Linux broker requires EOF at worker exit, before signalling the group.
// A sibling test forking rustc or a probe can hold a CLOEXEC pipe writer or
// package lock until exec. Keep those fixtures parallel with each other, but
// give the three worker tests exclusive access to this process's fd table.
// No changes to the production broker, timeouts, or authorization decisions.
#[cfg(target_os="linux")]
static FIXTURE_PROCESSES: std::sync::RwLock<()> = std::sync::RwLock::new(());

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
    versioned_fixture(root,abi,name,roles,1)
}
fn versioned_fixture(root:&Path,abi:u32,name:&str,roles:Vec<String>,revision:u32)->(Policy,PathBuf){
    let folder=root.join(name);fs::create_dir(&folder).unwrap();
    let source=root.parent().unwrap().join("fixture.rs");
    fs::write(&source,format!("#[no_mangle] pub extern \"C\" fn multi_backup_plugin_abi()->u32{{{abi}}}\n#[no_mangle] pub extern \"C\" fn multi_backup_plugin_probe()->i32{{0}}\n#[no_mangle] pub extern \"C\" fn fixture_revision()->u32{{{revision}}}")).unwrap();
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
        extern "C"{fn write(fd:i32,p:*const std::ffi::c_void,n:usize)->isize;}
        let typed=[20u8,2,1,0,0,0,11,0xA7];
        let secret=b"synthetic-private-diagnostic-string";
        unsafe{write(198,typed.as_ptr().cast(),typed.len());write(198,secret.as_ptr().cast(),secret.len());}
    }
    #[cfg(target_os="linux")]
    if body==b"{\"case\":\"synthetic-crash\"}"{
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
    if body==b"{\"case\":\"synthetic-orphan\"}"{
        extern "C"{fn fork()->i32;fn sleep(seconds:u32)->u32;fn _exit(status:i32)->!;}
        let pid=unsafe{fork()};
        if pid<0{return 6;}
        if pid==0{unsafe{sleep(30);_exit(0);}}
    }
    if body==b"{}"||body==b"{\"case\":\"synthetic-orphan\"}"{
        let receipt=b"{\"success\":true}";
        if out.is_null()||out_len.is_null()||cap<receipt.len(){return 3;}
        unsafe{std::ptr::copy_nonoverlapping(receipt.as_ptr(),out,receipt.len());*out_len=receipt.len();}
        0
    }else if body==b"{\"case\":\"invalid-receipt\"}"{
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
    let m=Manifest{id:name.into(),version:format!("1.0.{revision}"),abi:1,os:std::env::consts::OS.into(),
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
    #[cfg(target_os="linux")]
    let _fixture = FIXTURE_PROCESSES.read().unwrap();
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
    #[cfg(target_os="linux")]
    let _fixture = FIXTURE_PROCESSES.read().unwrap();
    let temp=tempfile::tempdir().unwrap();
    let root=temp.path().join("modules");fs::create_dir(&root).unwrap();
    let (policy,_)=fixture(&root,2);
    let verified=dp::verify(&root,"external-ci-fixture",&policy).unwrap();
    assert!(dp::probe(&verified,&policy,Path::new(env!("CARGO_BIN_EXE_multi-backup-plugin-host"))).is_err());
}

#[test]
fn mixed_cpu_cluster_accepts_same_logical_release_but_warns_on_real_drift(){
    #[cfg(target_os="linux")]
    let _fixture = FIXTURE_PROCESSES.read().unwrap();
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
    // The fixture starts at 1.0.1; use a genuinely different release.
    drift.modules.get_mut(name).unwrap().manifest.version="2.0.0".into();
    assert_ne!(drift.modules[name].manifest.version,x86.modules[name].manifest.version);
    assert!(dp::imbalanced(&BTreeMap::from([("a".into(),x86.clone()),("b".into(),drift)])));
    let mut duplicate=arm.clone();
    duplicate.modules.get_mut(name).unwrap().manifest.sha256="b".repeat(64);
    assert!(dp::imbalanced(&BTreeMap::from([("a".into(),x86.clone()),("b".into(),arm),("c".into(),duplicate)])));
    let mut signer_drift=x86.clone();
    signer_drift.modules.get_mut(name).unwrap().signer="c".repeat(64);
    assert!(dp::imbalanced(&BTreeMap::from([("a".into(),x86.clone()),("b".into(),signer_drift)])));
    let mut role_drift=x86.clone();
    role_drift.modules.get_mut(name).unwrap().manifest.roles=vec!["r-out".into()];
    assert!(dp::imbalanced(&BTreeMap::from([("a".into(),x86.clone()),("b".into(),role_drift)])));
    let mut rejected=x86.clone();
    rejected.rejected=1;
    assert!(dp::imbalanced(&BTreeMap::from([("a".into(),x86.clone()),("b".into(),rejected)])));
    let mut missing=x86.clone();
    missing.modules.clear();
    assert!(dp::imbalanced(&BTreeMap::from([("a".into(),x86),("b".into(),missing)])));
}

#[test]
fn live_registry_reloads_approval_without_restart_and_clears_failed_policy(){
    #[cfg(target_os="linux")]
    let _fixture = FIXTURE_PROCESSES.read().unwrap();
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
    let _worker = FIXTURE_PROCESSES.write().unwrap();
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
    let pinned=|digest:&str|dp::execute_local_pinned(&root,&policy_path,name,Role::BackupInput,host,b"{}",Duration::from_secs(5),digest);
    assert!(pinned(&"0".repeat(64)).is_err());
    assert!(pinned("invalid").is_err());
    assert_eq!(pinned(&policy.approved[name].sha256).unwrap(),serde_json::json!({"success":true}));
    assert!(run(Role::BackupInput,b"{\"case\":\"invalid-receipt\"}").is_err());
    let start=std::time::Instant::now();
    let orphan = run(Role::BackupInput,br#"{"case":"synthetic-orphan"}"#).unwrap_err();
    assert!(orphan.to_string().contains("open receipt channel"), "unexpected failure: {orphan}");
    assert!(start.elapsed()<Duration::from_secs(5));
    // A genuine leak must be refused, then a different clean worker must succeed.
    assert_eq!(run(Role::BackupInput,b"{}").unwrap(),serde_json::json!({"success":true}));
    assert!(run(Role::RestoreOutput,b"{}").is_err());
    assert!(run(Role::BackupInput,b"bad").is_err());
    assert!(run(Role::BackupInput,b"{\"case\":\"bad\"}").is_err());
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
    let _worker = FIXTURE_PROCESSES.write().unwrap();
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
        assert!(run(Role::BackupInput,b"{}").is_ok());
        assert!(run(Role::RestoreOutput,b"{}").is_err());
        assert!(run(Role::BackupInput,b"{\"case\":\"synthetic-crash\"}").is_err());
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
    assert!(run(Role::BackupInput,b"{}").is_err());
}

#[test]
fn migrated_catalog_id_accepts_only_its_removed_roles_and_other_ids_remain_reserved(){
    #[cfg(target_os="linux")]
    let _fixture = FIXTURE_PROCESSES.read().unwrap();
    let temp=tempfile::tempdir().unwrap();
    let root=temp.path().join("modules");fs::create_dir(&root).unwrap();
    let (policy,_)=named_fixture(&root,1,"mail-server",vec!["b-in".into(),"r-out".into()]);
    assert!(dp::verify(&root,"mail-server",&policy).is_ok());
    fs::remove_dir_all(root.join("mail-server")).unwrap();
    let (policy,_)=named_fixture(&root,1,"mail-server",vec!["b-out".into()]);
    assert!(dp::verify(&root,"mail-server",&policy).is_err());
    for name in ["postgresql","mysql","oracle"]{
        let (policy,_)=named_fixture(&root,1,name,vec!["b-in".into(),"r-out".into()]);
        assert!(dp::verify(&root,name,&policy).is_ok());
        fs::remove_dir_all(root.join(name)).unwrap();
        let (policy,_)=named_fixture(&root,1,name,vec!["b-out".into()]);
        assert!(dp::verify(&root,name,&policy).is_err());
    }
    let (policy,_)=named_fixture(&root,1,"afs",vec!["b-out".into()]);
    assert!(dp::verify(&root,"afs",&policy).is_err());
}

#[cfg(target_os="linux")]
#[test]
fn signed_lifecycle_is_atomic_exact_and_separate_from_policy(){
    let _worker = FIXTURE_PROCESSES.write().unwrap();
    use std::os::unix::fs::PermissionsExt;
    let temp=tempfile::tempdir().unwrap();
    let root=temp.path().join("installed");let source=temp.path().join("incoming");
    for p in [&root,&source]{fs::create_dir(p).unwrap();fs::set_permissions(p,fs::Permissions::from_mode(0o700)).unwrap();}
    let name="external-ci-fixture";
    let host=Path::new(env!("CARGO_BIN_EXE_multi-backup-plugin-host"));
    let (old_policy,old_binary)=fixture(&source,1);
    let old=old_policy.approved[name].sha256.clone();
    let policy_file=temp.path().join("policy.json");
    private_write(&policy_file,&serde_json::to_vec(&old_policy).unwrap());
    let policy_bytes=fs::read(&policy_file).unwrap();
    assert!(dp::lifecycle::install(&root,&policy_file,&source,host,name,&old,None,"wrong").is_err());
    let confirm=format!("INSTALL:{name}:{old}");
    dp::lifecycle::install(&root,&policy_file,&source,host,name,&old,None,&confirm).unwrap();
    assert_eq!(fs::read(&policy_file).unwrap(),policy_bytes);
    assert_eq!(dp::scan(&root,&old_policy).unwrap().modules.len(),1);
    assert_eq!(dp::scan(&root,&old_policy).unwrap().rejected,0);
    assert!(dp::lifecycle::install(&root,&policy_file,&source,host,name,&old,None,&confirm).is_err());
    assert!(dp::lifecycle::remove(&root,&policy_file,name,&old,&format!("REMOVE:{name}:{old}")).is_err());
    // Tampered source cannot replace an already installed valid package.
    private_write(&old_binary,b"tamper");
    assert!(dp::lifecycle::install(&root,&policy_file,&source,host,name,&old,None,&confirm).is_err());
    fs::remove_dir_all(source.join(name)).unwrap();
    let (bad_policy,_)=fixture(&source,2);
    let bad=bad_policy.approved[name].sha256.clone();
    private_write(&policy_file,&serde_json::to_vec(&bad_policy).unwrap());
    assert!(dp::lifecycle::install(&root,&policy_file,&source,host,name,&bad,Some(&old),&format!("UPDATE:{name}:{old}:{bad}")).is_err());
    assert!(dp::verify(&root,name,&old_policy).is_ok());
    fs::remove_dir_all(source.join(name)).unwrap();
    let (mut new_policy,_)=versioned_fixture(&source,1,name,vec!["b-in".into()],2);
    let new=new_policy.approved[name].sha256.clone();
    private_write(&policy_file,&policy_bytes);
    assert_ne!(old,new);
    let update=format!("UPDATE:{name}:{old}:{new}");
    assert!(dp::lifecycle::install(&root,&policy_file,&source,host,name,&new,Some(&old),&update).is_err());
    private_write(&policy_file,&serde_json::to_vec(&new_policy).unwrap());
    assert!(dp::verify(&root,name,&new_policy).is_err());
    // A publisher rotation must retain the previous verification key during replacement.
    assert!(dp::lifecycle::install(&root,&policy_file,&source,host,name,&new,Some(&old),&update).is_err());
    new_policy.keys.extend(old_policy.keys.clone());
    private_write(&policy_file,&serde_json::to_vec(&new_policy).unwrap());
    dp::lifecycle::install(&root,&policy_file,&source,host,name,&new,Some(&old),&update).unwrap();
    assert!(dp::verify(&root,name,&new_policy).is_ok());
    let receipt=dp::execute_local(&root,&policy_file,name,multi_backup_core::dynamic_task::Role::BackupInput,host,b"{}",std::time::Duration::from_secs(5)).unwrap();
    assert_eq!(receipt,serde_json::json!({"success":true}));
    assert!(dp::verify(&root,name,&old_policy).is_err());
    let lock_path=root.join(".mb-package-state/lock");
    let lock=fs::OpenOptions::new().read(true).write(true).open(&lock_path).unwrap();
    fs2::FileExt::try_lock_exclusive(&lock).unwrap();
    let run=||dp::execute_local(&root,&policy_file,name,multi_backup_core::dynamic_task::Role::BackupInput,host,b"{}",std::time::Duration::from_secs(5));
    assert!(run().is_err());
    fs2::FileExt::unlock(&lock).unwrap();
    assert!(run().is_ok());
    let interrupted=root.join(".mb-package-state/txn-interrupted");
    fs::create_dir(&interrupted).unwrap();
    assert!(run().is_err());
    fs::remove_dir(&interrupted).unwrap();
    assert!(run().is_ok());
    let mut revoked=new_policy.clone();
    revoked.revoked_digests.insert(new.clone());
    private_write(&policy_file,&serde_json::to_vec(&revoked).unwrap());
    assert!(dp::verify(&root,name,&revoked).is_err());
    // Unknown files must never be purged.
    let marker=root.join(name).join("unrelated");
    private_write(&marker,b"preserve");
    let remove=format!("REMOVE:{name}:{new}");
    assert!(dp::lifecycle::remove(&root,&policy_file,name,&new,&remove).is_err());
    assert_eq!(fs::read(&marker).unwrap(),b"preserve");
    fs::remove_file(marker).unwrap();
    fs2::FileExt::try_lock_shared(&lock).unwrap();
    assert!(dp::lifecycle::remove(&root,&policy_file,name,&new,&remove).is_err());
    assert!(root.join(name).exists());
    fs2::FileExt::unlock(&lock).unwrap();
    drop(lock);
    // With sibling forks excluded, a quiescent removal must succeed on its first try.
    dp::lifecycle::remove(&root,&policy_file,name,&new,&remove).unwrap();
    assert!(!root.join(name).exists());
    let scan=dp::scan(&root,&revoked).unwrap();
    assert!(scan.modules.is_empty()&&scan.rejected==0);
}

#[test]
fn mounted_bridge_ids_are_explicit_and_never_implicitly_qualified(){
    #[cfg(target_os="linux")]
    let _fixture = FIXTURE_PROCESSES.read().unwrap();
    for &name in dp::BRIDGE_CATALOG_IDS{
        let tmp=tempfile::tempdir().unwrap();let root=tmp.path().join("modules");fs::create_dir(&root).unwrap();
        let roles=if matches!(name,"vmware"|"ovirt"|"github"|"kubernetes"){vec!["b-in".into(),"r-out".into()]}else if name=="anti-ransomware-vault"{vec!["b-out".into(),"r-in".into()]}else if matches!(name,"icloud"|"hdfs"|"afs"){vec!["b-in".into(),"r-in".into()]}else{vec!["b-in".into(),"b-out".into(),"r-in".into(),"r-out".into()]};
        let (policy,_)=named_fixture(&root,1,name,roles);
        assert!(dp::verify(&root,name,&policy).is_ok());assert!(!dp::MIGRATED_CATALOG_IDS.contains(&name));
    }
}

#[test]
fn virtual_machine_bridge_rejects_unimplemented_archive_roles(){
    #[cfg(target_os="linux")]
    let _fixture = FIXTURE_PROCESSES.read().unwrap();
    for name in ["vmware","ovirt","github","kubernetes"]{
        let tmp=tempfile::tempdir().unwrap();let root=tmp.path().join("modules");fs::create_dir(&root).unwrap();
        let (policy,_)=named_fixture(&root,1,name,vec!["b-out".into()]);
        assert!(dp::verify(&root,name,&policy).is_err());
    }
}

#[test]
fn box_signed_new_provider_manifest_is_authorized(){
    #[cfg(target_os="linux")]
    let _fixture = FIXTURE_PROCESSES.read().unwrap();
    let tmp=tempfile::tempdir().unwrap();let root=tmp.path().join("modules");fs::create_dir(&root).unwrap();
    let (policy,_)=named_fixture(&root,1,"box",vec!["b-in".into(),"b-out".into(),"r-in".into(),"r-out".into()]);
    assert!(dp::verify(&root,"box",&policy).is_ok());
}

#[test]
fn worm_bridge_denies_plaintext_roles(){
    #[cfg(target_os="linux")]
    let _fixture = FIXTURE_PROCESSES.read().unwrap();
    let tmp=tempfile::tempdir().unwrap();let root=tmp.path().join("modules");fs::create_dir(&root).unwrap();
    let (policy,_)=named_fixture(&root,1,"anti-ransomware-vault",vec!["r-out".into()]);
    assert!(dp::verify(&root,"anti-ransomware-vault",&policy).is_err());
}

#[test]
fn icloud_write_roles_require_separate_local_approval(){
    #[cfg(target_os="linux")]
    let _fixture = FIXTURE_PROCESSES.read().unwrap();
    for role in ["b-out","r-out"]{
        let tmp=tempfile::tempdir().unwrap();let root=tmp.path().join("modules");fs::create_dir(&root).unwrap();
        let (mut policy,_)=named_fixture(&root,1,"icloud",vec![role.into()]);
        assert!(dp::verify(&root,"icloud",&policy).is_err());
        policy.approved.get_mut("icloud").unwrap().roles.push(format!("{role}-isolated"));
        assert!(dp::verify(&root,"icloud",&policy).is_ok());
    }
}

#[test]
fn approved_expansion_ids_have_exact_signed_role_boundaries(){
    #[cfg(target_os="linux")]
    let _fixture = FIXTURE_PROCESSES.read().unwrap();
    for (id,roles) in dp::EXPANSION_CATALOG_ROLES{
        let tmp=tempfile::tempdir().unwrap();let root=tmp.path().join("modules");fs::create_dir(&root).unwrap();
        for role in ["b-in","b-out","r-in","r-out"]{
            let (policy,_)=named_fixture(&root,1,id,vec![role.into()]);
            assert_eq!(dp::verify(&root,id,&policy).is_ok(),roles.contains(&role),"{} {}",id,role);
            fs::remove_dir_all(root.join(id)).unwrap();
        }
    }
}

#[test]
fn alfresco_has_only_independent_signed_role_authorization(){
    #[cfg(target_os="linux")]
    let _fixture = FIXTURE_PROCESSES.read().unwrap();
    let tmp=tempfile::tempdir().unwrap();let root=tmp.path().join("modules");fs::create_dir(&root).unwrap();
    let (policy,_)=named_fixture(&root,1,"alfresco",vec!["b-in".into(),"b-out".into(),"r-in".into(),"r-out".into()]);
    assert!(dp::verify(&root,"alfresco",&policy).is_ok());
    assert!(dp::MIGRATED_CATALOG_IDS.contains(&"alfresco"));
    assert!(!dp::BRIDGE_CATALOG_IDS.contains(&"alfresco"));
}

#[test]
fn hdfs_bridge_requires_exact_signed_approval_for_all_four_roles(){
    #[cfg(target_os="linux")]
    let _fixture = FIXTURE_PROCESSES.read().unwrap();
    let tmp=tempfile::tempdir().unwrap();let root=tmp.path().join("modules");fs::create_dir(&root).unwrap();
    for role in ["b-in","b-out","r-in","r-out"]{
        let (policy,_)=named_fixture(&root,1,"hdfs",vec![role.into()]);
        assert!(dp::verify(&root,"hdfs",&policy).is_ok());
        let mut denied=policy.clone();denied.approved.clear();
        assert!(dp::verify(&root,"hdfs",&denied).is_err());
        let mut wrong_role=policy.clone();
        wrong_role.approved.get_mut("hdfs").unwrap().roles=vec![if role=="b-in"{"r-out".into()}else{"b-in".into()}];
        assert!(dp::verify(&root,"hdfs",&wrong_role).is_err());
        let mut revoked=policy.clone();revoked.revoked_digests.insert(policy.approved["hdfs"].sha256.clone());
        assert!(dp::verify(&root,"hdfs",&revoked).is_err());
        fs::remove_dir_all(root.join("hdfs")).unwrap();
    }
}

#[test]
fn afs_write_roles_require_separate_local_approval(){
    #[cfg(target_os="linux")]
    let _fixture = FIXTURE_PROCESSES.read().unwrap();
    let tmp=tempfile::tempdir().unwrap();let root=tmp.path().join("modules");fs::create_dir(&root).unwrap();
    for role in ["b-out","r-out"]{
        let (mut policy,_)=named_fixture(&root,1,"afs",vec![role.into()]);
        assert!(dp::verify(&root,"afs",&policy).is_err());
        policy.approved.get_mut("afs").unwrap().roles.push(format!("{role}-isolated"));
        assert!(dp::verify(&root,"afs",&policy).is_ok());
        fs::remove_dir_all(root.join("afs")).unwrap();
    }
}

#[test]
fn gcs_signed_four_role_package_needs_every_local_grant_and_unrevoked_identity(){
    #[cfg(target_os="linux")]
    let _fixture = FIXTURE_PROCESSES.read().unwrap();
    let tmp=tempfile::tempdir().unwrap();
    let root=tmp.path().join("modules");fs::create_dir(&root).unwrap();
    let roles=["b-in","b-out","r-in","r-out"];
    let (policy,binary)=named_fixture(&root,1,"gcs",roles.iter().map(|r|r.to_string()).collect());
    let verified=dp::verify(&root,"gcs",&policy).unwrap();
    assert_eq!(verified.installed().manifest.roles,roles.iter().map(|r|r.to_string()).collect::<Vec<_>>());
    // A valid four-role signature is not sufficient if any independent
    // grant is missing. In particular do not infer remote writes from reads.
    for missing in roles{
        let mut restricted=policy.clone();
        restricted.approved.get_mut("gcs").unwrap().roles.retain(|role|role.as_str()!=missing);
        assert!(dp::verify(&root,"gcs",&restricted).is_err(),"missing {}",missing);
    }
    let mut unapproved=policy.clone();unapproved.approved.clear();
    assert!(dp::verify(&root,"gcs",&unapproved).is_err());
    let mut revoke_signer=policy.clone();
    revoke_signer.revoked_signers.insert(verified.installed().signer.clone());
    assert!(dp::verify(&root,"gcs",&revoke_signer).is_err());
    let mut revoke_digest=policy.clone();
    revoke_digest.revoked_digests.insert(verified.installed().manifest.sha256.clone());
    assert!(dp::verify(&root,"gcs",&revoke_digest).is_err());
    // A signed GCS package must not satisfy a different provider identity.
    fs::rename(root.join("gcs"),root.join("azure-blob")).unwrap();
    let mut alias=policy.clone();
    alias.approved.insert("azure-blob".into(),policy.approved["gcs"].clone());
    assert!(dp::verify(&root,"azure-blob",&alias).is_err());
    fs::rename(root.join("azure-blob"),root.join("gcs")).unwrap();
    private_write(&binary,b"modified CI fixture");
    assert!(dp::verify(&root,"gcs",&policy).is_err());
}
