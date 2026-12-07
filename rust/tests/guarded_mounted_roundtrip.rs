//! Run only inside the disposable signed mounted integration laboratory.
//! A local test authority exercises actual worker-to-broker IPC and store
//! publication checkpoints; this is not a real PostgreSQL or HA fence test.
#![cfg(target_os="linux")]
use multi_backup_core::{chunk_store::Store,dynamic_plugins,dynamic_task::Role};
use std::{path::PathBuf,sync::{Arc,atomic::{AtomicUsize,Ordering}},time::Duration};

#[test]
#[ignore="requires disposable mounted lab and installed signed module"]
fn exact_signed_worker_cannot_commit_after_coordinator_denies_checkpoint(){
 assert_eq!(std::env::var("GITHUB_ACTIONS").as_deref(),Ok("true"));
 assert_eq!(std::env::var("RUNNER_ENVIRONMENT").as_deref(),Ok("github-hosted"));
 let get=|key:&str|PathBuf::from(std::env::var_os(key).expect("mandatory fixture path"));
 let root=get("MB_GUARD_MODULE_ROOT");let policy=get("MB_GUARD_POLICY");
 let host=get("MB_GUARD_HOST");let request=get("MB_GUARD_REQUEST");
 let bytes=std::fs::read(request).unwrap();
 let value:serde_json::Value=serde_json::from_slice(&bytes).unwrap();
 assert_eq!(value["operation"],"tree-backup-v1");assert_eq!(value["lease_guard_required"],true);
 let store_path=PathBuf::from(value["root"].as_str().unwrap());
 let identity=PathBuf::from(value["identity"].as_str().unwrap());
 let store=Store::open(&store_path,&identity).unwrap();
 let before=store.list(&identity).unwrap().len();
 let policy_json:serde_json::Value=serde_json::from_slice(&std::fs::read(&policy).unwrap()).unwrap();
 let digest=policy_json["approved"]["posix"]["sha256"].as_str().unwrap();
 let timeout=Duration::from_secs(60);
 assert!(dynamic_plugins::execute_local_pinned(&root,&policy,"posix",Role::BackupInput,&host,&bytes,timeout,digest).is_err());
 assert_eq!(store.list(&identity).unwrap().len(),before);
 let n=Arc::new(AtomicUsize::new(0));let calls=n.clone();
 let deny=Arc::new(move |force:bool| {
    if force&&calls.fetch_add(1,Ordering::AcqRel)>=1{return Err("Fixture revoked lease before manifest".into());}
    Ok(())
 });
 assert!(dynamic_plugins::execute_local_guarded(&root,&policy,"posix",&host,&bytes,timeout,digest,5,deny).is_err());
 assert!(n.load(Ordering::Acquire)>=2);
 assert_eq!(store.list(&identity).unwrap().len(),before,"denied pre-publication checkpoint must not commit a manifest");
 let n=Arc::new(AtomicUsize::new(0));let calls=n.clone();
 let allow=Arc::new(move |force:bool|{if force{calls.fetch_add(1,Ordering::AcqRel);}Ok(())});
 let receipt=dynamic_plugins::execute_local_guarded(&root,&policy,"posix",&host,&bytes,timeout,digest,5,allow).unwrap();
 assert_eq!(receipt["lease_checkpoints"],true);assert_eq!(receipt["verified"],true);
 assert!(n.load(Ordering::Acquire)>=4);
 assert_eq!(store.list(&identity).unwrap().len(),before+1);
 assert!(store.verify(&identity,receipt["id"].as_str().unwrap()).unwrap().healthy);
}
