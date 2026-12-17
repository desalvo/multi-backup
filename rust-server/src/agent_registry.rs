//! Per-device registration, explicit approval, revocation and Ed25519
//! anti-spoof/replay checks backed by shared PostgreSQL, not in-process maps.
//! This code never issues a certificate bypass and never authorizes devices
//! merely because a valid token is presented before administrator approval.
use crate::cluster::Database;
use multi_backup_core::{agent_protocol::{self as wire,AgentProof},execution_policy::ExecutionLimits};
use base64::{engine::general_purpose::STANDARD as B64,Engine as _};
use serde_json::{json,Value};
use subtle::ConstantTimeEq;
use axum::http::HeaderMap;
use rand::RngCore;
use std::error::Error;

type Res<T>=Result<T,Box<dyn Error+Send+Sync>>;
fn fail(s:&str)->Box<dyn Error+Send+Sync>{s.to_owned().into()}
#[derive(Debug,serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Enrollment {
    pub agent_id:String,
    pub owner_user:String,
    pub device_public_key:String,
}
#[derive(Debug,serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AgentChange {pub agent_id:String}
#[derive(Debug,serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProfileApproval {
    pub agent_id:String,
    pub profile_id:String,
    pub profile_sha256:String,
    pub provider:String,
}
/// A profile must be separately reviewed before the agent can execute
/// an autonomous push, or accept a pull lease for that exact profile hash.
pub fn approve_profile(db:&Database,profile:&ProfileApproval)->Res<bool>{
    if !wire::valid_id(&profile.agent_id)||
       !wire::valid_id(&profile.profile_id)||
       !valid_hash(&profile.profile_sha256)||
       !wire::valid_id(&profile.provider) {
        return Err(fail("Unsafe agent profile approval"));
    }
    let mut conn=db.connect()?;
    let changed=conn.execute("INSERT INTO mb_agent_profiles
       (agent_id,profile_id,profile_sha256,provider,approved,approved_at)
       SELECT agent_id,$2,$3,$4,true,now() FROM mb_agent_registry
       WHERE agent_id=$1 AND approved AND NOT revoked
       ON CONFLICT(agent_id,profile_id)
       DO UPDATE SET profile_sha256=EXCLUDED.profile_sha256,
                     provider=EXCLUDED.provider,approved=true,
                     approved_at=now()",
       &[&profile.agent_id,&profile.profile_id,
         &profile.profile_sha256,&profile.provider])?;
    Ok(changed==1)
}
#[derive(Debug,serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PullJob{
    pub agent_id:String,pub profile_id:String,pub profile_sha256:String
}
#[derive(Debug,Clone,serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UploadManifest{
    pub backup_id:String,pub profile_id:String,pub profile_sha256:String,
    pub provider:String,
    pub cell:String,pub volume:String,pub encrypted_bytes:u64,
    pub recipient:String,
    #[serde(default)]pub pull_job_id:Option<String>,
    #[serde(default)]pub pull_lease_until_us:Option<i64>,
}
fn sha256(s:&str)->String{wire::token_sha(s)}
fn valid_hash(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_hexdigit())}
fn validate_public_key(s:&str)->Res<()>{
    let key=B64.decode(s)?;
    if key.len()!=32{return Err(fail("Device public key must be 32 bytes"));}
    Ok(())
}
pub fn register(db:&Database,form:&Enrollment)->Res<Value>{
    if !wire::valid_id(&form.agent_id)||!wire::valid_user(&form.owner_user){
        return Err(fail("Invalid device/account registration"));
    }
    validate_public_key(&form.device_public_key)?;
    let mut bytes=[0u8;32];rand::rngs::OsRng.fill_bytes(&mut bytes);
    let token=hex::encode(bytes);
    let mut conn=db.connect()?;
    conn.execute("INSERT INTO mb_agent_registry
        (agent_id,owner_user,device_public_key,token_sha256)
        VALUES ($1,$2,$3,$4)",
        &[&form.agent_id,&form.owner_user,&form.device_public_key,&sha256(&token)])?;
    // The token is presented ONCE over an authenticated admin session. It is
    // never stored in plaintext, returned by status or written into an audit.
    Ok(json!({"agent_id":form.agent_id,"owner_user":form.owner_user,
        "status":"pending_admin_approval","token_once":token,
        "device_key_sha256":sha256(&form.device_public_key)}))
}
pub fn set_approval(db:&Database,id:&str,approved:bool,revoke:bool)->Res<bool>{
    if !wire::valid_id(id){return Err(fail("Invalid registered device ID"));}
    let mut conn=db.connect()?;
    let n=conn.execute("UPDATE mb_agent_registry
        SET approved=$2,revoked=$3
        WHERE agent_id=$1 AND (NOT revoked OR $3)",
        &[&id,&approved,&revoke])?;
    Ok(n==1)
}
pub fn list(db:&Database)->Res<Value>{
    let mut conn=db.connect()?;
    let rows=conn.query("SELECT agent_id,owner_user,approved,revoked,
          last_sequence,last_seen IS NOT NULL AND
          last_seen>now()-interval '120 seconds',
          created_at::text FROM mb_agent_registry ORDER BY agent_id",&[])?;
    Ok(json!({"agents":rows.into_iter().map(|r|json!({
        "id":r.get::<_,String>(0),"user":r.get::<_,String>(1),
        "approved":r.get::<_,bool>(2),"revoked":r.get::<_,bool>(3),
        "last_sequence":r.get::<_,i64>(4),"online":r.get::<_,bool>(5),
        "registered":r.get::<_,String>(6)
    })).collect::<Vec<_>>()}))
}
#[derive(Debug,serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChangeLimits {pub agent_id:String,pub limits:ExecutionLimits}
pub fn update_limits(db:&Database,update:&ChangeLimits)->Res<bool>{
    if !wire::valid_id(&update.agent_id){return Err(fail("Invalid agent ID"));}
    update.limits.validate().map_err(|reason|fail(&reason))?;
    let limits=serde_json::to_value(&update.limits)?;
    let mut conn=db.connect()?;
    Ok(conn.execute("UPDATE mb_agent_registry SET execution_limits=$2
        WHERE agent_id=$1 AND NOT revoked",&[&update.agent_id,&limits])?==1)
}
pub fn policy(db:&Database,agent:&Verified)->Res<Value>{
    if !record_sequence(db,&agent.proof)?{return Err(fail("Agent policy replay denied"));}
    Ok(json!({"approved":true,"limits":agent.limits}))
}
pub fn enqueue_pull(db:&Database,job:&PullJob)->Res<String>{
    if !wire::valid_id(&job.agent_id)||!wire::valid_id(&job.profile_id)||
       !valid_hash(&job.profile_sha256){return Err(fail("Invalid approved profile hash"));}
    let mut conn=db.connect()?;
    let id=hex::encode(rand::random::<[u8;32]>());
    let n=conn.execute("INSERT INTO mb_agent_pull_jobs
        (job_id,agent_id,profile_id,profile_sha256)
        SELECT $1,r.agent_id,$3,$4 FROM mb_agent_registry r
        JOIN mb_agent_profiles p ON p.agent_id=r.agent_id
        WHERE r.agent_id=$2 AND r.approved AND NOT r.revoked
          AND p.profile_id=$3 AND p.profile_sha256=$4 AND p.approved",
        &[&id,&job.agent_id,&job.profile_id,&job.profile_sha256])?;
    if n==0{return Err(fail("Agent is unapproved, unknown or revoked"));}
    Ok(id)
}
#[derive(Clone)]
pub struct Verified {pub agent_id:String,pub owner_user:String,pub proof:AgentProof,
                     pub metadata:Vec<u8>,pub limits:ExecutionLimits}
pub fn authenticate(db:&Database,headers:&HeaderMap,method:&str,path:&str)
    ->Res<Verified>{
    let authorization=headers.get("authorization").and_then(|v|v.to_str().ok())
        .ok_or("Missing agent bearer token")?;
    let token=authorization.strip_prefix("Bearer ").ok_or("Invalid agent authorization type")?;
    if !(43..=256).contains(&token.len())||
       !token.bytes().all(|v|v.is_ascii_alphanumeric()){
        return Err(fail("Malformed agent bearer token"));
    }
    let encoded=headers.get("x-mb-agent-proof").and_then(|v|v.to_str().ok())
        .ok_or("Missing signed agent proof")?;
    if encoded.len()>8192{return Err(fail("Agent proof oversized"));}
    let proof:AgentProof=serde_json::from_slice(&B64.decode(encoded)?)?;
    let extra=headers.get("x-mb-agent-metadata").and_then(|v|v.to_str().ok())
        .ok_or("Missing agent metadata")?;
    if extra.len()>wire::MAX_METADATA_BYTES*2{
        return Err(fail("Agent metadata oversized"));
    }
    let metadata=B64.decode(extra)?;
    if !wire::valid_id(&proof.agent_id)||!wire::valid_user(&proof.user)||
       proof.sequence>i64::MAX as u64{
        return Err(fail("Invalid agent identity or sequence"));
    }
    let mut conn=db.connect()?;
    let row=conn.query_opt("SELECT owner_user,device_public_key,token_sha256,
            last_sequence,approved,revoked,execution_limits
            FROM mb_agent_registry WHERE agent_id=$1",&[&proof.agent_id])?
        .ok_or("Unknown agent")?;
    let owner:String=row.get(0);
    let key:String=row.get(1);
    let token_hash:String=row.get(2);
    let last:i64=row.get(3);
    let approved:bool=row.get(4);
    let revoked:bool=row.get(5);
    let limits:ExecutionLimits=serde_json::from_value(row.get::<_,Value>(6))?;
    limits.validate().map_err(|reason|fail(&reason))?;
    if !approved||revoked||owner!=proof.user{
        return Err(fail("Agent account not approved or revoked"));
    }
    let hashed=sha256(token);
    if hashed.as_bytes().ct_eq(token_hash.as_bytes()).unwrap_u8()!=1{
        return Err(fail("Agent credential rejected"));
    }
    // Permit bounded out-of-order completion of independently signed
    // parallel uploads; nonce uniqueness is enforced in PostgreSQL.
    // A stale sequence older than the 1024-wide replay window fails closed.
    wire::verify(&key,&proof,method,path,&metadata,
        (last as u64).saturating_sub(1024),wire::now())
        .map_err(|_|fail("Device signature or replay check failed"))?;
    Ok(Verified{agent_id:proof.agent_id.clone(),owner_user:owner,proof,metadata,limits})
}
/// Finish each signed request under an atomic monotonic sequence predicate.
/// Concurrent replays may pass the preflight but at most one can commit.
pub fn record_sequence(db:&Database,proof:&AgentProof)->Res<bool>{
    let mut conn=db.connect()?;
    let mut tx=conn.transaction()?;
    // Token/proof checks have already passed. Prevent any concurrent replay
    // via the unique(agent_id,sequence) key, regardless of arrival order.
    let n=tx.execute("INSERT INTO mb_agent_request_nonces (agent_id,sequence)
         SELECT agent_id,$2 FROM mb_agent_registry
         WHERE agent_id=$1 AND approved AND NOT revoked
           AND last_sequence - 1024 < $2
         ON CONFLICT DO NOTHING",
        &[&proof.agent_id,&(proof.sequence as i64)])?;
    if n!=1 {return Ok(false);}
    let changed=tx.execute("UPDATE mb_agent_registry
         SET last_sequence=GREATEST(last_sequence,$2),last_seen=now()
         WHERE agent_id=$1 AND approved AND NOT revoked",
        &[&proof.agent_id,&(proof.sequence as i64)])?;
    if changed!=1{return Ok(false);}
    tx.commit()?;
    Ok(true)
}
pub fn poll(db:&Database,identity:&Verified)->Res<Value>{
    if identity.metadata.as_slice()!=wire::LEASE_POLL{
        return Err(fail("Agent does not support fenced pull leases"));
    }
    if !record_sequence(db,&identity.proof)?{return Err(fail("Replayed agent poll"));}
    let mut conn=db.connect()?;
    let rows=conn.query("UPDATE mb_agent_pull_jobs SET
        state='leased',lease_until=clock_timestamp()+interval '15 minutes'
        WHERE job_id IN (
           SELECT j.job_id FROM mb_agent_pull_jobs j
           JOIN mb_agent_registry a ON a.agent_id=j.agent_id
           JOIN mb_agent_profiles p ON p.agent_id=j.agent_id AND p.profile_id=j.profile_id
           WHERE j.agent_id=$1 AND a.approved AND NOT a.revoked
             AND p.approved AND p.provider='afs' AND p.profile_sha256=j.profile_sha256
             AND (j.state='queued' OR (j.state='leased' AND j.lease_until<=now()))
           ORDER BY j.created_at LIMIT 4 FOR UPDATE OF j SKIP LOCKED FOR SHARE OF p,a
        )
        RETURNING job_id,profile_id,profile_sha256,
          (extract(epoch from lease_until)*1000000)::bigint",&[&identity.agent_id])?;
    Ok(json!({"approved":true,"limits":identity.limits,"jobs":rows.into_iter().map(|r|json!({
        "job_id":r.get::<_,String>(0),
        "profile_id":r.get::<_,String>(1),
        "profile_sha256":r.get::<_,String>(2),
        "lease_until_us":r.get::<_,i64>(3)
    })).collect::<Vec<_>>()}))
}
pub fn validate_upload(meta:&[u8])->Res<UploadManifest>{
    if meta.len()>wire::MAX_METADATA_BYTES{return Err(fail("Upload metadata oversized"));}
    let form:UploadManifest=serde_json::from_slice(meta)?;
    if !valid_hash(&form.backup_id)||!wire::valid_id(&form.profile_id)||
        !valid_hash(&form.profile_sha256)||
        form.provider!="afs"||!wire::valid_id(&form.cell)||
        !wire::valid_id(&form.volume)||form.encrypted_bytes==0||
        !multi_backup_core::age_format::recipient_with_legacy(&form.recipient,form.recipient.starts_with("age1")&&form.recipient.len()<=120)||
        form.pull_job_id.is_some()!=form.pull_lease_until_us.is_some()||
        form.pull_lease_until_us.is_some_and(|v|v<=0)||
        form.pull_job_id.as_deref().is_some_and(|v|!valid_hash(v)){
        return Err(fail("Invalid agent backup metadata or identity"));
    }
    Ok(form)
}
/// Check the exact approved profile before reading a potentially huge
/// ciphertext request body. The commit path repeats the check transactionally
/// so a revocation during an upload also fails closed.
pub fn preflight_upload(db:&Database,identity:&Verified,
                        form:&UploadManifest)->Res<bool>{
    let mut conn=db.connect()?;
    let row=conn.query_one("SELECT EXISTS(
        SELECT 1 FROM mb_agent_registry a
        JOIN mb_agent_profiles p ON p.agent_id=a.agent_id
        WHERE a.agent_id=$1 AND a.approved AND NOT a.revoked
          AND p.profile_id=$2 AND p.profile_sha256=$3
          AND p.provider=$4 AND p.approved
          AND ($5::text IS NULL OR EXISTS (
            SELECT 1 FROM mb_agent_pull_jobs j
            WHERE j.agent_id=a.agent_id AND j.job_id=$5
              AND j.profile_id=p.profile_id
              AND j.profile_sha256=p.profile_sha256
              AND j.state='leased' AND j.lease_until>clock_timestamp()
              AND (extract(epoch from j.lease_until)*1000000)::bigint=$6
          ))
    )",&[&identity.agent_id,&form.profile_id,&form.profile_sha256,
        &form.provider,&form.pull_job_id,&form.pull_lease_until_us])?;
    Ok(row.get(0))
}
/// Make the same scoped decision before disk I/O and after hashing. Never
/// return a row, reveal whether a different owner has this ID or open a DB path.
pub fn registered_copy(db: &Database, agent: &Verified, q: &wire::copy::Query,
                       expected_path: &str) -> Res<bool> {
    if !q.valid() { return Ok(false); }
    let mut db = db.connect()?;
    let row = db.query_opt(
        "SELECT u.cell, u.volume, u.recipient
         FROM mb_agent_uploads u
         JOIN mb_agent_registry a ON a.agent_id=u.agent_id AND a.owner_user=u.owner_user
         JOIN mb_agent_profiles p ON p.agent_id=u.agent_id AND p.profile_id=u.profile_id
         WHERE u.agent_id=$1 AND u.owner_user=$2 AND u.backup_id=$3
           AND u.profile_id=$4 AND u.profile_sha256=$5
           AND u.encrypted_bytes=$6 AND u.ciphertext_sha256=$7 AND u.blob_path=$8
           AND p.approved AND p.provider='afs' AND p.profile_sha256=u.profile_sha256
           AND a.approved AND NOT a.revoked AND NOT pg_is_in_recovery()
         FOR SHARE OF a,p,u",
        &[&agent.agent_id, &agent.owner_user, &q.backup_id, &q.profile_id,
          &q.profile_sha256, &(q.encrypted_bytes as i64), &q.ciphertext_sha256, &expected_path],
    )?;
    let Some(row) = row else { return Ok(false); };
    Ok(wire::copy::source_hash(row.try_get(0)?, row.try_get(1)?, row.try_get(2)?) == q.source_sha256)
}

pub fn commit_upload(db:&Database,identity:&Verified,form:&UploadManifest,
                     path:&str,digest:&str,bytes:u64)->Res<wire::UploadReceipt>{
    if bytes!=form.encrypted_bytes||digest!=identity.proof.body_sha256{
        return Err(fail("Ciphertext digest or size differs from signed upload"));
    }
    if !record_sequence(db,&identity.proof)? {
        return Err(fail("Agent upload sequence was replayed or revoked"));
    }
    let mut conn=db.connect()?;
    let mut tx=conn.transaction()?;
    // Revalidate approved pin under the SAME DB transaction as the receipt;
    // a valid agent identity never authorizes an arbitrary local script.
    let current=tx.query_opt("SELECT 1 FROM mb_agent_profiles p
        JOIN mb_agent_registry a ON a.agent_id=p.agent_id
        WHERE a.agent_id=$1 AND a.approved AND NOT a.revoked
          AND p.profile_id=$2 AND p.profile_sha256=$3
          AND p.provider=$4 AND p.approved
        FOR SHARE OF p,a",
        &[&identity.agent_id,&form.profile_id,
          &form.profile_sha256,&form.provider])?;
    if current.is_none(){return Err(fail("Agent profile is not approved"));}
    if let Some(job_id)=&form.pull_job_id{
        let changed=tx.execute("UPDATE mb_agent_pull_jobs SET state='success',
            lease_until=NULL WHERE job_id=$1 AND agent_id=$2 AND profile_id=$3
            AND profile_sha256=$4 AND state='leased' AND lease_until>clock_timestamp()
            AND (extract(epoch from lease_until)*1000000)::bigint=$5",
            &[&job_id,&identity.agent_id,&form.profile_id,&form.profile_sha256,
              &form.pull_lease_until_us])?;
        if changed!=1{return Err(fail("Pull job lease expired or not approved"));}
    }
    tx.execute("INSERT INTO mb_agent_uploads
        (backup_id,agent_id,owner_user,profile_id,profile_sha256,cell,volume,
         recipient,blob_path,encrypted_bytes,ciphertext_sha256)
        VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)",
        &[&form.backup_id,&identity.agent_id,&identity.owner_user,
          &form.profile_id,&form.profile_sha256,&form.cell,&form.volume,
          &form.recipient,&path,&(bytes as i64),&digest])?;
    tx.commit()?;
    Ok(wire::UploadReceipt::committed(&identity.proof,&form.backup_id,bytes))
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn malformed_upload_is_rejected(){
        assert!(validate_upload(br#"{}"#).is_err());
        assert!(validate_public_key("broken").is_err());
    }
    #[test]fn uploaded_source_profile_cannot_be_unsigned(){
        let raw=serde_json::to_vec(&json!({
            "backup_id":"b".repeat(64),"profile_id":"volume-one",
            "profile_sha256":"not-a-digest","provider":"afs",
            "cell":"example.org","volume":"user.test",
            "encrypted_bytes":123,"recipient":"age1validrecipient"
        })).unwrap();
        assert!(validate_upload(&raw).is_err());
    }
    #[test]fn unknown_agent_identity_is_not_a_valid_enrollment(){
        assert!(!wire::valid_id("../../tmp"));
        assert!(!wire::valid_user("user name"));
    }
    #[test]
    fn pull_deadline_and_job_id_are_an_inseparable_pair() {
        let mut item=json!({"backup_id":"1".repeat(64),"profile_id":"daily",
            "profile_sha256":"a".repeat(64),"provider":"afs","cell":"example.org",
            "volume":"user.test","encrypted_bytes":123,"recipient":format!("age1{}","q".repeat(32))});
        let valid=|v:&Value|validate_upload(&serde_json::to_vec(v).unwrap()).is_ok();
        assert!(valid(&item));
        item["pull_job_id"]=json!("f".repeat(64));
        assert!(!valid(&item));
        for bad in [json!(0),json!(-1),json!("123"),json!(1.5)] {
            item["pull_lease_until_us"]=bad;
            assert!(!valid(&item));
        }
        item["pull_lease_until_us"]=json!(123);
        assert!(valid(&item));
        item.as_object_mut().unwrap().remove("pull_job_id");
        assert!(!valid(&item));
    }
}
