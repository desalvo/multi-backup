//! Discovery-only signed module registry. No external provider work is
//! admitted yet; signature verification is not a functional readiness claim.
use super::{AppState,session,same_origin,audit_actor,secure_headers};
use axum::{extract::State,http::{HeaderMap,StatusCode},response::Response,Json};
use multi_backup_core::dynamic_plugins::Registry;
use serde_json::json;
use std::{path::PathBuf,sync::OnceLock,time::Duration};
static REGISTRY:OnceLock<Registry>=OnceLock::new();
pub async fn start()->Result<(),Box<dyn std::error::Error+Send+Sync>>{
    match (std::env::var_os("MULTI_BACKUP_PLUGIN_DIR"),std::env::var_os("MULTI_BACKUP_PLUGIN_POLICY")){
        (None,None)=>return Ok(()),
        (Some(root),Some(policy))=>{
            let registry=Registry::new(PathBuf::from(root),PathBuf::from(policy))?;
            REGISTRY.set(registry).map_err(|_|"Plugin registry already configured")?;
        },
        _=>return Err("Plugin discovery needs both directory and policy".into())
    }
    let registry=REGISTRY.get().ok_or("Plugin registry missing")?;
    tokio::task::spawn_blocking(move||registry.rescan()).await??;
    tokio::spawn(async move{
        let mut interval=tokio::time::interval(Duration::from_secs(60));
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        interval.tick().await;
        loop{
            interval.tick().await;
            if !matches!(tokio::task::spawn_blocking(move||registry.rescan()).await,Ok(Ok(_))){
                eprintln!("Plugin discovery failed; verified inventory cleared");
            }
        }
    });
    Ok(())
}
pub async fn inventory(State(state):State<AppState>,headers:HeaderMap)->Response{
    let Some((_,actor))=session(&headers,&state.0).await else{return secure_headers(StatusCode::UNAUTHORIZED)};
    if actor.user!=state.0.name{return secure_headers(StatusCode::FORBIDDEN);}
    let Some(registry)=REGISTRY.get() else{
        return secure_headers(Json(json!({"enabled":false,"execution_enabled":false,"modules":{}})));
    };
    match registry.snapshot(){
        Ok(value)=>secure_headers(Json(json!({"enabled":true,"execution_enabled":false,
            "modules":value.modules,"rejected":value.rejected,"scope":"verified_discovery_only"}))),
        Err(_)=>secure_headers(StatusCode::SERVICE_UNAVAILABLE)
    }
}
pub async fn rescan(State(state):State<AppState>,headers:HeaderMap)->Response{
    let Some((_,actor))=session(&headers,&state.0).await else{return secure_headers(StatusCode::UNAUTHORIZED)};
    if actor.user!=state.0.name||!same_origin(&headers,&state.0)||
        headers.get("x-csrf-token").and_then(|h|h.to_str().ok())!=Some(actor.csrf.as_str()){
        return secure_headers(StatusCode::FORBIDDEN);
    }
    let Some(registry)=REGISTRY.get() else{return secure_headers(StatusCode::SERVICE_UNAVAILABLE)};
    match tokio::task::spawn_blocking(move||registry.rescan()).await{
        Ok(Ok(value))=>{
            audit_actor(&state.0,"external_plugin_inventory_rescanned",&actor.user);
            secure_headers(Json(json!({"enabled":true,"execution_enabled":false,
                "modules":value.modules,"rejected":value.rejected,"scope":"verified_discovery_only"})))
        },
        _=>secure_headers(StatusCode::SERVICE_UNAVAILABLE)
    }
}
