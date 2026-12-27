//! Actual PostgreSQL 16 state-machine acceptance. These tests are ignored in
//! ordinary unit CI and explicitly invoked by the dedicated ephemeral PG job.
//! The loopback fixture is NOT a production TLS, ingress or Kubernetes test.
use crate::{agent_registry as agent,cluster::live_pg_ci_fixture};
use multi_backup_core::{
    agent_protocol as wire,
    cluster_placement::{StorageLocation,StorageVisibility,SourceTransport},
    execution_policy::ExecutionLimits,
};
use axum::http::HeaderMap;
use base64::{engine::general_purpose::STANDARD as B64,Engine as _};
use serde_json::json;
use uuid::Uuid;

#[cfg(unix)]
#[path = "agent_https_acceptance.rs"]
mod agent_https_acceptance;

#[test]
#[ignore = "requires disposable genuine PostgreSQL 16"]
fn real_pg_agent_approval_replay_profile_pull_receipt_and_revoke() {
    let db=live_pg_ci_fixture();
    let id=format!("agent{}",Uuid::new_v4().simple());
    let (private,public)=wire::device_keypair();
    let created=agent::register(&db,&agent::Enrollment{
        agent_id:id.clone(),owner_user:"operator".into(),
        device_public_key:public,
    }).unwrap();
    let token=created["token_once"].as_str().unwrap();
    assert_eq!(token.len(),64);
    assert!(!agent::list(&db).unwrap().to_string().contains(token));
    let headers=|n:u64,verb:&str,route:&str,meta:&[u8],body:&[u8]| {
        let proof=wire::sign(&private,verb,route,&id,"operator",n,
            wire::now(),&wire::hex_sha(body),meta).unwrap();
        let mut h=HeaderMap::new();
        h.insert("authorization",format!("Bearer {token}").parse().unwrap());
        h.insert("x-mb-agent-proof",
            B64.encode(serde_json::to_vec(&proof).unwrap()).parse().unwrap());
        h.insert("x-mb-agent-metadata",B64.encode(meta).parse().unwrap());
        h
    };
    let first=headers(1,"GET","/api/agents/policy",b"",b"");
    assert!(agent::authenticate(&db,&first,"GET","/api/agents/policy").is_err());
    assert!(agent::set_approval(&db,&id,true,false).unwrap());
    let verified=agent::authenticate(&db,&first,"GET","/api/agents/policy").unwrap();
    assert_eq!(agent::policy(&db,&verified).unwrap()["approved"],true);
    assert!(agent::policy(&db,&verified).is_err());
    let mut wrong=first.clone();
    wrong.insert("authorization",format!("Bearer {}", "Z".repeat(64)).parse().unwrap());
    assert!(agent::authenticate(&db,&wrong,"GET","/api/agents/policy").is_err());

    let hash=wire::hex_sha(b"reviewed profile");
    assert!(agent::approve_profile(&db,&agent::ProfileApproval{
        agent_id:id.clone(),profile_id:"test-volume".into(),
        profile_sha256:hash.clone(),provider:"afs".into(),
    }).unwrap());
    let lease=agent::enqueue_pull(&db,&agent::PullJob{
        agent_id:id.clone(),profile_id:"test-volume".into(),
        profile_sha256:hash.clone(),
    }).unwrap();
    let legacy=headers(2,"GET","/api/agents/poll",b"",b"");
    let old=agent::authenticate(&db,&legacy,"GET","/api/agents/poll").unwrap();
    assert!(agent::poll(&db,&old).is_err());
    let poll=headers(2,"GET","/api/agents/poll",wire::LEASE_POLL,b"");
    let verified=agent::authenticate(&db,&poll,"GET","/api/agents/poll").unwrap();
    let leased=agent::poll(&db,&verified).unwrap();
    let deadline=leased["jobs"].as_array().unwrap().iter()
        .find(|j|j["job_id"]==lease).unwrap()["lease_until_us"].as_i64().unwrap();
    assert!(agent::poll(&db,&verified).is_err());

    // This is SQL receipt authorization, NOT real encrypted payload transport.
    let payload=b"receipt-state-fixture";
    let digest=wire::hex_sha(payload);
    let meta=serde_json::to_vec(&json!({
        "backup_id":digest,"profile_id":"test-volume",
        "profile_sha256":hash,"provider":"afs","cell":"example.com",
        "volume":"user.test","encrypted_bytes":payload.len(),
        "recipient":format!("age1{}","q".repeat(32)),
        "pull_job_id":lease,"pull_lease_until_us":deadline,
    })).unwrap();
    let upload=headers(3,"POST","/api/agents/upload",&meta,payload);
    let verified=agent::authenticate(&db,&upload,"POST","/api/agents/upload").unwrap();
    let manifest=agent::validate_upload(&meta).unwrap();
    assert!(agent::preflight_upload(&db,&verified,&manifest).unwrap());
    let mut unapproved=manifest.clone();
    unapproved.profile_sha256="f".repeat(64);
    assert!(!agent::preflight_upload(&db,&verified,&unapproved).unwrap());
    let receipt=agent::commit_upload(&db,&verified,&manifest,"/tmp/ci-receipt-only",
        &digest,payload.len() as u64).unwrap();
    assert_eq!(receipt,wire::UploadReceipt::committed(&verified.proof,&digest,payload.len() as u64));
    assert!(agent::commit_upload(&db,&verified,&manifest,"/tmp/ci-replay",
        &digest,payload.len() as u64).is_err());
    let receipts:i64=db.connect().unwrap().query_one(
        "SELECT COUNT(*) FROM mb_agent_uploads WHERE agent_id=$1",&[&id])
        .unwrap().get(0);
    assert_eq!(receipts,1);
    assert!(agent::set_approval(&db,&id,false,true).unwrap());
    let revoked=headers(4,"GET","/api/agents/policy",b"",b"");
    assert!(agent::authenticate(&db,&revoked,"GET","/api/agents/policy").is_err());
    assert!(!agent::set_approval(&db,&id,true,false).unwrap());
}

#[test]
#[ignore = "requires disposable genuine PostgreSQL 16"]
fn real_pg_two_replica_affinity_capacity_lease_and_fencing(){
    let db=live_pg_ci_fixture();
    let tag=Uuid::new_v4().simple().to_string();
    let a=format!("a{tag}");let b=format!("b{tag}");
    let local=format!("local{tag}");let shared=format!("shared{tag}");
    let jlocal=format!("jl{tag}");let j1=format!("j1{tag}");let j2=format!("j2{tag}");
    db.register_storage(&StorageLocation{
        storage_id:local.clone(),backend:"posix".into(),
        visibility:StorageVisibility::NodeLocal,owner_replica:Some(a.clone()),
    }).unwrap();
    db.register_storage(&StorageLocation{
        storage_id:shared.clone(),backend:"posix".into(),
        visibility:StorageVisibility::Shared,owner_replica:None,
    }).unwrap();
    let eligible=vec![local.clone(),shared.clone()];
    db.heartbeat_replica(&a,1,&eligible).unwrap();
    db.heartbeat_replica(&b,1,&eligible).unwrap();
    let limits=ExecutionLimits::default();
    db.enqueue(&jlocal,"posix",&local,SourceTransport::ServerLocal,
        &limits,&json!({}),0).unwrap();
    assert!(db.claim(&b,60).unwrap().is_none());
    let local_lease=db.claim(&a,60).unwrap().unwrap();
    assert_eq!(local_lease.job_id,jlocal);
    assert!(db.is_current(&a,&jlocal,&local_lease.token).unwrap());
    assert!(!db.is_current(&b,&jlocal,&local_lease.token).unwrap());
    assert!(db.finish(&a,&jlocal,&local_lease.token,true,&json!({})).unwrap());

    for name in [&j1,&j2]{
        db.enqueue(name,"posix",&shared,SourceTransport::ServerLocal,
            &limits,&json!({}),0).unwrap();
    }
    let first=db.claim(&a,60).unwrap().unwrap();
    assert!(db.claim(&a,60).unwrap().is_none(),"Capacity=1 must be serialized");
    let second=db.claim(&b,60).unwrap().unwrap();
    assert_ne!(first.job_id,second.job_id);
    assert!(db.finish(&a,&first.job_id,&first.token,true,&json!({})).unwrap());
    let mut sql=db.connect().unwrap();
    sql.execute("UPDATE mb_cluster_jobs SET lease_until=now()-interval '3 seconds' WHERE job_id=$1",
        &[&second.job_id]).unwrap();
    assert!(!db.is_current(&b,&second.job_id,&second.token).unwrap());
    assert!(!db.finish(&b,&second.job_id,&second.token,true,&json!({})).unwrap());
    assert!(db.quarantine_expired().unwrap()>=1);
    assert!(db.claim(&a,60).unwrap().is_none(),"No auto-requeue after expiry");
    assert!(db.recover_quarantined(&second.job_id,&b,second.attempts,false,true).is_err());
    assert!(!db.recover_quarantined(&second.job_id,&b,second.attempts,true,true).unwrap(),
        "Cannot recover while the old node is live");
    sql.execute("UPDATE mb_cluster_replicas SET last_seen=now()-interval '3 minutes' WHERE replica_id=$1",
        &[&b]).unwrap();
    assert!(db.recover_quarantined(&second.job_id,&b,second.attempts,true,true).unwrap());
    let recovered=db.claim(&a,60).unwrap().unwrap();
    assert_eq!(recovered.job_id,second.job_id);
    assert_ne!(recovered.token,second.token);
    assert!(!db.is_current(&b,&second.job_id,&second.token).unwrap());
    assert!(db.finish(&a,&recovered.job_id,&recovered.token,true,&json!({})).unwrap());
}


