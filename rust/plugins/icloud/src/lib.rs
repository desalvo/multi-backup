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
        let mut data=Zeroizing::new(Vec::with_capacity(bytes as usize));
        let result=(||->Result<()>{
            part.reader(child.stdout.take().ok_or("Missing iCloud stream")?.take(bytes+1)).read_to_end(&mut *data)?;
            if data.len() as u64!=bytes||hex::encode(Sha256::digest(data.as_slice()))!=sha{
                return Err("Pinned iCloud length or SHA256 mismatch".into());
            }
            Ok(())
        })();
        if result.is_err(){let _=child.kill();}
        let status=child.wait()?;result?;
        if !status.success(){return Err("iCloud read failed".into());}
        Ok(data)
    }
    pub fn run(role:u32,body:&[u8])->Result<Value>{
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
