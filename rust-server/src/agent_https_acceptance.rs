//! Dedicated, ignored PG16 + TLS experiment. No production switches, network
//! credentials or AFS cell. The peer binds only to an ephemeral loopback port.
use crate::{agent_api, agent_registry as agent, cluster::{Database, live_pg_ci_fixture}};
use axum::{body::{Body, to_bytes}, response::Response};
use hyper::{Request, body::Incoming, server::conn::http1, service::service_fn};
use hyper_util::rt::TokioIo;
use multi_backup_core::agent_protocol as wire;
use rustls::pki_types::{CertificateDer, PrivatePkcs8KeyDer};
use serde_json::json;
use std::{env, fs, io, os::unix::fs::OpenOptionsExt, io::Write, path::Path,
          process::Command, sync::{Arc, mpsc}, time::Duration};
use tokio_rustls::TlsAcceptor;
use uuid::Uuid;

fn private(path: &Path, data: &[u8]) {
    fs::OpenOptions::new().create_new(true).write(true).mode(0o600)
        .open(path).unwrap().write_all(data).unwrap();
}

fn tls_peer(root: &Path) -> TlsAcceptor {
    let cert=CertificateDer::from(fs::read(root.join("leaf.der")).unwrap());
    let key=PrivatePkcs8KeyDer::from(fs::read(root.join("key.der")).unwrap());
    let provider=rustls::crypto::aws_lc_rs::default_provider();
    let config=rustls::ServerConfig::builder_with_provider(Arc::new(provider))
        .with_safe_default_protocol_versions().unwrap().with_no_client_auth()
        .with_single_cert(vec![cert],key.into()).unwrap();
    TlsAcceptor::from(Arc::new(config))
}

fn change(db: &Database, id: &str, action: &str) {
    let sql=match action {
        "revoked_queued" | "revoked" | "during" =>
            "UPDATE mb_agent_profiles SET approved=false WHERE agent_id=$1",
        "changed_queued" =>
            "UPDATE mb_agent_profiles SET profile_sha256=repeat('0',64) WHERE agent_id=$1",
        "during_lease" =>
            "UPDATE mb_agent_pull_jobs SET lease_until=now()+interval '20 minutes'
             WHERE agent_id=$1 AND state='leased'",
        "expired" | "reissued" =>
            "UPDATE mb_agent_pull_jobs SET lease_until=now()-interval '1 second'
             WHERE agent_id=$1 AND state='leased'",
        "device" => {
            assert!(agent::set_approval(db,id,false,true).unwrap());
            return;
        }
        _ => unreachable!(),
    };
    assert_eq!(db.connect().unwrap().execute(sql,&[&id]).unwrap(),1);
}

