//! Signed standalone SSH/SFTP transport implementation.
//! Legacy static routes still exist until scheduler migration.
use multi_backup_core::dynamic_task::{MAX_REQUEST,encode_receipt};
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[cfg(target_os="linux")]
#[path="../../database-snapshot-common/linux.rs"]mod common;
#[cfg(target_os="linux")]
mod ssh_input;
#[cfg(target_os="linux")]
mod ssh_output;
#[cfg(target_os="linux")]
mod linux{
    use super::*;
    use crate::common as c;
    use crate::{ssh_input,ssh_output};
    use multi_backup_core::protected_config;
    use serde::Deserialize;
    use serde_json::{json,Value};
    use std::path::{Path,PathBuf};
    use zeroize::Zeroizing;
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Import{profile:PathBuf,root:PathBuf,identity:PathBuf,label:String,namespace:String}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Export{profile:PathBuf,source:PathBuf,filename:String,recipient:String,identity:PathBuf,confirm:String}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Recover{profile:PathBuf,filename:String,identity:PathBuf,destination:PathBuf,confirm:String}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Restore{profile:PathBuf,source_profile:PathBuf,root:PathBuf,identity:PathBuf,id:String,namespace:String,filename:String,confirm:String}
    fn secret(path:&Path)->Result<()>{
        c::parent(path)?;let _key=Zeroizing::new(protected_config::read_owner_only(path,65536)?);Ok(())
    }
    fn input(path:&Path)->Result<ssh_input::Config>{
        c::parent(path)?;let p=ssh_input::Config::load(path)?;
        secret(&p.identity_file)?;secret(&p.known_hosts_file)?;
        if p.identity_file==p.known_hosts_file||p.identity_file==path||p.known_hosts_file==path{return Err("Distinct SSH profile and pinned credentials required".into());}Ok(p)
    }
    fn output(path:&Path)->Result<ssh_output::Config>{
        c::parent(path)?;let p=ssh_output::Config::load(path)?;
        secret(&p.identity_file)?;secret(&p.known_hosts_file)?;
        if p.identity_file==p.known_hosts_file||p.identity_file==path||p.known_hosts_file==path{return Err("Distinct SSH profile and pinned credentials required".into());}Ok(p)
    }
    fn snap(id:&str)->bool{id.len()==64&&id.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))}
    fn separate(root:&Path,paths:&[&Path])->Result<()>{
        if paths.iter().any(|f|f.starts_with(root)||root.starts_with(f)){return Err("Credentials must be separate from source/store".into());}Ok(())
    }
    pub fn run(role:u32,body:&[u8])->Result<Value>{
        match role{
            1=>{
                let r:Import=serde_json::from_slice(body)?;let p=input(&r.profile)?;
                c::private_dir(&r.root)?;secret(&r.identity)?;
                separate(&r.root,&[&r.profile,&r.identity,&p.identity_file,&p.known_hosts_file])?;
                let b=ssh_input::backup_file(&p,&r.root,&r.identity,&r.label,&r.namespace)?;
                Ok(json!({"plugin":"ssh","direction":"b-in","id":b.id,"verified":true}))
            }
            2=>{
                let r:Export=serde_json::from_slice(body)?;let p=output(&r.profile)?;
                c::private_dir(&r.source)?;secret(&r.identity)?;
                separate(&r.source,&[&r.profile,&r.identity,&p.identity_file,&p.known_hosts_file])?;
                if r.confirm!=format!("NEW-SSH:{}:{}:{}:{}/{}",p.host,p.port,p.user,p.remote_directory,r.filename){return Err("Exact remote archive confirmation required".into());}
                let b=ssh_output::backup(&p,&r.source,&r.filename,&r.recipient,&r.identity)?;
                Ok(json!({"plugin":"ssh","direction":"b-out","bytes":b.bytes,"sha256":b.sha256,"encrypted":b.encrypted,"create_only":b.create_only,"readback_verified":b.independent_remote_readback}))
            }
            3=>{
                let r:Recover=serde_json::from_slice(body)?;let p=output(&r.profile)?;
                secret(&r.identity)?;c::parent(&r.destination)?;c::absent(&r.destination)?;
                separate(&r.destination,&[&r.profile,&r.identity,&p.identity_file,&p.known_hosts_file])?;
                if r.confirm!=format!("NEW-SSH-LOCAL:{}",r.destination.display()){return Err("Exact local recovery confirmation required".into());}
                let n=ssh_output::restore(&p,&r.filename,&r.identity,&r.destination)?;
                Ok(json!({"plugin":"ssh","direction":"r-in","restored_members":n,"verified":true,"create_only":true}))
            }
            4=>{
                let r:Restore=serde_json::from_slice(body)?;let p=output(&r.profile)?;let source=input(&r.source_profile)?;
                c::private_dir(&r.root)?;secret(&r.identity)?;
                if !snap(&r.id){return Err("Pinned snapshot required".into());}
                separate(&r.root,&[&r.profile,&r.source_profile,&r.identity,&p.identity_file,&p.known_hosts_file,&source.identity_file,&source.known_hosts_file])?;
                let proof=ssh_output::restore_pinned_source(&source,&p,&r.filename,&r.root,&r.identity,&r.id,&r.namespace,&r.confirm)?;
                if proof["create_only"]!=true||proof["independent_remote_readback"]!=true{return Err("Missing restore proof".into());}
                Ok(json!({"plugin":"ssh","direction":"r-out","create_only":true,"readback_verified":true,"plaintext_spool":false}))
            }
            _=>Err("Unknown SSH role".into())
        }
    }
}
fn execute(role:u32,body:&[u8])->Result<serde_json::Value>{
    #[cfg(target_os="linux")]{linux::run(role,body)}
    #[cfg(not(target_os="linux"))]{let _=(role,body);Err("SSH signed task candidate requires Linux".into())}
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
#[cfg(test)]mod tests{#[test]fn deny_incomplete_and_unknown_roles(){for role in 0..=5{assert!(super::execute(role,b"{}").is_err());}}}
