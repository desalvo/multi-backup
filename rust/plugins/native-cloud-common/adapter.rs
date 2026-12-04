//! Fixed-provider signed native cloud tasks; separate protected role profiles.
use serde_json::Value;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[cfg(target_os="linux")]
#[path="../database-snapshot-common/linux.rs"]mod common;
#[cfg(target_os="linux")]
#[path="api.rs"]mod api;
#[cfg(target_os="linux")]
mod linux{
    use super::*;
    use crate::adapter::common as c;
    use super::api as n;
    use multi_backup_core::protected_config;
    use serde::Deserialize;
    use serde_json::json;
    use std::{fs::File,path::{Path,PathBuf}};
    use zeroize::Zeroizing;
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Profile{provider:String,access:String,config:PathBuf}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Input{profile:PathBuf,id:String,version:String,bytes:u64,sha256:String,recipient:String,destination:PathBuf,rate:Option<u64>}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Recovery{profile:PathBuf,id:String,version:String,bytes:u64,sha256:String,identity:PathBuf,destination:PathBuf,rate:Option<u64>}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Output{profile:PathBuf,archive:PathBuf,identity:PathBuf,bytes:u64,sha256:String,name:String,new_id:Option<String>,confirm:String,rate:Option<u64>}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Reservation{profile:PathBuf,operation:String,confirm:String}
    #[derive(Deserialize)]#[serde(untagged)]
    enum WriteRequest{Reservation(Reservation),Transfer(Output)}
    fn reservation_allowed(id:&str,role:u32,op:&str)->bool{
        id=="google-drive"&&matches!(role,2|4)&&op=="reserve-id"
    }
    fn secret(path:&Path)->Result<()>{c::parent(path)?;let _key=Zeroizing::new(protected_config::read_owner_only(path,65536)?);Ok(())}
    fn profile(id:&str,path:&Path,access:&str,other:&[&Path])->Result<n::Config>{
        let p:Profile=c::profile(path)?;
        if p.provider!=id||p.access!=access||p.config==path||other.iter().any(|v|*v==path||*v==p.config){
            return Err("Distinct role-specific profile required".into());
        }
        c::parent(&p.config)?;let v=n::Config::load(&p.config)?;
        if v.provider!=id||v.token_file==path||v.token_file==p.config||other.iter().any(|x|*x==v.token_file){
            return Err("Signed provider or credential mismatch".into());
        }
        secret(&v.token_file)?;Ok(v)
    }
    pub fn run(id:&str,role:u32,body:&[u8])->Result<Value>{
        match role{
            1=>{
                let r:Input=serde_json::from_slice(body)?;
                let dir=c::parent(&r.destination)?;c::absent(&r.destination)?;
                let p=profile(id,&r.profile,"backup-read",&[&r.destination])?;
                let b=n::signed_read(p,&r.id,&r.version,r.bytes,&r.sha256,&r.destination,Some(&r.recipient),None,r.rate)?;
                File::open(dir)?.sync_all()?;Ok(b)
            }
            3=>{
                let r:Recovery=serde_json::from_slice(body)?;
                let dir=c::parent(&r.destination)?;c::absent(&r.destination)?;secret(&r.identity)?;
                let p=profile(id,&r.profile,"recovery-read",&[&r.destination,&r.identity])?;
                let b=n::signed_read(p,&r.id,&r.version,r.bytes,&r.sha256,&r.destination,None,Some(&r.identity),r.rate)?;
                File::open(dir)?.sync_all()?;Ok(b)
            }
            2|4=>{
                let access=if role==2{"archive-write"}else{"restore-write"};
                let r=match serde_json::from_slice::<WriteRequest>(body)?{
                    WriteRequest::Reservation(r)=>{
                        if !reservation_allowed(id,role,&r.operation){return Err("Unsupported cloud reservation operation".into());}
                        let p=profile(id,&r.profile,access,&[])?;
                        return n::reserve_google_id(p,&r.confirm);
                    }
                    WriteRequest::Transfer(r)=>r
                };
                c::parent(&r.archive)?;secret(&r.identity)?;
                if r.archive==r.identity{return Err("Distinct ciphertext and identity required".into())}
                let p=profile(id,&r.profile,access,&[&r.archive,&r.identity])?;
                let b=if role==2{n::signed_archive_output(p,&r.archive,&r.identity,r.bytes,&r.sha256,&r.name,r.new_id.as_deref(),&r.confirm,r.rate)?}
                    else{n::signed_restore(p,&r.archive,&r.identity,r.bytes,&r.sha256,&r.name,r.new_id.as_deref(),&r.confirm,r.rate)?};
                if b["create_only"]!=true{return Err("Missing create-only cloud proof".into())}
                Ok(json!({"plugin":id,"direction":if role==2{"b-out"}else{"r-out"},"id":if role==2{&b["id"]}else{&b["new_id"]},"version":b["version"],"bytes":r.bytes,"sha256":r.sha256,"encrypted":role==2,"create_only":true,"readback_verified":true}))
            }
            _=>Err("Unknown native cloud task role".into())
        }
    }
    #[cfg(test)]mod tests{
        use super::*;
        #[test]fn reservation_requires_google_write_role_and_exact_operation(){
            for id in ["google-drive","onedrive","dropbox","box"]{
                for role in 0..=5{
                    assert_eq!(reservation_allowed(id,role,"reserve-id"),id=="google-drive"&&matches!(role,2|4));
                    assert!(!reservation_allowed(id,role,"unknown"));
                }
            }
            assert!(serde_json::from_str::<WriteRequest>(r#"{"profile":"/private/p","operation":"reserve-id","confirm":"exact","archive":"/a"}"#).is_err());
            assert!(serde_json::from_str::<WriteRequest>(r#"{"profile":"/private/p","operation":"reserve-id","confirm":"exact","confirm":"other"}"#).is_err());
        }
    }
}
pub fn execute(id:&str,role:u32,body:&[u8])->Result<Value>{
    #[cfg(target_os="linux")]{linux::run(id,role,body)}
    #[cfg(not(target_os="linux"))]{let _=(id,role,body);Err("Signed native cloud task requires Linux".into())}
}
