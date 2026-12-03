//! Read-only native Restic snapshot file import. Borg/Kopia remain pending.
use serde::Deserialize;
use std::path::PathBuf;
use multi_backup_core::dynamic_task::{MAX_REQUEST,encode_receipt};
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct Request{profile:PathBuf,destination:PathBuf,bytes:u64,sha256:String,recipient:Option<String>,identity:Option<PathBuf>}
#[cfg(target_os="linux")]
#[path="../../database-snapshot-common/linux.rs"]mod common;
#[cfg(target_os="linux")]
mod linux{
    use super::*;
    use crate::common as c;
    use multi_backup_core::{https_object,protected_config,plugin_diagnostics::{self as diag,Phase}};
    use std::{fs,io::Read,process::{Command,Stdio}};
    use zeroize::Zeroizing;
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Profile{repository:PathBuf,password_file:PathBuf,snapshot:String,file:PathBuf,offline_attested:bool}
    fn pin(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))}
    fn readonly(path:&std::path::Path)->Result<()>{
        if !c::safe_path(path)||path.canonicalize()?!=path||!fs::symlink_metadata(path)?.is_dir(){return Err("Canonical local repository required".into());}
        let o=Command::new("/usr/bin/findmnt").args(["-n","-T"]).arg(path).args(["-o","OPTIONS"]).output()?;
        if !o.status.success()||o.stdout.len()>16384||!std::str::from_utf8(&o.stdout)?.trim().split(',').any(|v|v=="ro"){
            return Err("Restic repository must be mounted read-only".into());
        } Ok(())
    }
    pub fn run(role:u32,r:Request)->Result<serde_json::Value>{
        if r.bytes==0||r.bytes>16*1024*1024||!pin(&r.sha256){return Err("Exact bounded file SHA256 required".into());}
        if (role==1&&(r.recipient.is_none()||r.identity.is_some()))||(role==3&&(r.recipient.is_some()||r.identity.is_none())){return Err("Wrong role credentials".into());}
        let p:Profile=c::profile(&r.profile)?;
        if !p.offline_attested||!pin(&p.snapshot)||!c::safe_path(&p.file){return Err("Full snapshot ID, exact file and offline attestation required".into());}
        readonly(&p.repository)?;c::parent(&p.password_file)?;
        let _password=Zeroizing::new(protected_config::read_owner_only(&p.password_file,65536)?);
        if p.password_file.starts_with(&p.repository){return Err("Password must be separate from repository".into());}
        let parent=c::parent(&r.destination)?;c::absent(&r.destination)?;
        if parent.starts_with(&p.repository)||!r.destination.extension().is_some_and(|e|e=="age"){return Err("New local .age destination required".into());}
        let temp=tempfile::tempdir_in(parent)?;let staged=temp.path().join("import.age");
        let mut child=Command::new("/usr/bin/restic").args(["--no-lock","--no-cache","-r"]).arg(&p.repository)
            .arg("--password-file").arg(&p.password_file).arg("dump").arg(&p.snapshot).arg(&p.file)
            .env_clear().env("PATH","/usr/bin:/bin").env("LC_ALL","C").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
        let pipe=child.stdout.take().ok_or("Missing Restic data stream")?;
        let result=diag::observe(Phase::Transfer,Some("restic-borg-import"),||{
            if role==1{
                let (bytes,sha)=https_object::encrypt_reader(pipe,r.bytes,&r.sha256,r.recipient.as_deref().ok_or("Missing recipient")?,&staged)?;
                Ok::<_,Box<dyn std::error::Error+Send+Sync>>(serde_json::json!({"ciphertext_bytes":bytes,"ciphertext_sha256":sha,"encrypted":true}))
            }else{
                let id=r.identity.as_ref().ok_or("Missing identity")?;c::parent(id)?;
                https_object::recover_reader(pipe,r.bytes,&r.sha256,id,&staged)?;
                Ok(serde_json::json!({"ciphertext_bytes":r.bytes,"ciphertext_sha256":r.sha256,"age_authenticated":true}))
            }
        });
        if result.is_err(){let _=child.kill();}
        let status=child.wait()?;let mut result=result?;
        if !status.success(){return Err("Native Restic dump failed".into());}
        readonly(&p.repository)?;fs::hard_link(&staged,&r.destination)?;fs::File::open(parent)?.sync_all()?;
        result["plugin"]=serde_json::json!("restic-borg-import");result["engine"]=serde_json::json!("restic");
        result["direction"]=serde_json::json!(if role==1{"b-in"}else{"r-in"});result["read_only"]=serde_json::json!(true);
        Ok(result)
    }
}
fn execute(role:u32,body:&[u8])->Result<serde_json::Value>{
    if !matches!(role,1|3){return Err("Only B-In/R-In supported".into());}
    #[cfg(target_os="linux")]{linux::run(role,serde_json::from_slice(body)?)}
    #[cfg(not(target_os="linux"))]{let _=body;Err("Restic candidate requires Linux".into())}
}
#[no_mangle]pub extern "C" fn multi_backup_plugin_abi()->u32{1}
#[no_mangle]pub extern "C" fn multi_backup_plugin_probe()->i32{0}
/// # Safety
/// Caller owns valid disjoint request and receipt buffers.
#[no_mangle]pub unsafe extern "C" fn multi_backup_plugin_execute_v2(role:u32,ptr:*const u8,len:usize,out:*mut u8,cap:usize,out_len:*mut usize)->i32{
    if ptr.is_null()||len==0||len>MAX_REQUEST{return 2;}
    let body=unsafe{std::slice::from_raw_parts(ptr,len)};
    match std::panic::catch_unwind(||execute(role,body)){Ok(Ok(value))=>unsafe{encode_receipt(&value,out,cap,out_len)},_=>3}
}
#[cfg(test)]mod tests{#[test]fn deny_incomplete_and_other_roles(){for role in 0..=5{assert!(super::execute(role,b"{}").is_err());}}}
