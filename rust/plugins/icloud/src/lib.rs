//! Signed iCloud exact-object development candidate.
//! Write roles are local isolated candidates only; explicit additional policy approval required.
use multi_backup_core::dynamic_task::{MAX_REQUEST,encode_receipt};
use serde_json::Value;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[cfg(target_os="linux")]
#[path="../../database-snapshot-common/linux.rs"]
mod common;
#[cfg(target_os="linux")]
#[path="../../write-attempt-common/journal.rs"]mod attempt_journal;
#[cfg(target_os="linux")]
mod write;
#[cfg(target_os="linux")]
mod guards;
#[cfg(target_os="linux")]
#[path="../../cloud-read-common/ram.rs"]mod ram;
#[cfg(target_os="linux")]
mod linux{
    use super::*;
    use super::common as c;
    use multi_backup_core::{cloud_drive,https_object,protected_config};
    use crate::guards as icloud_drive;
    use serde::Deserialize;
    use serde_json::json;
    use sha2::{Digest,Sha256};
    use std::{fs::{self,File},io::{Cursor,Read},os::unix::fs::PermissionsExt,path::{Path,PathBuf},process::{Command,Stdio}};
    use zeroize::Zeroizing;
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Profile{provider:String,access:String,config:PathBuf,config_sha256:String,ram_stage:PathBuf,#[serde(default="default_timeout")]operation_timeout_seconds:u64}
    fn default_timeout()->u64{multi_backup_core::operation_timeout::DEFAULT_SECONDS}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Request{profile:PathBuf,remote:String,bytes:u64,sha256:String,destination:PathBuf,
        recipient:Option<String>,identity:Option<PathBuf>}
    fn request_valid(r:&Request,role:u32)->Result<()>{
        if r.bytes==0||r.bytes>if role==1{8*1024*1024}else{16*1024*1024}{
            return Err("Invalid bounded iCloud object size".into());
        }
        icloud_drive::remote_path(&r.remote,false)?;
        cloud_drive::backup_digest(&r.sha256)?;
        match role{
            1 if r.recipient.is_some()&&r.identity.is_none()=>Ok(()),
            3 if r.recipient.is_none()&&r.identity.is_some()&&r.remote.ends_with(".age")=>Ok(()),
            _=>Err("Only explicit read-only iCloud backup/recovery roles permitted".into())
        }
    }
    fn read_pinned(config:&[u8],remote:&str,bytes:u64,sha:&str,parent:&Path,seconds:u64,part:multi_backup_core::task_progress::Part)->Result<Zeroizing<Vec<u8>>>{
        let mut data=Zeroizing::new(Vec::with_capacity(bytes as usize));
        read_pinned_into(config,remote,bytes,sha,parent,seconds,part,&mut *data)?;
        Ok(data)
    }
    fn read_pinned_into(config:&[u8],remote:&str,bytes:u64,sha:&str,parent:&Path,seconds:u64,
        part:multi_backup_core::task_progress::Part,out:&mut dyn std::io::Write)->Result<()>{
        multi_backup_core::operation_timeout::validate(seconds)?;
        // Each read uses a fresh private snapshot. No re-open of the original
        // credential path by rclone, no ambient rclone or proxy overrides,
        // no persistent write-back of refreshed Apple session credentials.
        let work=tempfile::tempdir_in(parent)?;
        fs::set_permissions(work.path(),fs::Permissions::from_mode(0o700))?;c::private_dir(work.path())?;
        let conf=work.path().join("rclone.conf");
        c::write_new(&conf,config)?;
        icloud_drive::config_guard(&conf)?;
        let mut child=Command::new("/usr/bin/timeout")
            .env_clear().env("PATH","/usr/bin:/bin").env("HOME",work.path()).env("LC_ALL","C")
            .env("XDG_CACHE_HOME",work.path()).env("XDG_CONFIG_HOME",work.path())
            .args(["--foreground","--kill-after=5s",&format!("{seconds}s"),"/usr/bin/rclone","--config"]).arg(&conf)
            .arg("--cache-dir").arg(work.path().join("cache")).args(["--no-check-certificate=false","--disable-http2",
                "--contimeout","10s","--timeout","30s","--retries","1","--low-level-retries","1","cat",remote])
            .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
        let result=(||->Result<()>{
            let stream=child.stdout.take().ok_or("Missing iCloud stream")?;
            https_object::pinned_copy(part.reader(stream.take(bytes+1)),out,bytes,sha)
        })();
        if result.is_err(){let _=child.kill();}
        let status=child.wait()?;result?;
        if !status.success(){return Err("iCloud read failed".into());}
        Ok(())
    }
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct BrowseProfile{provider:String,access:String,config:PathBuf,config_sha256:String,ram_stage:PathBuf,
        remote_parent:String,#[serde(default="default_timeout")]operation_timeout_seconds:u64}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Browse{operation:String,profile:PathBuf,limit:u32,offset:Option<u32>,snapshot_sha256:Option<String>,confirm:String}
    #[derive(Deserialize)]
    struct Listed{#[serde(rename="Name")]name:String,#[serde(rename="Path")]path:String,
        #[serde(rename="Size")]size:i64,#[serde(rename="IsDir")]directory:bool}
    fn browse_scope(r:&Browse,role:u32)->Result<()>{
        if role!=1||r.operation!="cloud-folder-browse-v1"||!(1..=40).contains(&r.limit)||
           r.offset.unwrap_or(0)>4096||(r.offset.unwrap_or(0)>0&&r.snapshot_sha256.is_none()){
            return Err("Bounded B-In iCloud browse with previous snapshot pin required".into());
        }
        if let Some(sha)=r.snapshot_sha256.as_deref(){cloud_drive::backup_digest(sha)?;}
        Ok(())
    }
    fn normalize_listing(raw:&[u8])->Result<Vec<Value>>{
        let rows:Vec<Listed>=serde_json::from_slice(raw)?;
        if rows.len()>4096{return Err("iCloud listing exceeds bounded snapshot".into());}
        let mut names=std::collections::BTreeSet::new();let mut result=Vec::new();
        for r in rows{
            if r.name.is_empty()||r.name.len()>256||r.name!=r.path||r.name=="."||r.name==".."||
                r.name.contains('/')||r.name.contains('\\')||r.name.contains(':')||r.name.chars().any(char::is_control)||
                !names.insert(r.name.to_lowercase())||(!r.directory&&r.size<0){
                return Err("Invalid or ambiguous iCloud direct-child metadata".into());
            }
            result.push(if r.directory{json!({"name":r.name,"kind":"folder"})}
                else{json!({"name":r.name,"kind":"file","bytes":r.size})});
        }
        result.sort_by(|a,b|a["name"].as_str().cmp(&b["name"].as_str()));Ok(result)
    }
    fn listing(config:&[u8],p:&BrowseProfile)->Result<Vec<Value>>{
        let work=tempfile::tempdir_in(&p.ram_stage)?;
        fs::set_permissions(work.path(),fs::Permissions::from_mode(0o700))?;c::private_dir(work.path())?;
        let conf=work.path().join("rclone.conf");c::write_new(&conf,config)?;icloud_drive::config_guard(&conf)?;
        let mut cmd=Command::new("/usr/bin/rclone");
        cmd.env_clear().env("PATH","/usr/bin:/bin").env("HOME",work.path()).env("LC_ALL","C")
            .env("XDG_CACHE_HOME",work.path()).env("XDG_CONFIG_HOME",work.path())
            .arg("--config").arg(&conf).arg("--cache-dir").arg(work.path().join("cache"))
            .args(["--no-check-certificate=false","--disable-http2","--contimeout","10s","--timeout","30s",
                "--retries","1","--low-level-retries","lsjson","--max-depth","1","--no-modtime","--no-mimetype",&p.remote_parent]);
        let raw=Zeroizing::new(multi_backup_core::operation_timeout::capture(cmd,p.operation_timeout_seconds,1024*1024)?);
        normalize_listing(&raw)
    }
    fn browse_snapshot_digest(config_sha:&str,parent:&str,items:&[Value])->Result<String>{
        Ok(hex::encode(Sha256::digest(serde_json::to_vec(&json!({"config_sha256":config_sha,"remote_parent":parent,"items":items}))?)))
    }
    fn browse(role:u32,body:&[u8])->Result<Value>{
        let r:Browse=serde_json::from_slice(body)?;browse_scope(&r,role)?;
        let p:BrowseProfile=c::profile(&r.profile)?;
        multi_backup_core::operation_timeout::validate(p.operation_timeout_seconds)?;
        icloud_drive::remote_path(&p.remote_parent,true)?;
        let sha=cloud_drive::backup_digest(&p.config_sha256)?;
        if p.provider!="icloud"||p.access!="browse-read"||p.config==r.profile||
           [&p.config,&r.profile].iter().any(|v|v.starts_with(&p.ram_stage))||
           r.confirm!=format!("BROWSE-ICLOUD:{}:{}",sha,p.remote_parent){
            return Err("Exact iCloud browse config and parent confirmation required".into());
        }
        c::parent(&p.config)?;
        let cfg=Zeroizing::new(protected_config::read_owner_only(&p.config,65536)?);
        if hex::encode(Sha256::digest(cfg.as_slice()))!=sha{return Err("Pinned iCloud browse config mismatch".into());}
        let proof=c::ram_proof(&p.ram_stage)?;
        let first=listing(&cfg,&p)?;
        if c::ram_proof(&p.ram_stage)?!=proof{return Err("iCloud RAM identity changed".into());}
        let second=listing(&cfg,&p)?;
        if first!=second||c::ram_proof(&p.ram_stage)?!=proof{return Err("Independent iCloud listing or RAM proof differs".into());}
        let snapshot=browse_snapshot_digest(&sha,&p.remote_parent,&first)?;
        if r.snapshot_sha256.as_deref().is_some_and(|s|s!=snapshot){return Err("iCloud listing changed between pages; restart browse".into());}
        let offset=r.offset.unwrap_or(0) as usize;
        if offset>first.len(){return Err("iCloud page offset exceeds snapshot".into());}
        let end=(offset+r.limit as usize).min(first.len());
        Ok(json!({"plugin":"icloud","direction":"b-in","operation":r.operation,
            "remote_parent":p.remote_parent,"items":&first[offset..end],"total_items":first.len(),
            "offset":offset,"next_offset":if end<first.len(){Some(end)}else{None},
            "snapshot_sha256":snapshot,"independent_listing_match":true,"remote_modified":false,
            "content_hashes_verified":false,"provider_versions_verified":false}))
    }
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct RamRead{operation:String,profile:PathBuf,remote:String,bytes:u64,sha256:String,destination:PathBuf,confirm:String}
    fn ram_scope(role:u32,r:&RamRead)->Result<()>{
        if role!=1||r.operation!="cloud-file-ram-read-v1"||!c::safe_path(&r.profile)||
            !c::safe_path(&r.destination)||r.profile==r.destination{
            return Err("Explicit local bounded B-In RAM read required".into());
        }
        icloud_drive::remote_path(&r.remote,false)?;
        super::ram::pin(r.bytes,&r.sha256)
    }
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct RamProfile{provider:String,access:String,config:PathBuf,config_sha256:String,ram_stage:PathBuf,
        remote_parent:String,#[serde(default="default_timeout")]operation_timeout_seconds:u64,
        #[serde(default="default_cache_bytes")]max_cache_bytes:u64,#[serde(default="default_cache_files")]max_cache_files:usize}
    fn default_cache_bytes()->u64{super::ram::DEFAULT_CACHE_BYTES}
    fn default_cache_files()->usize{super::ram::DEFAULT_CACHE_FILES}
    fn ram_task(role:u32,body:&[u8])->Result<Value>{
        let r:RamRead=serde_json::from_slice(body)?;ram_scope(role,&r)?;
        let p:RamProfile=c::profile(&r.profile)?;
        multi_backup_core::operation_timeout::validate(p.operation_timeout_seconds)?;
        icloud_drive::remote_path(&p.remote_parent,true)?;
        let sha=cloud_drive::backup_digest(&p.config_sha256)?;
        if p.provider!="icloud"||p.access!="ram-read"||p.config==r.profile||
           [&p.config,&r.profile].iter().any(|v|v.starts_with(&p.ram_stage)||p.ram_stage.starts_with(v))||
           r.remote.rsplit_once('/').map(|(parent,_)|parent)!=Some(p.remote_parent.as_str())||
           r.confirm!=format!("RAM-ICLOUD:{}:{}:{}:{}:{}:{}",sha,p.remote_parent,r.remote,r.bytes,r.sha256,r.destination.display()){
            return Err("Exact iCloud RAM-read profile, direct child and confirmation required".into());
        }
        c::parent(&p.config)?;
        let cfg=Zeroizing::new(protected_config::read_owner_only(&p.config,65536)?);
        if hex::encode(Sha256::digest(cfg.as_slice()))!=sha{return Err("Pinned iCloud RAM-read config mismatch".into());}
        let stage=super::ram::Stage::open(&p.ram_stage,p.max_cache_bytes,p.max_cache_files,c::ram_proof)?;
        stage.reserve(&r.destination,r.bytes)?;
        let proof=c::ram_proof(&p.ram_stage)?;
        let (plan,mut parts)=multi_backup_core::task_progress::ParallelPlan::new(multi_backup_core::task_progress::Phase::SourceReadback,&[r.bytes,r.bytes])?;
        stage.publish_stream(&r.destination,r.bytes,&r.sha256,c::ram_proof,|out|{
            if c::ram_proof(&p.ram_stage)?!=proof{return Err("RAM stage changed".into());}
            read_pinned_into(&cfg,&r.remote,r.bytes,&r.sha256,&p.ram_stage,p.operation_timeout_seconds,parts.remove(0),out)?;
            if c::ram_proof(&p.ram_stage)?!=proof{return Err("RAM stage changed".into());}
            Ok(())
        })?;
        plan.finalizing();
        Ok(json!({"plugin":"icloud","direction":"b-in","operation":r.operation,"bytes":r.bytes,"sha256":r.sha256,
            "source_remote":r.remote,"independent_readback":true,"version_verified":false,
            "remote_modified":false,"create_only_local":true,"ram_only":true,"owner_read_only":true}))
    }
    pub fn run(role:u32,body:&[u8])->Result<Value>{
        let envelope:Value=serde_json::from_slice(body)?;
        if envelope["operation"]=="cloud-folder-browse-v1"{return browse(role,body);}
        if envelope["operation"]=="cloud-file-ram-read-v1"{return ram_task(role,body);}
        let r:Request=serde_json::from_slice(body)?;
        request_valid(&r,role)?;
        let dir=c::parent(&r.destination)?;c::absent(&r.destination)?;
        cloud_drive::private_new_target(&r.destination)?;
        let p:Profile=c::profile(&r.profile)?;
        multi_backup_core::operation_timeout::validate(p.operation_timeout_seconds)?;
        if p.provider!="icloud"||p.access!=if role==1{"backup-read"}else{"recovery-read"}||
            p.config==r.profile||p.config==r.destination||r.profile==r.destination||
            r.identity.as_ref().is_some_and(|i|i==&p.config||i==&r.profile||i==&r.destination){
            return Err("Distinct role-specific iCloud profile and credentials required".into());
        }
        c::parent(&p.config)?;
        let cfg=Zeroizing::new(protected_config::read_owner_only(&p.config,65536)?);
        if hex::encode(Sha256::digest(cfg.as_slice()))!=cloud_drive::backup_digest(&p.config_sha256)?{
            return Err("Explicit iCloud configuration SHA256 mismatch".into());
        }
        if let Some(i)=r.identity.as_deref(){
            c::parent(i)?;let _key=Zeroizing::new(protected_config::read_owner_only(i,65536)?);
        }
        if [&p.config,&r.profile,&r.destination].iter().any(|v|v.starts_with(&p.ram_stage))||
            r.identity.as_ref().is_some_and(|v|v.starts_with(&p.ram_stage)){
            return Err("Separate private RAM credential stage required".into());
        }
        let proof=c::ram_proof(&p.ram_stage)?;
        let sha=cloud_drive::backup_digest(&r.sha256)?;
        let (plan,mut parts)=multi_backup_core::task_progress::ParallelPlan::new(multi_backup_core::task_progress::Phase::SourceReadback,&[r.bytes,r.bytes])?;
        let data=read_pinned(&cfg,&r.remote,r.bytes,&sha,&p.ram_stage,p.operation_timeout_seconds,parts.remove(0))?;
        if c::ram_proof(&p.ram_stage)?!=proof{return Err("RAM stage changed".into());}
        let second=read_pinned(&cfg,&r.remote,r.bytes,&sha,&p.ram_stage,p.operation_timeout_seconds,parts.remove(0))?;
        if c::ram_proof(&p.ram_stage)?!=proof{return Err("RAM stage changed".into());}
        if data.as_slice()!=second.as_slice(){return Err("Independent iCloud read differs".into());}
        drop(second);plan.finalizing();
        let stage=tempfile::tempdir_in(dir)?;
        let sealed=stage.path().join("sealed.age");
        let (cipher_bytes,cipher_sha)=if role==1{
            https_object::encrypt_reader(Cursor::new(data.as_slice()),r.bytes,&sha,r.recipient.as_deref().ok_or("Missing recipient")?,&sealed)?
        }else{
            https_object::recover_reader(Cursor::new(data.as_slice()),r.bytes,&sha,r.identity.as_deref().ok_or("Missing identity")?,&sealed)?;
            (r.bytes,sha.clone())
        };
        File::open(&sealed)?.sync_all()?;fs::hard_link(&sealed,&r.destination)?;File::open(dir)?.sync_all()?;
        Ok(json!({"plugin":"icloud","direction":if role==1{"b-in"}else{"r-in"},"ciphertext_bytes":cipher_bytes,
            "ciphertext_sha256":cipher_sha,"encrypted":true,"age_authenticated":role==3,
            "source_remote":r.remote,"source_bytes":r.bytes,"source_sha256":sha,
            "independent_readback":true,"remote_modified":false,"create_only_local":true}))
    }
    #[cfg(test)]
    mod tests{
        use super::*;
        #[test]fn ram_read_requires_bounded_exact_local_file(){
            let mut r:RamRead=serde_json::from_value(json!({"operation":"cloud-file-ram-read-v1","profile":"/private/p",
                "remote":"icloud:folder/file","bytes":3,"sha256":"a".repeat(64),"destination":"/ram/object","confirm":"exact"})).unwrap();
            assert!(ram_scope(1,&r).is_ok());
            for role in [0,2,3,4,5]{assert!(ram_scope(role,&r).is_err());}
            r.remote="icloud:folder/../file".into();assert!(ram_scope(1,&r).is_err());
            r.remote="icloud:folder/file".into();r.bytes=0;assert!(ram_scope(1,&r).is_err());
        }
        #[test]fn browse_snapshot_digest_binds_config_and_parent_even_for_empty_folders(){
            let a=browse_snapshot_digest(&"a".repeat(64),"icloud:one",&[]).unwrap();
            assert_ne!(a,browse_snapshot_digest(&"b".repeat(64),"icloud:one",&[]).unwrap());
            assert_ne!(a,browse_snapshot_digest(&"a".repeat(64),"icloud:two",&[]).unwrap());
            assert_eq!(a,browse_snapshot_digest(&"a".repeat(64),"icloud:one",&[]).unwrap());
        }
        #[test]fn browse_never_returns_raw_urls_and_rejects_case_aliases(){
            let raw=br#"[{"Name":"b","Path":"b","Size":3,"IsDir":false,"ID":"private"},{"Name":"a","Path":"a","Size":-1,"IsDir":true}]"#;
            let rows=normalize_listing(raw).unwrap();
            assert_eq!(rows,json!([{"name":"a","kind":"folder"},{"name":"b","kind":"file","bytes":3}]).as_array().unwrap().clone());
            assert!(normalize_listing(br#"[{"Name":"a","Path":"a","Size":1,"IsDir":false},{"Name":"A","Path":"A","Size":1,"IsDir":false}]"#).is_err());
            assert!(normalize_listing(br#"[{"Name":"a","Path":"dir/a","Size":1,"IsDir":false}]"#).is_err());
            let mut r=Browse{operation:"cloud-folder-browse-v1".into(),profile:"/missing".into(),limit:40,offset:None,snapshot_sha256:None,confirm:"wrong".into()};
            assert!(browse_scope(&r,1).is_ok());
            for role in [0,2,3,4,5]{assert!(browse_scope(&r,role).is_err());}
            r.offset=Some(1);assert!(browse_scope(&r,1).is_err());
            r.snapshot_sha256=Some("a".repeat(64));assert!(browse_scope(&r,1).is_ok());
            r.limit=41;assert!(browse_scope(&r,1).is_err());
        }
        #[test]fn scoped_roles_require_exclusive_credentials_and_bounded_sizes(){
            let mut r:Request=serde_json::from_value(json!({"profile":"/x/p","remote":"icloud:a.age","bytes":3,
                "sha256":"a".repeat(64),"destination":"/x/new.age","recipient":"age1example"})).unwrap();
            assert!(request_valid(&r,1).is_ok());
            for role in [0,2,3,4,5]{assert!(request_valid(&r,role).is_err());}
            r.recipient=None;r.identity=Some("/x/key".into());assert!(request_valid(&r,3).is_ok());
            r.remote="icloud:../x.age".into();assert!(request_valid(&r,3).is_err());
            r.remote="icloud:a.age".into();r.bytes=16*1024*1024+1;assert!(request_valid(&r,3).is_err());
        }
    }
}
fn execute(role:u32,body:&[u8])->Result<Value>{
    #[cfg(target_os="linux")]{match role{1|3=>linux::run(role,body),2|4=>write::run(role,body),_=>Err("Unsupported iCloud role".into())}}
    #[cfg(not(target_os="linux"))]{let _=body;Err("Signed iCloud candidate requires Linux".into())}
}
#[no_mangle]pub extern "C" fn multi_backup_plugin_abi()->u32{1}
#[no_mangle]pub extern "C" fn multi_backup_plugin_probe()->i32{0}
/// # Safety
/// Caller owns valid disjoint request and receipt buffers.
#[no_mangle]pub unsafe extern "C" fn multi_backup_plugin_execute_v2(role:u32,ptr:*const u8,len:usize,out:*mut u8,cap:usize,out_len:*mut usize)->i32{
    if ptr.is_null()||len==0||len>MAX_REQUEST{return 2;}
    let body=unsafe{std::slice::from_raw_parts(ptr,len)};
    match std::panic::catch_unwind(||execute(role,body)){
        Ok(Ok(value))=>unsafe{encode_receipt(&value,out,cap,out_len)},_=>3
    }
}
#[cfg(test)]mod tests{
    #[test]fn reject_empty_requests_and_all_unsupported_roles(){
        for role in 0..=5{assert!(super::execute(role,b"{}").is_err());}
    }
}
