//! Signed local append-only preview. Never advertises external WORM.
//! Existing on-disk archive layout is intentionally unchanged.
use crate::{guards::{common as c,disjoint,secret},publication::publish_new};
use crate::local_store as immutable_vault;
use serde::Deserialize;
use serde_json::{json,Value};
use std::path::{Path,PathBuf};
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct Profile{provider:String,access:String,root:PathBuf}
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct Request{
    operation:String,profile:PathBuf,confirm:String,
    #[serde(default)]recipient:Option<String>,
    #[serde(default)]source:Option<PathBuf>,
    #[serde(default)]id:Option<String>,
    #[serde(default)]identity:Option<PathBuf>,
    #[serde(default)]destination:Option<PathBuf>,
}
fn role_for(op:&str)->Option<(u32,&'static str)>{
    match op{
        "local-vault-init-v1"|"local-vault-backup-v1"=>Some((2,"local-archive-write")),
        "local-vault-status-v1"|"local-vault-list-v1"|"local-vault-verify-v1"|"local-vault-restore-v1"=>Some((3,"local-recovery-read")),
        _=>None,
    }
}
fn valid_id(id:&str)->bool{id.len()==32&&id.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))}
fn confirm(r:&Request,root:&Path)->Result<String>{
    let empty=r.recipient.is_none()&&r.source.is_none()&&r.id.is_none()&&r.identity.is_none()&&r.destination.is_none();
    let path=|p:&Path|->Result<String>{
        if !c::safe_path(p){return Err("Canonical absolute local preview path required".into());}
        Ok(p.display().to_string())
    };
    let root=path(root)?;
    match r.operation.as_str(){
        "local-vault-init-v1" if r.recipient.is_some()&&r.source.is_none()&&r.id.is_none()&&r.identity.is_none()&&r.destination.is_none()=>{
            Ok(format!("LOCAL-INIT:{root}:{}",r.recipient.as_deref().unwrap()))
        }
        "local-vault-backup-v1" if r.source.is_some()&&r.recipient.is_none()&&r.id.is_none()&&r.identity.is_none()&&r.destination.is_none()=>{
            Ok(format!("LOCAL-BACKUP:{root}:{}",path(r.source.as_deref().unwrap())?))
        }
        "local-vault-status-v1" if empty=>Ok(format!("LOCAL-STATUS:{root}")),
        "local-vault-list-v1" if empty=>Ok(format!("LOCAL-LIST:{root}")),
        "local-vault-verify-v1"|"local-vault-restore-v1" if r.recipient.is_none()&&r.source.is_none()&&
            r.id.as_deref().is_some_and(valid_id)&&r.identity.is_some()&&
            (r.destination.is_some()==(r.operation=="local-vault-restore-v1"))=>{
            let id=r.id.as_deref().unwrap();
            let key=path(r.identity.as_deref().unwrap())?;
            if let Some(target)=r.destination.as_deref(){Ok(format!("LOCAL-RESTORE:{root}:{id}:{key}:{}",path(target)?))}
            else{Ok(format!("LOCAL-VERIFY:{root}:{id}:{key}"))}
        }
        _=>Err("Wrong local preview request fields".into()),
    }
}
pub(crate) fn run(role:u32,body:&[u8])->Result<Value>{
    let r:Request=serde_json::from_slice(body)?;
    let (required,access)=role_for(&r.operation).ok_or("Unknown local vault operation")?;
    if required!=role{return Err("Wrong local vault role".into());}
    let p:Profile=c::profile(&r.profile)?;
    if p.provider!="anti-ransomware-vault"||p.access!=access{return Err("Explicit local preview profile role required".into());}
    c::private_dir(&p.root)?;
    disjoint(&p.root,&[&r.profile])?;
    if r.confirm!=confirm(&r,&p.root)?{return Err("Exact local preview scope confirmation required".into());}
    let payload=match r.operation.as_str(){
        "local-vault-init-v1"=>{
            immutable_vault::init(&p.root,r.recipient.as_deref().unwrap())?;
            immutable_vault::status(&p.root)?
        },
        "local-vault-status-v1"=>immutable_vault::status(&p.root)?,
        "local-vault-list-v1"=>{
            let entries=immutable_vault::list(&p.root)?;
            if entries.len()>128{return Err("Local preview list exceeds signed receipt bound; inspect offline inventory".into());}
            json!({"snapshots":entries})
        },
        "local-vault-backup-v1"=>{
            let source=r.source.as_deref().unwrap();
            c::private_dir(source)?;
            disjoint(source,&[&p.root,&r.profile])?;
            serde_json::to_value(immutable_vault::backup(&p.root,source)?)?
        },
        "local-vault-verify-v1"|"local-vault-restore-v1"=>{
            let id=r.id.as_deref().unwrap();let key=r.identity.as_deref().unwrap();
            secret(key)?;
            disjoint(&p.root,&[key])?;
            if key==r.profile{return Err("Distinct local preview identity required".into());}
            if let Some(target)=r.destination.as_deref(){
                c::parent(target)?;c::absent(target)?;
                disjoint(target,&[&p.root,key,&r.profile])?;
                // Publication owns the descriptor-pinned parent and validates
                // the entire recovered tree before no-replace publication.
                let record=publish_new(target,|stage|{
                    let parent=stage.parent().ok_or("Missing private recovery stage")?.canonicalize()?;
                    immutable_vault::restore(&p.root,id,key,&parent.join("result"))
                })?;
                serde_json::to_value(record)?
            }else{serde_json::to_value(immutable_vault::verify(&p.root,id,key)?)?}
        },
        _=>return Err("Unknown local preview operation".into()),
    };
    Ok(json!({"plugin":"anti-ransomware-vault","direction":if role==2{"b-out"}else{"r-in"},
        "operation":r.operation,"local_append_only_preview":true,"external_worm_verified":false,
        "root_compromise_certified":false,"result":payload}))
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn local_preview_roles_are_disjoint(){
        assert_eq!(role_for("local-vault-init-v1").unwrap().0,2);
        assert_eq!(role_for("local-vault-restore-v1").unwrap().0,3);
        assert!(role_for("local-vault-delete-v1").is_none());
        let body=br#"{"operation":"local-vault-backup-v1","profile":"/missing","confirm":"wrong"}"#;
        assert!(run(3,body).unwrap_err().to_string().contains("Wrong local vault role"));
    }
    #[test]fn exact_scope_rejects_extra_parameters_and_traversal(){
        let mut r:Request=serde_json::from_str(r#"{"operation":"local-vault-status-v1","profile":"/private/p","confirm":"wrong"}"#).unwrap();
        assert_eq!(confirm(&r,Path::new("/private/vault")).unwrap(),"LOCAL-STATUS:/private/vault");
        r.source=Some("/private/source".into());assert!(confirm(&r,Path::new("/private/vault")).is_err());
        r.operation="local-vault-restore-v1".into();r.source=None;r.id=Some("../bad".into());
        r.identity=Some("/private/key".into());r.destination=Some("/private/new".into());
        assert!(confirm(&r,Path::new("/private/vault")).is_err());
    }
}
