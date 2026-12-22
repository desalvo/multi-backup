//! Rust server endpoints for approved agents, remote encrypted spool
//! reception and cluster status. Agent API cannot be accessed through the
//! public browser session; proxy TLS proof, per-user token and a registered
//! Ed25519 device signature are all mandatory.
use crate::{AppState,session,same_origin,secure_headers};
use crate::{agent_registry as agents,cluster};
use axum::{
    body::Body,extract::{Json,State},http::{HeaderMap,StatusCode},
    response::{IntoResponse,Response}
};
use futures_util::StreamExt;
use multi_backup_core::{
    cluster_placement::{StorageLocation,SourceTransport},
    execution_policy::ExecutionLimits
};
use serde::Deserialize;
use serde_json::{json,Value};
use sha2::{Digest,Sha256};
use std::{fs,path::PathBuf};
use tokio::io::AsyncWriteExt;

fn response(status:StatusCode,data:Value)->Response{
    secure_headers((status,Json(data)).into_response())
}
fn error(status:StatusCode,message:&str)->Response{
    response(status,json!({"error":message}))
}
async fn admin(state:&AppState,headers:&HeaderMap,write:bool)->Result<cluster::Database,Response>{
    let auth=session(headers,&state.0).await
        .ok_or_else(||error(StatusCode::UNAUTHORIZED,"authentication_required"))?.1;
    if auth.user!=state.0.name {
        return Err(error(StatusCode::FORBIDDEN,"admin_required"));
    }
    if write && (!same_origin(headers,&state.0)||
        headers.get("x-csrf-token").and_then(|x|x.to_str().ok())!=Some(auth.csrf.as_str())){
        return Err(error(StatusCode::FORBIDDEN,"csrf_rejected"));
    }
    state.0.cluster.clone().ok_or_else(||
        error(StatusCode::SERVICE_UNAVAILABLE,"cluster_registry_not_enabled"))
}
pub async fn list_agents(State(state):State<AppState>,headers:HeaderMap)->Response{
    let db=match admin(&state,&headers,false).await{Ok(v)=>v,Err(r)=>return r};
    match tokio::task::spawn_blocking(move||agents::list(&db)).await{
        Ok(Ok(data))=>response(StatusCode::OK,data),
        _=>error(StatusCode::SERVICE_UNAVAILABLE,"agent_registry_unavailable")
    }
}
pub async fn enroll(State(state):State<AppState>,headers:HeaderMap,
                    Json(body):Json<agents::Enrollment>)->Response{
    let db=match admin(&state,&headers,true).await{Ok(v)=>v,Err(r)=>return r};
    // Enrollment/approval are high-impact administration actions.
    if !state.0.security.recovery_ok(&headers){
        return error(StatusCode::FORBIDDEN,"device_enrollment_requires_recovery_approval");
    }
    match tokio::task::spawn_blocking(move||agents::register(&db,&body)).await{
        Ok(Ok(data))=>response(StatusCode::CREATED,data),
        _=>error(StatusCode::BAD_REQUEST,"device_enrollment_rejected")
    }
}
pub async fn approve(State(state):State<AppState>,headers:HeaderMap,
                    Json(body):Json<agents::AgentChange>)->Response{
    let db=match admin(&state,&headers,true).await{Ok(v)=>v,Err(r)=>return r};
    if !state.0.security.recovery_ok(&headers){
        return error(StatusCode::FORBIDDEN,"device_approval_requires_recovery_authorization");
    }
    match tokio::task::spawn_blocking(move||
        agents::set_approval(&db,&body.agent_id,true,false)).await{
        Ok(Ok(true))=>response(StatusCode::OK,json!({"approved":true})),
        _=>error(StatusCode::BAD_REQUEST,"device_approval_rejected")
    }
}
pub async fn revoke(State(state):State<AppState>,headers:HeaderMap,
                   Json(body):Json<agents::AgentChange>)->Response{
    let db=match admin(&state,&headers,true).await{Ok(v)=>v,Err(r)=>return r};
    if !state.0.security.recovery_ok(&headers){
        return error(StatusCode::FORBIDDEN,"device_revocation_requires_recovery_authorization");
    }
    match tokio::task::spawn_blocking(move||
        agents::set_approval(&db,&body.agent_id,false,true)).await{
        Ok(Ok(true))=>response(StatusCode::OK,json!({"revoked":true})),
        _=>error(StatusCode::BAD_REQUEST,"device_revocation_rejected")
    }
}
pub async fn approve_profile(State(state):State<AppState>,headers:HeaderMap,
               Json(profile):Json<agents::ProfileApproval>)->Response{
    let db=match admin(&state,&headers,true).await{Ok(v)=>v,Err(r)=>return r};
    // Adding or replacing a remote runnable command/profile is privileged;
    // a valid agent token alone cannot authorize a new executable.
    if !state.0.security.recovery_ok(&headers){
        return error(StatusCode::FORBIDDEN,"profile_approval_requires_recovery_authorization");
    }
    match tokio::task::spawn_blocking(move||
        agents::approve_profile(&db,&profile)).await{
        Ok(Ok(true))=>response(StatusCode::OK,json!({"profile_approved":true})),
        _=>error(StatusCode::BAD_REQUEST,"agent_profile_approval_rejected")
    }
}
pub async fn enqueue_pull(State(state):State<AppState>,headers:HeaderMap,
                    Json(body):Json<agents::PullJob>)->Response{
    let db=match admin(&state,&headers,true).await{Ok(v)=>v,Err(r)=>return r};
    match tokio::task::spawn_blocking(move||agents::enqueue_pull(&db,&body)).await{
        Ok(Ok(id))=>response(StatusCode::CREATED,json!({"job_id":id,"state":"queued"})),
        _=>error(StatusCode::BAD_REQUEST,"agent_job_rejected")
    }
}
pub async fn policy(State(state):State<AppState>,headers:HeaderMap)->Response{
    let Some(db)=state.0.cluster.clone() else {
        return error(StatusCode::SERVICE_UNAVAILABLE,"agent_registry_not_enabled");
    };
    match tokio::task::spawn_blocking(move||{
        let approved=agents::authenticate(&db,&headers,"GET","/api/agents/policy")?;
        if approved.proof.body_sha256!=multi_backup_core::agent_protocol::hex_sha(b""){
            return Err("Unexpected signed policy request body".into());
        }
        agents::policy(&db,&approved)
    }).await{
        Ok(Ok(value))=>response(StatusCode::OK,value),
        _=>error(StatusCode::UNAUTHORIZED,"agent_policy_authentication_failed")
    }
}
pub async fn update_agent_limits(State(state):State<AppState>,headers:HeaderMap,
                    Json(body):Json<agents::ChangeLimits>)->Response{
    let db=match admin(&state,&headers,true).await{Ok(v)=>v,Err(r)=>return r};
    match tokio::task::spawn_blocking(move||
        agents::update_limits(&db,&body)).await{
        Ok(Ok(true))=>response(StatusCode::OK,json!({"updated":true})),
        _=>error(StatusCode::BAD_REQUEST,"agent_limit_update_rejected")
    }
}
pub async fn poll(State(state):State<AppState>,headers:HeaderMap)->Response{
    let Some(db)=state.0.cluster.clone() else {
        return error(StatusCode::SERVICE_UNAVAILABLE,"agent_registry_not_enabled")
    };
    poll_registry(db,headers).await
}
pub(crate) async fn poll_registry(db:cluster::Database,proof_headers:HeaderMap)->Response{
    match tokio::task::spawn_blocking(move||{
        let verified=agents::authenticate(&db,&proof_headers,"GET","/api/agents/poll")?;
        if verified.proof.body_sha256!=multi_backup_core::agent_protocol::hex_sha(b""){
            return Err("Unexpected signed body on agent poll".into());
        }
        agents::poll(&db,&verified)
    }).await{
        Ok(Ok(payload))=>response(StatusCode::OK,payload),
        _=>error(StatusCode::UNAUTHORIZED,"agent_authentication_failed")
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EndpointBudgetChange{
    pub direction:String,pub endpoint_id:String,
    pub max_jobs:Option<i32>,pub max_bps:Option<i64>,pub aliases:Vec<String>,
}
pub async fn endpoint_budgets(State(state):State<AppState>,headers:HeaderMap)->Response{
    let db=match admin(&state,&headers,false).await{Ok(v)=>v,Err(r)=>return r};
    match tokio::task::spawn_blocking(move||db.endpoint_budgets()).await{
        Ok(Ok(value))=>response(StatusCode::OK,value),
        _=>error(StatusCode::SERVICE_UNAVAILABLE,"endpoint_budget_unavailable")
    }
}
pub async fn change_endpoint_budget(State(state):State<AppState>,headers:HeaderMap,
                      Json(req):Json<EndpointBudgetChange>)->Response{
    let db=match admin(&state,&headers,true).await{Ok(v)=>v,Err(r)=>return r};
    // Removal or loosening affects all independent jobs sharing an endpoint.
    if !state.0.security.recovery_ok(&headers){
        return error(StatusCode::FORBIDDEN,"endpoint_budget_requires_recovery_authorization");
    }
    match tokio::task::spawn_blocking(move||db.configure_endpoint_budget(
        &req.direction,&req.endpoint_id,req.max_jobs,req.max_bps,&req.aliases)).await{
        Ok(Ok(()))=>response(StatusCode::OK,json!({"updated":true})),
        _=>error(StatusCode::CONFLICT,"endpoint_budget_rejected_check_aliases_and_active_jobs")
    }
}
#[derive(Deserialize)]
pub struct CreateStorage{
    pub storage:StorageLocation,
    /// No automatic inference of shared storage merely from a mount path.
    pub confirmed_shared:bool,
}
pub async fn register_storage(State(state):State<AppState>,headers:HeaderMap,
                      Json(body):Json<CreateStorage>)->Response{
    let db=match admin(&state,&headers,true).await{Ok(v)=>v,Err(r)=>return r};
    if body.storage.visibility==multi_backup_core::cluster_placement::StorageVisibility::Shared &&
       !body.confirmed_shared {
        return error(StatusCode::BAD_REQUEST,"shared_storage_requires_explicit_confirmation");
    }
    match tokio::task::spawn_blocking(move||db.register_storage(&body.storage)).await{
        Ok(Ok(()))=>response(StatusCode::CREATED,json!({"registered":true})),
        _=>error(StatusCode::BAD_REQUEST,"storage_registration_rejected")
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnqueueCluster {
    pub job_id:String,pub plugin_id:String,pub storage_id:String,
    pub source_transport:SourceTransport,
    pub execution_limits:ExecutionLimits,
    pub job_spec:Value,
    #[serde(default)]pub priority:i32,
}
pub async fn enqueue_cluster(State(state):State<AppState>,headers:HeaderMap,
                      Json(req):Json<EnqueueCluster>)->Response{
    let db=match admin(&state,&headers,true).await{Ok(v)=>v,Err(r)=>return r};
    if multi_backup_core::plugins::find(&req.plugin_id).is_none(){
        return error(StatusCode::BAD_REQUEST,"unregistered_input_plugin");
    }
    match tokio::task::spawn_blocking(move||{
        db.enqueue(&req.job_id,&req.plugin_id,&req.storage_id,
                   req.source_transport,&req.execution_limits,
                   &req.job_spec,req.priority)
    }).await{
        Ok(Ok(()))=>response(StatusCode::CREATED,json!({"state":"queued"})),
        _=>error(StatusCode::BAD_REQUEST,"cluster_job_rejected")
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecoverClusterJob{
    pub job_id:String,
    pub previous_replica_id:String,
    pub expected_attempts:i32,
    pub writer_terminated:bool,
    pub encrypted_store_reconciled:bool,
}
/// Never recover an in-flight distributed job merely because its lease
/// expired. The operator needs independent proof of old writer termination
/// and a verified storage catalog. Both are explicitly attested here, and
/// the old replica must no longer have a live DB heartbeat.
pub async fn recover_cluster_job(State(state):State<AppState>,headers:HeaderMap,
                       Json(req):Json<RecoverClusterJob>)->Response{
    let db=match admin(&state,&headers,true).await{Ok(v)=>v,Err(r)=>return r};
    if !state.0.security.recovery_ok(&headers){
        return error(StatusCode::FORBIDDEN,"cluster_recovery_requires_independent_approval");
    }
    match tokio::task::spawn_blocking(move||
        db.recover_quarantined(&req.job_id,&req.previous_replica_id,
            req.expected_attempts,req.writer_terminated,
            req.encrypted_store_reconciled)).await{
        Ok(Ok(true))=>response(StatusCode::OK,
            json!({"state":"queued","reconciled":true})),
        Ok(Ok(false))=>error(StatusCode::CONFLICT,
            "job_not_quarantined_or_original_writer_still_healthy"),
        _=>error(StatusCode::BAD_REQUEST,"unsafe_cluster_job_recovery_rejected")
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InternalDbPolicyUpdate {
    pub enabled:bool,
    pub interval_minutes:i32,
    pub target:String,
}
pub async fn internal_db_backup_status(
    State(state):State<AppState>,headers:HeaderMap)->Response{
    let db=match admin(&state,&headers,false).await {Ok(v)=>v,Err(e)=>return e};
    match tokio::task::spawn_blocking(move||db.db_backup_dashboard()).await{
        Ok(Ok(value))=>response(StatusCode::OK,value),
        _=>error(StatusCode::SERVICE_UNAVAILABLE,"internal_db_backup_catalog_unavailable")
    }
}
pub async fn internal_db_backup_policy(
    State(state):State<AppState>,headers:HeaderMap,
    Json(req):Json<InternalDbPolicyUpdate>)->Response{
    let db=match admin(&state,&headers,true).await {Ok(v)=>v,Err(e)=>return e};
    if !state.0.security.recovery_ok(&headers) {
        return error(StatusCode::FORBIDDEN,"offline_recovery_approval_required");
    }
    if req.enabled {
        if crate::internal_db_backup::require_ready().is_err(){
            return error(StatusCode::SERVICE_UNAVAILABLE,"db_s3_worm_backup_not_configured");
        }
    }
    let enabled=req.enabled;let interval=req.interval_minutes;let target=req.target;
    match tokio::task::spawn_blocking(move||
         db.configure_db_backups(enabled,interval,&target)).await{
        Ok(Ok(()))=>response(StatusCode::OK,json!({"configured":true})),
        _=>error(StatusCode::BAD_REQUEST,"db_backup_policy_rejected")
    }
}
pub async fn internal_db_backup_now(
    State(state):State<AppState>,headers:HeaderMap)->Response{
    let db=match admin(&state,&headers,true).await {Ok(v)=>v,Err(e)=>return e};
    if !state.0.security.recovery_ok(&headers){
        return error(StatusCode::FORBIDDEN,"offline_recovery_approval_required");
    }
    if crate::internal_db_backup::require_ready().is_err(){
        return error(StatusCode::SERVICE_UNAVAILABLE,"db_s3_worm_backup_not_configured");
    }
    let replica=match std::env::var("MULTI_BACKUP_REPLICA_ID"){
        Ok(s)=>s,Err(_)=>return error(StatusCode::SERVICE_UNAVAILABLE,"cluster_replica_id_not_set")
    };
    let copy=db.clone();
    let id=replica.clone();
    let claim=tokio::task::spawn_blocking(move||copy.claim_db_backup(&id,true)).await;
    let lease=match claim {
        Ok(Ok(Some(lease)))=>lease,
        Ok(Ok(None))=>return error(StatusCode::CONFLICT,"database_backup_busy_or_requires_reconciliation"),
        _=>return error(StatusCode::SERVICE_UNAVAILABLE,"database_backup_lease_failed"),
    };
    let job=lease.split(':').next().unwrap_or("").to_string();
    tokio::task::spawn_blocking(move||crate::internal_db_backup::execute(db,replica,lease));
    response(StatusCode::ACCEPTED,json!({"accepted":true,"job_id":job,"state":"running"}))
}

pub async fn cluster_backups(State(state):State<AppState>,headers:HeaderMap)->Response{
    let db=match admin(&state,&headers,false).await{Ok(v)=>v,Err(r)=>return r};
    match tokio::task::spawn_blocking(move||db.backup_inventory()).await{
        Ok(Ok(value))=>response(StatusCode::OK,value),
        _=>error(StatusCode::SERVICE_UNAVAILABLE,"cluster_backup_inventory_unavailable")
    }
}
pub async fn cluster_status(State(state):State<AppState>,headers:HeaderMap)->Response{
    let db=match admin(&state,&headers,false).await{Ok(v)=>v,Err(r)=>return r};
    match tokio::task::spawn_blocking(move||db.status()).await{
        Ok(Ok(status))=>response(StatusCode::OK,status),
        _=>error(StatusCode::SERVICE_UNAVAILABLE,"shared_cluster_registry_unavailable")
    }
}
fn spool_directory()->Result<PathBuf,String>{
    let root=std::env::var("MULTI_BACKUP_AGENT_UPLOAD_ROOT")
        .map_err(|_|"Agent encrypted spool is not configured".to_string())?;
    let path=PathBuf::from(root);
    if !path.is_absolute(){return Err("Agent upload root must be absolute".into());}
    fs::create_dir_all(&path).map_err(|e|e.to_string())?;
    let md=fs::symlink_metadata(&path).map_err(|e|e.to_string())?;
    if !md.file_type().is_dir(){return Err("Unsafe agent upload root".into());}
    #[cfg(unix)]{
        use std::os::unix::fs::PermissionsExt;
        if md.permissions().mode()&0o077!=0{
            return Err("Agent encrypted spool must have 0700 permissions".into());
        }
    }
    Ok(path)
}
/// Atomically publish ciphertext on the SAME filesystem without replacing
/// an existing backup ID. A preflight exists()+rename() is a race across
/// concurrent agents and replicas; hard_link is a kernel no-replace operation.
fn publish_ciphertext_no_replace(temporary:tempfile::TempPath,destination:&std::path::Path)
    ->std::io::Result<()>{
    fs::hard_link(&temporary,destination)?;
    // The link exists even if cleanup fails; an operator can reconcile it.
    temporary.close()?;
    #[cfg(unix)]{
        let parent=destination.parent().ok_or_else(||
            std::io::Error::new(std::io::ErrorKind::InvalidInput,"No spool parent"))?;
        fs::File::open(parent)?.sync_all()?;
    }
    Ok(())
}
pub async fn reconcile(State(state): State<AppState>, headers: HeaderMap, body: Body) -> Response {
    let Some(db) = state.0.cluster.clone() else {
        return error(StatusCode::SERVICE_UNAVAILABLE, "agent_registry_not_enabled");
    };
    reconcile_registry(db, headers, body).await
}

/// Comparison never calls commit_upload, leases work, accepts a path or
/// removes either copy. A fresh signed nonce is mandatory even for a retry.
pub(crate) async fn reconcile_registry(db: cluster::Database, headers: HeaderMap, body: Body) -> Response {
    use multi_backup_core::agent_protocol::{self as wire, copy};
    use std::time::{Duration, Instant};
    static SLOTS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(2);
    static EXTENDED: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(1);
    let setting = std::env::var_os("MULTI_BACKUP_AGENT_RECONCILE_MAX_SECONDS");
    let ceiling = match setting.as_ref() {
        None => copy::DEFAULT_SECONDS,
        Some(value) => match value.to_str().and_then(|s| copy::seconds(Some(s)).ok()) {
            Some(seconds) => seconds,
            None => return error(StatusCode::SERVICE_UNAVAILABLE, "invalid_comparison_policy"),
        },
    };
    let Ok(slot) = SLOTS.try_acquire() else {
        return error(StatusCode::TOO_MANY_REQUESTS, "comparison_busy");
    };
    if !matches!(tokio::time::timeout(Duration::from_secs(5),
            axum::body::to_bytes(body, 0)).await, Ok(Ok(bytes)) if bytes.is_empty()) {
        return error(StatusCode::BAD_REQUEST, "expected_empty_body");
    }
    // Dropping the request closes the receiver. Keep the reservation and
    // process slot in the blocking task until it actually stops reading.
    let (sender, receiver) = tokio::sync::oneshot::channel::<()>();
    let start = Instant::now();
    let deadline = tokio::time::Instant::now();
    let (permit_tx, permit_rx) = tokio::sync::oneshot::channel::<u64>();
    let task = tokio::task::spawn_blocking(move || -> Option<copy::Match> {
        let _slot = slot;
        if sender.is_closed() { return None; }
        let agent = agents::authenticate(&db, &headers, "POST", copy::ROUTE).ok()?;
        if agent.proof.body_sha256 != wire::hex_sha(b"") || agent.metadata.first() != Some(&b'{') {
            return None;
        }
        let query: copy::Query = serde_json::from_slice(&agent.metadata).ok()?;
        if !query.valid() || query.server_seconds > ceiling { return None; }
        let expired = || sender.is_closed() || start.elapsed() >= Duration::from_secs(query.server_seconds);
        if expired() || !agents::record_sequence(&db, &agent.proof).ok()? { return None; }
        let _extended = if query.server_seconds > copy::DEFAULT_SECONDS {
            Some(EXTENDED.try_acquire().ok()?)
        } else { None };
        let root = PathBuf::from(std::env::var("MULTI_BACKUP_AGENT_UPLOAD_ROOT").ok()?);
        copy::private_root(&root).ok()?;
        let path = root.join(format!("{}.age", query.backup_id));
        let current = || agents::registered_copy(&db, &agent, &query, path.to_str()?).ok();
        if !current()? || expired() { return None; }
        permit_tx.send(query.server_seconds).ok()?;
        // Keep checking authority even while a long read is rate limited.
        let last = std::cell::Cell::new(Instant::now());
        let cancelled = || {
            if expired() { return true; }
            if last.get().elapsed() >= Duration::from_secs(30) {
                if current() != Some(true) || expired() { return true; }
                last.set(Instant::now());
            }
            false
        };
        let selector = format!("agent:{}", agent.agent_id);
        let ticket = db.reserve_external(Some(&selector), Some("agent:spool"),
                                         agent.limits.max_transfer_bytes_per_sec).ok()??;
        if !copy::fits_window(query.encrypted_bytes, ticket.rate, query.server_seconds)
            || cancelled() { return None; }
        let remote = copy::Snapshot::read(path.clone(), Some(query.encrypted_bytes),
                                          &agent.limits, ticket.rate, &cancelled).ok()?;
        if remote.sha256 != query.ciphertext_sha256 || cancelled() || !current()? { return None; }
        remote.check().ok()?;
        if cancelled() { return None; }
        Some(copy::Match::for_query(&agent.proof))
    });
    // A slow authentication or stalled registry lookup cannot consume the
    // longer allowance before the signed request has been authorized.
    let initial = deadline + Duration::from_secs(copy::DEFAULT_SECONDS + 5);
    let allowed = tokio::time::timeout_at(initial, permit_rx).await
        .ok().and_then(|r| r.ok()).unwrap_or(copy::DEFAULT_SECONDS);
    let outcome = tokio::time::timeout_at(deadline + Duration::from_secs(allowed + 5), task).await;
    drop(receiver);
    match outcome {
        Ok(Ok(Some(matched))) => response(StatusCode::OK, json!(matched)),
        _ => error(StatusCode::CONFLICT, "registered_copy_unconfirmed"),
    }
}

pub async fn upload(State(state):State<AppState>,headers:HeaderMap,
                    body:Body)->Response{
    let Some(db)=state.0.cluster.clone() else {
        return error(StatusCode::SERVICE_UNAVAILABLE,"agent_registry_not_enabled")
    };
    upload_to_registry(db,headers,body).await
}
pub(crate) async fn upload_to_registry(db:cluster::Database,headers:HeaderMap,body:Body)->Response{
    let verify_db=db.clone();
    let verify_headers=headers.clone();
    let verified=match tokio::task::spawn_blocking(move||
        agents::authenticate(&verify_db,&verify_headers,"POST","/api/agents/upload")).await{
        Ok(Ok(approved))=>approved,
        _=>return error(StatusCode::UNAUTHORIZED,"agent_authentication_failed")
    };
    let form=match agents::validate_upload(&verified.metadata){
        Ok(v)=>v,Err(_)=>return error(StatusCode::BAD_REQUEST,"invalid_agent_upload_metadata")
    };
    // Validate approved profile and active pull lease before accepting any
    // large incoming body; a valid device must not upload arbitrary commands.
    let precheck_db=db.clone();
    let precheck_identity=verified.clone();
    let precheck_form=form.clone();
    match tokio::task::spawn_blocking(move||
        agents::preflight_upload(&precheck_db,&precheck_identity,&precheck_form)).await{
        Ok(Ok(true))=>{},
        _=>return error(StatusCode::FORBIDDEN,"agent_profile_not_approved")
    }
    const MAX_UPLOAD_BYTES:u64=multi_backup_core::agent_protocol::copy::MAX_BYTES;
    if form.encrypted_bytes>MAX_UPLOAD_BYTES {
        return error(StatusCode::PAYLOAD_TOO_LARGE,"agent_upload_too_large");
    }
    let limits=verified.limits.clone();
    if tokio::task::spawn_blocking(move||limits.check_host()).await
        .map_or(true,|result|result.is_err()){
        return error(StatusCode::SERVICE_UNAVAILABLE,"server_resource_threshold_reached");
    }
    let reservation_db=db.clone();
    let selector=format!("agent:{}",verified.agent_id);
    let requested=verified.limits.max_transfer_bytes_per_sec;
    let reservation=match tokio::task::spawn_blocking(move||
        reservation_db.reserve_external(Some(&selector),Some("agent:spool"),requested)).await{
        Ok(Ok(Some(ticket)))=>ticket,
        Ok(Ok(None))=>return error(StatusCode::TOO_MANY_REQUESTS,"endpoint_budget_busy_retry"),
        _=>return error(StatusCode::SERVICE_UNAVAILABLE,"endpoint_budget_unavailable")
    };
    let folder=match spool_directory(){
        Ok(v)=>v,Err(_)=>return error(StatusCode::SERVICE_UNAVAILABLE,"encrypted_spool_unavailable")
    };
    // Create mode 0600 on Unix. The path guard owns only the temporary link,
    // even if the request future is cancelled during creation or streaming.
    let staging=folder.clone();
    let (file,temporary)=match tokio::task::spawn_blocking(move||
        tempfile::Builder::new().prefix(".incoming-").suffix(".age").tempfile_in(staging)).await{
        Ok(Ok(tmp))=>tmp.into_parts(),
        _=>return error(StatusCode::SERVICE_UNAVAILABLE,"encrypted_spool_unavailable")
    };
    let mut output=tokio::fs::File::from_std(file);
    let mut stream=body.into_data_stream();
    let mut digest=Sha256::new();
    let mut bytes=0u64;
    let mut prefix=Vec::with_capacity(24);
    let transfer_rate=reservation.rate;
    let mut failed=false;
    while let Some(chunk)=stream.next().await{
        let Ok(data)=chunk else {failed=true;break};
        bytes=bytes.saturating_add(data.len() as u64);
        if bytes>MAX_UPLOAD_BYTES || bytes>form.encrypted_bytes {failed=true;break;}
        // Pace *every* byte, including a transport frame larger than a
        // full second's budget. Do not accumulate idle-time burst credit.
        if let Some(limit)=transfer_rate {
            let quantum=(limit/10).clamp(1,65536) as usize;
            for part in data.chunks(quantum){
                tokio::time::sleep(std::time::Duration::from_secs_f64(part.len() as f64/limit as f64)).await;
                if output.write_all(part).await.is_err(){failed=true;break;}
            }
            if failed{break;}
        }else if output.write_all(&data).await.is_err(){failed=true;break;}
        digest.update(&data);
        if prefix.len()<24 {
            let n=(24-prefix.len()).min(data.len());
            prefix.extend_from_slice(&data[..n]);
        }
    }
    if output.flush().await.is_err()||output.sync_all().await.is_err(){failed=true;}
    drop(output);
    if failed||bytes!=form.encrypted_bytes||
       !prefix.starts_with(b"age-encryption.org/v1"){
        return error(StatusCode::BAD_REQUEST,"invalid_or_incomplete_encrypted_upload");
    }
    let hash=hex::encode(digest.finalize());
    if hash!=verified.proof.body_sha256{
        return error(StatusCode::UNAUTHORIZED,"signed_ciphertext_integrity_mismatch");
    }
    let destination=folder.join(format!("{}.age",form.backup_id));
    let publishing_destination=destination.clone();
    let published=tokio::task::spawn_blocking(move||
        publish_ciphertext_no_replace(temporary,&publishing_destination)).await;
    match published {
        Ok(Ok(()))=>{},
        Ok(Err(e)) if e.kind()==std::io::ErrorKind::AlreadyExists=>{
            return error(StatusCode::CONFLICT,"backup_id_already_present");
        }
        _=>{
            // Any published but uncommitted object is quarantined for operator
            // reconciliation. Never delete the destination or claim success.
            return error(StatusCode::SERVICE_UNAVAILABLE,"encrypted_upload_commit_uncertain");
        }
    }
    let final_path=destination.to_string_lossy().into_owned();
    let record=tokio::task::spawn_blocking(move||
        agents::commit_upload(&db,&verified,&form,&final_path,&hash,bytes)).await;
    match record {
        Ok(Ok(receipt))=>response(StatusCode::CREATED,json!(receipt)),
        _=>{
            // If DB commit failed the age ciphertext must remain available
            // for an operator to reconcile; never claim completed backup.
            error(StatusCode::SERVICE_UNAVAILABLE,"upload_stored_uncommitted_reconcile_required")
        }
    }
}

#[cfg(test)]
mod atomic_publish_tests{
    use super::*;
    #[test]
    fn existing_destination_is_never_replaced(){
        let root=tempfile::tempdir().unwrap();
        let existing=root.path().join("same-backup.age");
        let incoming=tempfile::NamedTempFile::new_in(root.path()).unwrap().into_temp_path();
        let staging=incoming.to_path_buf();
        fs::write(&existing,b"original ciphertext").unwrap();
        fs::write(&incoming,b"malicious replacement").unwrap();
        let e=publish_ciphertext_no_replace(incoming,&existing).unwrap_err();
        assert_eq!(e.kind(),std::io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read(&existing).unwrap(),b"original ciphertext");
        assert!(!staging.exists());
    }
    #[test]
    fn racing_uploads_for_same_id_publish_exactly_once(){
        let root=tempfile::tempdir().unwrap();
        let target=root.path().join("same-backup.age");
        let temp_a=tempfile::NamedTempFile::new_in(root.path()).unwrap().into_temp_path();
        let temp_b=tempfile::NamedTempFile::new_in(root.path()).unwrap().into_temp_path();
        fs::write(&temp_a,b"ciphertext-a").unwrap();
        fs::write(&temp_b,b"ciphertext-b").unwrap();
        let dest_a=target.clone();
        let dest_b=target.clone();
        let a=std::thread::spawn(move||
            publish_ciphertext_no_replace(temp_a,&dest_a).is_ok());
        let b=std::thread::spawn(move||
            publish_ciphertext_no_replace(temp_b,&dest_b).is_ok());
        let successes=u8::from(a.join().unwrap())+u8::from(b.join().unwrap());
        assert_eq!(successes,1);
        assert!(matches!(fs::read(&target).unwrap().as_slice(),
            b"ciphertext-a"|b"ciphertext-b"));
    }
}
