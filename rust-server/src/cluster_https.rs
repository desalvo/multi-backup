//! Candidate shared HTTPS listener. The connection-level extension is
//! derived ONLY after rustls verifies the actual TLS handshake. Ordinary
//! browser traffic may omit a certificate; peer routes must not.
//! Never forward this extension from a header or use this as a fencing lease.
use axum::{extract::{DefaultBodyLimit,State},http::StatusCode,routing::post,Extension,Json,Router};
use axum_server::{accept::Accept,tls_rustls::{RustlsAcceptor,RustlsConfig}};
use multi_backup_core::{cluster_transport::{PeerEnvelope,EventRequest},cluster_offline::Cursor};
use rustls::{pki_types::{CertificateDer,PrivateKeyDer},server::WebPkiClientVerifier,RootCertStore,ServerConfig};
use sha2::{Digest,Sha256};
use std::{future::Future,io,pin::Pin,sync::Arc,time::Duration};
use tokio::{net::TcpStream,sync::Semaphore};
type Res<T>=Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[derive(Clone)]
struct VerifiedPeer(Option<String>);
#[derive(Clone)]
struct TunnelBinding([u8;32]);
#[path="cluster_pg_tunnel.rs"]
pub(crate) mod pg_tunnel;
#[cfg(unix)]
#[path="cluster_shard_https.rs"]
pub(crate) mod shard;
#[derive(Clone)]
pub struct PeerAcceptor{inner:RustlsAcceptor}
type Stream=<RustlsAcceptor as Accept<TcpStream,Router>>::Stream;
impl Accept<TcpStream,Router> for PeerAcceptor{
 type Stream=Stream;
 type Service=Router;
 type Future=Pin<Box<dyn Future<Output=io::Result<(Stream,Router)>>+Send>>;
 fn accept(&self,stream:TcpStream,service:Router)->Self::Future{
    let inner=self.inner.clone();
    Box::pin(async move{
        let (tls,service)=inner.accept(stream,service).await?;
        let leaf=tls.get_ref().1.peer_certificates().and_then(|chain|chain.first());
        let fingerprint=leaf.map(|c|hex::encode(Sha256::digest(c.as_ref())));
        // Router is connection-local: clients cannot inject an Extension.
        let binding=tls.get_ref().1.export_keying_material([0u8;32],pg_tunnel::EXPORTER,None)
            .map_err(|_|io::Error::other("TLS exporter failed"))?;
        Ok((tls,service.layer(Extension(VerifiedPeer(fingerprint))).layer(Extension(TunnelBinding(binding)))))
    })
 }
}
impl PeerAcceptor{
 pub fn new(roots:Vec<CertificateDer<'static>>,chain:Vec<CertificateDer<'static>>,key:PrivateKeyDer<'static>)->Res<Self>{
    if roots.is_empty()||roots.len()>16||chain.is_empty()||chain.len()>8{
        return Err("Explicit peer CA and server identity required".into());
    }
    let mut store=RootCertStore::empty();for root in roots{store.add(root)?;}
    let provider=Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    // Unauthenticated clients may reach ordinary browser routes. If a
    // certificate is offered, the dedicated CA validates it at handshake.
    let verifier=WebPkiClientVerifier::builder_with_provider(Arc::new(store),provider.clone())
        .allow_unauthenticated().build()?;
    let mut config=ServerConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13])?
        .with_client_cert_verifier(verifier).with_single_cert(chain,key)?;
    config.alpn_protocols=vec![b"h2".to_vec(),b"http/1.1".to_vec()];
    // Avoid resumption tickets: every new connection reauthenticates.
    config.send_tls13_tickets=0;
    Ok(Self{inner:RustlsAcceptor::new(RustlsConfig::from_config(Arc::new(config)))
        .handshake_timeout(Duration::from_secs(10))})
 }
}
type Admission=Arc<dyn Fn(&str,&PeerEnvelope)->Res<()>+Send+Sync>;
#[derive(Clone)]
struct HeartbeatState{admit:Admission,limit:Arc<Semaphore>}
/// Merge into a common Router only under the trusted acceptor. The injected
/// admission closure must obtain a fresh authoritative connection with its
/// own timeouts and resolve local node identity from protected configuration.
pub fn heartbeat_routes(admit:Admission)->Router{
 let state=HeartbeatState{admit,limit:Arc::new(Semaphore::new(8))};
 Router::new().route("/api/cluster/v1/heartbeat",post(heartbeat))
    .layer(DefaultBodyLimit::max(4096)).with_state(state)
}
async fn heartbeat(State(state):State<HeartbeatState>,peer:Option<Extension<VerifiedPeer>>,Json(e):Json<PeerEnvelope>)->StatusCode{
 let Some(Extension(VerifiedPeer(Some(pin))))=peer else{return StatusCode::FORBIDDEN;};
 let Ok(permit)=state.limit.clone().try_acquire_owned() else{return StatusCode::SERVICE_UNAVAILABLE;};
 // PostgreSQL synchronous client must run off the async executor.
 match tokio::task::spawn_blocking(move||{let _permit=permit;(state.admit)(&pin,&e)}).await{
    Ok(Ok(()))=>StatusCode::NO_CONTENT,
    // Do not leak registry/credential/revocation details.
    _=>StatusCode::FORBIDDEN,
 }
}
type EventAdmission=Arc<dyn Fn(&str,&EventRequest)->Res<Cursor>+Send+Sync>;
#[derive(Clone)]
struct EventState{admit:EventAdmission,limit:Arc<Semaphore>}
/// Bulk event admission has a separate bounded worker budget, leaving the
/// heartbeat budget independent. No caller-supplied key or TLS header.
pub fn event_routes(admit:EventAdmission)->Router{
 let state=EventState{admit,limit:Arc::new(Semaphore::new(4))};
 Router::new().route("/api/cluster/v1/events",post(events))
    .layer(DefaultBodyLimit::max(64*1024)).with_state(state)
}
async fn events(State(state):State<EventState>,peer:Option<Extension<VerifiedPeer>>,Json(request):Json<EventRequest>)->Result<Json<Cursor>,StatusCode>{
 let Some(Extension(VerifiedPeer(Some(pin))))=peer else{return Err(StatusCode::FORBIDDEN);};
 let Ok(permit)=state.limit.clone().try_acquire_owned() else{return Err(StatusCode::SERVICE_UNAVAILABLE);};
 match tokio::task::spawn_blocking(move||{let _permit=permit;(state.admit)(&pin,&request)}).await{
    Ok(Ok(receipt))=>Ok(Json(receipt)),
    _=>Err(StatusCode::FORBIDDEN),
 }
}
type ControlAdmission=Arc<dyn Fn(&str,&multi_backup_core::cluster_transport::PlacementEndorsementRequest)->Res<multi_backup_core::cluster_transport::PlacementReview>+Send+Sync>;
#[derive(Clone)]
struct ControlState{admit:ControlAdmission,limit:Arc<Semaphore>}
/// Advisory control, on the same HTTPS listener. No browser credential,
/// forwarded certificate, generic command, promotion or fencing action.
pub fn control_routes(admit:ControlAdmission)->Router{
 let state=ControlState{admit,limit:Arc::new(Semaphore::new(4))};
 Router::new().route("/api/cluster/v1/control",post(control))
   .layer(DefaultBodyLimit::max(4096)).with_state(state)
}
async fn control(State(state):State<ControlState>,peer:Option<Extension<VerifiedPeer>>,
 Json(req):Json<multi_backup_core::cluster_transport::PlacementEndorsementRequest>)
 ->Result<Json<multi_backup_core::cluster_transport::PlacementReview>,StatusCode>{
 let Some(Extension(VerifiedPeer(Some(pin))))=peer else{return Err(StatusCode::FORBIDDEN);};
 let Ok(permit)=state.limit.clone().try_acquire_owned() else{return Err(StatusCode::SERVICE_UNAVAILABLE);};
 match tokio::task::spawn_blocking(move||{
    let _permit=permit;let receipt=(state.admit)(&pin,&req)?;
    receipt.verify(&req.vote,&req.envelope.sender)?;Ok::<_,Box<dyn std::error::Error+Send+Sync>>(receipt)
 }).await{
    Ok(Ok(receipt))=>Ok(Json(receipt)),
    _=>Err(StatusCode::FORBIDDEN),
 }
}
#[cfg(all(test,unix))]
mod tests{
 use super::*;
 use axum::routing::get;
 use multi_backup_core::cluster_transport::{Channel,sign_peer,peer_public_key,Endpoint,Network,HeartbeatClient,SequenceStore};
 use postgres::{Client,NoTls};
 use std::{fs,path::Path,process::Command};
 fn connect(socket:&str)->Client{
    let mut db=Client::connect(&format!("host={socket} port=25432 dbname=postgres sslmode=disable connect_timeout=5"),NoTls).unwrap();
    db.batch_execute("SET search_path TO mb_https_fixture; SET statement_timeout='30s'").unwrap();db
 }
 fn cert(dir:&Path,name:&str)->CertificateDer<'static>{CertificateDer::from(fs::read(dir.join(name)).unwrap())}
 #[test]
 #[ignore="requires isolated PostgreSQL and ephemeral TLS certificates"]
 fn physical_pg_https_heartbeat(){
    let socket=std::env::var("MB_OFFLINE_TEST_SOCKET").expect("isolated PG socket");
    assert!(socket.starts_with("/tmp/")&&socket.ends_with("/primary-sock"));
    let dir=Path::new(&socket).parent().unwrap();
    let mut db=Client::connect(&format!("host={socket} port=25432 dbname=postgres sslmode=disable"),NoTls).unwrap();
    db.batch_execute("CREATE SCHEMA mb_https_fixture; SET search_path TO mb_https_fixture; SET synchronous_commit=remote_apply").unwrap();
    db.batch_execute(super::super::peer::SCHEMA).unwrap();
    db.execute("INSERT INTO mb_peer_control VALUES(true,'c1',1,2)",&[]).unwrap();
    let pin=hex::encode(Sha256::digest(cert(dir,"peer.der").as_ref()));
    let other_pin=hex::encode(Sha256::digest(cert(dir,"other.der").as_ref()));
    let seed=[9;32];let public=peer_public_key(&seed).unwrap().to_vec();let other=peer_public_key(&[8;32]).unwrap().to_vec();
    db.execute("INSERT INTO mb_peer_enrolled VALUES('n1','boot1',1,$1,$2,true),('n2','boot2',1,$3,$4,true)",
       &[&public,&pin,&other,&other_pin]).unwrap();
    let now:i64=db.query_one("SELECT floor(extract(epoch FROM clock_timestamp()))::bigint",&[]).unwrap().get(0);
    let mut e=PeerEnvelope{cluster:"c1".into(),sender:"n1".into(),recipient:"n2".into(),boot_id:"boot1".into(),epoch:1,
       channel:Channel::Heartbeat,sequence:1,issued_at:now as u64,body_sha256:hex::encode(Sha256::digest(b"")),signature:String::new()};
    sign_peer(&mut e,&seed).unwrap();
    let socket_owned=socket.clone();
    let admit:Admission=Arc::new(move|actual,e|super::super::peer::heartbeat(&mut connect(&socket_owned),"n2",actual,e,b""));
    use multi_backup_core::cluster_offline::{Activity,Store};
    let spool=tempfile::tempdir_in(dir).unwrap();
    let spool_path=spool.path().canonicalize().unwrap();
    let mut outbox=Store::init(&spool_path,"n1",[6;32]).unwrap();
    let stream=outbox.cursor().unwrap().stream.clone();
    let start=outbox.record(Activity::JobStarted{job_id:"j1".into(),owner:"u1".into(),namespace:"ns".into()}).unwrap();
    let done=outbox.record(Activity::JobCompleted{job_id:"j1".into(),owner:"u1".into(),namespace:"ns".into(),success:true}).unwrap();
    db.batch_execute(super::super::reconcile::SCHEMA).unwrap();
    db.execute("INSERT INTO mb_sync_control VALUES(true,'c1',1,2)",&[]).unwrap();
    db.execute("INSERT INTO mb_sync_peers VALUES('n1',$1,1,true,0,$2)",&[&stream,&"0".repeat(64)]).unwrap();
    let scope=super::super::reconcile::scope_id("n1","u1","ns").unwrap();
    db.execute("INSERT INTO mb_sync_grants VALUES('n1',$1,'key1',true)",&[&scope]).unwrap();
    let event_socket=socket.clone();let broker_scope=scope.clone();
    let event_admit:EventAdmission=Arc::new(move|actual,request|super::super::reconcile::receive_wire(
        &mut connect(&event_socket),"n2",actual,request,|scope,id|{
            if scope!=broker_scope||id!="key1"{return Err("Unknown fixture key".into());}Ok([7;32])
        }));
    // Real bounded immutable EC shard over the same peer listener.
    use multi_backup_core::cluster_vault::{self as vault,storage as shard_store,Node,ClusterOffer,FailureDomain,Profile,Enrollment};
    use multi_backup_core::cluster_transport::shard_wire::{Command as ShardCommand,Operation as ShardOp};
    let nodes:Vec<_>=(1..=3).map(|i|Node{node_id:format!("n{i}"),hostname:format!("n{i}.site.example"),site:"site.example".into(),
        local_vault_ids:vec![],clustered:Some(ClusterOffer{failure_domain:FailureDomain::Server,storage_ids:vec![format!("d{i}")]})}).collect();
    let enrollment=Enrollment::new(&nodes).unwrap();let healthy=(1..=3).map(|i|format!("d{i}")).collect::<Vec<_>>();
    let shard_key=[11;32];let (manifest,shards)=vault::encode(Profile{k:2,m:1},"vault","stripe",1,&enrollment,&healthy,&[vec![1;2048],vec![2;4096]],&shard_key).unwrap();
    let slot=manifest.manifest.shards.iter().position(|s|s.target.node_id=="n2").unwrap();
    let receipt=shard_store::expected_receipt(&manifest,"vault","stripe",1,slot,&shard_key).unwrap();
    let shard_dir=tempfile::tempdir_in(dir).unwrap();let shard_root=shard_dir.path().canonicalize().unwrap();
    let store=Arc::new(shard_store::Store::open(&shard_root,manifest.manifest.shards[slot].target.clone()).unwrap());
    db.batch_execute(shard::SCHEMA).unwrap();
    db.execute("INSERT INTO mb_shard_grants VALUES('n1','n2',1,$1,$2,1,$3,$4,$5,$6,true,true)",
       &[&receipt.vault,&receipt.stripe,&(slot as i32),&receipt.storage_id,&(receipt.bytes as i64),&receipt.sha256]).unwrap();
    let shard_socket=socket.clone();let trusted=manifest.clone();let pinned=receipt.clone();let receiver=store.clone();
    let shard_route=shard::routes(Arc::new(move|actual,e,body|shard::receive(&mut connect(&shard_socket),"n2",actual,e,body,|cmd,data|{
        if cmd.expected!=pinned{return Err("Untrusted manifest selection".into());}
        match cmd.op{
            ShardOp::Publish=>Ok(serde_json::to_vec(&receiver.publish(&trusted,"vault","stripe",1,slot,&shard_key,data)?)?),
            ShardOp::Read=>receiver.read(&trusted,"vault","stripe",1,slot,&shard_key)
        }
    })));
    let grant=pg_tunnel::Grant::new("c1".into(),"n1".into(),"n2".into(),"boot1".into(),1,
        peer_public_key(&seed).unwrap(),pin.clone(),now as u64+240).unwrap();
    let app=Router::new().route("/healthz",get(||async{"ok"})).merge(heartbeat_routes(admit)).merge(event_routes(event_admit))
        .merge(pg_tunnel::routes(grant.clone(),"127.0.0.1:25432".parse().unwrap()).unwrap()).merge(shard_route);
    let acceptor=PeerAcceptor::new(vec![cert(dir,"ca.der")],vec![cert(dir,"server.der")],
       PrivateKeyDer::try_from(fs::read(dir.join("server-key.der")).unwrap()).unwrap()).unwrap();
    let listener=std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();let addr=listener.local_addr().unwrap();
    let runtime=tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap();
    let server=runtime.block_on(async{let server=axum_server::from_tcp(listener).unwrap().acceptor(acceptor);
        tokio::spawn(async move{server.serve(app.into_make_service()).await.unwrap();})});
    let curl=|path:&str,identity:Option<&str>,body:Option<&str>,spoof:bool|{
       let mut cmd=Command::new("curl");
       cmd.args(["--noproxy","*","--silent","--show-error","--max-time","15","--output","/dev/null","--write-out","%{http_code}",
            "--cacert"]).arg(dir.join("ca.pem"));
       if let Some(name)=identity{cmd.arg("--cert").arg(dir.join(format!("{name}.pem"))).arg("--key").arg(dir.join(format!("{name}.key")));}
       if spoof{cmd.arg("-H").arg(format!("X-Forwarded-Client-Cert: {pin}"));}
       if let Some(body)=body{cmd.args(["-H","Content-Type: application/json","--data-binary",body]);}
       let output=cmd.arg(format!("https://localhost:{}{path}",addr.port())).output().unwrap();
       assert!(output.status.success(),"curl transport failed: {}",String::from_utf8_lossy(&output.stderr));
       String::from_utf8(output.stdout).unwrap()
    };
    let path="/api/cluster/v1/heartbeat";let body=serde_json::to_string(&e).unwrap();
    assert_eq!(curl("/healthz",None,None,false),"200");
    assert_eq!(curl(path,None,Some(&body),true),"403");
    assert_eq!(curl(path,Some("other"),Some(&body),true),"403");
    assert_eq!(curl(path,Some("peer"),Some(&body),false),"204");
    assert_eq!(curl(path,Some("peer"),Some(&body),false),"403");
    assert_eq!(curl(path,Some("peer"),Some(&"x".repeat(4097)),false),"413");
    e.sequence=2;sign_peer(&mut e,&seed).unwrap();
    assert_eq!(curl(path,Some("peer"),Some(&serde_json::to_string(&e).unwrap()),false),"204");
    // Native Rust sender: the existing curl requests consumed 1 and 2.
    // Failed/replayed sends still consume a durable sequence; reopening must
    // send 4, not reset to 1. This fixture uses localhost DNS and explicit
    // WAN opt-in solely because the endpoint policy denies literal loopback.
    let root=tempfile::tempdir_in(dir).unwrap();
    let root_path=root.path().canonicalize().unwrap();
    let mut counter=SequenceStore::init(&root_path,"c1","n1",1,[3;32]).unwrap();
    let endpoint=Endpoint{origin:format!("https://localhost:{}",addr.port()),network:Network::Wan,allow_wan:true};
    let client=HeartbeatClient::new(&endpoint,"n2",vec![cert(dir,"ca.der")],vec![cert(dir,"peer.der")],
        PrivateKeyDer::try_from(fs::read(dir.join("peer-key.der")).unwrap()).unwrap()).unwrap();
    assert!(client.send(&mut counter,"boot1",now as u64,&seed).is_err());
    assert_eq!(counter.last().unwrap(),1);
    assert!(client.send(&mut counter,"boot1",now as u64,&seed).is_err());
    assert_eq!(counter.last().unwrap(),2);
    assert_eq!(client.send(&mut counter,"boot1",now as u64,&seed).unwrap(),3);
    drop(counter);
    let mut counter=SequenceStore::open(&root_path,"c1","n1",1,[3;32]).unwrap();
    assert_eq!(client.send(&mut counter,"boot1",now as u64,&seed).unwrap(),4);
    assert_eq!(db.query_one("SELECT sequence FROM mb_peer_heartbeat",&[]).unwrap().get::<_,i64>(0),4);
    println!("PASS native mTLS sender durable sequence across rejected sends and process-store reopen");
    // Real event path: lost ACK, retry, revoked grant and revoked TLS peer.
    let mut wrong=e.clone();wrong.channel=Channel::Events;wrong.sequence=5;
    wrong.body_sha256=hex::encode(Sha256::digest(serde_json::to_vec(&start).unwrap()));
    sign_peer(&mut wrong,&seed).unwrap();
    let request=serde_json::to_string(&EventRequest{envelope:wrong,event:start.clone()}).unwrap();
    assert_eq!(curl("/api/cluster/v1/events",None,Some(&request),true),"403");
    assert_eq!(curl("/api/cluster/v1/events",Some("other"),Some(&request),true),"403");
    assert!(client.send_event(&mut counter,"boot1",now as u64,&seed,&done).is_err()); // gap
    let lost=client.send_event(&mut counter,"boot1",now as u64,&seed,&start).unwrap();
    assert_eq!(lost.sequence,1);assert_eq!(outbox.pending().unwrap().len(),2);
    drop(outbox);let mut outbox=Store::open(&spool_path,"n1",[6;32]).unwrap();
    assert!(client.sync_next(&mut counter,"boot1",now as u64,&seed,&mut outbox).unwrap());
    assert_eq!(outbox.pending().unwrap().len(),1);
    db.execute("UPDATE mb_sync_grants SET enabled=false WHERE node='n1'",&[]).unwrap();
    assert!(client.sync_next(&mut counter,"boot1",now as u64,&seed,&mut outbox).is_err());
    db.execute("UPDATE mb_sync_grants SET enabled=true WHERE node='n1'",&[]).unwrap();
    db.execute("UPDATE mb_peer_enrolled SET admitted=false WHERE node='n1'",&[]).unwrap();
    assert!(client.sync_next(&mut counter,"boot1",now as u64,&seed,&mut outbox).is_err());
    db.execute("UPDATE mb_peer_enrolled SET admitted=true WHERE node='n1'",&[]).unwrap();
    assert_eq!(outbox.pending().unwrap().len(),1);
    assert!(client.sync_next(&mut counter,"boot1",now as u64,&seed,&mut outbox).unwrap());
    assert!(!client.sync_next(&mut counter,"boot1",now as u64,&seed,&mut outbox).unwrap());
    assert_eq!(db.query_one("SELECT count(*) FROM mb_sync_events",&[]).unwrap().get::<_,i64>(0),2);
    assert_eq!(db.query_one("SELECT head_seq FROM mb_sync_peers",&[]).unwrap().get::<_,i64>(0),2);
    assert_eq!(db.query_one("SELECT sequence FROM mb_sync_wire_cursor",&[]).unwrap().get::<_,i64>(0),10);
    assert!(db.query_one("SELECT completed FROM mb_sync_jobs",&[]).unwrap().get::<_,bool>(0));
    println!("PASS native HTTPS offline outbox reconciliation, lost ACK retry, scope and TLS peer revocation, exact durable receipt");
    let publish=ShardCommand{op:ShardOp::Publish,expected:receipt.clone()};
    let read=ShardCommand{op:ShardOp::Read,expected:receipt.clone()};
    assert!(client.shard(&mut counter,"boot1",now as u64,&seed,&publish,b"bad").is_err());
    let first=client.shard(&mut counter,"boot1",now as u64,&seed,&publish,&shards[slot]).unwrap();
    assert_eq!(client.shard(&mut counter,"boot1",now as u64,&seed,&publish,&shards[slot]).unwrap(),first);
    assert_eq!(client.shard(&mut counter,"boot1",now as u64,&seed,&read,b"").unwrap(),shards[slot]);
    let other_client=HeartbeatClient::new(&endpoint,"n2",vec![cert(dir,"ca.der")],vec![cert(dir,"other.der")],
        PrivateKeyDer::try_from(fs::read(dir.join("other-key.der")).unwrap()).unwrap()).unwrap();
    assert!(other_client.shard(&mut counter,"boot1",now as u64,&seed,&read,b"").is_err());
    db.execute("UPDATE mb_shard_grants SET can_read=false",&[]).unwrap();
    assert!(client.shard(&mut counter,"boot1",now as u64,&seed,&read,b"").is_err());
    db.execute("UPDATE mb_shard_grants SET can_read=true,can_publish=false",&[]).unwrap();
    assert!(client.shard(&mut counter,"boot1",now as u64,&seed,&publish,&shards[slot]).is_err());
    assert_eq!(client.shard(&mut counter,"boot1",now as u64,&seed,&read,b"").unwrap(),shards[slot]);
    assert_eq!(store.read(&manifest,"vault","stripe",1,slot,&shard_key).unwrap(),shards[slot]);
    let body=read.encode(b"").unwrap();let mut replay=e.clone();
    replay.channel=Channel::VaultShard;replay.sequence=13;replay.body_sha256=hex::encode(Sha256::digest(&body));
    sign_peer(&mut replay,&seed).unwrap();
    assert!(shard::receive(&mut db,"n2",&pin,&replay,&body,|_,_|panic!("replay reached storage")).is_err());
    assert_eq!(db.query_one("SELECT sequence FROM mb_shard_wire_cursor",&[]).unwrap().get::<_,i64>(0),17);
    println!("PASS native HTTPS shard immutable publish/duplicate/read, independent disk readback, wrong cert, scope revocation, replay denial");
    // Real PostgreSQL replication protocol through the SAME HTTPS listener.
    // The local loopback bridge exists only in this isolated test; production
    // needs a protected Unix socket or local authenticated bridge supervisor.
    let server_pin=hex::encode(Sha256::digest(cert(dir,"server.der").as_ref()));
    let make_tunnel=|identity:&str|pg_tunnel::client::Client::new(&endpoint,"n2".into(),vec![cert(dir,"ca.der")],
        vec![cert(dir,&format!("{identity}.der"))],
        PrivateKeyDer::try_from(fs::read(dir.join(format!("{identity}-key.der"))).unwrap()).unwrap(),server_pin.clone()).unwrap();
    let tunnel=make_tunnel("peer");
    assert!(runtime.block_on(make_tunnel("other").connect(&mut counter,"boot1",&seed)).is_err());
    let mut tls=runtime.block_on(tunnel.connect(&mut counter,"boot1",&seed)).unwrap();
    let bridge=runtime.block_on(tokio::net::TcpListener::bind("127.0.0.1:0")).unwrap();
    let port=bridge.local_addr().unwrap().port();
    let copy=runtime.spawn(async move{
        use tokio::io::AsyncWriteExt;
        let(mut pg,_)=bridge.accept().await.unwrap();
        let result=tokio::io::copy_bidirectional(&mut pg,&mut tls).await;
        let _=tokio::time::timeout(Duration::from_secs(2),async{tokio::join!(pg.shutdown(),tls.shutdown())}).await;
        result
    });
    let dsn=format!("host=localhost hostaddr=127.0.0.1 port={port} user=mb_repl dbname=replication replication=true sslmode=verify-full sslrootcert={} passfile={} connect_timeout=5",
        dir.join("ca.pem").display(),dir.join("tunnel-pgpass").display());
    let result=Command::new("/usr/lib/postgresql/16/bin/psql").args(["-X","-qAt","-w","-v","ON_ERROR_STOP=1","-d",&dsn,"-c","IDENTIFY_SYSTEM"]).output().unwrap();
    assert!(result.status.success(),"native replication command failed: {}",String::from_utf8_lossy(&result.stderr));
    let expected:String=db.query_one("SELECT system_identifier::text FROM pg_control_system()",&[]).unwrap().get(0);
    assert_eq!(String::from_utf8(result.stdout).unwrap().trim().split('|').next(),Some(expected.as_str()));
    let close=runtime.block_on(async{tokio::time::timeout(Duration::from_secs(10),copy).await.unwrap().unwrap()});
    match close{Ok(_)=>println!("PASS clean native tunnel close"),Err(e) if e.kind()==std::io::ErrorKind::UnexpectedEof=>{
        eprintln!("WARN outer tunnel close_notify absent; native IDENTIFY_SYSTEM independently verified; graceful shutdown not qualified");
    },Err(e)=>panic!("Tunnel transfer error: {e}")}
    // Separate mTLS connection per basebackup/WAL stream; local fixture only.
    let counter=Arc::new(tokio::sync::Mutex::new(counter));let tunnel=Arc::new(tunnel);
    let bridge=runtime.block_on(tokio::net::TcpListener::bind("127.0.0.1:0")).unwrap();
    let port=bridge.local_addr().unwrap().port();
    let bc=counter.clone();let bt=tunnel.clone();
    let bridge_task=runtime.spawn(async move{
        let slots=Arc::new(tokio::sync::Semaphore::new(2));
        let mut jobs=tokio::task::JoinSet::new();
        loop{
            tokio::select!{
                Some(_)=jobs.join_next(),if !jobs.is_empty()=>{},
                incoming=bridge.accept()=>{
                    let Ok((mut pg,_))=incoming else{break;};
                    let Ok(permit)=slots.clone().try_acquire_owned() else{continue;};
                    let c=bc.clone();let client=bt.clone();
                    jobs.spawn(async move{
                        use tokio::io::AsyncWriteExt;
                        let _permit=permit;
                        let connected={let mut c=c.lock().await;client.connect(&mut c,"boot1",&seed).await};
                        let Ok(mut tls)=connected else{return;};
                        if let Err(e)=tokio::io::copy_bidirectional(&mut pg,&mut tls).await{
                            eprintln!("Tunnel bridge transport closed: {:?}",e.kind());
                        }
                        let _=tokio::time::timeout(Duration::from_secs(2),async{tokio::join!(pg.shutdown(),tls.shutdown())}).await;
                    });
                }
            }
        }
    });
    let replica=dir.join("tunnel-standby");let socket_dir=dir.join("tunnel-standby-sock");
    assert!(!replica.exists());
    let dsn=format!("host=localhost hostaddr=127.0.0.1 port={port} user=mb_repl sslmode=verify-full sslrootcert={} passfile={} application_name=mb_https_standby connect_timeout=5",
        dir.join("ca.pem").display(),dir.join("tunnel-pgpass").display());
    let pg_bin=|bin:&str|format!("/usr/lib/postgresql/16/bin/{bin}");
    let run=|cmd:&mut Command|{
        let result=cmd.output().unwrap();
        assert!(result.status.success(),"native PG fixture command failed: {}",String::from_utf8_lossy(&result.stderr));
    };
    run(Command::new(pg_bin("pg_basebackup")).args(["-D"]).arg(&replica).args(["-d",&dsn,"--no-password","--checkpoint=fast","--wal-method=stream","--write-recovery-conf","--manifest-checksums=SHA256"]));
    run(Command::new(pg_bin("pg_verifybackup")).arg(&replica));
    use std::io::Write;
    writeln!(fs::OpenOptions::new().append(true).open(replica.join("postgresql.conf")).unwrap(),
        "port=25436\nunix_socket_directories='{}'",socket_dir.display()).unwrap();
    writeln!(fs::OpenOptions::new().append(true).open(replica.join("postgresql.auto.conf")).unwrap(),
        "synchronous_standby_names=''").unwrap();
    struct StopPg(std::path::PathBuf);
    impl Drop for StopPg{fn drop(&mut self){
        if self.0.join("postmaster.pid").exists(){let _=Command::new("/usr/lib/postgresql/16/bin/pg_ctl").arg("-D").arg(&self.0).args(["-m","immediate","-w","stop"]).output();}
    }}
    let cleanup=StopPg(replica.clone());
    run(Command::new(pg_bin("pg_ctl")).arg("-D").arg(&replica).arg("-l").arg(dir.join("tunnel-standby.log")).args(["-w","-t","20","start"]));
    let connect_standby=||Client::connect(&format!("host={} port=25436 dbname=postgres sslmode=disable connect_timeout=5",socket_dir.display()),NoTls).unwrap();
    let mut standby=connect_standby();
    assert!(standby.query_one("SELECT pg_is_in_recovery()",&[]).unwrap().get::<_,bool>(0));
    assert_eq!(standby.query_one("SELECT system_identifier::text FROM pg_control_system()",&[]).unwrap().get::<_,String>(0),expected);
    let streaming=|db:&mut Client|db.query_one("SELECT count(*) FROM pg_stat_replication r JOIN pg_stat_ssl s USING(pid) WHERE r.application_name='mb_https_standby' AND r.state='streaming' AND s.ssl",&[]).unwrap().get::<_,i64>(0)==1;
    let wait=|check:&mut dyn FnMut()->bool|{
        for _ in 0..80{if check(){return;}std::thread::sleep(Duration::from_millis(250));}
        panic!("Timed out waiting for independently verified replication");
    };
    wait(&mut ||streaming(&mut db));
    db.batch_execute("CREATE TABLE mb_tunnel_wal_proof(id integer PRIMARY KEY, marker text); INSERT INTO mb_tunnel_wal_proof VALUES(1,'after-seed');").unwrap();
    standby.batch_execute("SET search_path TO mb_https_fixture").unwrap();
    wait(&mut ||standby.query_one("SELECT marker FROM mb_tunnel_wal_proof WHERE id=1",&[]).is_ok_and(|r|r.get::<_,String>(0)=="after-seed"));
    assert!(standby.execute("UPDATE mb_tunnel_wal_proof SET marker='forbidden'",&[]).is_err());
    drop(standby);
    run(Command::new(pg_bin("pg_ctl")).arg("-D").arg(&replica).args(["-m","fast","-w","-t","20","stop"]));
    run(Command::new(pg_bin("pg_ctl")).arg("-D").arg(&replica).arg("-l").arg(dir.join("tunnel-standby.log")).args(["-w","-t","20","start"]));
    let mut standby=connect_standby();
    standby.batch_execute("SET search_path TO mb_https_fixture").unwrap();
    wait(&mut ||streaming(&mut db));
    db.execute("UPDATE mb_tunnel_wal_proof SET marker='after-reconnect' WHERE id=1",&[]).unwrap();
    wait(&mut ||standby.query_one("SELECT marker FROM mb_tunnel_wal_proof WHERE id=1",&[]).is_ok_and(|r|r.get::<_,String>(0)=="after-reconnect"));
    println!("PASS native pg_basebackup streaming WAL over HTTPS, manifest verification, read-only standby, WAL after seed and reconnect");
    let mut active=runtime.block_on(async{let mut c=counter.lock().await;tunnel.connect(&mut c,"boot1",&seed).await}).unwrap();
    grant.revoke();
    wait(&mut ||!streaming(&mut db));
    runtime.block_on(async{
        use tokio::io::AsyncReadExt;
        let result=tokio::time::timeout(Duration::from_secs(3),active.read_u8()).await.unwrap();
        assert!(result.is_err());
    });
    assert!(runtime.block_on(async{let mut c=counter.lock().await;tunnel.connect(&mut c,"boot1",&seed).await}).is_err());
    drop(standby);drop(cleanup);bridge_task.abort();
    runtime.block_on(async{let _=bridge_task.await;});
    println!("PASS native PostgreSQL IDENTIFY_SYSTEM over same HTTPS port, inner verify-full TLS, wrong peer denial and live grant revocation");
    server.abort();runtime.block_on(async{let _=server.await;});
    println!("PASS real single HTTPS listener browser health, verified TLS peer heartbeat, spoof and replay rejection, bounded payload");
 }
}
