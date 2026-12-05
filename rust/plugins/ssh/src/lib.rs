//! Signed standalone SSH/SFTP transport implementation.
//! Former static provider APIs terminate without execution.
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
    use multi_backup_core::{protected_config,execution_policy::ExecutionLimits};
    use serde::Deserialize;
    use serde_json::{json,Value};
    use std::path::{Path,PathBuf};
    use zeroize::Zeroizing;
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Import{profile:PathBuf,root:PathBuf,identity:PathBuf,label:String,namespace:String,#[serde(default)]limits:ExecutionLimits}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Export{profile:PathBuf,source:PathBuf,filename:String,recipient:String,identity:PathBuf,confirm:String,#[serde(default)]rate:Option<u64>}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Recover{profile:PathBuf,filename:String,identity:PathBuf,destination:PathBuf,confirm:String,#[serde(default)]rate:Option<u64>}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Restore{profile:PathBuf,source_profile:PathBuf,root:PathBuf,identity:PathBuf,id:String,namespace:String,filename:String,confirm:String,#[serde(default)]rate:Option<u64>}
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
    fn cap(p:&mut ssh_output::Config,rate:Option<u64>)->Result<()>{
        if let Some(rate)=rate{p.max_transfer_bps=Some(p.max_transfer_bps.map_or(rate,|old|old.min(rate)));}
        ExecutionLimits{max_transfer_bytes_per_sec:p.max_transfer_bps,..Default::default()}.validate()?;
        Ok(())
    }
    // Recovery may use an ordinary rename internally only in a private,
    // same-filesystem staging directory. Final publication is strict
    // kernel no-replace, never a preflight followed by overwrite.
    fn publish_new<T>(target:&Path,recover:impl FnOnce(&Path)->Result<T>)->Result<T>{
        use std::{ffi::CString,fs::{self,File,OpenOptions},os::fd::AsRawFd,
            os::unix::{ffi::OsStrExt,fs::{MetadataExt,OpenOptionsExt,PermissionsExt}}};
        fn directory(p:&Path)->Result<File>{
            Ok(OpenOptions::new().read(true).custom_flags(libc::O_DIRECTORY|libc::O_NOFOLLOW|libc::O_CLOEXEC).open(p)?)
        }
        fn same(a:&File,b:&File)->Result<bool>{let (a,b)=(a.metadata()?,b.metadata()?);Ok(a.dev()==b.dev()&&a.ino()==b.ino())}
        fn sync_dirs(p:&Path)->Result<()>{
            for entry in fs::read_dir(p)?{let entry=entry?;let kind=entry.file_type()?;
                if kind.is_dir(){sync_dirs(&entry.path())?;}else if !kind.is_file(){return Err("Unexpected recovered object".into());}
            }
            directory(p)?.sync_all()?;Ok(())
        }
        let parent=c::parent(target)?;c::absent(target)?;
        let parent_fd=directory(parent)?;
        let pm=parent_fd.metadata()?;
        if pm.uid()!=unsafe{libc::geteuid()}||pm.mode()&0o077!=0{return Err("Private recovery parent required".into());}
        let root=PathBuf::from(format!("/proc/self/fd/{}",parent_fd.as_raw_fd()));
        let stage=tempfile::Builder::new().prefix(".mb-ssh-recovery-").tempdir_in(&root)?;
        let stage_fd=directory(stage.path())?;
        stage_fd.set_permissions(fs::Permissions::from_mode(0o700))?;
        let sm=stage_fd.metadata()?;
        if sm.uid()!=pm.uid()||sm.dev()!=pm.dev()||sm.mode()&0o077!=0{return Err("Unsafe SSH recovery stage".into());}
        let work=PathBuf::from(format!("/proc/self/fd/{}/result",stage_fd.as_raw_fd()));
        let value=recover(&work)?;
        let recovered=directory(&work)?;
        recovered.set_permissions(fs::Permissions::from_mode(0o700))?;
        if recovered.metadata()?.dev()!=pm.dev()||!same(&parent_fd,&directory(parent)?)?{
            return Err("Recovery parent changed".into());
        }
        sync_dirs(&work)?;stage_fd.sync_all()?;
        let from=CString::new("result")?;
        let to=CString::new(target.file_name().ok_or("Missing recovery name")?.as_bytes())?;
        if unsafe{libc::syscall(libc::SYS_renameat2,stage_fd.as_raw_fd(),from.as_ptr(),parent_fd.as_raw_fd(),to.as_ptr(),libc::RENAME_NOREPLACE)}!=0{
            return Err("Exclusive local SSH recovery publication failed; no overwrite".into());
        }
        parent_fd.sync_all()?;
        if !same(&parent_fd,&directory(parent)?)?||!same(&recovered,&directory(&root.join(target.file_name().ok_or("Missing name")?))?)?{
            return Err("Recovery publication uncertain; inspect target, do not retry".into());
        }
        Ok(value)
    }
    pub fn run(role:u32,body:&[u8])->Result<Value>{
        match role{
            1=>{
                let r:Import=serde_json::from_slice(body)?;let p=input(&r.profile)?;
                c::private_dir(&r.root)?;secret(&r.identity)?;
                separate(&r.root,&[&r.profile,&r.identity,&p.identity_file,&p.known_hosts_file])?;
                let b=ssh_input::backup_file_with_limits(&p,&r.root,&r.identity,&r.label,&r.namespace,&r.limits)?;
                Ok(json!({"plugin":"ssh","direction":"b-in","id":b.id,"top_namespace":b.top_namespace,"verified":true}))
            }
            2=>{
                let r:Export=serde_json::from_slice(body)?;let mut p=output(&r.profile)?;cap(&mut p,r.rate)?;
                c::private_dir(&r.source)?;secret(&r.identity)?;
                separate(&r.source,&[&r.profile,&r.identity,&p.identity_file,&p.known_hosts_file])?;
                if r.confirm!=format!("NEW-SSH:{}:{}:{}:{}/{}",p.host,p.port,p.user,p.remote_directory,r.filename){return Err("Exact remote archive confirmation required".into());}
                let b=ssh_output::backup(&p,&r.source,&r.filename,&r.recipient,&r.identity)?;
                let mut receipt=serde_json::to_value(b)?;
                receipt["plugin"]=json!("ssh");receipt["direction"]=json!("b-out");
                receipt["readback_verified"]=receipt["independent_remote_readback"].clone();
                Ok(receipt)
            }
            3=>{
                let r:Recover=serde_json::from_slice(body)?;let mut p=output(&r.profile)?;cap(&mut p,r.rate)?;
                secret(&r.identity)?;c::parent(&r.destination)?;c::absent(&r.destination)?;
                separate(&r.destination,&[&r.profile,&r.identity,&p.identity_file,&p.known_hosts_file])?;
                if r.confirm!=format!("NEW-SSH-LOCAL:{}",r.destination.display()){return Err("Exact local recovery confirmation required".into());}
                let n=publish_new(&r.destination,|stage|ssh_output::restore(&p,&r.filename,&r.identity,stage))?;
                Ok(json!({"plugin":"ssh","direction":"r-in","provider":p.transport.as_deref().unwrap_or("ssh"),"restored_members":n,"verified":true,"create_only":true}))
            }
            4=>{
                let r:Restore=serde_json::from_slice(body)?;let mut p=output(&r.profile)?;cap(&mut p,r.rate)?;let source=input(&r.source_profile)?;
                c::private_dir(&r.root)?;secret(&r.identity)?;
                if !snap(&r.id){return Err("Pinned snapshot required".into());}
                separate(&r.root,&[&r.profile,&r.source_profile,&r.identity,&p.identity_file,&p.known_hosts_file,&source.identity_file,&source.known_hosts_file])?;
                let mut proof=ssh_output::restore_pinned_source(&source,&p,&r.filename,&r.root,&r.identity,&r.id,&r.namespace,&r.confirm)?;
                if proof["create_only"]!=true||proof["independent_remote_readback"]!=true{return Err("Missing restore proof".into());}
                proof["plugin"]=json!("ssh");proof["direction"]=json!("r-out");proof["readback_verified"]=json!(true);Ok(proof)
            }
            _=>Err("Unknown SSH role".into())
        }
    }
    #[cfg(test)]mod publication_tests{
        use super::*;
        #[test]fn no_replace_even_if_empty_target_appears_during_recovery(){
            use std::{fs,os::unix::fs::{PermissionsExt,MetadataExt}};
            let t=tempfile::tempdir().unwrap();
            fs::set_permissions(t.path(),fs::Permissions::from_mode(0o700)).unwrap();
            let dest=t.path().join("target");let mut inode=0;
            assert!(publish_new(&dest,|stage|{
                fs::create_dir(stage)?;fs::write(stage.join("proof"),b"test")?;
                fs::create_dir(&dest)?;inode=fs::metadata(&dest)?.ino();Ok(())
            }).is_err());
            assert_eq!(fs::metadata(&dest).unwrap().ino(),inode);
            assert_eq!(fs::read_dir(&dest).unwrap().count(),0);
            let fresh=t.path().join("fresh");
            publish_new(&fresh,|stage|{fs::create_dir(stage)?;fs::write(stage.join("proof"),b"test")?;Ok(())}).unwrap();
            assert_eq!(fs::read(fresh.join("proof")).unwrap(),b"test");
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
