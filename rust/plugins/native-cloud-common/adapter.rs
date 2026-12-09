//! Fixed-provider signed native cloud tasks; separate protected role profiles.
use serde_json::Value;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[cfg(target_os="linux")]
#[path="../database-snapshot-common/linux.rs"]pub(crate) mod common;
#[cfg(target_os="linux")]
#[path="api.rs"]pub(crate) mod api;
#[cfg(target_os="linux")]
#[path="../virtual-storage-common/adapter.rs"]mod publication;
#[cfg(target_os="linux")]
#[path="../cloud-read-common/ram.rs"]mod ram;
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
    fn profile_with_path(id:&str,path:&Path,access:&str,other:&[&Path])->Result<(n::Config,PathBuf)>{
        let p:Profile=c::profile(path)?;
        if p.provider!=id||p.access!=access||p.config==path||other.iter().any(|v|*v==path||*v==p.config){
            return Err("Distinct role-specific profile required".into());
        }
        c::parent(&p.config)?;let v=n::Config::load(&p.config)?;
        if v.provider!=id||v.token_file==path||v.token_file==p.config||other.iter().any(|x|*x==v.token_file){
            return Err("Signed provider or credential mismatch".into());
        }
        secret(&v.token_file)?;Ok((v,p.config))
    }
    fn profile(id:&str,path:&Path,access:&str,other:&[&Path])->Result<n::Config>{Ok(profile_with_path(id,path,access,other)?.0)}
    // Do not synthesize success from request fields; bind returned provider
    // evidence to the exact authorized bytes/hash and newly created object.
    fn write_receipt(id:&str,role:u32,r:&Output,b:&Value)->Result<Value>{
        if !matches!(role,2|4){return Err("Invalid cloud write role".into());}
        let (direction,object,length,digest,proof)=if role==2{
            ("b-out","id","ciphertext_bytes","ciphertext_sha256","readback_verified")
        }else{("r-out","new_id","bytes","sha256","independent_remote_readback")};
        let expected=multi_backup_core::cloud_drive::backup_digest(&r.sha256)?;
        if b["plugin"]!=id||b["direction"]!=direction||b["create_only"]!=true||b[proof]!=true||
            b[length].as_u64()!=Some(r.bytes)||b[digest].as_str()!=Some(expected.as_str())||
            !b[object].as_str().is_some_and(|s|!s.is_empty())||
            !b["version"].as_str().is_some_and(|s|!s.is_empty())||
            (role==2&&b["encrypted"]!=true)||(role==4&&b["plaintext_spool"]!=false)||
            r.new_id.as_ref().is_some_and(|pin|b[object].as_str()!=Some(pin.as_str())){
            return Err("Missing or inconsistent exact cloud publication/readback proof; reconcile target".into());
        }
        Ok(json!({"plugin":id,"direction":direction,"id":b[object],"version":b["version"],
            "bytes":r.bytes,"sha256":expected,"encrypted":role==2,"create_only":true,"readback_verified":true}))
    }
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct BundlePin{id:String,version:String,bytes:u64,sha256:String}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct PortableRequest{operation:String,profile:PathBuf,directory:String,identity:PathBuf,workspace:PathBuf,
        backup_id:String,index_sha256:String,max_bytes:u64,objects:std::collections::BTreeMap<String,BundlePin>,
        destination:Option<PathBuf>,#[serde(default)]selections:Vec<String>,confirm:Option<String>,rate:Option<u64>}
    fn portable_scope(role:u32,r:&PortableRequest)->Result<()>{
        use multi_backup_core::cloud_drive::{valid_path,backup_digest};
        let restore=r.operation=="cloud-portable-restore-v1";
        if role!=3||(!restore&&r.operation!="cloud-portable-inspect-v1")||
            (restore!=(r.destination.is_some()&&r.confirm.is_some()))||
            (!restore&&(r.destination.is_some()||r.confirm.is_some()||!r.selections.is_empty()))||
            r.max_bytes==0||r.max_bytes>32*1024*1024*1024||r.objects.is_empty()||r.objects.len()>512||r.selections.len()>1000{
            return Err("Invalid signed cloud portable scope".into());
        }
        valid_path(&r.directory,false)?;
        backup_digest(&r.backup_id)?;backup_digest(&r.index_sha256)?;
        let index=r.objects.get("bundle.index.age").ok_or("Missing pinned portable index")?;
        if index.sha256!=r.index_sha256||index.bytes>8*1024*1024{return Err("Portable index pin differs".into());}
        let mut ids=std::collections::BTreeSet::new();
        let mut total=index.bytes;
        for (name,pin) in &r.objects{
            valid_path(name,false)?;
            if name.contains('/')||(!name.eq("bundle.index.age")&&!name.ends_with(".zip"))||
                pin.bytes==0||!ids.insert(&pin.id)||backup_digest(&pin.sha256)?!=pin.sha256{
                return Err("Invalid or duplicate portable member pin".into());
            }
            total=total.checked_add(pin.bytes).ok_or("Portable byte budget overflow")?;
        }
        if total>r.max_bytes{return Err("Portable pins exceed transfer budget".into());}
        Ok(())
    }
    fn portable_task(id:&str,role:u32,body:&[u8])->Result<Value>{
        use super::publication as pubguard;
        let r:PortableRequest=serde_json::from_slice(body)?;portable_scope(role,&r)?;
        c::private_dir(&r.workspace)?;secret(&r.identity)?;
        let (p,config_path)=profile_with_path(id,&r.profile,"recovery-read",&[&r.identity,&r.workspace])?;
        let inputs=[r.profile.as_path(),r.identity.as_path(),config_path.as_path(),p.token_file.as_path()];
        pubguard::disjoint(&r.workspace,&inputs)?;
        let expected=r.destination.as_ref().map(|d|format!("NEW-CLOUD-PORTABLE:{}:{}:{}:{}:{}:{}:{}",id,p.principal_id,p.drive_id.as_deref().unwrap_or("-"),p.parent_id,r.directory,r.backup_id,d.display()));
        if r.confirm!=expected{return Err("Exact cloud portable destination confirmation required".into());}
        let work=|destination:Option<&Path>|->Result<Value>{
            let mut used=std::collections::BTreeSet::new();
            let prefix=format!("{}/",r.directory);
            let mut receipt=multi_backup_core::cloud_recovery::signed_portable_with(id,&r.directory,&r.identity,&r.workspace,r.max_bytes,&r.backup_id,&r.index_sha256,destination,&r.selections,
                |path,out,cap|{
                    let name=path.strip_prefix(&prefix).ok_or("Portable path outside requested directory")?;
                    let pin=r.objects.get(name).ok_or("Missing independent portable member pin")?;
                    let result=n::portable_part(&p,&pin.id,&pin.version,name,pin.bytes,&pin.sha256,out,cap,r.rate)?;
                    used.insert(name.to_owned());Ok(result)
                })?;
            if used.len()!=r.objects.len(){return Err("Unexpected unused portable member pins".into());}
            receipt["plugin"]=json!(id);receipt["direction"]=json!("r-in");receipt["operation"]=json!(r.operation);
            receipt["provider_version_pins_verified"]=json!(true);Ok(receipt)
        };
        if let Some(dest)=r.destination.as_deref(){
            pubguard::disjoint(dest,&inputs)?;pubguard::disjoint(dest,&[&r.workspace])?;
            let mut receipt=pubguard::publish_new(dest,|stage|work(Some(stage)))?;
            receipt["create_only"]=json!(true);receipt["new_restore_directory"]=json!(dest);Ok(receipt)
        }else{work(None)}
    }
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Browse{operation:String,profile:PathBuf,limit:u32,confirm:String,#[serde(default)]offset:Option<usize>,#[serde(default)]snapshot_sha256:Option<String>}
    fn browse_scope(role:u32,r:&Browse)->Result<()>{
        if role!=1||r.operation!="cloud-folder-browse-v1"||!(1..=40).contains(&r.limit)||r.offset.is_some_and(|o|o>4096||(o>0&&r.snapshot_sha256.is_none()))||(r.snapshot_sha256.is_some()&&r.offset.is_none())||r.snapshot_sha256.as_deref().is_some_and(|p|p.len()!=64||!p.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))){
            return Err("Bounded B-In cloud browse required".into());
        }Ok(())
    }
    fn browse_task(id:&str,role:u32,body:&[u8])->Result<Value>{
        let r:Browse=serde_json::from_slice(body)?;browse_scope(role,&r)?;
        let p=profile(id,&r.profile,"browse-read",&[])?;
        match r.offset{Some(offset)=>n::signed_browse_snapshot(p,r.limit,&r.confirm,offset,r.snapshot_sha256.as_deref()),None=>n::signed_browse(p,r.limit,&r.confirm)}
    }
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct RamProfile{provider:String,access:String,config:PathBuf,config_sha256:String,ram_stage:PathBuf,
        #[serde(default="default_cache_bytes")]max_cache_bytes:u64,#[serde(default="default_cache_files")]max_cache_files:usize}
    fn default_cache_bytes()->u64{super::ram::DEFAULT_CACHE_BYTES}
    fn default_cache_files()->usize{super::ram::DEFAULT_CACHE_FILES}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct RamRead{operation:String,profile:PathBuf,id:String,version:String,bytes:u64,sha256:String,
        destination:PathBuf,confirm:String,rate:Option<u64>,#[serde(default)]offset:Option<u64>,#[serde(default)]object_bytes:Option<u64>}
    fn ram_scope(role:u32,r:&RamRead)->Result<()>{
        if role!=1||!matches!(r.operation.as_str(),"cloud-file-ram-read-v1"|"cloud-file-ram-range-v1")||!c::safe_path(&r.profile)||!c::safe_path(&r.destination)||
            r.profile==r.destination||r.id.is_empty()||r.id.len()>256||r.version.is_empty()||r.version.len()>256{
            return Err("Explicit local bounded B-In RAM read required".into());
        }
        match (r.operation.as_str(),r.offset,r.object_bytes){
            ("cloud-file-ram-read-v1",None,None)=>{},
            ("cloud-file-ram-range-v1",Some(offset),Some(total))=>{n::range_end(total,offset,r.bytes)?;},
            _=>return Err("Exact full-object or bounded range request required".into())
        }
        super::ram::pin(r.bytes,&r.sha256)
    }
    fn ram_task(id:&str,role:u32,body:&[u8])->Result<Value>{
        let r:RamRead=serde_json::from_slice(body)?;ram_scope(role,&r)?;
        let range=r.offset.zip(r.object_bytes);
        if range.is_some()&&!matches!(id,"google-drive"|"onedrive"|"dropbox"|"box"){
            return Err("Native range provider not admitted".into());
        }
        let p:RamProfile=c::profile(&r.profile)?;
        if p.provider!=id||p.access!="ram-read"||p.config==r.profile||
           multi_backup_core::cloud_drive::backup_digest(&p.config_sha256)?!=p.config_sha256{
            return Err("Dedicated pinned RAM-read profile required".into());
        }
        c::parent(&p.config)?;
        let config=n::Config::load_pinned(&p.config,&p.config_sha256)?;
        if config.provider!=id||config.token_file==r.profile||config.token_file==p.config||
            [&r.profile,&p.config,&config.token_file].iter().any(|v|v.starts_with(&p.ram_stage)||
                p.ram_stage.starts_with(v)){
            return Err("Private RAM stage must be separate from all credentials and profiles".into());
        }
        secret(&config.token_file)?;
        let expected=if let Some((offset,total))=range{
            format!("RAM-RANGE-CLOUD:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}",id,config.principal_id,
                config.drive_id.as_deref().unwrap_or("-"),config.parent_id,r.id,r.version,total,offset,r.bytes,r.sha256,r.destination.display())
        }else{format!("RAM-CLOUD:{}:{}:{}:{}:{}:{}:{}:{}:{}",id,config.principal_id,
            config.drive_id.as_deref().unwrap_or("-"),config.parent_id,r.id,r.version,r.bytes,r.sha256,r.destination.display())};
        if r.confirm!=expected{return Err("Exact cloud object and RAM destination confirmation required".into());}
        let stage=super::ram::Stage::open(&p.ram_stage,p.max_cache_bytes,p.max_cache_files,c::ram_proof)?;
        stage.reserve(&r.destination,r.bytes)?;
        let (plan,mut parts)=multi_backup_core::task_progress::ParallelPlan::new(
            multi_backup_core::task_progress::Phase::SourceReadback,&[r.bytes,r.bytes])?;
        stage.publish_stream(&r.destination,r.bytes,&r.sha256,c::ram_proof,|out|{
            if let Some((offset,total))=range{
                n::ram_range_into(&config,&r.id,&r.version,total,offset,r.bytes,&r.sha256,r.rate,parts.remove(0),out)
            }else{n::ram_read_into(&config,&r.id,&r.version,r.bytes,&r.sha256,r.rate,parts.remove(0),out)}
        })?;
        plan.finalizing();
        Ok(json!({"plugin":id,"direction":"b-in","operation":r.operation,"bytes":r.bytes,"sha256":r.sha256,
            "object_bytes":r.object_bytes,"offset":r.offset,"whole_object_verified":range.is_none(),
            "source_id":r.id,"source_version":r.version,"independent_readback":true,"version_verified":true,
            "remote_modified":false,"create_only_local":true,"ram_only":true,"owner_read_only":true}))
    }
    pub fn run(id:&str,role:u32,body:&[u8])->Result<Value>{
        let envelope:Value=serde_json::from_slice(body)?;
        if envelope["operation"]=="cloud-folder-browse-v1"{return browse_task(id,role,body);}
        if matches!(envelope["operation"].as_str(),Some("cloud-file-ram-read-v1"|"cloud-file-ram-range-v1")){return ram_task(id,role,body);}
        if matches!(envelope["operation"].as_str(),Some("cloud-portable-inspect-v1"|"cloud-portable-restore-v1")){
            return portable_task(id,role,body);
        }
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
                write_receipt(id,role,&r,&b)
            }
            _=>Err("Unknown native cloud task role".into())
        }
    }
    #[cfg(test)]mod tests{
        use super::*;
        #[test]fn ram_read_requires_bounded_exact_local_request(){
            let mut r:RamRead=serde_json::from_value(json!({"operation":"cloud-file-ram-read-v1","profile":"/private/p",
                "id":"object","version":"1","bytes":3,"sha256":"a".repeat(64),"destination":"/ram/object","confirm":"exact"})).unwrap();
            assert!(ram_scope(1,&r).is_ok());
            for role in [0,2,3,4,5]{assert!(ram_scope(role,&r).is_err());}
            r.offset=Some(0);assert!(ram_scope(1,&r).is_err());
            r.operation="cloud-file-ram-range-v1".into();assert!(ram_scope(1,&r).is_err());
            r.object_bytes=Some(10);assert!(ram_scope(1,&r).is_ok());
            r.offset=Some(9);assert!(ram_scope(1,&r).is_err());
            r.operation="cloud-file-ram-read-v1".into();r.offset=None;r.object_bytes=None;
            r.bytes=0;assert!(ram_scope(1,&r).is_err());
            r.bytes=3;r.destination="/ram/../object".into();assert!(ram_scope(1,&r).is_err());
            assert!(serde_json::from_str::<RamRead>(r#"{"operation":"cloud-file-ram-read-v1","profile":"/private/p","id":"x","version":"1","bytes":1,"sha256":"x","destination":"/ram/object","confirm":"x","url":"https://example.org"}"#).is_err());
        }
        #[test]fn browse_scope_requires_read_role_and_bounded_page(){
            let mut r=Browse{operation:"cloud-folder-browse-v1".into(),profile:"/missing".into(),limit:40,confirm:"wrong".into(),offset:None,snapshot_sha256:None};
            assert!(browse_scope(1,&r).is_ok());
            for role in [0,2,3,4,5]{assert!(browse_scope(role,&r).is_err());}
            r.limit=41;assert!(browse_scope(1,&r).is_err());r.limit=0;assert!(browse_scope(1,&r).is_err());
            r.limit=40;r.offset=Some(0);assert!(browse_scope(1,&r).is_ok());
            r.offset=Some(1);assert!(browse_scope(1,&r).is_err());r.snapshot_sha256=Some("a".repeat(64));assert!(browse_scope(1,&r).is_ok());
            r.offset=Some(4097);assert!(browse_scope(1,&r).is_err());r.offset=None;assert!(browse_scope(1,&r).is_err());
            r.offset=Some(1);r.snapshot_sha256=Some("z".repeat(64));assert!(browse_scope(1,&r).is_err());
        }
        #[test]fn portable_scope_rejects_wrong_role_budget_and_duplicate_object(){
            let mut v=json!({"operation":"cloud-portable-inspect-v1","profile":"/missing/profile","identity":"/missing/key",
                "workspace":"/missing/work","directory":"snapshot","backup_id":"a".repeat(64),"index_sha256":"b".repeat(64),
                "max_bytes":3,"objects":{"bundle.index.age":{"id":"fixture","version":"1","bytes":1,"sha256":"b".repeat(64)}}});
            let parse=|v:&Value|serde_json::from_value::<PortableRequest>(v.clone()).unwrap();
            assert!(portable_scope(3,&parse(&v)).is_ok());
            for role in [0,1,2,4,5]{assert!(portable_scope(role,&parse(&v)).is_err());}
            v["max_bytes"]=json!(1);assert!(portable_scope(3,&parse(&v)).is_err());
            v["max_bytes"]=json!(4);v["objects"]["part-000001.zip"]=v["objects"]["bundle.index.age"].clone();
            assert!(portable_scope(3,&parse(&v)).is_err());
        }
        #[test]fn write_receipt_cannot_invent_remote_success(){
            let sha="a".repeat(64);
            let r:Output=serde_json::from_value(json!({"profile":"/p","archive":"/a","identity":"/k","bytes":3,
                "sha256":sha,"name":"archive-x.age","new_id":"reserved-id","confirm":"exact"})).unwrap();
            let good=json!({"plugin":"google-drive","direction":"b-out","id":"reserved-id","version":"7",
                "ciphertext_bytes":3,"ciphertext_sha256":sha,"encrypted":true,"create_only":true,"readback_verified":true});
            assert!(write_receipt("google-drive",2,&r,&good).is_ok());
            for (field,value) in [("id",json!("different")),("version",json!("")),("ciphertext_bytes",json!(4)),
                ("ciphertext_sha256",json!("wrong")),("readback_verified",json!(false)),("create_only",json!(false))]{
                let mut bad=good.clone();bad[field]=value;
                assert!(write_receipt("google-drive",2,&r,&bad).is_err());
            }
            assert!(write_receipt("google-drive",4,&r,&good).is_err());
        }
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