async fn serve_request(req: Request<Incoming>, db: Database, id: String,
                       case: &'static str, first: bool, observed: mpsc::Sender<u16>)
    -> io::Result<Response> {
    let (parts,stream)=req.into_parts();
    if parts.method==hyper::Method::GET && parts.uri.path()=="/api/agents/poll" {
        let response=agent_api::poll_registry(db.clone(),parts.headers).await;
        if first && matches!(case,"revoked"|"expired"|"reissued"|"device") {
            tokio::task::spawn_blocking(move||change(&db,&id,case)).await.unwrap();
        }
        observed.send(response.status().as_u16()).unwrap();
        return Ok(response);
    }
    assert_eq!(parts.method,hyper::Method::POST);
    if parts.uri.path()==wire::copy::ROUTE {
        let replay=parts.headers.clone();
        let mut response=agent_api::reconcile_registry(db.clone(),parts.headers,Body::new(stream)).await;
        observed.send(response.status().as_u16()).unwrap();
        if case=="lost" {
            let unexpected=agent_api::reconcile_registry(db.clone(),replay.clone(),Body::from("nonempty")).await;
            assert_eq!(unexpected.status(),400);
            let again=agent_api::reconcile_registry(db,replay,Body::empty()).await;
            assert_eq!(again.status(),409);
        }
        if case=="check_reply" {
            *response.body_mut()=Body::from("{}");
            response.headers_mut().remove(hyper::header::CONTENT_LENGTH);
        }
        return Ok(response);
    }
    assert_eq!(parts.uri.path(),"/api/agents/upload");
    let mut body=Body::new(stream);
    // Perform fault injection only when the production handler starts reading,
    // i.e. after signature, approved-profile, lease and budget checks.
    if matches!(case,"altered"|"short"|"during"|"during_lease") {
        let registry=db.clone();
        let original=body;
        body=Body::from_stream(futures_util::stream::once(async move {
            let mut data=to_bytes(original,1024*1024).await.unwrap().to_vec();
            match case {
                "altered" => *data.last_mut().unwrap()^=1,
                "short" => data.truncate(data.len()/2),
                "during" | "during_lease" => tokio::task::spawn_blocking(move||
                    change(&registry,&id,case)).await.unwrap(),
                _ => unreachable!(),
            }
            Ok::<_,io::Error>(bytes::Bytes::from(data))
        }));
    }
    let mut response=agent_api::upload_to_registry(db,parts.headers,body).await;
    observed.send(response.status().as_u16()).unwrap();
    if matches!(case,"lost"|"lost_push") {
        // Drop the transport after the real commit, before any response headers.
        return Err(io::Error::new(io::ErrorKind::ConnectionAborted,"injected ACK loss"));
    }
    if case=="empty" || case.starts_with("check_") {
        *response.body_mut()=Body::from("{}");
        response.headers_mut().remove(hyper::header::CONTENT_LENGTH);
    }
    Ok(response)
}

#[test]
#[ignore = "dedicated ephemeral PG16, age, native agent and TLS fixture"]
fn loopback_https_receipts_and_recovery() {
    https_matrix(false);
}

#[path = "windows_peer.rs"]
mod windows_peer;

#[test]
#[ignore = "native Windows peer, disposable Linux PG16 and ephemeral TLS"]
fn windows_to_unix_pg16() {
    https_matrix(true);
}

fn https_matrix(windows: bool) {
    let db=live_pg_ci_fixture();
    let root=std::path::PathBuf::from(env::var_os("MB_HTTPS_ROOT").unwrap());
    let server=root.join("server");
    assert_eq!(std::path::PathBuf::from(env::var_os("MULTI_BACKUP_AGENT_UPLOAD_ROOT").unwrap()),server);
    assert_eq!(fs::read_dir(&server).unwrap().count(),0);
    let encrypted=fs::read(root.join("payload.age")).unwrap();
    let recipient=fs::read_to_string(root.join("recipient")).unwrap();
    let tls=tls_peer(&root);
    let runtime=tokio::runtime::Runtime::new().unwrap();
    let cases: &[(&str,&[u16])]=&[
        ("untrusted",&[0]), ("push",&[201]), ("pull",&[200,201]),
        ("revoked_queued",&[200]), ("changed_queued",&[200]),
        ("revoked",&[200,403]), ("device",&[200,401]), ("expired",&[200,403]),
        ("reissued",&[200,200,403]), ("altered",&[200,401]), ("short",&[200,400]),
        ("collision",&[200,409]), ("during",&[200,503]), ("during_lease",&[200,503,409]),
        ("empty",&[200,201,200]), ("lost",&[200,201,200]), ("lost_push",&[201,200]),
        ("check_extended",&[200,201,200]), ("check_ceiling",&[200,201,409]),
        ("check_reply",&[200,201,200]), ("check_local",&[200,201,409]),
        ("check_remote",&[200,201,409]), ("check_link",&[200,201,409]),
        ("check_device",&[200,201,409]), ("check_profile",&[200,201,409]),
        ("check_owner",&[200,201,409]), ("check_pin",&[200,201,409]),
        ("check_path",&[200,201,409]), ("check_source",&[200,201,409]),
        // Unsafe local files must fail before a comparison request or nonce.
        ("check_local_mode",&[200,201]), ("check_local_symlink",&[200,201]),
        ("check_server_mode",&[200,201,409]), ("check_server_symlink",&[200,201,409]),
        ("check_server_spool",&[200,201,409]),
    ];
    let mut executed = 0;
    for &(case,statuses) in cases {
        // A second NTFS name is a hard link. The Unix fixture uses a symlink.
        let case = match (windows, case) {
            (true, "check_local_mode") => "check_local_acl",
            (true, "check_local_symlink") => "check_local_link",
            _ => case,
        };
        executed += 1;
        let dir=tempfile::tempdir_in(&root).unwrap();
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(dir.path(),fs::Permissions::from_mode(0o700)).unwrap();
        let push=matches!(case,"push"|"lost_push");
        let compare=case.starts_with("check_") || matches!(case,"empty"|"lost"|"lost_push"|"during_lease");
        let id=format!("agent{}",Uuid::new_v4().simple());
        let backup=wire::hex_sha(Uuid::new_v4().as_bytes());
        let path=server.join(format!("{backup}.age"));
        let (key,public)=wire::device_keypair();
        let enroll=agent::register(&db,&agent::Enrollment{
            agent_id:id.clone(),owner_user:"operator".into(),device_public_key:public,
        }).unwrap();
        assert!(agent::set_approval(&db,&id,true,false).unwrap());
        private(&dir.path().join("key"),&key);
        private(&dir.path().join("token"),enroll["token_once"].as_str().unwrap().as_bytes());
        let local=dir.path().join(format!("pending-afs-{backup}.age"));
        private(&local,&encrypted);
        let profile=serde_json::to_vec(&json!({
            "id":"daily","recipient":recipient.trim(),"enable_push":true,
            "job":{"id":"daily","cell":"example.com","volume":"test",
                "auth":{"type":"existing_token"},"execution":{"type":"managed_agent","agent_id":id},
                "mode":{"kind":"full"}}
        })).unwrap();
        let hash=wire::hex_sha(&profile);
        private(&dir.path().join("daily.json"),&profile);
        assert!(agent::approve_profile(&db,&agent::ProfileApproval{
            agent_id:id.clone(),profile_id:"daily".into(),profile_sha256:hash.clone(),
            provider:"afs".into(),
        }).unwrap());
        if case!="untrusted" && !push {
            agent::enqueue_pull(&db,&agent::PullJob{
                agent_id:id.clone(),profile_id:"daily".into(),profile_sha256:hash.clone(),
            }).unwrap();
        }
        if matches!(case,"revoked_queued"|"changed_queued") { change(&db,&id,case); }
        if case=="collision" { private(&path,b"existing object"); }

        let listener=runtime.block_on(tokio::net::TcpListener::bind("127.0.0.1:0")).unwrap();
        let port=listener.local_addr().unwrap().port();
        let (tx,rx)=mpsc::channel();
        let (acceptor,registry,device)=(tls.clone(),db.clone(),id.clone());
        let count=statuses.len();
        let peer=runtime.spawn(async move {
            for n in 0..count {
                let (tcp,_)=listener.accept().await.unwrap();
                let Ok(socket)=acceptor.accept(tcp).await else {
                    assert_eq!(case,"untrusted");
                    tx.send(0).unwrap();
                    continue;
                };
                let (db,id,record)=(registry.clone(),device.clone(),tx.clone());
                let service=service_fn(move |req|serve_request(req,db.clone(),id.clone(),case,n==0,record.clone()));
                let result=http1::Builder::new().keep_alive(false)
                    .serve_connection(TokioIo::new(socket),service).await;
                if matches!(case,"lost"|"lost_push") && n+2==count { assert!(result.is_err()); }
            }
        });
        let ca=if case=="untrusted" {"other.pem"} else {"ca.pem"};
        if windows {
            windows_peer::exchange(case, "upload", json!({
                "agent": id, "port": port, "backup": backup, "case": case,
            }), dir.path(), &root.join(ca), &backup);
        } else {
            let child=Command::new(env::var_os("MB_AGENT_TEST_BIN").unwrap())
                .env_clear().env("SSL_CERT_FILE",root.join(ca)).env("MB_TEST_DIR",dir.path())
                .env("MB_TEST_AGENT",&id).env("MB_TEST_BACKUP",&backup).env("MB_TEST_CASE",case)
                .env("MB_TEST_PORT",port.to_string())
                .args(["--ignored","--exact","tests::loopback_agent_upload","--nocapture"])
                .output().unwrap();
            assert!(child.status.success() && String::from_utf8_lossy(&child.stdout)
                .contains("MB_AGENT_FIXTURE_OK"),"agent fixture failed for {case}: {}",
                String::from_utf8_lossy(&child.stderr));
        }
        if compare {
            // The producer has exited. Use a separate production CLI process
            // with only its private on-disk configuration and the backup ID.
            let config=dir.path().join("agent.json");
            private(&config,&serde_json::to_vec(&json!({
                "agent_id":id,"user":"operator","server_url":format!("https://127.0.0.1:{port}"),
                "signing_key":dir.path().join("key"),"token_file":dir.path().join("token"),
                "sequence_file":dir.path().join("sequence"),"profiles_dir":dir.path(),
                "spool_dir":dir.path()
            })).unwrap());
            let mut changed=encrypted.clone();
            *changed.last_mut().unwrap()^=1;
            let mutate=|sql:&str|assert_eq!(db.connect().unwrap().execute(sql,&[&id]).unwrap(),1);
            let previous_sequence=fs::read(dir.path().join("sequence")).unwrap();
            let replace_with_alias=|target: &Path| {
                let original=target.with_extension("original");
                fs::rename(target,&original).unwrap();
                std::os::unix::fs::symlink(original,target).unwrap();
            };
            match case {
                "check_local_mode" => fs::set_permissions(&local,fs::Permissions::from_mode(0o640)).unwrap(),
                "check_local_symlink" => replace_with_alias(&local),
                "check_server_mode" => fs::set_permissions(&path,fs::Permissions::from_mode(0o640)).unwrap(),
                "check_server_symlink" => replace_with_alias(&path),
                "check_server_spool" => fs::set_permissions(&server,fs::Permissions::from_mode(0o750)).unwrap(),
                "check_local" => fs::write(&local,&changed).unwrap(),
                "check_remote" => fs::write(&path,&changed).unwrap(),
                "check_link" => fs::hard_link(&path,dir.path().join("extra-link")).unwrap(),
                "check_profile" => change(&db,&id,"revoked"),
                "check_device" => change(&db,&id,"device"),
                "check_pin" => change(&db,&id,"changed_queued"),
                "check_owner" => mutate("UPDATE mb_agent_uploads SET owner_user='another' WHERE agent_id=$1"),
                "check_source" => mutate("UPDATE mb_agent_uploads SET volume='different' WHERE agent_id=$1"),
                "check_path" => mutate("UPDATE mb_agent_uploads SET blob_path='other.age' WHERE agent_id=$1"),
                _ => {}
            }
            let before=fs::read(&local).unwrap();
            let remote=fs::read(&path).unwrap();
            let (success, stdout) = if windows {
                windows_peer::exchange(case, "compare", json!({"case": case, "backup": backup}),
                                       dir.path(), &root.join(ca), &backup)
            } else {
                let mut cli=Command::new(env::var_os("MB_AGENT_CLI").unwrap());
                cli
                    .env_clear().env("SSL_CERT_FILE",root.join("ca.pem"))
                    .args(["reconcile","--config"]).arg(&config)
                    .args(["--profile","daily","--backup-id",&backup]);
                if case=="check_extended" { cli.args(["--server-seconds","900"]); }
                if case=="check_ceiling" { cli.args(["--server-seconds","901"]); }
                let outcome=cli.output().unwrap();
                if outcome.status.success() != matches!(case,"lost"|"lost_push"|"empty"|"check_extended") {
                    eprintln!("comparison failed for {case}: {}", String::from_utf8_lossy(&outcome.stderr));
                }
                (outcome.status.success(), outcome.stdout)
            };
            if case=="check_server_spool" {
                fs::set_permissions(&server,fs::Permissions::from_mode(0o700)).unwrap();
            }
            if matches!(case,"check_local_mode"|"check_local_symlink") {
                assert_eq!(fs::read(dir.path().join("sequence")).unwrap(),previous_sequence);
            }
            if case=="check_local_symlink" { assert!(local.is_symlink()); }
            if case=="check_server_symlink" { assert!(path.is_symlink()); }
            let matched=matches!(case,"lost"|"lost_push"|"empty"|"check_extended");
            assert_eq!(success, matched, "comparison outcome for {case}");
            if matched {
                let report:serde_json::Value=serde_json::from_slice(&stdout).unwrap();
                assert_eq!(report,json!({"registered_copy_matches":true,"local_retained":true,
                                         "backup_id":backup,"encrypted_bytes":encrypted.len()}));
            } else {
                assert!(stdout.is_empty());
            }
            assert_eq!(fs::read(&local).unwrap(),before);
            assert_eq!(fs::read(&path).unwrap(),remote);
            println!("HTTPS_COMPARE={case} MATCH={matched} BOTH_RETAINED=true");
        }
        runtime.block_on(async {tokio::time::timeout(Duration::from_secs(8),peer).await})
            .expect("agent never reached the expected TLS endpoint").unwrap();
        assert_eq!(rx.try_iter().collect::<Vec<_>>().as_slice(),statuses,"{case}");
        let mut sql=db.connect().unwrap();
        let rows=sql.query("SELECT backup_id,profile_sha256,encrypted_bytes,ciphertext_sha256,blob_path
            FROM mb_agent_uploads WHERE agent_id=$1",&[&id]).unwrap();
        let committed=case.starts_with("check_") || matches!(case,"push"|"pull"|"empty"|"lost"|"lost_push");
        assert_eq!(rows.len(),committed as usize,"{case}");
        if committed {
            let row=&rows[0];
            assert_eq!(row.get::<_,String>(0),backup);
            assert_eq!(row.get::<_,String>(1),hash);
            assert_eq!(row.get::<_,i64>(2),encrypted.len() as i64);
            assert_eq!(row.get::<_,String>(3),wire::hex_sha(&encrypted));
            let expected_path=if case=="check_path" { "other.age" } else { path.to_str().unwrap() };
            assert_eq!(row.get::<_,String>(4),expected_path);
        }
        if case!="untrusted" && !push {
            let state:String=sql.query_one("SELECT state FROM mb_agent_pull_jobs WHERE agent_id=$1",
                &[&id]).unwrap().get(0);
            let want=if committed {"success"} else if case.ends_with("_queued") {"queued"} else {"leased"};
            assert_eq!(state,want,"{case}");
        }
        if case=="check_remote" {
            assert_ne!(fs::read(&path).unwrap(),encrypted);
            let broken=Command::new("age").arg("--decrypt").arg("-i").arg(root.join("identity"))
                .arg(&path).output().unwrap();
            assert!(!broken.status.success());
        } else if committed || matches!(case,"during"|"during_lease") {
            assert_eq!(fs::read(&path).unwrap(),encrypted);
            let plain=Command::new("age").arg("--decrypt").arg("-i").arg(root.join("identity"))
                .arg(&path).output().unwrap();
            assert!(plain.status.success());
            assert_eq!(plain.stdout,fs::read(root.join("expected")).unwrap());
        } else if case=="collision" {
            assert_eq!(fs::read(&path).unwrap(),b"existing object");
        } else {
            assert!(!path.exists(),"{case}");
        }
        assert!(fs::read_dir(&server).unwrap().all(|e|
            !e.unwrap().file_name().to_string_lossy().starts_with(".incoming-")));
        let retained=!matches!(case,"push"|"pull");
        assert_eq!(local.exists(),retained);
        println!("HTTPS_CASE={case} DB_COMMIT={committed} LOCAL_RETAINED={retained}");
    }
    if windows {
        assert_eq!(executed, cases.len());
        println!("MB_WINDOWS_UNIX_PG16_PASS={executed}");
    } else {
        assert_eq!(executed, cases.len());
        println!("MB_AGENT_TLS_PG16_PASS={}",cases.len());
    }
}
