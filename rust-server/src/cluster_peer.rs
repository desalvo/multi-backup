//! Candidate durable peer heartbeat admission. Never call with a raw
//! forwarded certificate header or unauthenticated local node identity.
//! This is not a consensus lease, route, or general-purpose request executor.
use multi_backup_core::cluster_transport::{Channel,PeerEnvelope,PeerTrust};
use postgres::Client;
type Res<T>=Result<T,Box<dyn std::error::Error+Send+Sync>>;
pub const SCHEMA:&str=r#"
CREATE TABLE IF NOT EXISTS mb_peer_control(
 singleton boolean PRIMARY KEY CHECK(singleton), cluster_id text NOT NULL,
 epoch bigint NOT NULL CHECK(epoch>0), sync_required integer NOT NULL CHECK(sync_required BETWEEN 1 AND 16)
);
CREATE TABLE IF NOT EXISTS mb_peer_enrolled(
 node text PRIMARY KEY, boot_id text NOT NULL, epoch bigint NOT NULL CHECK(epoch>0),
 public_key bytea NOT NULL CHECK(octet_length(public_key)=32),
 cert_sha256 text NOT NULL CHECK(length(cert_sha256)=64), admitted boolean NOT NULL
);
CREATE TABLE IF NOT EXISTS mb_peer_heartbeat(
 sender text NOT NULL REFERENCES mb_peer_enrolled(node), recipient text NOT NULL REFERENCES mb_peer_enrolled(node),
 epoch bigint NOT NULL CHECK(epoch>0), sequence bigint NOT NULL CHECK(sequence>0),
 received_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 PRIMARY KEY(sender,recipient,epoch), CHECK(sender<>recipient)
);
"#;
/// Empty heartbeat only; no claimed release, health or fencing data accepted.
/// Every retry needs a freshly signed, strictly increasing sequence. The
/// sender must persist its sequence across restarts or enroll a new epoch.
/// No authorization for other channels yet.
pub fn heartbeat(db:&mut Client,local_node:&str,actual_cert_sha256:&str,e:&PeerEnvelope,body:&[u8])->Res<()>{
 if !body.is_empty(){return Err("Heartbeat body must be empty".into());}
 let mut tx=db.transaction()?;
 tx.batch_execute("SET LOCAL synchronous_commit='remote_apply'; SET LOCAL statement_timeout='30s'; SET LOCAL lock_timeout='10s'")?;
 let ctl=tx.query_one("SELECT cluster_id,epoch,sync_required FROM mb_peer_control WHERE singleton FOR SHARE",&[])?;
 let cluster:String=ctl.get(0);let epoch:i64=ctl.get(1);let required:i32=ctl.get(2);
 let status=tx.query_one("SELECT pg_is_in_recovery(),current_setting('synchronous_standby_names'),
   (SELECT count(DISTINCT NULLIF(application_name,'')) FROM pg_stat_replication WHERE state='streaming' AND sync_state IN ('sync','quorum'))",&[])?;
 if status.get::<_,bool>(0)||status.get::<_,String>(1).trim().is_empty()||status.get::<_,i64>(2)<i64::from(required){
    return Err("Synchronous peer admission unavailable".into());
 }
 // Lock both enrollment rows in stable order; revoke or change epoch
 // transactionally before accepting a new incarnation.
 let rows=tx.query("SELECT node,boot_id,epoch,public_key,cert_sha256,admitted FROM mb_peer_enrolled WHERE node IN ($1,$2) ORDER BY node FOR SHARE",&[&e.sender,&local_node])?;
 if rows.len()!=2||rows.iter().any(|r|!r.get::<_,bool>(5)||r.get::<_,i64>(2)!=epoch){return Err("Peer not enrolled for current epoch".into());}
 let row=rows.iter().find(|r|r.get::<_,String>(0)==e.sender).ok_or("Unknown sender")?;
 let key:Vec<u8>=row.get(3);let public_key:[u8;32]=key.try_into().map_err(|_|"Invalid enrolled peer key")?;
 let boot:String=row.get(1);let cert:String=row.get(4);
 let now:i64=tx.query_one("SELECT floor(extract(epoch FROM clock_timestamp()))::bigint",&[])?.get(0);
 let trust=PeerTrust{cluster:&cluster,sender:&e.sender,recipient:local_node,boot_id:&boot,epoch:u64::try_from(epoch)?,
    public_key:&public_key,certificate_sha256:&cert};
 e.verify(&trust,actual_cert_sha256,Channel::Heartbeat,body,u64::try_from(now)?)?;
 let seq=i64::try_from(e.sequence)?;
 let changed=tx.execute("INSERT INTO mb_peer_heartbeat(sender,recipient,epoch,sequence) VALUES($1,$2,$3,$4)
   ON CONFLICT(sender,recipient,epoch) DO UPDATE SET sequence=EXCLUDED.sequence,received_at=clock_timestamp()
   WHERE mb_peer_heartbeat.sequence<EXCLUDED.sequence",&[&e.sender,&local_node,&epoch,&seq])?;
 if changed!=1{return Err("Peer replay or stale sequence".into());}
 tx.commit()?;
 // Independent replay proof before success. A lost response must not
 // authorize replay; sender can issue a fresh higher sequence.
 let lsn:String=db.query_one("SELECT pg_current_wal_insert_lsn()::text",&[])?.get(0);
 for _ in 0..50{
    let r=db.query_one("SELECT pg_is_in_recovery(),current_setting('synchronous_standby_names'),
      (SELECT count(DISTINCT NULLIF(application_name,'')) FROM pg_stat_replication WHERE state='streaming' AND sync_state IN ('sync','quorum') AND replay_lsn >= $1::text::pg_lsn)",&[&lsn])?;
    if !r.get::<_,bool>(0)&&!r.get::<_,String>(1).trim().is_empty()&&r.get::<_,i64>(2)>=i64::from(required){return Ok(());}
    std::thread::sleep(std::time::Duration::from_millis(100));
 }
 Err("Peer heartbeat commit outcome ambiguous; replay unconfirmed".into())
}
#[cfg(all(test,unix))]
mod tests{
 use super::*;
 use multi_backup_core::cluster_transport::{sign_peer,peer_public_key};
 use sha2::{Digest,Sha256};
 fn connect(socket:&str)->Client{
    let mut db=Client::connect(&format!("host={socket} port=25432 dbname=postgres sslmode=disable"),postgres::NoTls).unwrap();
    db.batch_execute("SET search_path TO mb_peer_fixture").unwrap();db
 }
 #[test]
 #[ignore="requires isolated PostgreSQL primary with two synchronous standbys"]
 fn physical_pg_peer_heartbeat(){
    let socket=std::env::var("MB_OFFLINE_TEST_SOCKET").expect("isolated PG socket");
    assert!(socket.starts_with("/tmp/")&&socket.ends_with("/primary-sock"));
    let mut db=Client::connect(&format!("host={socket} port=25432 dbname=postgres sslmode=disable"),postgres::NoTls).unwrap();
    db.batch_execute("CREATE SCHEMA mb_peer_fixture; SET search_path TO mb_peer_fixture; SET synchronous_commit=remote_apply").unwrap();
    db.batch_execute(SCHEMA).unwrap();
    db.execute("INSERT INTO mb_peer_control VALUES(true,'c1',1,2)",&[]).unwrap();
    let cert="a".repeat(64);let other_cert="b".repeat(64);let seed=[9;32];
    let public=peer_public_key(&seed).unwrap().to_vec();let other=peer_public_key(&[8;32]).unwrap().to_vec();
    db.execute("INSERT INTO mb_peer_enrolled VALUES('n1','boot1',1,$1,$2,true),('n2','boot2',1,$3,$4,true)",
       &[&public,&cert,&other,&other_cert]).unwrap();
    let now:i64=db.query_one("SELECT floor(extract(epoch FROM clock_timestamp()))::bigint",&[]).unwrap().get(0);
    let mut e=PeerEnvelope{cluster:"c1".into(),sender:"n1".into(),recipient:"n2".into(),boot_id:"boot1".into(),epoch:1,
       channel:Channel::Heartbeat,sequence:1,issued_at:now as u64,body_sha256:hex::encode(Sha256::digest(b"")),signature:String::new()};
    sign_peer(&mut e,&seed).unwrap();
    assert!(heartbeat(&mut db,"n2",&other_cert,&e,b"").is_err());
    assert!(heartbeat(&mut db,"n1",&cert,&e,b"").is_err());
    assert!(heartbeat(&mut db,"n2",&cert,&e,b"x").is_err());
    heartbeat(&mut db,"n2",&cert,&e,b"").unwrap();
    assert!(heartbeat(&mut connect(&socket),"n2",&cert,&e,b"").is_err());
    e.sequence=2;sign_peer(&mut e,&seed).unwrap();
    let barrier=std::sync::Arc::new(std::sync::Barrier::new(2));
    let outcomes=std::thread::scope(|s|{
       let mut workers=Vec::new();
       for _ in 0..2{
          let b=barrier.clone();let sock=&socket;let req=&e;let pin=&cert;
          workers.push(s.spawn(move||{let mut conn=connect(sock);b.wait();heartbeat(&mut conn,"n2",pin,req,b"").is_ok()}));
       }
       workers.into_iter().map(|w|w.join().unwrap()).collect::<Vec<_>>()
    });
    assert_eq!(outcomes.iter().filter(|v|**v).count(),1);
    e.sequence=3;sign_peer(&mut e,&[8;32]).unwrap();
    assert!(heartbeat(&mut db,"n2",&cert,&e,b"").is_err());
    sign_peer(&mut e,&seed).unwrap();
    db.execute("UPDATE mb_peer_enrolled SET admitted=false WHERE node='n1'",&[]).unwrap();
    assert!(heartbeat(&mut db,"n2",&cert,&e,b"").is_err());
    db.execute("UPDATE mb_peer_enrolled SET admitted=true,boot_id='boot-new' WHERE node='n1'",&[]).unwrap();
    assert!(heartbeat(&mut db,"n2",&cert,&e,b"").is_err());
    e.boot_id="boot-new".into();e.sequence=1;sign_peer(&mut e,&seed).unwrap();
    assert!(heartbeat(&mut db,"n2",&cert,&e,b"").is_err()); // same epoch cannot reset sequence
    db.execute("UPDATE mb_peer_control SET epoch=2",&[]).unwrap();
    assert!(heartbeat(&mut db,"n2",&cert,&e,b"").is_err());
    assert_eq!(db.query_one("SELECT sequence FROM mb_peer_heartbeat",&[]).unwrap().get::<_,i64>(0),2);
    println!("PASS signed heartbeat peer context, concurrent replay exclusion, revocation, boot and epoch fencing predicates");
 }
}
