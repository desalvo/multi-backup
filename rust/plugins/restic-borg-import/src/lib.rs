//! Read-only native Restic and Borg 1.x exact file import. Kopia remains pending.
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
    use std::{fs,path::Path,os::unix::fs::MetadataExt,process::{Command,Stdio}};
    use zeroize::Zeroizing;
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Profile{repository:PathBuf,password_file:PathBuf,snapshot:String,file:PathBuf,offline_attested:bool,
        #[serde(default="restic")]engine:String,archive:Option<String>}
    fn restic()->String{"restic".into()}
    fn pin(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))}
    fn readonly(path:&Path)->Result<(u64,u64,u64)>{
        if !c::safe_path(path)||path.canonicalize()?!=path||!fs::symlink_metadata(path)?.is_dir(){return Err("Canonical local repository required".into());}
        let mut cmd=Command::new("/usr/bin/findmnt");
        cmd.args(["-n","-T"]).arg(path).args(["-o","ID,OPTIONS"]);
        let o=c::run(cmd)?;
        let mut fields=std::str::from_utf8(&o)?.split_whitespace();
        let id:u64=fields.next().ok_or("Missing mount ID")?.parse()?;
        let options=fields.next().ok_or("Missing mount options")?;
        if fields.next().is_some()||!options.split(',').any(|v|v=="ro"){
            return Err("Repository must be mounted read-only".into());
        }
        let m=fs::metadata(path)?;Ok((id,m.dev(),m.ino()))
    }
    fn restic_command(p:&Profile)->Command{
        let mut cmd=Command::new("/usr/bin/restic");
        cmd.args(["--no-lock","--no-cache","-r"]).arg(&p.repository)
            .arg("--password-file").arg(&p.password_file)
            .env_clear().env("PATH","/usr/bin:/bin").env("LC_ALL","C");
        cmd
    }
    fn restic_manifest(raw:&[u8],snapshot:&str,file:&Path,bytes:u64)->Result<()>{
        let mut lines=std::str::from_utf8(raw)?.lines();
        let header:serde_json::Value=serde_json::from_str(lines.next().ok_or("Missing Restic snapshot")?)?;
        if header["struct_type"]!="snapshot"||header["id"].as_str()!=Some(snapshot){
            return Err("Restic snapshot fingerprint mismatch".into());
        }
        let mut found=false;
        for line in lines{
            let node:serde_json::Value=serde_json::from_str(line)?;
            let path=node["path"].as_str().ok_or("Missing Restic node path")?;
            if node["struct_type"]!="node"{return Err("Unexpected Restic manifest record".into());}
            if Some(path)==file.to_str(){
                if found||node["type"]!="file"||node["size"].as_u64()!=Some(bytes){
                    return Err("Restic exact ordinary item size/type mismatch".into());
                }
                found=true;
            }else if node["type"]!="dir"||!file.starts_with(Path::new(path)){
                return Err("Unexpected Restic manifest item".into());
            }
        }
        if !found{return Err("Missing exact Restic item".into());}
        Ok(())
    }
    fn restic_prove(p:&Profile,bytes:u64)->Result<()>{
        let mut cmd=restic_command(p);
        cmd.args(["ls","--json"]).arg(&p.snapshot).arg(&p.file);
        restic_manifest(&c::run(cmd)?,&p.snapshot,&p.file,bytes)
    }
    #[cfg(test)]
    #[test]
    fn exact_restic_manifest(){
        let id="a".repeat(64);let path=Path::new("/a/file");
        let header=serde_json::json!({"struct_type":"snapshot","id":id});
        let item=serde_json::json!({"struct_type":"node","path":"/a/file","type":"file","size":10});
        let raw=format!("{header}\n{item}\n");
        assert!(restic_manifest(raw.as_bytes(),&id,path,10).is_ok());
        assert!(restic_manifest(raw.as_bytes(),&id,path,11).is_err());
        assert!(restic_manifest(raw.as_bytes(),&"b".repeat(64),path,10).is_err());
        assert!(restic_manifest(raw.as_bytes(),&id,Path::new("/a/other"),10).is_err());
        let dup=format!("{raw}{item}\n");
        assert!(restic_manifest(dup.as_bytes(),&id,path,10).is_err());
        let link=raw.replace("\"type\":\"file\"","\"type\":\"symlink\"");
        assert!(restic_manifest(link.as_bytes(),&id,path,10).is_err());
    }
    fn archive_name(name:&str)->bool{
        !name.is_empty()&&name.len()<=128&&name.as_bytes()[0].is_ascii_alphanumeric()&&
            name.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'-'|b'_'|b'.'))
    }
    fn borg(p:&Profile,stage:&Path)->Result<Command>{
        let mut cmd=Command::new("/usr/bin/borg");
        // Only fixed binary + safe-path password command; no arbitrary
        // executable or shell fragments supplied by the profile.
        cmd.env_clear().env("PATH","/usr/bin:/bin").env("LC_ALL","C.UTF-8")
            .env("HOME",stage).env("BORG_CACHE_DIR",stage.join("cache"))
            .env("BORG_CONFIG_DIR",stage.join("config"))
            .env("BORG_SECURITY_DIR",stage.join("security"))
            .env("BORG_KEYS_DIR",stage.join("keys"))
            .env("BORG_PASSCOMMAND",format!("/usr/bin/cat {}",p.password_file.display()))
            .env("BORG_RELOCATED_REPO_ACCESS_IS_OK","no")
            .env("BORG_UNKNOWN_UNENCRYPTED_REPO_ACCESS_IS_OK","no")
            .current_dir(stage);
        Ok(cmd)
    }
    fn borg_location(p:&Profile)->Result<String>{
        let name=p.archive.as_deref().filter(|n|archive_name(n)).ok_or("Exact Borg archive name required")?;
        Ok(format!("{}::{name}",p.repository.display()))
    }
    fn borg_prove(p:&Profile,stage:&Path,bytes:u64)->Result<()>{
        let location=borg_location(p)?;
        let mut info=borg(p,stage)?;info.args(["info","--bypass-lock","--json"]).arg(&location);
        let info:serde_json::Value=serde_json::from_slice(&c::run_with_limit(info,64*1024*1024)?)?;
        let entries=info["archives"].as_array().filter(|a|a.len()==1).ok_or("Expected one Borg archive")?;
        if entries[0]["id"].as_str()!=Some(p.snapshot.as_str())||
           entries[0]["name"].as_str()!=p.archive.as_deref(){return Err("Borg archive fingerprint mismatch".into());}
        let file=p.file.to_str().and_then(|s|s.strip_prefix('/')).ok_or("Invalid archive file")?;
        let mut list=borg(p,stage)?;list.args(["list","--bypass-lock","--json-lines","--format","{type}{size}{path}"])
            .arg(&location).arg(format!("pf:{file}"));
        let raw=c::run_with_limit(list,64*1024*1024)?;
        let mut lines=std::str::from_utf8(&raw)?.lines();
        let item:serde_json::Value=serde_json::from_str(lines.next().ok_or("Missing Borg item")?)?;
        if lines.next().is_some()||item["path"].as_str()!=Some(file)||item["type"]!="-"||item["size"].as_u64()!=Some(bytes){
            return Err("Borg exact ordinary item size/type mismatch".into());
        }
        Ok(())
    }
    pub fn run(role:u32,r:Request)->Result<serde_json::Value>{
        if r.bytes==0||r.bytes>16*1024*1024||!pin(&r.sha256){return Err("Exact bounded file SHA256 required".into());}
        if (role==1&&(r.recipient.is_none()||r.identity.is_some()))||(role==3&&(r.recipient.is_some()||r.identity.is_none())){return Err("Wrong role credentials".into());}
        let p:Profile=c::profile(&r.profile)?;
        if !p.offline_attested||!pin(&p.snapshot)||!c::safe_path(&p.file){return Err("Full snapshot ID, exact file and offline attestation required".into());}
        let proof=readonly(&p.repository)?;c::parent(&p.password_file)?;
        if role==3{c::parent(r.identity.as_ref().ok_or("Missing identity")?)?;}
        if !matches!(p.engine.as_str(),"restic"|"borg")||p.engine=="restic"&&p.archive.is_some(){
            return Err("Unsupported repository engine or unexpected archive name".into());
        }
        let _password=Zeroizing::new(protected_config::read_owner_only(&p.password_file,65536)?);
        if p.password_file.starts_with(&p.repository){return Err("Password must be separate from repository".into());}
        let parent=c::parent(&r.destination)?;c::absent(&r.destination)?;
        if parent.starts_with(&p.repository)||!r.destination.extension().is_some_and(|e|e=="age"){return Err("New local .age destination required".into());}
        let temp=tempfile::tempdir_in(parent)?;let staged=temp.path().join("import.age");
        let mut cmd=if p.engine=="restic"{
            restic_prove(&p,r.bytes)?;
            let mut cmd=restic_command(&p);
            cmd.arg("dump").arg(&p.snapshot).arg(&p.file);
            cmd
        }else{
            borg_prove(&p,temp.path(),r.bytes)?;
            let mut cmd=borg(&p,temp.path())?;
            let file=p.file.to_str().and_then(|s|s.strip_prefix('/')).ok_or("Invalid archive file")?;
            cmd.args(["extract","--bypass-lock","--stdout"]).arg(borg_location(&p)?).arg(format!("pf:{file}"));
            cmd
        };
        let mut child=cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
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
        if !status.success(){return Err("Native repository extraction failed".into());}
        if p.engine=="borg"{borg_prove(&p,temp.path(),r.bytes)?;}else{restic_prove(&p,r.bytes)?;}
        if readonly(&p.repository)?!=proof{return Err("Repository mount changed".into());}
        fs::File::open(&staged)?.sync_all()?;
        fs::hard_link(&staged,&r.destination)?;fs::File::open(parent)?.sync_all()?;
        result["plugin"]=serde_json::json!("restic-borg-import");result["engine"]=serde_json::json!(p.engine);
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