#[test]
#[ignore = "requires disposable genuine PostgreSQL 16"]
fn real_pg_remote_queue_is_never_misclaimed_by_local_worker(){
    let db=live_pg_ci_fixture();
    let tag=Uuid::new_v4().simple().to_string();
    let node=format!("worker{tag}");
    let storage=format!("shared{tag}");
    let remote=format!("remote{tag}");
    let local=format!("local{tag}");
    db.register_storage(&StorageLocation{
        storage_id:storage.clone(),backend:"posix".into(),
        visibility:StorageVisibility::Shared,owner_replica:None,
    }).unwrap();
    db.heartbeat_replica(&node,1,&[storage.clone()]).unwrap();
    let limits=ExecutionLimits::default();
    // These jobs are reserved for a separately authorized SSH/agent
    // dispatcher; a filesystem worker must not claim-and-fail them.
    db.enqueue(&remote,"posix",&storage,SourceTransport::ManagedAgentPull,
        &limits,&json!({"profile_id":"authorized-later"}),100).unwrap();
    assert!(db.claim(&node,60).unwrap().is_none());
    let status=db.status().unwrap();
    assert!(status["jobs"].as_array().unwrap().iter().any(|j|
        j["id"]==remote && j["status"]=="queued" && j["attempts"]==0));
    db.enqueue(&local,"posix",&storage,SourceTransport::ServerLocal,
        &limits,&json!({}),0).unwrap();
    let lease=db.claim(&node,60).unwrap().unwrap();
    assert_eq!(lease.job_id,local);
    assert!(db.finish(&node,&local,&lease.token,true,&json!({})).unwrap());
    // No automatic downgrade of the high-priority remote job to local.
    assert!(db.claim(&node,60).unwrap().is_none());
}

