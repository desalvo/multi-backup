//! Discovery-only signed module registry. No external provider work is
//! admitted yet; signature verification is not a functional readiness claim.
use super::{AppState,session,same_origin,audit_actor,secure_headers};
use axum::{extract::State,http::{HeaderMap,StatusCode},response::Response,Json};
use multi_backup_core::dynamic_plugins::{Registry,Policy,release_catalog::{self,Catalog}};
use serde_json::json;
use std::{path::PathBuf,sync::{Mutex,OnceLock},time::Duration};
static REGISTRY:OnceLock<Registry>=OnceLock::new();
struct CatalogState{feed:Option<Catalog>,floor:u64,error:bool}
static CATALOG:Mutex<CatalogState>=Mutex::new(CatalogState{feed:None,floor:0,error:false});
static FETCH_LOCK:Mutex<()>=Mutex::new(());
fn now()->i64{std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
    .map(|d|d.as_secs() as i64).unwrap_or(0)}
fn channel()->String{
    std::env::var("MULTI_BACKUP_PLUGIN_CHANNEL").unwrap_or_else(|_|multi_backup_core::updater::default_channel(option_env!("GITHUB_REF")).into())
}
fn fetch_catalog()->Result<(),Box<dyn std::error::Error+Send+Sync>>{
    let _guard=FETCH_LOCK.try_lock().map_err(|_|"Plugin catalog refresh unavailable")?;
    let floor=CATALOG.lock().map_err(|_|"Plugin catalog unavailable")?.floor;
    let result=(||{
        let path=std::env::var_os("MULTI_BACKUP_PLUGIN_POLICY").ok_or("Plugin trust not configured")?;
        let policy=Policy::load(&PathBuf::from(path))?;
        release_catalog::fetch(&policy,now(),floor)
    })();
    let mut state=CATALOG.lock().map_err(|_|"Plugin catalog unavailable")?;
    match result{
        Ok(feed)=>{state.floor=feed.sequence;state.feed=Some(feed);state.error=false;Ok(())},
        Err(e)=>{state.feed=None;state.error=true;Err(e)}
    }
}
pub async fn catalog(State(state):State<AppState>,headers:HeaderMap)->Response{
    let Some((_,actor))=session(&headers,&state.0).await else{return secure_headers(StatusCode::UNAUTHORIZED)};
    if actor.user!=state.0.name{return secure_headers(StatusCode::FORBIDDEN);}
    let Some(registry)=REGISTRY.get() else{
        return secure_headers(Json(json!({"configured":false,"offers":[],"channel":channel()})));
    };
    let Ok(inventory)=registry.snapshot() else{return secure_headers(StatusCode::SERVICE_UNAVAILABLE)};
    let Ok(cache)=CATALOG.lock() else{return secure_headers(StatusCode::SERVICE_UNAVAILABLE)};
    let feed=cache.feed.as_ref().filter(|f|f.expires_at>now());
    let Some(feed)=feed else{
        return secure_headers(Json(json!({"configured":true,"available":false,"error":cache.error,
            "offers":[],"channel":channel(),"management_enabled":false})));
    };
    let selected=channel();
    match release_catalog::offers(feed,&inventory,env!("CARGO_PKG_VERSION"),std::env::consts::OS,std::env::consts::ARCH,&selected){
        Ok(offers)=>secure_headers(Json(json!({"configured":true,"available":true,
            "channel":selected,"sequence":feed.sequence,"expires_at":feed.expires_at,
            "offers":offers,"management_enabled":false}))),
        Err(_)=>secure_headers(StatusCode::SERVICE_UNAVAILABLE)
    }
}
pub async fn catalog_refresh(State(state):State<AppState>,headers:HeaderMap)->Response{
    let Some((_,actor))=session(&headers,&state.0).await else{return secure_headers(StatusCode::UNAUTHORIZED)};
    if actor.user!=state.0.name||!same_origin(&headers,&state.0)||
        headers.get("x-csrf-token").and_then(|h|h.to_str().ok())!=Some(actor.csrf.as_str()){
        return secure_headers(StatusCode::FORBIDDEN);
    }
    if REGISTRY.get().is_none(){return secure_headers(StatusCode::SERVICE_UNAVAILABLE);}
    if matches!(tokio::task::spawn_blocking(fetch_catalog).await,Ok(Ok(()))){
        audit_actor(&state.0,"external_plugin_catalog_refreshed",&actor.user);
        secure_headers(StatusCode::NO_CONTENT)
    }else{secure_headers(StatusCode::SERVICE_UNAVAILABLE)}
}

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
    tokio::spawn(async{
        loop{
            if !matches!(tokio::task::spawn_blocking(fetch_catalog).await,Ok(Ok(()))){
                eprintln!("Verified plugin catalog unavailable; local operation unchanged");
            }
            tokio::time::sleep(Duration::from_secs(6*3600)).await;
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
