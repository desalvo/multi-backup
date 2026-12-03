//! Signed Redis/Valkey RDB snapshot candidate, local protected Unix socket.
use serde::Deserialize;
use std::path::PathBuf;
use multi_backup_core::dynamic_task::{MAX_REQUEST,encode_receipt};
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct Backup{profile:PathBuf,recipient:String,destination:PathBuf}
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct Restore{profile:PathBuf,archive:PathBuf,identity:PathBuf,bytes:u64,sha256:String,confirm:String}
#[cfg(target_os="linux")]
#[path="../../database-snapshot-common/linux.rs"]mod common;
#[cfg(target_os="linux")]
mod linux{
    use super::*;
    use crate::common as c;
    use multi_backup_core::plugin_diagnostics::{self as diag,Phase,Outcome};
    use std::{fs,path::Path,process::Command,os::unix::fs::{FileTypeExt,MetadataExt}};
    use zeroize::Zeroizing;
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Source{ram_stage:PathBuf,socket:PathBuf,socket_dev:u64,socket_ino:u64,
        username:Option<String>,password_file:PathBuf}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Target{ram_stage:PathBuf,destination:PathBuf}
    fn socket(p:&Source)->Result<()>{
        c::parent(&p.socket)?;
        let m=fs::symlink_metadata(&p.socket)?;
        if !m.file_type().is_socket()||m.uid()!=unsafe{libc::geteuid()}||m.mode()&0o077!=0||
           m.dev()!=p.socket_dev||m.ino()!=p.socket_ino{return Err("Pinned private Redis socket mismatch".into());}
        Ok(())
    }
    fn check(path:&Path)->Result<()>{
        c::open_snapshot(path)?;
        let mut cmd=Command::new("/usr/bin/redis-check-rdb");cmd.arg(path);
        c::run(cmd)?;Ok(())
    }
    pub fn backup(r:Backup)->Result<serde_json::Value>{
        let p:Source=c::profile(&r.profile)?;socket(&p)?;
        let proof=c::ram_proof(&p.ram_stage)?;
        c::parent(&p.password_file)?;c::parent(&r.destination)?;c::absent(&r.destination)?;
        let raw=Zeroizing::new(multi_backup_core::protected_config::read_owner_only(&p.password_file,1024)?);
        let password=Zeroizing::new(std::str::from_utf8(&raw)?.to_owned());
        if password.is_empty()||password.chars().any(|v|matches!(v,'\n'|'\r'|'\0')){return Err("Invalid private Redis credential".into());}
        let stage=tempfile::Builder::new().prefix("mb-redis-").tempdir_in(&p.ram_stage)?;
        let file=stage.path().join("snapshot.rdb");
        let mut cmd=Command::new("/usr/bin/redis-cli");
        cmd.arg("-s").arg(&p.socket).env("REDISCLI_AUTH",password.as_str());
        if let Some(user)=p.username.as_ref(){
            if user.is_empty()||user.len()>128||!user.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'-'|b'_')){
                return Err("Invalid ACL username".into());
            }
            cmd.arg("--user").arg(user);
        }
        cmd.arg("--rdb").arg(&file);
        diag::observe(Phase::Transfer,Some("redis"),||c::run(cmd))?;
        // Credential never travels through argv, a receipt or diagnostic event.
        if c::ram_proof(&p.ram_stage)?!=proof{return Err("RAM stage changed".into());}
        socket(&p)?;diag::observe(Phase::Integrity,Some("redis"),||check(&file))?;
        let (bytes,sha256,ciphertext_bytes,ciphertext_sha256)=diag::observe(Phase::Verify,Some("redis"),||c::seal(&file,&r.destination,&r.recipient))?;
        diag::record_bytes(Phase::Transfer,Outcome::Success,"redis",bytes,0);
        Ok(serde_json::json!({"plugin":"redis","direction":"b-in","bytes":bytes,"sha256":sha256,
            "ciphertext_bytes":ciphertext_bytes,"ciphertext_sha256":ciphertext_sha256,
            "native_rdb":true,"integrity_check":true,"stage":"preview"}))
    }
    pub fn restore(r:Restore)->Result<serde_json::Value>{
        let p:Target=c::profile(&r.profile)?;
        if r.confirm!=format!("NEW-REDIS-RDB:{}",p.destination.display())||
           p.destination.extension().and_then(|v|v.to_str())!=Some("rdb"){return Err("Exact new RDB confirmation required".into());}
        c::parent(&p.destination)?;c::absent(&p.destination)?;
        let proof=c::ram_proof(&p.ram_stage)?;
        let data=diag::observe(Phase::Integrity,Some("redis"),||c::decrypt(&r.archive,&r.identity,r.bytes,&r.sha256))?;
        let stage=tempfile::Builder::new().prefix("mb-redis-").tempdir_in(&p.ram_stage)?;
        let file=stage.path().join("verified.rdb");c::write_new(&file,&data)?;check(&file)?;
        if c::ram_proof(&p.ram_stage)?!=proof{return Err("RAM stage changed".into());}
        c::publish_file(&p.destination,&data,r.bytes,&r.sha256)?;
        Ok(serde_json::json!({"plugin":"redis","direction":"r-out","bytes":r.bytes,"sha256":r.sha256,
            "native_rdb":true,"integrity_check":true,"age_authenticated":true,
            "create_only":true,"independent_readback":true,"stage":"preview"}))
    }
}
fn execute(role:u32,body:&[u8])->Result<serde_json::Value>{
    #[cfg(target_os="linux")]
    {match role{1=>linux::backup(serde_json::from_slice(body)?),4=>linux::restore(serde_json::from_slice(body)?),_=>Err("Unsupported Redis role".into())}}
    #[cfg(not(target_os="linux"))]
    {let _=(role,body);Err("Redis snapshot worker candidate requires Linux".into())}
}
#[no_mangle]pub extern "C" fn multi_backup_plugin_abi()->u32{1}
#[no_mangle]pub extern "C" fn multi_backup_plugin_probe()->i32{0}
/// # Safety
/// Caller owns valid disjoint input and output buffers.
#[no_mangle]pub unsafe extern "C" fn multi_backup_plugin_execute_v2(role:u32,ptr:*const u8,len:usize,
    out:*mut u8,cap:usize,out_len:*mut usize)->i32{
    if ptr.is_null()||len==0||len>MAX_REQUEST{return 2;}
    let body=unsafe{std::slice::from_raw_parts(ptr,len)};
    match std::panic::catch_unwind(||execute(role,body)){
        Ok(Ok(value))=>unsafe{encode_receipt(&value,out,cap,out_len)},_=>3
    }
}
#[cfg(test)]mod tests{
    #[test]fn rejects_unknown_roles_and_incomplete_requests(){
        for role in 0..=5{assert!(super::execute(role,b"{}").is_err());}
    }
}
