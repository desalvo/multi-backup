//! Server access policy, independent of adapter implementation readiness.
use serde::Serialize;
#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize)]
#[serde(rename_all="snake_case")]
pub enum Personal { No, Yes, Restricted }
#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize)]
pub struct Access {pub personal:Personal,pub admin:bool}
pub fn policy(id:&str)->Option<Access>{
    use Personal::*;
    let (personal,admin)=match id{
        "github"|"dropbox"|"google-drive"|"onedrive"|"owncloud"|"nextcloud"|
        "alfresco"|"webdav"|"s3"|"ssh"|"sshfs"|"mail-server"|"box"=>(Yes,true),
        "icloud"=>(Yes,false),
        "posix"|"nfs"|"smb"|"cephfs"|"glusterfs"|"lustre"|"gpfs"|"afs"|"hdfs"|
        "mysql"|"postgresql"|"oracle"|"kubernetes"=>(Restricted,true),
        "rbd"|"iscsi"|"fc"|"nvmeof"|"tape-library"|"anti-ransomware-vault"|
        "proxmox"|"pbs"|"vmware"|"ovirt"=>(No,true),
        _=>return None,
    };
    Some(Access{personal,admin})
}
pub fn admin_allowed(id:&str,actor:&str,administrator:&str)->bool{
    !actor.is_empty()&&actor==administrator&&policy(id).is_some_and(|p|p.admin)
}
pub fn personal_allowed(id:&str,actor:&str,owner:&str)->bool{
    !actor.is_empty()&&actor==owner&&policy(id).is_some_and(|p|p.personal!=Personal::No)
}
pub async fn catalog(axum::extract::State(state):axum::extract::State<super::AppState>,
    headers:axum::http::HeaderMap)
    ->Result<axum::Json<serde_json::Value>,(axum::http::StatusCode,axum::Json<serde_json::Value>)>{
    let auth=super::session(&headers,&state.0).await.ok_or_else(super::unauthorized)?.1;
    let admin=auth.user==state.0.name;
    let rows=multi_backup_core::plugins::CATALOG.iter().map(|p|{
        let access=policy(p.id);
        serde_json::json!({"id":p.id,"title":p.title,"access":access,
          "admin_authorized":admin&&admin_allowed(p.id,&auth.user,&state.0.name),
          "personal_eligible":personal_allowed(p.id,&auth.user,&auth.user),
          "personal_execution_enabled":false,
          "readiness":{"backup_input":p.backup_input,"backup_output":p.backup_output,
            "restore_input":p.restore_input,"restore_output":p.restore_output}})
    }).collect::<Vec<_>>();
    Ok(axum::Json(serde_json::json!({"actor_is_admin":admin,"plugins":rows,
        "delegated_output_enabled":state.0.delegated_root.is_some()&&state.0.cluster.is_some(),
        "personal_vault_enabled":state.0.personal_vault.is_some(),"personal_scheduler_enabled":false,"policy_is_not_execution_qualification":true})))
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn every_catalog_id_has_explicit_scope(){
        assert_eq!(multi_backup_core::plugins::CATALOG.len(),36);
        for p in multi_backup_core::plugins::CATALOG{assert!(policy(p.id).is_some(),"{}",p.id);}
        assert!(policy("unknown").is_none());
    }
    #[test]fn no_admin_personal_owner_bypass(){
        assert!(personal_allowed("github","oidc:alice","oidc:alice"));
        assert!(!personal_allowed("github","admin","oidc:alice"));
        assert!(!personal_allowed("github","oidc:bob","oidc:alice"));
        assert!(personal_allowed("github","admin","admin"));
        assert!(!personal_allowed("rbd","admin","admin"));
        assert!(!admin_allowed("icloud","admin","admin"));
        assert!(admin_allowed("github","admin","admin"));
        assert!(!admin_allowed("github","oidc:alice","admin"));
        assert!(!admin_allowed("unknown","admin","admin"));
    }
}
