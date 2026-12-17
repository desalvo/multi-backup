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
    if case=="lost" {
        // Drop the transport after the real commit, before any response headers.
        return Err(io::Error::new(io::ErrorKind::ConnectionAborted,"injected ACK loss"));
    }
    if case=="empty" {
        *response.body_mut()=Body::from("{}");
        response.headers_mut().remove(hyper::header::CONTENT_LENGTH);
    }
    Ok(response)
}

#[test]
#[ignore = "dedicated ephemeral PG16, age, native agent and TLS fixture"]
fn loopback_https_receipts_and_recovery() {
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
        ("collision",&[200,409]), ("during",&[200,503]), ("during_lease",&[200,503]),
        ("empty",&[200,201]), ("lost",&[200,201]),
    ];
    for &(case,statuses) in cases {
        let dir=tempfile::tempdir_in(&root).unwrap();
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
        private(&dir.path().join("local.age"),&encrypted);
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
        if !matches!(case,"untrusted"|"push") {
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
                if case=="lost" && n+1==count { assert!(result.is_err()); }
            }
        });
        let ca=if case=="untrusted" {"other.pem"} else {"ca.pem"};
        let child=Command::new(env::var_os("MB_AGENT_TEST_BIN").unwrap())
            .env_clear().env("SSL_CERT_FILE",root.join(ca)).env("MB_TEST_DIR",dir.path())
            .env("MB_TEST_AGENT",&id).env("MB_TEST_BACKUP",&backup).env("MB_TEST_CASE",case)
            .env("MB_TEST_PORT",port.to_string())
            .args(["--ignored","--exact","tests::loopback_agent_upload","--nocapture"])
            .output().unwrap();
        assert!(child.status.success() && String::from_utf8_lossy(&child.stdout)
            .contains("MB_AGENT_FIXTURE_OK"),"agent fixture failed for {case}: {}",
            String::from_utf8_lossy(&child.stderr));
        runtime.block_on(async {tokio::time::timeout(Duration::from_secs(8),peer).await})
            .expect("agent never reached the expected TLS endpoint").unwrap();
        assert_eq!(rx.try_iter().collect::<Vec<_>>().as_slice(),statuses,"{case}");
        let mut sql=db.connect().unwrap();
        let rows=sql.query("SELECT backup_id,profile_sha256,encrypted_bytes,ciphertext_sha256,blob_path
            FROM mb_agent_uploads WHERE agent_id=$1",&[&id]).unwrap();
        let committed=matches!(case,"push"|"pull"|"empty"|"lost");
        assert_eq!(rows.len(),committed as usize,"{case}");
        if committed {
            let row=&rows[0];
            assert_eq!(row.get::<_,String>(0),backup);
            assert_eq!(row.get::<_,String>(1),hash);
            assert_eq!(row.get::<_,i64>(2),encrypted.len() as i64);
            assert_eq!(row.get::<_,String>(3),wire::hex_sha(&encrypted));
            assert_eq!(row.get::<_,String>(4),path.to_str().unwrap());
        }
        if !matches!(case,"untrusted"|"push") {
            let state:String=sql.query_one("SELECT state FROM mb_agent_pull_jobs WHERE agent_id=$1",
                &[&id]).unwrap().get(0);
            let want=if committed {"success"} else if case.ends_with("_queued") {"queued"} else {"leased"};
            assert_eq!(state,want,"{case}");
        }
        if committed || matches!(case,"during"|"during_lease") {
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
        assert_eq!(dir.path().join("local.age").exists(),retained);
        println!("HTTPS_CASE={case} DB_COMMIT={committed} LOCAL_RETAINED={retained}");
    }
    println!("MB_AGENT_TLS_PG16_PASS={}",cases.len());
}
