//! Local update notification only; no automatic installation or upload of data.
use super::{AppState,session,same_origin,audit_actor,secure_headers};
use axum::{extract::State,http::{HeaderMap,StatusCode},response::Response,Json};
use multi_backup_core::updater::{self,NoticeSettings,ReleaseNotice};
use serde_json::json;
use std::{path::PathBuf,sync::{Mutex,OnceLock},time::Duration};
struct Current{settings:NoticeSettings,notice:Option<ReleaseNotice>,error:bool,generation:u64}
struct Service{path:PathBuf,current:Mutex<Current>,changed:tokio::sync::Notify}
static SERVICE:OnceLock<Service>=OnceLock::new();
const BUILD_SHA:&str=match option_env!("GITHUB_SHA"){Some(v)=>v,None=>"local"};
pub fn start(path:PathBuf)->Result<(),Box<dyn std::error::Error+Send+Sync>>{
    if !path.is_absolute(){return Err("Absolute update settings path required".into());}
    let settings=NoticeSettings::load(&path,option_env!("GITHUB_REF"))?;
    SERVICE.set(Service{path,current:Mutex::new(Current{settings,notice:None,error:false,generation:0}),
        changed:tokio::sync::Notify::new()}).map_err(|_|"Update service already configured")?;
    let service=SERVICE.get().ok_or("Update service unavailable")?;
    tokio::spawn(async move{
        loop{
            let (settings,generation)=match service.current.lock(){
                Ok(state)=>(state.settings.clone(),state.generation),
                Err(_)=>return,
            };
            if settings.enabled{
                let result=tokio::task::spawn_blocking(move||updater::notice(&settings.channel,BUILD_SHA)).await;
                if let Ok(mut state)=service.current.lock(){
                    if state.generation==generation{
                        match result{
                            Ok(Ok(value))=>{state.notice=Some(value);state.error=false;},
                            _=>{state.notice=None;state.error=true;}
                        }
                    }
                }
            }
            tokio::select!{
                _=tokio::time::sleep(Duration::from_secs(6*3600))=>{},
                _=service.changed.notified()=>{},
            }
        }
    });
    Ok(())
}
pub async fn status(State(state):State<AppState>,headers:HeaderMap)->Response{
    let Some((_,actor))=session(&headers,&state.0).await else{return secure_headers(StatusCode::UNAUTHORIZED)};
    let Some(service)=SERVICE.get() else{return secure_headers(StatusCode::SERVICE_UNAVAILABLE)};
    match service.current.lock(){
        Ok(current)=>secure_headers(Json(json!({"settings":current.settings,"notice":current.notice,
            "error":current.error,"admin":actor.user==state.0.name,"installed_commit":BUILD_SHA}))),
        Err(_)=>secure_headers(StatusCode::SERVICE_UNAVAILABLE)
    }
}
pub async fn settings(State(state):State<AppState>,headers:HeaderMap,Json(req):Json<NoticeSettings>)->Response{
    let Some((_,actor))=session(&headers,&state.0).await else{return secure_headers(StatusCode::UNAUTHORIZED)};
    if actor.user!=state.0.name||!same_origin(&headers,&state.0)||
        headers.get("x-csrf-token").and_then(|h|h.to_str().ok())!=Some(actor.csrf.as_str()){
        return secure_headers(StatusCode::FORBIDDEN);
    }
    if req.validate().is_err(){return secure_headers(StatusCode::BAD_REQUEST);}
    let Some(service)=SERVICE.get() else{return secure_headers(StatusCode::SERVICE_UNAVAILABLE)};
    let result=tokio::task::spawn_blocking(move||->Result<(),Box<dyn std::error::Error+Send+Sync>>{
        let mut current=service.current.lock().map_err(|_|"Update settings unavailable")?;
        req.save(&service.path)?;
        current.settings=req;current.notice=None;current.error=false;
        current.generation=current.generation.wrapping_add(1);
        Ok(())
    }).await;
    if !matches!(result,Ok(Ok(()))){return secure_headers(StatusCode::SERVICE_UNAVAILABLE);}
    service.changed.notify_one();
    audit_actor(&state.0,"update_notification_settings_changed",&actor.user);
    secure_headers(StatusCode::NO_CONTENT)
}
