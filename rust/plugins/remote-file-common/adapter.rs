//! Exact bounded signed remote object bridge shared by S3 and DAV modules.
use serde::Deserialize;
use serde_json::{json,Value};
use std::path::PathBuf;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[cfg(target_os="linux")]
#[path="../database-snapshot-common/linux.rs"]mod common;
#[cfg(target_os="linux")]
mod linux{
    use super::*;
    use crate::adapter::common as c;
    use multi_backup_core::{cloud_drive,cloud_dav,https_object,protected_config,s3_vault,webdav_output};
    use zeroize::{Zeroize,Zeroizing};
    use std::{io::{Cursor,Write},path::Path,fs::File};
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Profile{provider:String,config:PathBuf,credential:PathBuf,access:String}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct KdriveConfig{drive_id:String,endpoint:String,username:String}
    fn kdrive_config(raw:&[u8])->Result<webdav_output::Config>{
        let c:KdriveConfig=serde_json::from_slice(raw)?;
        if c.drive_id.is_empty()||c.drive_id.len()>20||c.drive_id.starts_with('0')||
           !c.drive_id.bytes().all(|b|b.is_ascii_digit()){
            return Err("Explicit numeric kDrive ID required".into());
        }
        let prefix=format!("https://{}.connect.kdrive.infomaniak.com/",c.drive_id);
        let path=c.endpoint.strip_prefix(&prefix).ok_or("kDrive HTTPS host mismatch")?;
        if path.is_empty()||path.len()>768||!path.ends_with('/')||
           path.strip_suffix('/').is_none_or(|p|p.split('/').any(|part|part.is_empty()||part.starts_with('.')||
             !part.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'-'|b'_'|b'.')))){
            return Err("Canonical dedicated kDrive HTTPS folder required".into());
        }
        Ok(webdav_output::Config{endpoint:c.endpoint,username:c.username})
    }
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Credential{password:Option<String>,access_key:Option<String>,secret_key:Option<String>,session_token:Option<String>}
    impl Drop for Credential{fn drop(&mut self){for v in [&mut self.password,&mut self.access_key,&mut self.secret_key,&mut self.session_token]{if let Some(s)=v.as_mut(){s.zeroize();}}}}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Request{profile:PathBuf,object:String,version:Option<String>,bytes:u64,sha256:String,
        destination:Option<PathBuf>,archive:Option<PathBuf>,identity:Option<PathBuf>,recipient:Option<String>,confirm:Option<String>,rate:Option<u64>}
    fn secret(path:&Path)->Result<()>{c::parent(path)?;let _key=Zeroizing::new(protected_config::read_owner_only(path,65536)?);Ok(())}
    fn separate(p:&Profile,r:&Request)->Result<()>{
        let mut inputs=vec![&r.profile,&p.config,&p.credential];
        if let Some(v)=r.identity.as_ref(){inputs.push(v);}
        if let Some(v)=r.archive.as_ref(){inputs.push(v);}
        for (i,a) in inputs.iter().enumerate(){if inputs[..i].contains(a){return Err("Protected inputs must be distinct".into());}}
        Ok(())
    }
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct DirectoryRequest{
        operation:String,profile:PathBuf,filename:String,identity:PathBuf,confirm:String,
        source:Option<PathBuf>,destination:Option<PathBuf>,recipient:Option<String>,
        expected_bytes:Option<u64>,expected_sha256:Option<String>,rate:Option<u64>,
        #[serde(default)]source_snapshot_attested:bool
    }
    fn directory_task(id:&str,role:u32,body:&[u8])->Result<Value>{
        use std::{ffi::CString,os::unix::{ffi::OsStrExt,fs::MetadataExt,io::AsRawFd}};
        if !matches!(id,"webdav"|"owncloud"|"nextcloud"){return Err("DAV directory operation unavailable for this provider".into());}
        let r:DirectoryRequest=serde_json::from_slice(body)?;
        let write=role==2&&r.operation=="dav-directory-backup-v1";
        let read=role==3&&r.operation=="dav-directory-recover-v1";
        if !(write||read){return Err("Directory operation and role differ".into());}
        if write&&!(r.source.is_some()&&r.destination.is_none()&&r.recipient.is_some()&&r.expected_bytes.is_none()&&r.expected_sha256.is_none()&&r.source_snapshot_attested)
        ||read&&!(r.source.is_none()&&r.destination.is_some()&&r.recipient.is_none()&&r.expected_bytes.is_some()&&r.expected_sha256.is_some()&&!r.source_snapshot_attested){
            return Err("Exact directory request required".into());
        }
        let p:Profile=c::profile(&r.profile)?;
        if p.provider!=id||p.access!=if write{"archive-write"}else{"recovery-read"}{
            return Err("Signed DAV directory profile mismatch".into());
        }
        let inputs=[&r.profile,&p.config,&p.credential,&r.identity];
        for (i,path) in inputs.iter().enumerate(){if inputs[..i].contains(path){return Err("Distinct private directory-task inputs required".into());}c::parent(path)?;}
        secret(&r.identity)?;
        let raw=Zeroizing::new(protected_config::read_owner_only(&p.config,16384)?);
        let credential:Credential=c::profile(&p.credential)?;
        if credential.access_key.is_some()||credential.secret_key.is_some()||credential.session_token.is_some(){return Err("DAV password only".into());}
        let password=credential.password.as_deref().ok_or("Password required")?;
        let (cfg,rate)=if id=="webdav"{(serde_json::from_slice(&raw)?,r.rate)}else{
            let cfg:cloud_dav::Config=serde_json::from_slice(&raw)?;
            if r.rate.is_some(){return Err("Vendor rate is configured in private profile".into());}
            (cfg.signed_webdav(id)?,cfg.max_transfer_bps)
        };
        if write{
            let source=r.source.as_deref().ok_or("Missing source")?;
            c::private_dir(source)?;
            if inputs.iter().any(|path|path.starts_with(source))||
               ["/etc","/proc","/sys","/dev","/boot","/usr","/run"].iter().any(|p|source.starts_with(p)){
                return Err("Directory source overlaps protected inputs or system tree".into());
            }
            if r.confirm!=format!("NEW-DAV-ARCHIVE:{}:{}:{}",cfg.endpoint,cfg.username,r.filename){
                return Err("Exact new DAV archive confirmation required".into());
            }
            let receipt=webdav_output::signed_backup_directory(cfg,source,&r.filename,r.recipient.as_deref().ok_or("Missing recipient")?,&r.identity,rate,password,id=="webdav")?;
            let mut out=serde_json::to_value(receipt)?;
            out["plugin"]=json!(id);out["direction"]=json!("b-out");out["operation"]=json!(r.operation);
            out["provider"]=json!(id);out["vendor_status_verified"]=json!(id!="webdav");
            return Ok(out);
        }
        let dest=r.destination.as_deref().ok_or("Missing destination")?;
        let parent=c::parent(dest)?;c::absent(dest)?;
        if r.confirm!=format!("NEW-DAV-RECOVERY:{}:{}:{}:{}",cfg.endpoint,cfg.username,r.filename,dest.display()){
            return Err("Exact new DAV recovery confirmation required".into());
        }
        let parent_fd=File::open(parent)?;let original=parent_fd.metadata()?;
        let stage=tempfile::Builder::new().prefix(".mb-dav-recovery-").tempdir_in(parent)?;
        let tree=stage.path().join("tree");
        let bytes=r.expected_bytes.ok_or("Missing ciphertext length")?;
        let sha=r.expected_sha256.as_deref().ok_or("Missing ciphertext digest")?;
        let count=webdav_output::signed_recover_directory(cfg,&r.filename,&r.identity,&tree,bytes,sha,rate,password)?;
        let stage_fd=File::open(stage.path())?;
        c::private_dir(parent)?;let current=std::fs::metadata(parent)?;
        if original.dev()!=current.dev()||original.ino()!=current.ino(){return Err("Recovery parent changed".into());}
        let from=CString::new("tree")?;
        let to=CString::new(dest.file_name().ok_or("Missing destination name")?.as_bytes())?;
        if unsafe{libc::syscall(libc::SYS_renameat2,stage_fd.as_raw_fd(),from.as_ptr(),parent_fd.as_raw_fd(),to.as_ptr(),libc::RENAME_NOREPLACE)}!=0{
            return Err("Exclusive DAV directory publication refused".into());
        }
        stage_fd.sync_all()?;parent_fd.sync_all()?;
        Ok(json!({"plugin":id,"provider":id,"direction":"r-in","operation":r.operation,
            "restored_members":count,"ciphertext_bytes":bytes,"ciphertext_sha256":sha,
            "age_verified":true,"create_only":true,"vendor_status_verified":id!="webdav"}))
    }
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct ChunkRequest{
        operation:String,profile:PathBuf,filename:String,root:PathBuf,identity:PathBuf,
        storage_id:String,expected_bytes:u64,expected_sha256:String,
        label:Option<String>,backup_id:Option<String>,new_filename:Option<String>,
        confirm:Option<String>,rate:Option<u64>
    }
    fn chunk_task(id:&str,role:u32,body:&[u8])->Result<Value>{
        if !matches!(id,"webdav"|"owncloud"|"nextcloud"){return Err("DAV chunk operation unavailable".into());}
        let r:ChunkRequest=serde_json::from_slice(body)?;
        let backup=role==1&&r.operation=="dav-chunk-backup-v1";
        let restore=role==4&&r.operation=="dav-chunk-restore-v1";
        if !(backup||restore)||r.expected_bytes==0||r.expected_bytes>1_099_511_627_776||
            cloud_drive::backup_digest(&r.expected_sha256)?!=r.expected_sha256||
            (backup&&!(r.label.as_ref().is_some_and(|s|!s.trim().is_empty()&&s.len()<=256)&&r.backup_id.is_none()&&r.new_filename.is_none()&&r.confirm.is_none()))||
            (restore&&!(r.label.is_none()&&r.backup_id.as_ref().is_some_and(|v|cloud_drive::backup_digest(v).is_ok())&&r.new_filename.is_some()&&r.confirm.is_some())){
            return Err("Exact typed DAV chunk request required".into());
        }
        let p:Profile=c::profile(&r.profile)?;
        if p.provider!=id||p.access!=if backup{"backup-read"}else{"restore-write"}{
            return Err("Signed DAV chunk profile mismatch".into());
        }
        let inputs=[&r.profile,&p.config,&p.credential,&r.identity];
        c::private_dir(&r.root)?;
        for (i,path) in inputs.iter().enumerate(){
            if inputs[..i].contains(path)||path.starts_with(&r.root){return Err("Distinct private chunk inputs outside store required".into());}
            c::parent(path)?;
        }
        secret(&r.identity)?;
        let store=multi_backup_core::chunk_store::Store::open(&r.root,&r.identity)?;
        if store.storage_id()!=r.storage_id{return Err("Exact authenticated storage ID required".into());}
        drop(store);
        let raw=Zeroizing::new(protected_config::read_owner_only(&p.config,16384)?);
        let credential:Credential=c::profile(&p.credential)?;
        if credential.access_key.is_some()||credential.secret_key.is_some()||credential.session_token.is_some(){return Err("DAV password only".into());}
        let password=credential.password.as_deref().ok_or("Password required")?;
        let (cfg,rate)=if id=="webdav"{(serde_json::from_slice(&raw)?,r.rate)}else{
            let cfg:cloud_dav::Config=serde_json::from_slice(&raw)?;
            if r.rate.is_some(){return Err("Vendor rate is configured in private profile".into());}
            (cfg.signed_webdav(id)?,cfg.max_transfer_bps)
        };
        if backup{
            let result=webdav_output::signed_backup_pinned_file(cfg,id,&r.filename,r.expected_bytes,&r.expected_sha256,&r.root,&r.identity,r.label.as_deref().ok_or("Missing label")?,rate,password)?;
            let mut out=serde_json::to_value(result)?;
            out["plugin"]=json!(id);out["direction"]=json!("b-in");out["operation"]=json!(r.operation);out["verified"]=json!(true);
            return Ok(out);
        }
        let target=r.new_filename.as_deref().ok_or("Missing target")?;
        if r.confirm.as_deref()!=Some(format!("NEW-DAV:{}:{}:{}:{}",id,cfg.endpoint,cfg.username,target).as_str()){
            return Err("Exact DAV chunk recovery confirmation required".into());
        }
        let mut out=webdav_output::signed_restore_pinned_file(cfg,id,&r.filename,target,r.expected_bytes,&r.expected_sha256,&r.root,&r.identity,r.backup_id.as_deref().ok_or("Missing backup ID")?,rate,password)?;
        out["plugin"]=json!(id);out["direction"]=json!("r-out");out["operation"]=json!(r.operation);
        Ok(out)
    }
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct PortableRequest{
        operation:String,profile:PathBuf,directory:String,identity:PathBuf,workspace:PathBuf,
        backup_id:String,index_sha256:String,max_bytes:u64,destination:Option<PathBuf>,
        #[serde(default)]selections:Vec<String>,confirm:Option<String>,rate:Option<u64>
    }
    fn portable_task(id:&str,role:u32,body:&[u8])->Result<Value>{
        use std::{ffi::CString,os::unix::{ffi::OsStrExt,fs::MetadataExt,io::AsRawFd}};
        if role!=3||!matches!(id,"webdav"|"owncloud"|"nextcloud"){return Err("Signed portable recovery requires DAV R-In".into());}
        let r:PortableRequest=serde_json::from_slice(body)?;
        let restore=r.operation=="dav-portable-restore-v1";
        if (!restore&&r.operation!="dav-portable-inspect-v1")||
            (restore!=(r.destination.is_some()&&r.confirm.is_some()))||
            (!restore&&(r.destination.is_some()||r.confirm.is_some()||!r.selections.is_empty()))||
            r.selections.len()>1000||r.max_bytes==0||r.max_bytes>32*1024*1024*1024{
            return Err("Invalid signed portable scope".into());
        }
        let p:Profile=c::profile(&r.profile)?;
        if p.provider!=id||p.access!="recovery-read"{return Err("Signed DAV portable profile mismatch".into());}
        let inputs=[&r.profile,&p.config,&p.credential,&r.identity];
        c::private_dir(&r.workspace)?;
        for (i,path) in inputs.iter().enumerate(){
            if inputs[..i].contains(path)||path.starts_with(&r.workspace){return Err("Distinct private portable inputs outside workspace required".into());}
            c::parent(path)?;
        }
        secret(&r.identity)?;
        let raw=Zeroizing::new(protected_config::read_owner_only(&p.config,16384)?);
        let credential:Credential=c::profile(&p.credential)?;
        if credential.access_key.is_some()||credential.secret_key.is_some()||credential.session_token.is_some(){return Err("DAV password only".into());}
        let password=credential.password.as_deref().ok_or("Password required")?;
        let (cfg,rate)=if id=="webdav"{(serde_json::from_slice(&raw)?,r.rate)}else{
            let cfg:cloud_dav::Config=serde_json::from_slice(&raw)?;
            if r.rate.is_some(){return Err("Vendor rate is configured in private profile".into());}
            (cfg.signed_webdav(id)?,cfg.max_transfer_bps)
        };
        let confirmation=r.destination.as_ref().map(|d|format!("NEW-DAV-PORTABLE:{}:{}:{}:{}:{}",cfg.endpoint,cfg.username,r.directory,r.backup_id,d.display()));
        if r.confirm!=confirmation{return Err("Exact new DAV portable target confirmation required".into());}
        let reader=webdav_output::SignedBundleReader::new(cfg,rate,password)?;
        let work=|destination:Option<&Path>|multi_backup_core::cloud_recovery::signed_portable_with(id,&r.directory,&r.identity,&r.workspace,r.max_bytes,&r.backup_id,&r.index_sha256,destination,&r.selections,|path,out,cap|reader.download(path,out,cap));
        let mut out=if let Some(dest)=r.destination.as_deref(){
            let parent=c::parent(dest)?;c::absent(dest)?;
            if dest.starts_with(&r.workspace)||r.workspace.starts_with(dest)||inputs.iter().any(|p|p.starts_with(dest)){
                return Err("Portable restore target overlaps workspace or protected inputs".into());
            }
            let parent_fd=File::open(parent)?;let original=parent_fd.metadata()?;
            let stage=tempfile::Builder::new().prefix(".mb-dav-portable-").tempdir_in(parent)?;
            let tree=stage.path().join("tree");
            let mut receipt=work(Some(&tree))?;
            let stage_fd=File::open(stage.path())?;
            c::private_dir(parent)?;let current=std::fs::metadata(parent)?;
            if original.dev()!=current.dev()||original.ino()!=current.ino(){return Err("Portable recovery parent changed".into());}
            let from=CString::new("tree")?;
            let to=CString::new(dest.file_name().ok_or("Missing destination name")?.as_bytes())?;
            if unsafe{libc::syscall(libc::SYS_renameat2,stage_fd.as_raw_fd(),from.as_ptr(),parent_fd.as_raw_fd(),to.as_ptr(),libc::RENAME_NOREPLACE)}!=0{
                return Err("Exclusive DAV portable publication refused".into());
            }
            stage_fd.sync_all()?;parent_fd.sync_all()?;
            receipt["create_only"]=json!(true);receipt["new_restore_directory"]=json!(dest);receipt
        }else{work(None)?};
        out["plugin"]=json!(id);out["direction"]=json!("r-in");out["operation"]=json!(r.operation);out["vendor_status_verified"]=json!(id!="webdav");Ok(out)
    }
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct S3ChunkRequest{
        operation:String,profile:PathBuf,root:PathBuf,identity:PathBuf,storage_id:String,
        object:String,expected_bytes:u64,expected_sha256:String,
        #[serde(default)]top_namespace:String,
        version:Option<String>,label:Option<String>,source_config:Option<PathBuf>,
        backup_id:Option<String>,new_key:Option<String>,confirm:Option<String>
    }
    fn s3_chunk_task(id:&str,role:u32,body:&[u8])->Result<Value>{
        if id!="s3"{return Err("S3 chunk task requires fixed S3 provider".into());}
        let r:S3ChunkRequest=serde_json::from_slice(body)?;
        let read=role==1&&r.operation=="s3-chunk-backup-v1";
        let write=role==4&&r.operation=="s3-chunk-restore-v1";
        if !(read||write)||r.expected_bytes==0||r.expected_bytes>1_099_511_627_776||
            cloud_drive::backup_digest(&r.expected_sha256)?!=r.expected_sha256||
            (read&&!(r.version.is_some()&&r.label.is_some()&&r.source_config.is_none()&&r.backup_id.is_none()&&r.new_key.is_none()&&r.confirm.is_none()))||
            (write&&!(r.version.is_none()&&r.label.is_none()&&r.source_config.is_some()&&r.backup_id.as_ref().is_some_and(|s|cloud_drive::backup_digest(s).is_ok_and(|v|v==*s))&&r.new_key.is_some()&&r.confirm.is_some())){
            return Err("Exact typed S3 chunk scope required".into());
        }
        let p:Profile=c::profile(&r.profile)?;
        if p.provider!=id||p.access!=if read{"backup-read"}else{"restore-write"}{
            return Err("Signed S3 chunk profile mismatch".into());
        }
        c::private_dir(&r.root)?;
        let mut inputs=vec![&r.profile,&p.config,&p.credential,&r.identity];
        if let Some(s)=r.source_config.as_ref(){inputs.push(s);}
        for (i,path) in inputs.iter().enumerate(){
            if inputs[..i].contains(path)||path.starts_with(&r.root)||r.root.starts_with(path){return Err("Distinct private S3 inputs outside store required".into());}
            c::parent(path)?;
        }
        secret(&r.identity)?;
        let store=multi_backup_core::chunk_store::Store::open(&r.root,&r.identity)?;
        if store.storage_id()!=r.storage_id{return Err("Exact authenticated storage ID required".into());}
        drop(store);
        let cfg:s3_vault::Config=c::profile(&p.config)?;
        if cfg.allow_loopback_http_for_testing||!cfg.endpoint.starts_with("https://"){return Err("Signed S3 requires HTTPS".into());}
        let key:Credential=c::profile(&p.credential)?;
        if key.password.is_some(){return Err("Explicit scoped S3 credential required".into());}
        let client=s3_vault::SignedFileClient::new(&cfg,key.access_key.as_deref().ok_or("Missing access key")?,
            key.secret_key.as_deref().ok_or("Missing secret key")?,key.session_token.as_deref(),write)?;
        let mut out=if read{
            let record=client.backup_to_store(&r.object,r.version.as_deref().ok_or("Missing version")?,r.expected_bytes,
                &r.expected_sha256,&r.root,&r.identity,r.label.as_deref().ok_or("Missing label")?,&r.top_namespace)?;
            let mut out=serde_json::to_value(record)?;out["verified"]=json!(true);out
        }else{
            let source:s3_vault::Config=c::profile(r.source_config.as_deref().ok_or("Missing source descriptor")?)?;
            if source.allow_loopback_http_for_testing||!source.endpoint.starts_with("https://"){return Err("Signed S3 source descriptor must use HTTPS".into());}
            client.restore_from_store(&source,&r.object,r.new_key.as_deref().ok_or("Missing target")?,r.expected_bytes,
                &r.expected_sha256,&r.root,&r.identity,r.backup_id.as_deref().ok_or("Missing backup ID")?,
                &r.top_namespace,r.confirm.as_deref().ok_or("Missing confirmation")?)?
        };
        out["plugin"]=json!(id);out["direction"]=json!(if read{"b-in"}else{"r-out"});out["operation"]=json!(r.operation);Ok(out)
    }
    pub fn run(id:&str,role:u32,body:&[u8])->Result<Value>{
        let envelope:Value=serde_json::from_slice(body)?;
        match envelope.get("operation").and_then(Value::as_str){
            Some("dav-chunk-backup-v1"|"dav-chunk-restore-v1")=>return chunk_task(id,role,body),
            Some("dav-portable-inspect-v1"|"dav-portable-restore-v1")=>return portable_task(id,role,body),
            Some("s3-chunk-backup-v1"|"s3-chunk-restore-v1")=>return s3_chunk_task(id,role,body),
            Some(_)=>return directory_task(id,role,body),
            None=>{if envelope.get("operation").is_some(){return Err("Invalid DAV operation".into());}}
        }
        let r:Request=serde_json::from_slice(body)?;
        let write=matches!(role,2|4);
        let max=if matches!(role,1|4){8*1024*1024}else{16*1024*1024};
        let valid=match role{
            1=>r.destination.is_some()&&r.recipient.is_some()&&r.version.is_some()&&r.identity.is_none()&&r.archive.is_none()&&r.confirm.is_none(),
            3=>r.destination.is_some()&&r.identity.is_some()&&r.version.is_some()&&r.recipient.is_none()&&r.archive.is_none()&&r.confirm.is_none()&&r.object.ends_with(".age"),
            2|4=>r.destination.is_none()&&r.archive.is_some()&&r.identity.is_some()&&r.confirm.is_some()&&r.version.is_none()&&r.recipient.is_none(),
            _=>false
        };
        if !valid||r.bytes==0||r.bytes>max||r.object.is_empty()||r.object.len()>512||
           !r.object.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'/'|b'.'|b'-'|b'_'))||
           r.object.split('/').any(|s|s.is_empty()||s.starts_with('.')||s.contains(".."))||
           (id!="s3"&&r.object.contains('/')){return Err("Invalid exact bounded object request".into());}
        if write&&!(if role==2{r.object.starts_with(if id=="s3"{"archive/"}else{"archive-"})&&r.object.ends_with(".age")}
                     else{r.object.starts_with(if id=="s3"{"restored/"}else{"restored-"})}){
            return Err("New archive or restored namespace required".into());
        }
        let sha=cloud_drive::backup_digest(&r.sha256)?;
        let p:Profile=c::profile(&r.profile)?;
        let access=match role{1=>"backup-read",2=>"archive-write",3=>"recovery-read",4=>"restore-write",_=>return Err("Unknown role".into())};
        if p.provider!=id||p.access!=access{return Err("Signed provider or role profile mismatch".into());}
        separate(&p,&r)?;
        c::parent(&p.config)?;
        let raw=Zeroizing::new(protected_config::read_owner_only(&p.config,16384)?);
        let credential:Credential=c::profile(&p.credential)?;
        if let Some(key)=r.identity.as_deref(){secret(key)?;}
        let s3;let dav;let read_rate;
        if id=="s3"{
            if credential.password.is_some()||r.rate.is_some(){return Err("S3 uses explicit scoped key pair; rate not supported".into());}
            let cfg:s3_vault::Config=serde_json::from_slice(&raw)?;
            if cfg.allow_loopback_http_for_testing{return Err("Signed S3 requires HTTPS".into());}
            s3=Some(s3_vault::SignedFileClient::new(&cfg,credential.access_key.as_deref().ok_or("Access key required")?,
                credential.secret_key.as_deref().ok_or("Secret key required")?,credential.session_token.as_deref(),write)?);dav=None;read_rate=None;
        }else{
            if credential.access_key.is_some()||credential.secret_key.is_some()||credential.session_token.is_some(){return Err("DAV password only".into());}
            let (cfg,rate)=if id=="webdav"{(serde_json::from_slice(&raw)?,r.rate)}
            else if id=="kdrive"{(kdrive_config(&raw)?,r.rate)}else{
                let cfg:cloud_dav::Config=serde_json::from_slice(&raw)?;
                if r.rate.is_some(){return Err("Vendor rate is configured in private profile".into());}
                (cfg.signed_webdav(id)?,cfg.max_transfer_bps)
            };
            let password=credential.password.as_deref().ok_or("Password required")?;
            dav=Some(if id=="kdrive"{webdav_output::SignedFileClient::new_locked_transport(cfg,id,password,write,rate)?}
                else{webdav_output::SignedFileClient::new(cfg,id,password,write,rate)?});s3=None;read_rate=rate;
        }
        if !write{
            let dest=r.destination.as_deref().ok_or("Missing destination")?;
            let parent=c::parent(dest)?;c::absent(dest)?;
            if dest.extension().and_then(|s|s.to_str())!=Some("age"){return Err("New private age destination required".into());}
            let stage=tempfile::tempdir_in(parent)?;let sealed=stage.path().join("sealed.age");
            let v=r.version.as_deref().ok_or("Missing version")?;
            let response=if let Some(client)=s3.as_ref(){client.get(&r.object,v,r.bytes)?}
                else{dav.as_ref().ok_or("Missing DAV client")?.get(&r.object,v,r.bytes)?};
            let reader=multi_backup_core::execution_policy::ThrottledReader::new(response.into_reader(),multi_backup_core::execution_policy::ExecutionLimits{max_transfer_bytes_per_sec:read_rate,..Default::default()})?;
            let receipt=if role==1{
                let(n,d)=https_object::encrypt_reader(reader,r.bytes,&sha,r.recipient.as_deref().ok_or("Missing recipient")?,&sealed)?;
                json!({"ciphertext_bytes":n,"ciphertext_sha256":d,"encrypted":true})
            }else{
                https_object::recover_reader(reader,r.bytes,&sha,r.identity.as_deref().ok_or("Missing identity")?,&sealed)?;
                json!({"ciphertext_bytes":r.bytes,"ciphertext_sha256":sha,"age_authenticated":true})
            };
            File::open(&sealed)?.sync_all()?;std::fs::hard_link(&sealed,dest)?;File::open(parent)?.sync_all()?;
            let mut receipt=receipt;receipt["plugin"]=json!(id);receipt["direction"]=json!(if role==1{"b-in"}else{"r-in"});receipt["read_only"]=json!(true);Ok(receipt)
        }else{
            let archive=r.archive.as_deref().ok_or("Missing archive")?;let key=r.identity.as_deref().ok_or("Missing identity")?;
            let confirm=if let Some(client)=s3.as_ref(){client.confirm(&r.object)}else{dav.as_ref().ok_or("Missing client")?.confirm(&r.object)};
            if r.confirm.as_deref()!=Some(confirm.as_str())||archive.extension().and_then(|s|s.to_str())!=Some("age"){return Err("Exact destination confirmation required".into());}
            let data=if role==4{cloud_drive::decrypt_pinned_raw(archive,key,r.bytes,&sha)?}else{
                let mut data=Zeroizing::new(Vec::with_capacity(r.bytes as usize));
                https_object::pinned_copy(cloud_drive::private_cipher(archive)?,&mut *data,r.bytes,&sha)?;
                let stage=tempfile::tempdir_in(c::parent(archive)?)?;let verified=stage.path().join("verified.age");
                let mut f=cloud_drive::create_private_cipher(&verified)?;f.write_all(&data)?;f.sync_all()?;drop(f);
                cloud_drive::auth_age(&verified,key)?;data
            };
            let mut receipt=json!({"plugin":id,"direction":if role==2{"b-out"}else{"r-out"},"bytes":r.bytes,"sha256":sha,"encrypted":role==2,"create_only":true,"readback_verified":true});
            if let Some(client)=s3.as_ref(){let version=client.put(&r.object,&data,&sha,role==2)?;receipt["version_id"]=json!(version);receipt["compliance_locked"]=json!(role==2);}
            else{dav.as_ref().ok_or("Missing DAV client")?.put(&r.object,&data,&sha)?;}
            Ok(receipt)
        }
    }
    #[cfg(test)]mod tests{
        use super::*;
        #[test]fn chunk_operation_requires_exact_role_and_provider(){
            for (provider,role) in [("s3",1),("kdrive",4),("webdav",2),("owncloud",3),("nextcloud",0)]{
                assert!(run(provider,role,br#"{"operation":"dav-chunk-backup-v1","profile":"/missing","filename":"x","root":"/missing-store","identity":"/missing-key","storage_id":"bad","expected_bytes":1,"expected_sha256":"bad","label":"test"}"#).is_err());
            }
        }
        #[test]fn s3_chunk_rejects_wrong_role_provider_and_incomplete_body(){
            for (provider,role) in [("webdav",1),("owncloud",4),("s3",2),("s3",3),("s3",1),("s3",4)]{
                assert!(run(provider,role,br#"{"operation":"s3-chunk-backup-v1","profile":"/missing"}"#).is_err());
            }
        }
        #[test]fn portable_requires_read_only_dav_and_complete_request(){
            for (provider,role) in [("s3",3),("kdrive",3),("webdav",2),("owncloud",4),("nextcloud",1),("nextcloud",3)]{
                assert!(run(provider,role,br#"{"operation":"dav-portable-restore-v1","profile":"/missing"}"#).is_err());
            }
        }
        #[test]fn directory_operation_requires_exact_role_and_provider(){
            for (provider,role) in [("s3",2),("kdrive",3),("webdav",1),("nextcloud",4),("owncloud",0)]{
                assert!(run(provider,role,br#"{"operation":"dav-directory-backup-v1","profile":"/missing","filename":"x.tar.gz.age","identity":"/missing-key","confirm":"bad"}"#).is_err());
            }
        }
        #[test]fn kdrive_origin_is_bound_to_numeric_id(){
            let valid=|id:&str,endpoint:&str|kdrive_config(&serde_json::to_vec(&json!({"drive_id":id,"endpoint":endpoint,"username":"ci@example.invalid"})).unwrap());
            assert!(valid("123","https://123.connect.kdrive.infomaniak.com/backup/").is_ok());
            for endpoint in ["https://124.connect.kdrive.infomaniak.com/backup/","https://123.connect.kdrive.infomaniak.com.evil.invalid/backup/","https://123.connect.kdrive.infomaniak.com/","http://123.connect.kdrive.infomaniak.com/backup/","https://123.connect.kdrive.infomaniak.com/a/%2e%2e/b/","https://user@123.connect.kdrive.infomaniak.com/backup/","https://123.connect.kdrive.infomaniak.com/backup/?secret=fixture"]{
                assert!(valid("123",endpoint).is_err());
            }
            assert!(valid("00123","https://00123.connect.kdrive.infomaniak.com/backup/").is_err());
        }
    }
}
pub fn execute(id:&str,role:u32,body:&[u8])->Result<Value>{
    #[cfg(target_os="linux")]{linux::run(id,role,body)}
    #[cfg(not(target_os="linux"))]{let _=(id,role,body);Err("Signed remote file task requires Linux".into())}
}