#[test]
#[ignore = "requires disposable genuine PostgreSQL 16"]
fn real_pg_parallel_claims_and_signed_nonce_single_winner(){
    use std::sync::{Arc,Barrier};
    use std::thread;
    let db=live_pg_ci_fixture();
    let tag=Uuid::new_v4().simple().to_string();
    let node=format!("node{tag}");
    let store=format!("store{tag}");
    db.register_storage(&StorageLocation{
        storage_id:store.clone(),backend:"posix".into(),
        visibility:StorageVisibility::Shared,owner_replica:None,
    }).unwrap();
    db.heartbeat_replica(&node,1,&[store.clone()]).unwrap();
    let limits=ExecutionLimits::default();
    for n in 0..8{
        db.enqueue(&format!("job{tag}{n}"),"posix",&store,
            SourceTransport::ServerLocal,&limits,&json!({}),0).unwrap();
    }
    let barrier=Arc::new(Barrier::new(9));
    let workers=(0..8).map(|_|{
        let db=db.clone();
        let barrier=barrier.clone();
        let node=node.clone();
        thread::spawn(move||{
            barrier.wait();
            db.claim(&node,60).unwrap()
        })
    }).collect::<Vec<_>>();
    barrier.wait();
    let results=workers.into_iter().filter_map(|h|h.join().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(results.len(),1,
        "Parallel PostgreSQL claims must not overbook capacity=1");
    let leased=&results[0];
    assert!(db.is_current(&node,&leased.job_id,&leased.token).unwrap());
    assert!(db.claim(&node,60).unwrap().is_none());
    assert!(db.finish(&node,&leased.job_id,&leased.token,true,
        &json!({})).unwrap());
    assert!(db.claim(&node,60).unwrap().is_some(),
        "A finished slot must become available again");

    let device=format!("replay{tag}");
    let (secret,public)=wire::device_keypair();
    agent::register(&db,&agent::Enrollment{
        agent_id:device.clone(),owner_user:"operator".into(),
        device_public_key:public,
    }).unwrap();
    assert!(agent::set_approval(&db,&device,true,false).unwrap());
    let signed=wire::sign(&secret,"GET","/api/agents/policy",&device,
        "operator",1,wire::now(),&wire::hex_sha(b""),b"").unwrap();
    let barrier=Arc::new(Barrier::new(9));
    let workers=(0..8).map(|_|{
        let db=db.clone();
        let barrier=barrier.clone();
        let proof=signed.clone();
        thread::spawn(move||{
            barrier.wait();
            agent::record_sequence(&db,&proof).unwrap()
        })
    }).collect::<Vec<_>>();
    barrier.wait();
    let accepted=workers.into_iter().map(|h|h.join().unwrap())
        .filter(|accepted|*accepted).count();
    assert_eq!(accepted,1,"Concurrent requests must never reuse a signed nonce");
}


#[test]
#[ignore = "requires disposable genuine PostgreSQL 16"]
fn real_pg_monitor_token_issue_revoke_and_single_db_backup_lease(){
    let db=live_pg_ci_fixture();
    // After concurrent-safe auto-migration the real PG catalog must contain
    // all five schema versions exactly once, with SHA256 digests. Repeat the
    // schema initializer to assert that restarting another server replica
    // preserves the ledger rather than attempting a destructive rebuild.
    let before=db.connect().unwrap().query(
       "SELECT version, checksum_sha256 FROM mb_schema_migrations ORDER BY version",&[]).unwrap();
    assert_eq!(before.len(),5);
    for (idx,row) in before.iter().enumerate(){
        assert_eq!(row.get::<_,i64>(0),(idx+1) as i64);
        assert_eq!(row.get::<_,String>(1).len(),64);
    }
    let _another_replica=live_pg_ci_fixture();
    let after=db.connect().unwrap().query(
       "SELECT version, checksum_sha256 FROM mb_schema_migrations ORDER BY version",&[]).unwrap();
    assert_eq!(after.len(),5);
    for (a,b) in before.iter().zip(after.iter()) {
        assert_eq!(a.get::<_,i64>(0),b.get::<_,i64>(0));
        assert_eq!(a.get::<_,String>(1),b.get::<_,String>(1));
    }
    let id=format!("monitor-{}",Uuid::new_v4().simple());
    assert!(db.create_monitor_token("",30).is_err());
    assert!(db.create_monitor_token(&id,0).is_err());
    assert!(db.create_monitor_token(&id,366).is_err());
    let token=db.create_monitor_token(&id,7).unwrap();
    let raw=token["token"].as_str().unwrap();
    assert_eq!(raw.len(),70);
    assert!(raw.starts_with("mbmon_"));
    assert!(db.monitor_token_valid(raw).unwrap());
    assert!(!db.monitor_token_valid("bad").unwrap());
    assert!(!db.monitor_token_valid(&format!("mbmon_{}","F".repeat(64))).unwrap());
    let catalog=db.monitor_token_list().unwrap().to_string();
    assert!(!catalog.contains(raw),"token plaintext must never reach catalog");
    assert!(db.revoke_monitor_token(token["id"].as_str().unwrap()).unwrap());
    assert!(!db.monitor_token_valid(raw).unwrap());
    assert!(!db.revoke_monitor_token(token["id"].as_str().unwrap()).unwrap());

    // This tests the PostgreSQL lease state machine only. It does NOT claim
    // a real age/WORM backup, which has an independent integration test.
    db.configure_db_backups(false,1440,"s3_worm").unwrap();
    let replica="pg-live-dbbackup";
    let claimed=db.claim_db_backup(replica,true).unwrap().unwrap();
    assert!(db.renew_db_backup_lease(&claimed).unwrap(),
        "Only live current-lease writer can renew a long database dump");
    assert!(db.claim_db_backup(replica,true).unwrap().is_none());
    let (id,_token)=claimed.split_once(':').unwrap();
    let forged=format!("{id}:{}",Uuid::new_v4());
    assert!(!db.renew_db_backup_lease(&forged).unwrap(),
        "A writer with another token must never extend the real writer's lease");
    assert!(db.renew_db_backup_lease("invalid").is_err());
    assert!(db.finish_db_backup(&claimed,None,Some("ci_expected_failure")).unwrap());
    assert!(!db.renew_db_backup_lease(&claimed).unwrap(),
        "A completed writer can no longer renew a lease");
    assert!(!db.finish_db_backup(&claimed,None,Some("replay")).unwrap());

    let stale=db.claim_db_backup(replica,true).unwrap().unwrap();
    let stale_job=stale.split_once(':').unwrap().0.to_string();
    db.connect().unwrap().execute("UPDATE mb_internal_backup_policy
      SET lease_until=now()-interval '5 seconds'
      WHERE current_job=$1",&[&stale_job]).unwrap();
    assert!(!db.renew_db_backup_lease(&stale).unwrap(),
        "Expired lease cannot be revived by the same stale writer");
    assert!(!db.finish_db_backup(&stale,None,Some("late_success")).unwrap());
    assert!(db.claim_db_backup(replica,true).unwrap().is_none(),
        "Expired backup must enter manual reconciliation rather than retry");
    assert_eq!(db.db_backup_dashboard().unwrap()["lease_state"],"needs_reconciliation");
    db.connect().unwrap().execute("UPDATE mb_internal_backup_policy SET
      lease_state='idle',lease_until=NULL,lease_token=NULL,current_job=NULL,
      enabled=false,updated_at=now() WHERE singleton=TRUE",&[]).unwrap();
    let dashboard=db.db_backup_dashboard().unwrap();
    assert_eq!(dashboard["lease_state"],"idle");
    assert!(dashboard["history"].as_array().unwrap().iter()
        .any(|item|item["status"]=="failed"&&item["error_code"]=="ci_expected_failure"));
}


/// Real PostgreSQL16, Ed25519-authenticated agent upload handler and native
/// age ciphertext acceptance. It is deliberately a direct in-process HTTP
/// handler exercise, not a remote TLS/three-physical-machine certification.
#[test]
#[ignore = "requires disposable PostgreSQL16 plus age and age-keygen"]
fn real_pg_agent_encrypted_upload_no_clobber_and_restore(){
    use crate::{agent_api,security::SecurityPolicy,AppConfig,AppState};
    use axum::{body::Body,extract::State,http::StatusCode};
    use std::{collections::HashMap,fs,io::Write,path::PathBuf,
        process::{Command,Stdio},sync::{Arc,Mutex}};
    let db=live_pg_ci_fixture();
    let temp=tempfile::tempdir().unwrap();
    let private_spool=temp.path().join("upload");
    fs::create_dir(&private_spool).unwrap();
    #[cfg(unix)] {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&private_spool,fs::Permissions::from_mode(0o700)).unwrap();
    }
    // Ignored live tests run --test-threads=1. Do not change production env
    // or use a non-disposable destination here.
    std::env::set_var("MULTI_BACKUP_AGENT_UPLOAD_ROOT",&private_spool);
    let key=temp.path().join("identity.agekey");
    let gen=Command::new("age-keygen").arg("-o").arg(&key).output()
        .expect("Real age-keygen executable is mandatory");
    assert!(gen.status.success(),"age-keygen did not produce a test identity");
    let public=Command::new("age-keygen").arg("-y").arg(&key).output().unwrap();
    assert!(public.status.success());
    let recipient=String::from_utf8(public.stdout).unwrap().trim().to_owned();
    assert!(recipient.starts_with("age1"));
    let cipher=temp.path().join("out.age");
    let payload=b"Multi Backup real signed agent encrypted upload restore fixture\n".repeat(160);
    let mut writer=Command::new("age").arg("-r").arg(&recipient)
        .arg("-o").arg(&cipher)
        .stdin(Stdio::piped()).spawn().expect("age binary missing");
    writer.stdin.take().unwrap().write_all(&payload).unwrap();
    assert!(writer.wait().unwrap().success());
    let ciphertext=fs::read(&cipher).unwrap();
    assert!(ciphertext.starts_with(b"age-encryption.org/v1"));
    let agent_id=format!("agent{}",Uuid::new_v4().simple());
    let (private,public_key)=wire::device_keypair();
    let registration=agent::register(&db,&agent::Enrollment{
        agent_id:agent_id.clone(),owner_user:"operator".into(),
        device_public_key:public_key,
    }).unwrap();
    let token=registration["token_once"].as_str().unwrap().to_owned();
    assert!(agent::set_approval(&db,&agent_id,true,false).unwrap());
    let profile_id=format!("profile{}",Uuid::new_v4().simple());
    let profile_hash=wire::hex_sha(b"approved dedicated age/AFS profile");
    assert!(agent::approve_profile(&db,&agent::ProfileApproval{
        agent_id:agent_id.clone(),profile_id:profile_id.clone(),
        profile_sha256:profile_hash.clone(),provider:"afs".into(),
    }).unwrap());
    let backup_id=wire::hex_sha(Uuid::new_v4().as_bytes());
    let metadata=serde_json::to_vec(&json!({
        "backup_id":backup_id,
        "profile_id":profile_id,
        "profile_sha256":profile_hash,
        "provider":"afs",
        "cell":"example.org",
        "volume":"user.test",
        "encrypted_bytes":ciphertext.len(),
        "recipient":recipient
    })).unwrap();
    let runtime=tokio::runtime::Builder::new_multi_thread()
        .enable_all().worker_threads(2).build().unwrap();
    let state=AppState(Arc::new(AppConfig{
        name:"ciadmin".into(),
        password_hash:String::new(),
        origin:"http://127.0.0.1:8080".into(),
        security:SecurityPolicy::from_env("http://127.0.0.1:8080").unwrap(),
        cloud_config:None,cloud_write_enabled:false,cloud_delete_enabled:false,cloud_recovery_enabled:false,
        root:PathBuf::from(temp.path()),
        expected_storage_id:None,
        identity:None,
        immutable_vault_root:None,
        s3_vault_config:None,
        exports:temp.path().join("exports"),
        audit:temp.path().join("audit.log"),
        smtp:None,dav:None,ldap:None,oidc:None,
        pending_oidc:Mutex::new(HashMap::new()),
        sessions:Mutex::new(HashMap::new()),
        failed_logins:Mutex::new(HashMap::new()),
        last_smtp_test:Mutex::new(None),
        cluster:Some(db.clone()),
        agent_proxy_key:None,
    }));
    let build_headers=|sequence|{
        let signed=wire::sign(&private,"POST","/api/agents/upload",
            &agent_id,"operator",sequence,wire::now(),
            &wire::hex_sha(&ciphertext),&metadata).unwrap();
        let mut headers=HeaderMap::new();
        headers.insert("authorization",format!("Bearer {token}").parse().unwrap());
        headers.insert("x-mb-agent-proof",
            B64.encode(serde_json::to_vec(&signed).unwrap()).parse().unwrap());
        headers.insert("x-mb-agent-metadata",B64.encode(&metadata).parse().unwrap());
        headers
    };
    // Hold the only source-group reservation from another independent worker.
    // The real signed HTTP upload must refuse admission without creating media.
    let selector=format!("agent:{agent_id}");
    let endpoint=format!("upload{}",Uuid::new_v4().simple());
    db.configure_endpoint_budget("source",&endpoint,Some(1),Some(4096),&[selector.clone()]).unwrap();
    let occupied=db.reserve_external(Some(&selector),Some("agent:spool"),None).unwrap().unwrap();
    let denied=runtime.block_on(agent_api::upload(State(state.clone()),build_headers(1),
        Body::from(ciphertext.clone())));
    assert_eq!(denied.status(),StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(fs::read_dir(&private_spool).unwrap().count(),0);
    drop(occupied);
    let start=std::time::Instant::now();
    let response=runtime.block_on(agent_api::upload(State(state.clone()),build_headers(2),
        Body::from(ciphertext.clone())));
    assert_eq!(response.status(),StatusCode::CREATED);
    assert!(start.elapsed().as_secs_f64()>=ciphertext.len() as f64/4096.0,
        "real encrypted HTTP upload must inherit and enforce the global source payload rate");
    // Drop releases on a blocking worker; poll the exact alias rather than
    // racing an asynchronous DB deletion before the duplicate-upload test.
    let mut removed=false;
    for _ in 0..50{
        if db.configure_endpoint_budget("source",&endpoint,None,None,&[]).is_ok(){removed=true;break;}
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    assert!(removed,"completed upload must release its distributed reservation");
    let committed=private_spool.join(format!("{backup_id}.age"));
    assert_eq!(fs::read(&committed).unwrap(),ciphertext);
    let rows:i64=db.connect().unwrap().query_one(
        "SELECT COUNT(*) FROM mb_agent_uploads WHERE backup_id=$1",&[&backup_id])
        .unwrap().get(0);
    assert_eq!(rows,1,"Receipt must commit once in real PostgreSQL");
    let decrypted=Command::new("age").arg("-d").arg("-i")
        .arg(&key).arg(&committed).output().unwrap();
    assert!(decrypted.status.success());
    assert_eq!(decrypted.stdout,payload);

    // Exercise the SAME PostgreSQL-backed REST read-only monitoring API that
    // the native GUI consumes; reuse this real agent fixture, no duplicate CI.
    let issued=db.create_monitor_token(
        &format!("live-monitor-{}",Uuid::new_v4().simple()),7).unwrap();
    let monitor_token=issued["token"].as_str().unwrap().to_owned();
    let token_id=issued["id"].as_str().unwrap().to_owned();
    let monitor_headers=|secret:&str|{
        let mut headers=HeaderMap::new();
        headers.insert("authorization",format!("Bearer {secret}").parse().unwrap());
        headers
    };
    let anonymous=runtime.block_on(crate::monitoring::api_status(
        State(state.clone()),HeaderMap::new()));
    assert_eq!(anonymous.status(),StatusCode::UNAUTHORIZED);
    let invalid=runtime.block_on(crate::monitoring::api_agents(
        State(state.clone()),monitor_headers("invalid")));
    assert_eq!(invalid.status(),StatusCode::UNAUTHORIZED);
    let status=runtime.block_on(crate::monitoring::api_status(
        State(state.clone()),monitor_headers(&monitor_token)));
    assert_eq!(status.status(),StatusCode::OK);
    assert_eq!(status.headers()["cache-control"],"no-store");
    let bytes=runtime.block_on(axum::body::to_bytes(status.into_body(),1_048_576))
        .expect("Bounded REST JSON status");
    let live_status:serde_json::Value=serde_json::from_slice(&bytes).unwrap();
    assert_eq!(live_status["schema"],2);
    assert_eq!(live_status["read_only"],true);
    assert!(live_status["cluster"]["nodes_total"].is_u64());
    assert!(live_status["cluster"]["jobs_queued"].is_u64());
    assert!(live_status["database"]["primary"].is_u64());
    for name in ["cluster","database"] {
        let reply=if name=="cluster" {
            runtime.block_on(crate::monitoring::api_cluster(State(state.clone()),monitor_headers(&monitor_token)))
        }else{
            runtime.block_on(crate::monitoring::api_db(State(state.clone()),monitor_headers(&monitor_token)))
        };
        assert_eq!(reply.status(),StatusCode::OK);
        assert_eq!(reply.headers()["cache-control"],"no-store");
        let body=runtime.block_on(axum::body::to_bytes(reply.into_body(),8192)).unwrap();
        let data:serde_json::Value=serde_json::from_slice(&body).unwrap();
        assert_eq!(data,live_status[name]);
        assert!(data.as_object().unwrap().values().all(|v|v.is_u64()));
    }
    for secret in [&token, &monitor_token, &agent_id, &profile_hash] {
        assert!(!live_status.to_string().contains(secret));
    }

    let visible=runtime.block_on(crate::monitoring::api_agents(
        State(state.clone()),monitor_headers(&monitor_token)));
    assert_eq!(visible.status(),StatusCode::OK);
    assert_eq!(visible.headers()["cache-control"],"no-store");
    let bytes=runtime.block_on(axum::body::to_bytes(visible.into_body(),1_048_576))
        .expect("Bounded REST JSON agent counts");
    let counts:serde_json::Value=serde_json::from_slice(&bytes).unwrap();
    assert_eq!(counts["schema"],1);
    assert_eq!(counts["read_only"],true);
    assert!(counts["agents"]["total"].as_u64().unwrap()>=1);
    assert!(counts["agents"]["approved"].as_u64().unwrap()>=1);
    let exposed=counts.to_string();
    for secret in [&token, &monitor_token, &agent_id, &profile_hash] {
        assert!(!exposed.contains(secret),"Monitor response must hide identities and tokens");
    }
    assert!(db.revoke_monitor_token(&token_id).unwrap());
    let revoked_monitor=runtime.block_on(crate::monitoring::api_status(
        State(state.clone()),monitor_headers(&monitor_token)));
    assert_eq!(revoked_monitor.status(),StatusCode::UNAUTHORIZED);

    // Another valid signed device request with the SAME backup ID must get
    // conflict and never replace the committed age file or add a PG receipt.
    let duplicate=runtime.block_on(agent_api::upload(State(state.clone()),build_headers(3),
        Body::from(ciphertext.clone())));
    assert_eq!(duplicate.status(),StatusCode::CONFLICT);
    assert_eq!(fs::read(&committed).unwrap(),ciphertext);
    let rows:i64=db.connect().unwrap().query_one(
        "SELECT COUNT(*) FROM mb_agent_uploads WHERE backup_id=$1",&[&backup_id])
        .unwrap().get(0);
    assert_eq!(rows,1);
    assert!(agent::set_approval(&db,&agent_id,false,true).unwrap());
    let revoked=runtime.block_on(agent_api::upload(State(state),build_headers(4),
        Body::from(ciphertext)));
    assert_eq!(revoked.status(),StatusCode::UNAUTHORIZED);
    std::env::remove_var("MULTI_BACKUP_AGENT_UPLOAD_ROOT");
}

#[test]
#[ignore = "requires disposable genuine PostgreSQL 16"]
fn real_pg_fenced_local_storage_transfer(){
    let db=live_pg_ci_fixture();
    let tag=Uuid::new_v4().simple().to_string();
    let old=format!("old{tag}");let new=format!("new{tag}");
    let storage=format!("local{tag}");let job=format!("job{tag}");
    let mut location=StorageLocation{storage_id:storage.clone(),backend:"posix".into(),
        visibility:StorageVisibility::NodeLocal,owner_replica:Some(old.clone())};
    db.register_storage(&location).unwrap();
    db.heartbeat_replica(&old,1,&[storage.clone()]).unwrap();
    db.enqueue(&job,"posix",&storage,SourceTransport::ServerLocal,&ExecutionLimits::default(),&json!({}),0).unwrap();
    location.owner_replica=Some(new.clone());
    assert!(db.register_storage(&location).is_err());
    assert!(db.transfer_local_storage(&storage,&old,&new,false,&|_|Ok(())).is_err());
    assert!(db.transfer_local_storage(&storage,&old,&new,true,&|_|Ok(())).is_err());
    let mut sql=db.connect().unwrap();
    sql.execute("UPDATE mb_cluster_replicas SET last_seen=now()-interval '3 minutes' WHERE replica_id=$1",&[&old]).unwrap();
    assert!(db.transfer_local_storage(&storage,&old,&new,true,&|_|Err("unresolved path".into())).is_err());
    assert!(db.job_storage_is_local(&old,&storage).unwrap());
    assert_eq!(db.transfer_local_storage(&storage,&old,&new,true,&|l|{assert_eq!(l.job_id,job);Ok(())}).unwrap(),1);
    db.heartbeat_replica(&old,1,&[storage.clone()]).unwrap();
    assert!(db.claim(&old,60).unwrap().is_none());
    db.heartbeat_replica(&new,1,&[storage.clone()]).unwrap();
    let lease=db.claim(&new,60).unwrap().unwrap();
    assert_eq!(lease.job_id,job);
    assert!(db.finish(&new,&job,&lease.token,true,&json!({})).unwrap());
}

// Build only operator-side local-directory profiles for disposable live CI.
// The workflow installs an actual signed POSIX module and pins its digest.
fn live_signed_posix_profile(source:&std::path::Path,profile:&std::path::Path)->serde_json::Value{
    use std::{fs,os::unix::fs::PermissionsExt,process::Command};
    let read=|field:&str|->String{
        let out=Command::new("findmnt").args(["-rn","--target"]).arg(source).args(["-o",field]).output().unwrap();
        assert!(out.status.success(),"findmnt failed for {field}");
        let result=String::from_utf8(out.stdout).unwrap().trim().to_owned();
        assert!(!result.is_empty()&&!result.contains('\n'));
        result
    };
    fs::set_permissions(profile.parent().unwrap(),fs::Permissions::from_mode(0o700)).unwrap();
    let value=json!({"provider":"posix","mount":source,"source":read("SOURCE"),
        "fs_type":read("FSTYPE"),"mount_id":read("ID").parse::<u64>().unwrap(),
        "access":"backup-read","snapshot_attested":true,"local_directory":true});
    fs::write(profile,serde_json::to_vec(&value).unwrap()).unwrap();
    fs::set_permissions(profile,fs::Permissions::from_mode(0o600)).unwrap();
    live_signed_posix_spec(profile)
}
fn live_signed_posix_spec(profile:&std::path::Path)->serde_json::Value{
    let digest=std::env::var("MB_LIVE_PG_POSIX_DIGEST").expect("mandatory signed POSIX fixture");
    assert_eq!(digest.len(),64);
    json!({"profile":profile,"module_sha256":digest,"timeout_seconds":120,"checkpoint_timeout_seconds":5})
}

#[test]
#[ignore = "requires disposable genuine PostgreSQL 16 plus age"]
fn real_pg_relocated_filesystem_job_and_encrypted_restore(){
    use crate::cluster_worker::{RecoveryContext,route};
    use multi_backup_core::{chunk_store::{Store,DEFAULT_CHUNK},local_recovery::{Registry,Entity,Kind,mark_directory}};
    use std::{fs,os::unix::fs::PermissionsExt,process::Command};
    let db=live_pg_ci_fixture();
    let tmp=tempfile::tempdir().unwrap();
    let root=fs::canonicalize(tmp.path()).unwrap();
    let keys=root.join("keys");
    fs::create_dir(&keys).unwrap();
    fs::set_permissions(&keys,fs::Permissions::from_mode(0o700)).unwrap();
    let key=keys.join("age.key");
    assert!(Command::new("age-keygen").arg("-o").arg(&key).output().unwrap().status.success());
    let recipient=String::from_utf8(Command::new("age-keygen").arg("-y").arg(&key).output().unwrap().stdout).unwrap();
    let old_store=root.join("old-store");let new_store=root.join("new-store");
    let old_source=root.join("old-source");let new_source=root.join("new-source");
    fs::create_dir(&old_source).unwrap();
    let source_id=mark_directory(&old_source).unwrap();
    let proof=b"original source after VM replacement".repeat(256);
    fs::write(old_source.join("proof.txt"),&proof).unwrap();
    Store::init(&old_store,recipient.trim(),DEFAULT_CHUNK).unwrap();
    let id=Store::open(&old_store,&key).unwrap().storage_id();
    let registry=Registry{schema:1,entities:vec![
        Entity{id:id.clone(),kind:Kind::Store,previous_path:old_store.clone(),primary:true},
        Entity{id:source_id,kind:Kind::Directory,previous_path:old_source.clone(),primary:false}
    ],search_roots:vec![root.clone()],scan_local_mounts:false};
    let tag=Uuid::new_v4().simple().to_string();
    let old=format!("old{tag}");let new=format!("new{tag}");let job=format!("job{tag}");
    db.register_storage(&StorageLocation{storage_id:id.clone(),backend:"posix".into(),
        visibility:StorageVisibility::NodeLocal,owner_replica:Some(old.clone())}).unwrap();
    db.heartbeat_replica(&old,1,&[id.clone()]).unwrap();
    let rate=ExecutionLimits{max_transfer_bytes_per_sec:Some(4096),..Default::default()};
    let signed_path=root.join("relocated-profile.json");
    db.enqueue(&job,"posix",&id,SourceTransport::ServerLocal,&rate,
        &json!({"source":old_source,"store":old_store,"identity":"/old-guest/key","label":"relocated","namespace":"fixture",
            "snapshot_attested":true,"signed":live_signed_posix_spec(&signed_path)}),0).unwrap();
    fs::rename(&old_store,&new_store).unwrap();fs::rename(&old_source,&new_source).unwrap();
    live_signed_posix_profile(&new_source,&signed_path);
    // Wrong or replacement data at historical paths must never be selected.
    fs::create_dir(&old_source).unwrap();fs::write(old_source.join("proof.txt"),b"wrong source").unwrap();
    let report=registry.discover(&key).unwrap();
    let context=RecoveryContext{report,identity:key.clone(),primary_alias:None};
    assert_eq!(context.report.primary_root().unwrap(),new_store.as_path());
    db.connect().unwrap().execute("UPDATE mb_cluster_replicas SET last_seen=now()-interval '3 minutes' WHERE replica_id=$1",&[&old]).unwrap();
    assert_eq!(db.transfer_local_storage(&id,&old,&new,true,&|l|context.validate_local_job(l)).unwrap(),1);
    db.heartbeat_replica(&new,1,&[id.clone()]).unwrap();
    let lease=db.claim(&new,120).unwrap().unwrap();
    let guard_db=db.clone();let guard_replica=new.clone();let guard_job=job.clone();let token=lease.token.clone();
    let guard=std::sync::Arc::new(move|_:bool|if guard_db.is_current(&guard_replica,&guard_job,&token).unwrap(){Ok(())}else{Err("lease lost".into())});
    let started=std::time::Instant::now();
    let result=route(&lease,guard,Some((&context,true))).unwrap();
    assert!(started.elapsed()>=std::time::Duration::from_millis(1800),"worker must enforce actual source-read bandwidth cap");
    let snapshot=result["backup_id"].as_str().unwrap();
    let store=Store::open(&new_store,&key).unwrap();
    assert!(store.verify(&key,snapshot).unwrap().healthy);
    let restored=root.join("restored");
    store.restore(&key,snapshot,None,&restored).unwrap();
    assert_eq!(fs::read(restored.join("fixture/proof.txt")).unwrap(),proof);
    assert!(db.finish(&new,&job,&lease.token,true,&result).unwrap());
    // Changing the marker after discovery invalidates the resolved source.
    fs::remove_file(new_source.join(".multi-backup-local-id")).unwrap();
    mark_directory(&new_source).unwrap();
    assert!(context.validate_local_job(&lease).is_err());
}

#[test]
#[ignore = "requires disposable genuine PostgreSQL 16"]
fn real_pg_aggregate_storage_budget_across_replicas(){
    use std::{sync::{Arc,Barrier},thread};
    let db=live_pg_ci_fixture();
    let tag=Uuid::new_v4().simple().to_string();
    let storage=format!("budget{tag}");
    let a=format!("a{tag}");let b=format!("b{tag}");
    db.register_storage(&StorageLocation{storage_id:storage.clone(),backend:"posix".into(),
        visibility:StorageVisibility::Shared,owner_replica:None}).unwrap();
    db.configure_storage_budget(&storage,2,8192).unwrap();
    for replica in [&a,&b]{db.heartbeat_replica(replica,4,&[storage.clone()]).unwrap();}
    let rate=ExecutionLimits{max_transfer_bytes_per_sec:Some(6144),..Default::default()};
    for n in 0..2{db.enqueue(&format!("bounded{n}{tag}"),"posix",&storage,SourceTransport::ServerLocal,&rate,&json!({}),0).unwrap();}
    db.enqueue(&format!("unbounded{tag}"),"posix",&storage,SourceTransport::ServerLocal,&ExecutionLimits::default(),&json!({}),100).unwrap();
    let barrier=Arc::new(Barrier::new(3));
    let handles=[a.clone(),b.clone()].into_iter().map(|replica|{
        let db=db.clone();let barrier=barrier.clone();
        thread::spawn(move||{barrier.wait();let lease=db.claim(&replica,60).unwrap();(replica,lease)})
    }).collect::<Vec<_>>();
    barrier.wait();
    let mut claims=handles.into_iter().filter_map(|h|{let (replica,lease)=h.join().unwrap();lease.map(|l|(replica,l))}).collect::<Vec<_>>();
    assert_eq!(claims.len(),1,"sum of reserved input rates must not exceed storage limit");
    let (owner,lease)=claims.pop().unwrap();
    assert!(db.configure_storage_budget(&storage,3,16384).is_err());
    let other=if owner==a{&b}else{&a};
    db.connect().unwrap().execute("UPDATE mb_cluster_jobs SET lease_until=now()-interval '1 second' WHERE job_id=$1",&[&lease.job_id]).unwrap();
    db.quarantine_expired().unwrap();
    assert!(db.claim(other,60).unwrap().is_none(),"quarantine still holds budget");
    db.connect().unwrap().execute("UPDATE mb_cluster_replicas SET last_seen=now()-interval '3 minutes' WHERE replica_id=$1",&[&owner]).unwrap();
    assert!(db.recover_quarantined(&lease.job_id,&owner,lease.attempts,true,true).unwrap());
    let next=db.claim(other,60).unwrap().unwrap();
    assert!(next.job_id.starts_with("bounded"));
    assert!(db.finish(other,&next.job_id,&next.token,true,&json!({})).unwrap());
    let last=db.claim(other,60).unwrap().unwrap();
    assert!(db.finish(other,&last.job_id,&last.token,true,&json!({})).unwrap());
    assert!(db.claim(other,60).unwrap().is_none(),"unlimited job cannot bypass configured budget");
    db.configure_storage_budget(&storage,1,4096).unwrap();
}


#[test]
#[ignore = "requires disposable genuine PostgreSQL 16"]
fn real_pg_endpoint_budget_aliases_independent_jobs(){
    use std::{sync::{Arc,Barrier},thread};
    let db=live_pg_ci_fixture();
    let tag=Uuid::new_v4().simple().to_string();
    let a=format!("a{tag}");let b=format!("b{tag}");
    let d1=format!("d1{tag}");let d2=format!("d2{tag}");
    let group=format!("g{tag}");
    let p1=format!("/fixture/{tag}/source-a");let p2=format!("/fixture/{tag}/source-b");
    for storage in [&d1,&d2]{
        db.register_storage(&StorageLocation{storage_id:storage.clone(),backend:"posix".into(),
            visibility:StorageVisibility::Shared,owner_replica:None}).unwrap();
    }
    for replica in [&a,&b]{db.heartbeat_replica(replica,4,&[d1.clone(),d2.clone()]).unwrap();}
    db.configure_endpoint_budget("source",&group,Some(2),Some(8192),&[p1.clone(),p2.clone()]).unwrap();
    // Two aliases representing one destination share a stricter policy.
    db.configure_endpoint_budget("destination",&group,Some(1),None,&[d1.clone(),d2.clone()]).unwrap();
    for (n,(source,destination)) in [(&p1,&d1),(&p2,&d2)].into_iter().enumerate(){
        db.enqueue(&format!("endpoint{n}{tag}"),"posix",destination,SourceTransport::ServerLocal,
            &ExecutionLimits::default(),&json!({"source":source}),0).unwrap();
    }
    let barrier=Arc::new(Barrier::new(3));
    let handles=[a.clone(),b.clone()].into_iter().map(|replica|{
        let db=db.clone();let barrier=barrier.clone();
        thread::spawn(move||{barrier.wait();let claim=db.claim(&replica,60).unwrap();(replica,claim)})
    }).collect::<Vec<_>>();
    barrier.wait();
    let mut claims=handles.into_iter().filter_map(|h|{let (r,l)=h.join().unwrap();l.map(|lease|(r,lease))}).collect::<Vec<_>>();
    assert_eq!(claims.len(),1,"destination aliases must share one parallel slot");
    let (owner,lease)=claims.pop().unwrap();
    assert_eq!(lease.limits["max_transfer_bytes_per_sec"],4096);
    let policies=db.endpoint_budgets().unwrap();
    let source=policies["policies"].as_array().unwrap().iter()
        .find(|p|p["direction"]=="source"&&p["endpoint_id"]==group).unwrap();
    assert_eq!(source["active_jobs"],1);
    assert_eq!(source["reserved_bps"],"4096");
    assert_eq!(source["max_bps"],"8192");
    assert_eq!(source["aliases"].as_array().unwrap().len(),2);
    let requested:serde_json::Value=db.connect().unwrap().query_one(
        "SELECT execution_limits FROM mb_cluster_jobs WHERE job_id=$1",&[&lease.job_id]).unwrap().get(0);
    assert!(requested["max_transfer_bytes_per_sec"].is_null(),"job policy must remain unchanged");
    assert!(db.configure_endpoint_budget("source",&group,None,None,&[]).is_err());
    assert!(db.configure_endpoint_budget("destination",&group,None,None,&[]).is_err());
    let other=if owner==a{&b}else{&a};
    db.connect().unwrap().execute("UPDATE mb_cluster_jobs SET lease_until=now()-interval '1 second' WHERE job_id=$1",&[&lease.job_id]).unwrap();
    db.quarantine_expired().unwrap();
    assert!(db.claim(other,60).unwrap().is_none(),"expired writer retains endpoint reservation");
    db.connect().unwrap().execute("UPDATE mb_cluster_replicas SET last_seen=now()-interval '3 minutes' WHERE replica_id=$1",&[&owner]).unwrap();
    assert!(db.recover_quarantined(&lease.job_id,&owner,lease.attempts,true,true).unwrap());
    db.configure_endpoint_budget("destination",&group,None,None,&[]).unwrap();
    // Two independent replicas may now run, but both inherit a 4096 B/s cap.
    db.heartbeat_replica(&owner,4,&[d1.clone(),d2.clone()]).unwrap();
    let first=db.claim(&owner,60).unwrap().unwrap();
    let second=db.claim(other,60).unwrap().unwrap();
    for claimed in [&first,&second]{assert_eq!(claimed.limits["max_transfer_bytes_per_sec"],4096);}
    db.enqueue(&format!("third{tag}"),"posix",&d2,SourceTransport::ServerLocal,
        &ExecutionLimits::default(),&json!({"source":p2}),0).unwrap();
    assert!(db.claim(other,60).unwrap().is_none(),"source aliases share slots across destinations");
    assert!(db.finish(&owner,&first.job_id,&first.token,true,&json!({})).unwrap());
    assert!(db.finish(other,&second.job_id,&second.token,true,&json!({})).unwrap());
    db.configure_endpoint_budget("source",&group,None,None,&[]).unwrap();
    let unrestricted=db.claim(other,60).unwrap().unwrap();
    assert!(unrestricted.limits["max_transfer_bytes_per_sec"].is_null());
    assert!(db.finish(other,&unrestricted.job_id,&unrestricted.token,true,&json!({})).unwrap());
}


#[test]
#[ignore = "requires disposable genuine PostgreSQL 16 plus age"]
fn real_pg_endpoint_inherited_rate_two_encrypted_jobs(){
    use crate::cluster_worker::route;
    use multi_backup_core::chunk_store::{Store,DEFAULT_CHUNK};
    use std::{fs,os::unix::fs::PermissionsExt,process::Command,sync::{Arc,Barrier},thread,time::{Instant,Duration}};
    let db=live_pg_ci_fixture();
    let temp=tempfile::tempdir().unwrap();
    let root=fs::canonicalize(temp.path()).unwrap();
    let tag=Uuid::new_v4().simple().to_string();
    let source=root.join("source");
    fs::create_dir(&source).unwrap();
    let proof=vec![42u8;12288];
    fs::write(source.join("proof.bin"),&proof).unwrap();
    let keys=root.join("keys");
    fs::create_dir(&keys).unwrap();
    fs::set_permissions(&keys,fs::Permissions::from_mode(0o700)).unwrap();
    let identity=keys.join("identity.age");
    assert!(Command::new("age-keygen").arg("-o").arg(&identity).output().unwrap().status.success());
    let recipient=String::from_utf8(Command::new("age-keygen").arg("-y").arg(&identity).output().unwrap().stdout).unwrap();
    let signed=live_signed_posix_profile(&source,&root.join("rate-profile.json"));
    let source_alias=source.to_str().unwrap().to_string();
    let group=format!("rate{tag}");
    db.configure_endpoint_budget("source",&group,Some(2),Some(8192),&[source_alias]).unwrap();
    let mut tasks=Vec::new();
    for n in 0..2{
        let replica=format!("rep{n}{tag}");
        let job=format!("ratejob{n}{tag}");
        let store_path=root.join(format!("store{n}"));
        Store::init(&store_path,recipient.trim(),DEFAULT_CHUNK).unwrap();
        let store_id=Store::open(&store_path,&identity).unwrap().storage_id();
        db.register_storage(&StorageLocation{storage_id:store_id.clone(),backend:"posix".into(),visibility:StorageVisibility::NodeLocal,owner_replica:Some(replica.clone())}).unwrap();
        db.heartbeat_replica(&replica,1,&[store_id.clone()]).unwrap();
        db.enqueue(&job,"posix",&store_id,SourceTransport::ServerLocal,&ExecutionLimits::default(),
            &json!({"source":source,"store":store_path,"identity":identity,"label":"endpoint rate","namespace":"fixture",
                "snapshot_attested":true,"signed":signed}),0).unwrap();
        let lease=db.claim(&replica,120).unwrap().unwrap();
        assert_eq!(lease.limits["max_transfer_bytes_per_sec"],4096);
        tasks.push((replica,job,store_path,lease));
    }
    let barrier=Arc::new(Barrier::new(3));
    let handles=tasks.into_iter().map(|(replica,job,store_path,lease)|{
        let db=db.clone();let barrier=barrier.clone();
        let key=identity.clone();let proof=proof.clone();
        thread::spawn(move||{
            let guard_db=db.clone();let guard_replica=replica.clone();let guard_job=job.clone();let token=lease.token.clone();
            let guard=Arc::new(move|_:bool|if guard_db.is_current(&guard_replica,&guard_job,&token).unwrap(){Ok(())}else{Err("lease lost".into())});
            barrier.wait();
            let start=Instant::now();
            let result=route(&lease,guard,None).unwrap();
            assert!(start.elapsed()>=Duration::from_millis(2700),"inherited rate must pace real payload, not just admission");
            let id=result["backup_id"].as_str().unwrap();
            let store=Store::open(&store_path,&key).unwrap();
            assert!(store.verify(&key,id).unwrap().healthy);
            let restored=store_path.with_extension("recovered");
            store.restore(&key,id,None,&restored).unwrap();
            assert_eq!(fs::read(restored.join("fixture/proof.bin")).unwrap(),proof);
            assert!(db.finish(&replica,&job,&lease.token,true,&result).unwrap());
        })
    }).collect::<Vec<_>>();
    barrier.wait();
    for h in handles{h.join().unwrap();}
    db.configure_endpoint_budget("source",&group,None,None,&[]).unwrap();
}


#[test]
#[ignore = "requires disposable genuine PostgreSQL 16"]
fn real_pg_external_endpoint_reservations(){
    use std::{sync::{Arc,Barrier},thread};
    let db=live_pg_ci_fixture();
    let tag=Uuid::new_v4().simple().to_string();
    let source=format!("agent:agent{tag}");let alias=format!("agent:other{tag}");
    let group=format!("ext{tag}");
    db.configure_endpoint_budget("source",&group,Some(2),Some(8192),&[source.clone(),alias.clone()]).unwrap();
    let barrier=Arc::new(Barrier::new(4));
    let handles=[source.clone(),alias.clone(),source.clone()].into_iter().map(|selector|{
        let db=db.clone();let barrier=barrier.clone();
        thread::spawn(move||{barrier.wait();db.reserve_external(Some(&selector),Some("agent:spool"),None).unwrap()})
    }).collect::<Vec<_>>();
    barrier.wait();
    let mut tickets=handles.into_iter().filter_map(|h|h.join().unwrap()).collect::<Vec<_>>();
    assert_eq!(tickets.len(),2);
    assert!(tickets.iter().all(|t|t.rate==Some(4096)));
    assert!(db.configure_endpoint_budget("source",&group,None,None,&[]).is_err());
    let policies=db.endpoint_budgets().unwrap();
    let policy=policies["policies"].as_array().unwrap().iter().find(|p|p["endpoint_id"]==group).unwrap();
    assert_eq!(policy["active_jobs"],2);
    assert_eq!(policy["reserved_bps"],"8192");
    let abandoned=tickets.pop().unwrap();
    let id=abandoned.ticket.clone();
    // Simulate process death: Drop is never run, no expiry may free capacity.
    std::mem::forget(abandoned);
    assert!(db.reserve_external(Some(&alias),None,None).unwrap().is_none());
    drop(tickets);
    assert!(db.release_external(&id).unwrap());
    db.configure_endpoint_budget("source",&group,None,None,&[]).unwrap();
    let unrestricted=db.reserve_external(Some(&source),None,None).unwrap().unwrap();
    assert_eq!(unrestricted.rate,None);
    assert!(db.configure_endpoint_budget("source",&group,Some(1),None,&[source]).is_err());
    drop(unrestricted);
}

#[test]
#[ignore = "requires disposable genuine PostgreSQL 16"]
fn real_pg_cloud_directional_reservations(){
    let db=live_pg_ci_fixture();
    let tag=Uuid::new_v4().simple().to_string();
    let group=format!("cloud{tag}");
    let aliases=["cloud:dropbox".to_string(),"cloud:box".to_string()];
    db.configure_endpoint_budget("source",&group,Some(2),Some(8192),&aliases).unwrap();
    db.configure_endpoint_budget("destination",&group,Some(1),Some(2048),&aliases).unwrap();
    let write=db.reserve_external(Some("cloud:dropbox"),Some("cloud:dropbox"),None).unwrap().unwrap();
    assert_eq!(write.rate,Some(2048));
    let read=db.reserve_external(Some("cloud:box"),None,None).unwrap().unwrap();
    assert_eq!(read.rate,Some(4096));
    assert!(db.reserve_external(Some("cloud:box"),Some("cloud:box"),None).unwrap().is_none());
    assert!(db.reserve_external(None,Some("cloud:box"),None).unwrap().is_none());
    drop(write);drop(read);
    db.configure_endpoint_budget("source",&group,None,None,&[]).unwrap();
    db.configure_endpoint_budget("destination",&group,None,None,&[]).unwrap();
}

#[test]
#[ignore = "requires an isolated PostgreSQL 16 session table, single-threaded test suite"]
fn real_pg_session_limit_expiry_and_concurrent_admission() {
    let db = live_pg_ci_fixture();
    let mut sql = db.connect().unwrap();
    let principal = format!("oidc:{}", Uuid::new_v4().simple());
    let active: i64 = sql.query_one(
        "SELECT count(*) FROM mb_cluster_sessions WHERE expires_at>now()", &[]).unwrap().get(0);
    let fill = crate::SESSION_LIMIT as i64 - active - 1;
    assert!(fill > 0);
    sql.execute("INSERT INTO mb_cluster_sessions (token_sha256,user_id,csrf_token,expires_at)
        SELECT $1||'-'||n::text,$1,'fixture',now()+interval '1 hour' FROM generate_series(1,$2::bigint) n",
        &[&principal, &fill]).unwrap();
    let start = std::sync::Arc::new(std::sync::Barrier::new(2));
    let jobs: Vec<_> = (0..2).map(|_| {
        let (db, user, start) = (db.clone(), principal.clone(), start.clone());
        std::thread::spawn(move || {
            let token = crate::random_token();
            start.wait();
            let accepted = db.put_session(&token, &user, &crate::random_token()).unwrap();
            (token, accepted)
        })
    }).collect();
    let rows: Vec<_> = jobs.into_iter().map(|j| j.join().unwrap()).collect();
    assert_eq!(rows.iter().filter(|r| r.1).count(), 1);
    for (token, accepted) in &rows {
        assert_eq!(db.get_session(token).unwrap().is_some(), *accepted);
    }
    sql.execute("UPDATE mb_cluster_sessions SET expires_at=now()-interval '1 minute' WHERE user_id=$1",
                &[&principal]).unwrap();
    let fresh = crate::random_token();
    assert!(db.put_session(&fresh, &principal, &crate::random_token()).unwrap());
    assert_eq!(sql.query_one("SELECT count(*) FROM mb_cluster_sessions WHERE user_id=$1",
                             &[&principal]).unwrap().get::<_,i64>(0), 1);
    db.delete_session(&fresh).unwrap();
    assert!(db.get_session(&fresh).unwrap().is_none());
}

/// Two distinct HTTP listeners and state objects, sharing only the PostgreSQL
/// session authority. The loopback client disables proxies and redirects.
#[test]
#[ignore = "requires disposable genuine PostgreSQL 16"]
fn real_pg_http_replica_logout_rotation_and_stale_cache() {
    use crate::{security::SecurityPolicy, AppConfig, AppState};
    use axum::{http::StatusCode, routing::{get, post}, Router};
    use std::{collections::HashMap, fs, sync::{Arc, Mutex}, time::{Duration, Instant}};
    let db = live_pg_ci_fixture();
    let temp = tempfile::tempdir().unwrap();
    let token = crate::random_token();
    let csrf = crate::random_token();
    let user = "ciadmin";
    let origin = "http://127.0.0.1:8080";
    assert!(db.put_session(&token, user, &csrf).unwrap());
    let replica = |id: &str| {
        let root = temp.path().join(id);
        fs::create_dir(&root).unwrap();
        let mut sessions = HashMap::new();
        // Leave an apparently valid local session behind on both replicas.
        sessions.insert(token.clone(), crate::Session {
            user: user.into(), csrf: csrf.clone(), until: Instant::now()+Duration::from_secs(60),
        });
        AppState(Arc::new(AppConfig{
            name: user.into(), password_hash: String::new(), origin: origin.into(),
            security: SecurityPolicy::from_env(origin).unwrap(),
            cloud_config: None, cloud_write_enabled: false, cloud_delete_enabled: false,
            cloud_recovery_enabled: false, expected_storage_id: None, identity: None,
            immutable_vault_root: None, s3_vault_config: None, exports: root.join("exports"),
            audit: root.join("audit.log"), root, smtp: None, dav: None, ldap: None, oidc: None,
            pending_oidc: Mutex::new(HashMap::new()), sessions: Mutex::new(sessions),
            failed_logins: Mutex::new(HashMap::new()), last_smtp_test: Mutex::new(None),
            cluster: Some(db.clone()), agent_proxy_key: None,
        }))
    };
    let a = replica("one");
    let b = replica("two");
    let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
    runtime.block_on(async {
        let mut urls = Vec::new();
        let mut servers = Vec::new();
        for state in [a.clone(), b.clone()] {
            let router = Router::new().route("/capabilities", get(crate::plugin_catalog))
                .route("/logout", post(crate::logout)).with_state(state);
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            urls.push(format!("http://{}", listener.local_addr().unwrap()));
            servers.push(tokio::spawn(async move { axum::serve(listener, router).await.unwrap() }));
        }
        let client = reqwest::Client::builder().no_proxy().redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(10)).build().unwrap();
        let cookie = format!("mb_session={token}");
        let access = |i: usize| client.get(format!("{}/capabilities", urls[i])).header("cookie", &cookie);
        let logout = |site: &str, proof: &str| client.post(format!("{}/logout", urls[0]))
            .header("origin", site).header("x-csrf-token", proof).header("cookie", &cookie);
        for i in 0..2 {
            assert_eq!(access(i).send().await.unwrap().status(), StatusCode::OK);
        }
        for denied in [logout("https://other.invalid", &csrf), logout(origin, "wrong")] {
            assert_eq!(denied.send().await.unwrap().status(), StatusCode::FORBIDDEN);
            assert_eq!(access(1).send().await.unwrap().status(), StatusCode::OK);
        }
        let out = logout(origin, &csrf).send().await.unwrap();
        assert_eq!(out.status(), StatusCode::SEE_OTHER);
        assert!(out.headers()["set-cookie"].to_str().unwrap().contains("Max-Age=0"));
        for i in 0..2 {
            assert_eq!(access(i).send().await.unwrap().status(), StatusCode::UNAUTHORIZED);
        }
        assert_eq!(logout(origin, &csrf).send().await.unwrap().status(), StatusCode::FORBIDDEN);
        for server in servers { server.abort(); }
    });
    assert!(b.0.sessions.lock().unwrap().contains_key(&token));
    assert!(db.get_session(&token).unwrap().is_none());
    let previous = a.0.root.join("rotated.log");
    fs::rename(&a.0.audit, &previous).unwrap();
    crate::audit(&a.0, "rotation");
    for (path, expected) in [(&previous, "logout"), (&a.0.audit, "rotation")] {
        let text = fs::read_to_string(path).unwrap();
        assert!(!text.contains(&csrf) && !text.contains(&token));
        let row: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(row["event"], expected);
        assert_eq!(row.as_object().unwrap().len(), 3);
        #[cfg(unix)] {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(fs::metadata(path).unwrap().permissions().mode() & 0o077, 0);
        }
    }
}
