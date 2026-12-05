//! Transactional offline event receiver candidate. NOT registered as a
//! public endpoint: authenticated peer admission and durable epoch fencing
//! must be wired before activation. Explicit schema installation only.
use multi_backup_core::cluster_offline::{self as offline,Activity,Admission,Cursor,Event};
use postgres::{Client,Transaction};
use multi_backup_core::cluster_transport::{Channel,EventRequest,PeerTrust};
use zeroize::Zeroizing;
use sha2::{Digest,Sha256};
type Res<T>=Result<T,Box<dyn std::error::Error+Send+Sync>>;
const ZERO:&str="0000000000000000000000000000000000000000000000000000000000000000";
/// Separate schema, deliberately not an automatic migration of legacy tables.
/// No foreign keys into the legacy unscoped catalogue. The future controller
/// must install and initialize atomically with the fenced identity registry.
pub const SCHEMA:&str=r#"
CREATE TABLE IF NOT EXISTS mb_sync_control(
 singleton boolean PRIMARY KEY CHECK(singleton), cluster_id text NOT NULL,
 epoch bigint NOT NULL CHECK(epoch>0), sync_required integer NOT NULL CHECK(sync_required BETWEEN 1 AND 16)
);
CREATE TABLE IF NOT EXISTS mb_sync_peers(
 node text PRIMARY KEY, stream text NOT NULL CHECK(length(stream)=64),
 epoch bigint NOT NULL CHECK(epoch>0), admitted boolean NOT NULL,
 head_seq bigint NOT NULL DEFAULT 0 CHECK(head_seq>=0),
 head_digest text NOT NULL CHECK(length(head_digest)=64)
);
CREATE TABLE IF NOT EXISTS mb_sync_grants(
 node text NOT NULL REFERENCES mb_sync_peers(node), scope_id text NOT NULL CHECK(length(scope_id)=64),
 key_id text NOT NULL, enabled boolean NOT NULL, PRIMARY KEY(node,scope_id)
);
CREATE TABLE IF NOT EXISTS mb_sync_wire_cursor(
 sender text NOT NULL,recipient text NOT NULL,epoch bigint NOT NULL CHECK(epoch>0),
 sequence bigint NOT NULL CHECK(sequence>0),PRIMARY KEY(sender,recipient,epoch),CHECK(sender<>recipient)
);
CREATE TABLE IF NOT EXISTS mb_sync_events(
 node text NOT NULL REFERENCES mb_sync_peers(node), stream text NOT NULL, seq bigint NOT NULL CHECK(seq>0),
 digest text NOT NULL CHECK(length(digest)=64), scope_id text NOT NULL, key_id text NOT NULL,
 sealed bytea NOT NULL CHECK(octet_length(sealed) BETWEEN 28 AND 16412),
 PRIMARY KEY(node,stream,seq)
);
CREATE TABLE IF NOT EXISTS mb_sync_backups(
 node text NOT NULL, backup_id text NOT NULL CHECK(length(backup_id)=64),
 scope_id text NOT NULL, stream text NOT NULL, seq bigint NOT NULL,
 PRIMARY KEY(node,backup_id), FOREIGN KEY(node,stream,seq) REFERENCES mb_sync_events(node,stream,seq)
);
CREATE TABLE IF NOT EXISTS mb_sync_jobs(
 node text NOT NULL, job_id text NOT NULL CHECK(length(job_id)=64), scope_id text NOT NULL,
 completed boolean NOT NULL DEFAULT false, stream text NOT NULL, seq bigint NOT NULL,
 PRIMARY KEY(node,job_id), FOREIGN KEY(node,stream,seq) REFERENCES mb_sync_events(node,stream,seq)
);
"#;
/// Hash a structured tuple rather than concatenating ambiguous identities.
/// These identifiers are opaque indexes, not encryption; use per-scope key
/// separation for payloads. Low entropy IDs can still be guessed by DB root.
pub fn scope_id(node:&str,owner:&str,namespace:&str)->Res<String>{
    Ok(hex::encode(Sha256::digest(serde_json::to_vec(&("scope-v1",node,owner,namespace))?)))
}
fn job_key(node:&str,job:&str)->Res<String>{
    Ok(hex::encode(Sha256::digest(serde_json::to_vec(&("job-v1",node,job))?)))
}
#[derive(Clone,Debug)]
pub struct Peer<'a>{pub cluster:&'a str,pub node:&'a str,pub stream:&'a str,pub epoch:i64}
/// Only called by authenticated, authorized controller. The supplied
/// scope-specific key must come from the independent key broker. Do not
/// accept it or the peer context from request JSON. Require synchronous
/// durability in real operation, not just HTTP success.
pub fn receive(db:&mut Client,peer:&Peer<'_>,event:&Event,key_id:&str,key:&[u8;32])->Res<Cursor>{
    receive_inner(db,peer,event,None,|_,id|{
        if id!=key_id{return Err("Current namespace/key grant required".into());}Ok(*key)
    })
}
/// Authenticated wire admission. The controller supplies local node and
/// independent scope key broker; neither key nor local identity is remote JSON.
/// Peer enrollment, wire replay cursor, namespace grant, event and projection
/// are locked/updated in the SAME transaction. Never expose legacy receive().
pub fn receive_wire<F>(db:&mut Client,local_node:&str,actual_cert:&str,request:&EventRequest,broker:F)->Res<Cursor>
where F:FnOnce(&str,&str)->Res<[u8;32]>{
    let e=&request.envelope;let event=&request.event;
    let peer=Peer{cluster:&e.cluster,node:&e.sender,stream:&event.stream,epoch:i64::try_from(e.epoch)?};
    receive_inner(db,&peer,event,Some((local_node,actual_cert,request)),broker)
}
fn wire_admission(tx:&mut Transaction<'_>,local_node:&str,actual_cert:&str,request:&EventRequest,sync_required:i32)->Res<()>{
    let e=&request.envelope;
    let ctl=tx.query_one("SELECT cluster_id,epoch,sync_required FROM mb_peer_control WHERE singleton FOR SHARE",&[])?;
    let cluster:String=ctl.get(0);let epoch:i64=ctl.get(1);
    if ctl.get::<_,i32>(2)!=sync_required{return Err("Peer/sync policy mismatch".into());}
    let rows=tx.query("SELECT node,boot_id,epoch,public_key,cert_sha256,admitted FROM mb_peer_enrolled WHERE node IN ($1,$2) ORDER BY node FOR SHARE",&[&e.sender,&local_node])?;
    if rows.len()!=2||rows.iter().any(|r|!r.get::<_,bool>(5)||r.get::<_,i64>(2)!=epoch){return Err("Peer not enrolled".into());}
    let row=rows.iter().find(|r|r.get::<_,String>(0)==e.sender).ok_or("Unknown sender")?;
    let key:Vec<u8>=row.get(3);let public_key:[u8;32]=key.try_into().map_err(|_|"Invalid enrolled peer key")?;
    let boot:String=row.get(1);let cert:String=row.get(4);
    let now:i64=tx.query_one("SELECT floor(extract(epoch FROM clock_timestamp()))::bigint",&[])?.get(0);
    let trust=PeerTrust{cluster:&cluster,sender:&e.sender,recipient:local_node,boot_id:&boot,
        epoch:u64::try_from(epoch)?,public_key:&public_key,certificate_sha256:&cert};
    e.verify(&trust,actual_cert,Channel::Events,&serde_json::to_vec(&request.event)?,u64::try_from(now)?)?;
    let seq=i64::try_from(e.sequence)?;
    let changed=tx.execute("INSERT INTO mb_sync_wire_cursor(sender,recipient,epoch,sequence) VALUES($1,$2,$3,$4)
       ON CONFLICT(sender,recipient,epoch) DO UPDATE SET sequence=EXCLUDED.sequence WHERE mb_sync_wire_cursor.sequence<EXCLUDED.sequence",
       &[&e.sender,&local_node,&epoch,&seq])?;
    if changed!=1{return Err("Wire replay or stale sequence".into());}Ok(())
}
fn receive_inner<F>(db:&mut Client,peer:&Peer<'_>,event:&Event,wire:Option<(&str,&str,&EventRequest)>,broker:F)->Res<Cursor>
where F:FnOnce(&str,&str)->Res<[u8;32]>{
    event.verify()?;
    if event.node!=peer.node||event.stream!=peer.stream||peer.epoch<=0{return Err("Peer/event mismatch".into());}
    let seq=i64::try_from(event.sequence)?;
    let (owner,namespace)=event.activity.owner_namespace();
    let scope=scope_id(peer.node,owner,namespace)?;
    let mut tx=db.transaction()?;
    tx.batch_execute("SET LOCAL synchronous_commit='remote_apply'; SET LOCAL statement_timeout='30s'; SET LOCAL lock_timeout='10s'")?;
    // A real controller must hold a fencing lease and ensure replication
    // policy cannot be weakened concurrently outside this transaction.
    let ctl=tx.query_one("SELECT cluster_id,epoch,sync_required FROM mb_sync_control WHERE singleton FOR SHARE",&[])?;
    if ctl.get::<_,String>(0)!=peer.cluster||ctl.get::<_,i64>(1)!=peer.epoch{return Err("Stale cluster generation".into());}
    let sync_required:i32=ctl.get(2);
    // Check that actual synchronous streaming peers exist and no read-only
    // endpoint can issue a receipt. Do not treat this observation alone as
    // distributed fencing or protection against privileged DB reconfiguration.
    let status=tx.query_one("SELECT pg_is_in_recovery(),current_setting('synchronous_standby_names'),
        (SELECT count(DISTINCT NULLIF(application_name,'')) FROM pg_stat_replication WHERE state='streaming' AND sync_state IN ('sync','quorum'))",&[])?;
    if status.get::<_,bool>(0)||status.get::<_,String>(1).trim().is_empty()||status.get::<_,i64>(2)<i64::from(sync_required){
        return Err("Synchronous durability unavailable".into());
    }
    if let Some((local,cert,request))=wire{wire_admission(&mut tx,local,cert,request,sync_required)?;}
    let row=tx.query_opt("SELECT stream,epoch,admitted,head_seq,head_digest FROM mb_sync_peers WHERE node=$1 FOR UPDATE",&[&peer.node])?
        .ok_or("Unknown enrolled peer")?;
    if row.get::<_,String>(0)!=peer.stream||row.get::<_,i64>(1)!=peer.epoch||!row.get::<_,bool>(2){
        return Err("Peer not admitted in this epoch".into());
    }
    let grant=tx.query_opt("SELECT key_id,enabled FROM mb_sync_grants WHERE node=$1 AND scope_id=$2 FOR SHARE",&[&peer.node,&scope])?
        .ok_or("Current namespace grant required")?;
    if !grant.get::<_,bool>(1){return Err("Current namespace/key grant required".into());}
    let key_id_owned:String=grant.get(0);let key_id=key_id_owned.as_str();
    let key=Zeroizing::new(broker(&scope,key_id)?);let key:&[u8;32]=&key;
    let head=row.get::<_,i64>(3);
    let cursor=Cursor{node:peer.node.into(),stream:peer.stream.into(),sequence:u64::try_from(head)?,digest:row.get(4)};
    let receipt=offline::event_cursor(event);
    if seq<=head{
        let old=tx.query_opt("SELECT digest,scope_id,key_id,sealed FROM mb_sync_events WHERE node=$1 AND stream=$2 AND seq=$3",
            &[&peer.node,&peer.stream,&seq])?.ok_or("Historical receipt missing")?;
        if old.get::<_,String>(0)!=event.digest||old.get::<_,String>(1)!=scope||old.get::<_,String>(2)!=key_id{
            return Err("Conflicting historical event".into());
        }
        let sealed:Vec<u8>=old.get(3);
        if offline::open_event(peer.cluster,key_id,&receipt,&sealed,key)?!=*event{return Err("Historical event mismatch".into());}
        // Read-only duplicate transaction: earlier event is already durable.
        tx.commit()?;confirm_replay(db,sync_required)?;return Ok(receipt);
    }
    if offline::admit(&cursor,event)?!=Admission::Next{return Err("Event gap or fork".into());}
    let sealed=offline::seal_event(peer.cluster,key_id,event,key)?;
    tx.execute("INSERT INTO mb_sync_events(node,stream,seq,digest,scope_id,key_id,sealed) VALUES($1,$2,$3,$4,$5,$6,$7)",
        &[&peer.node,&peer.stream,&seq,&event.digest,&scope,&key_id,&sealed])?;
    apply_projection(&mut tx,peer,event,&scope,seq)?;
    let updated=tx.execute("UPDATE mb_sync_peers SET head_seq=$1,head_digest=$2 WHERE node=$3 AND stream=$4 AND epoch=$5 AND head_seq=$6",
        &[&seq,&event.digest,&peer.node,&peer.stream,&peer.epoch,&head])?;
    if updated!=1{return Err("Receiver cursor CAS failed".into());}
    // Projection + receipt + cursor are one commit. No ACK before commit.
    tx.commit()?;confirm_replay(db,sync_required)?;Ok(receipt)
}
/// A synchronous wait can be interrupted after local commit. Before issuing
/// even a historical duplicate ACK, verify replay of a conservative upper
/// bound of the committed WAL on the required number of sync standbys.
/// Failure leaves the sender's durable outbox intact.
pub(super) fn confirm_replay(db:&mut Client,required:i32)->Res<()>{
    let lsn:String=db.query_one("SELECT pg_current_wal_insert_lsn()::text",&[])?.get(0);
    // A remote_apply commit has already completed. pg_stat_replication
    // can report the replay position on the standby status interval
    // (10 seconds by default); five seconds was an undersized observation
    // window. Keep the same WAL barrier and replica count, never replay a
    // write or return an acknowledgement on timeout.
    let deadline=std::time::Instant::now()+std::time::Duration::from_secs(20);
    loop{
        let row=db.query_one("SELECT pg_is_in_recovery(),current_setting('synchronous_standby_names'),
            (SELECT count(DISTINCT NULLIF(application_name,'')) FROM pg_stat_replication WHERE state='streaming' AND sync_state IN ('sync','quorum') AND replay_lsn >= $1::text::pg_lsn)",&[&lsn])?;
        if !row.get::<_,bool>(0)&&!row.get::<_,String>(1).trim().is_empty()&&row.get::<_,i64>(2)>=i64::from(required){
            return Ok(());
        }
        let remaining=deadline.saturating_duration_since(std::time::Instant::now());
        if remaining.is_zero(){break;}
        std::thread::sleep(remaining.min(std::time::Duration::from_millis(100)));
    }
    Err("Durable synchronous replay not confirmed; retain outbox".into())
}
fn apply_projection(tx:&mut Transaction<'_>,peer:&Peer<'_>,event:&Event,scope:&str,seq:i64)->Res<()>{
    match &event.activity{
        Activity::BackupCommitted{backup}=>{
            // Immutable backup identity: no upsert, overwrite or deletion.
            tx.execute("INSERT INTO mb_sync_backups(node,backup_id,scope_id,stream,seq) VALUES($1,$2,$3,$4,$5)",
                &[&peer.node,&backup.backup_id,&scope,&peer.stream,&seq])?;
        }
        Activity::JobStarted{job_id,..}=>{
            let job=job_key(peer.node,job_id)?;
            tx.execute("INSERT INTO mb_sync_jobs(node,job_id,scope_id,stream,seq) VALUES($1,$2,$3,$4,$5)",
                &[&peer.node,&job,&scope,&peer.stream,&seq])?;
        }
        Activity::JobCompleted{job_id,..}=>{
            let job=job_key(peer.node,job_id)?;
            let n=tx.execute("UPDATE mb_sync_jobs SET completed=true,stream=$1,seq=$2 WHERE node=$3 AND job_id=$4 AND scope_id=$5 AND NOT completed",
                &[&peer.stream,&seq,&peer.node,&job,&scope])?;
            if n!=1{return Err("No matching incomplete job".into());}
        }
    }Ok(())
}
#[cfg(all(test,unix))]
mod tests{
    use super::*;
    use multi_backup_core::cluster_offline::{Backup,Store,LocalGrant};
    use std::{fs,os::unix::fs::PermissionsExt};
    // Run only from the actual isolated primary+standby CI fixture.
    #[test]
    #[ignore="requires disposable PostgreSQL primary with synchronous standby"]
    fn physical_pg_offline_reconcile(){
        let socket=std::env::var("MB_OFFLINE_TEST_SOCKET").expect("isolated PG socket");
        assert!(socket.starts_with("/tmp/")&&socket.ends_with("/primary-sock"));
        let mut db=Client::connect(&format!("host={socket} port=25432 dbname=postgres sslmode=disable"),postgres::NoTls).unwrap();
        db.batch_execute("CREATE SCHEMA mb_offline_fixture; SET search_path TO mb_offline_fixture").unwrap();
        db.batch_execute(SCHEMA).unwrap();
        let d=tempfile::tempdir().unwrap();fs::set_permissions(d.path(),fs::Permissions::from_mode(0o700)).unwrap();
        let local_key=[5;32];let key=[7;32];
        let mut store=Store::init(d.path(),"n1",local_key).unwrap();
        let stream=store.cursor().unwrap().stream.clone();
        let peer=Peer{cluster:"c1",node:"n1",stream:&stream,epoch:1};
        let scope=scope_id("n1","u1","ns").unwrap();
        db.execute("INSERT INTO mb_sync_control VALUES(true,'c1',1,1)",&[]).unwrap();
        db.execute("INSERT INTO mb_sync_peers VALUES('n1',$1,1,true,0,$2)",&[&stream,&ZERO]).unwrap();
        db.execute("INSERT INTO mb_sync_grants VALUES('n1',$1,'key1',true)",&[&scope]).unwrap();
        let start=store.record(Activity::JobStarted{job_id:"j1".into(),owner:"u1".into(),namespace:"ns".into()}).unwrap();
        let backup=store.record(Activity::BackupCommitted{backup:Backup{backup_id:"a".repeat(64),owner:"u1".into(),owner_server:"n1".into(),
            namespace:"ns".into(),storage_id:"disk".into(),manifest_sha256:"b".repeat(64),bytes:42,local_complete:true}}).unwrap();
        let done=store.record(Activity::JobCompleted{job_id:"j1".into(),owner:"u1".into(),namespace:"ns".into(),success:true}).unwrap();
        // Network unavailable: local store remains readable after reopening.
        drop(store);let mut store=Store::open(d.path(),"n1",local_key).unwrap();
        assert_eq!(store.list_local(&LocalGrant{node:"n1",principal:"u1",expires_at:100,authenticated:true,local_admin:false},1).unwrap().len(),1);
        assert!(receive(&mut db,&peer,&backup,"key1",&key).is_err()); // gap
        assert!(receive(&mut db,&Peer{epoch:2,..peer.clone()},&start,"key1",&key).is_err());
        assert!(receive(&mut db,&Peer{node:"n2",..peer.clone()},&start,"key1",&key).is_err());
        assert!(receive(&mut db,&peer,&start,"other",&key).is_err());
        let lost=receive(&mut db,&peer,&start,"key1",&key).unwrap();
        // Lost ACK; retry exact event, including after server connection restart.
        drop(db);let mut db=Client::connect(&format!("host={socket} port=25432 dbname=postgres sslmode=disable"),postgres::NoTls).unwrap();
        db.batch_execute("SET search_path TO mb_offline_fixture").unwrap();
        assert_eq!(receive(&mut db,&peer,&start,"key1",&key).unwrap(),lost);
        assert!(receive(&mut db,&peer,&start,"key1",&[8;32]).is_err());
        store.acknowledge(&lost,true).unwrap();
        let receipt=receive(&mut db,&peer,&backup,"key1",&key).unwrap();store.acknowledge(&receipt,true).unwrap();
        db.execute("UPDATE mb_sync_grants SET enabled=false WHERE node='n1'",&[]).unwrap();
        assert!(receive(&mut db,&peer,&done,"key1",&key).is_err());assert_eq!(store.pending().unwrap().len(),1);
        db.execute("UPDATE mb_sync_grants SET enabled=true WHERE node='n1'",&[]).unwrap();
        let receipt=receive(&mut db,&peer,&done,"key1",&key).unwrap();store.acknowledge(&receipt,true).unwrap();
        assert!(store.pending().unwrap().is_empty());
        assert_eq!(receive(&mut db,&peer,&start,"key1",&key).unwrap(),lost); // older duplicate
        assert_eq!(db.query_one("SELECT count(*) FROM mb_sync_events",&[]).unwrap().get::<_,i64>(0),3);
        assert_eq!(db.query_one("SELECT count(*) FROM mb_sync_backups",&[]).unwrap().get::<_,i64>(0),1);
        assert!(db.query_one("SELECT completed FROM mb_sync_jobs",&[]).unwrap().get::<_,bool>(0));
        // Projection conflict must roll back event insertion AND head update.
        let conflict=store.record(backup.activity.clone()).unwrap();
        assert!(receive(&mut db,&peer,&conflict,"key1",&key).is_err());
        assert_eq!(db.query_one("SELECT head_seq FROM mb_sync_peers",&[]).unwrap().get::<_,i64>(0),3);
        assert_eq!(db.query_one("SELECT count(*) FROM mb_sync_events",&[]).unwrap().get::<_,i64>(0),3);
        assert_eq!(store.pending().unwrap().len(),1);
        let sealed:Vec<u8>=db.query_one("SELECT sealed FROM mb_sync_events WHERE seq=2",&[]).unwrap().get(0);
        assert!(!sealed.windows(7).any(|x|x==b"storage"));
        assert_eq!(offline::open_event("c1","key1",&offline::event_cursor(&backup),&sealed,&key).unwrap(),backup);
        // A read-only replica cannot issue even a duplicate receipt.
        let standby_socket=std::env::var("MB_OFFLINE_TEST_STANDBY_SOCKET").expect("isolated PG standby socket");
        assert!(standby_socket.starts_with("/tmp/")&&standby_socket.ends_with("/standby-sock"));
        let mut standby=Client::connect(&format!("host={standby_socket} port=25433 dbname=postgres sslmode=disable"),postgres::NoTls).unwrap();
        standby.batch_execute("SET search_path TO mb_offline_fixture").unwrap();
        assert!(standby.query_one("SELECT pg_is_in_recovery()",&[]).unwrap().get::<_,bool>(0));
        assert!(receive(&mut standby,&peer,&start,"key1",&key).is_err());
        assert_eq!(standby.query_one("SELECT head_seq FROM mb_sync_peers",&[]).unwrap().get::<_,i64>(0),3);
        println!("PASS physical read-only standby cannot acknowledge offline events");
        // Keep rows for an independent read on the physical standby.
        println!("PASS durable offline reconciliation, lost ACK replay, revoked scope, encrypted projection and atomic conflict rollback");
    }
}
