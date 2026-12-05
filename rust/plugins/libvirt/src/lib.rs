//! Offline local libvirt/QEMU candidate. New verified recovery package,
//! never silently redefine or boot a domain.
use serde::Deserialize;
use std::path::PathBuf;
use multi_backup_core::dynamic_task::{MAX_REQUEST,encode_receipt};
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct Backup{profile:PathBuf,root:PathBuf,identity:PathBuf,label:String}
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct Restore{profile:PathBuf,root:PathBuf,identity:PathBuf,id:String,confirm:String}
#[cfg(target_os="linux")]
#[path="../../database-snapshot-common/linux.rs"]mod common;
#[cfg(target_os="linux")]
mod linux{
    use super::*;
    use crate::common as c;
    use multi_backup_core::{chunk_store::{Store,Source,BackupKind},plugin_diagnostics::{self as diag,Phase,Outcome}};
    use std::{fs,io::{Read,Write},path::Path,ffi::CString,os::unix::{ffi::OsStrExt,fs::{OpenOptionsExt,MetadataExt,PermissionsExt}},process::Command};
    use sha2::{Digest,Sha256};
    use zeroize::Zeroizing;
    const MAX_DISK:u64=64*1024*1024*1024;
    const MAX_XML:u64=65536;
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Pin{bytes:u64,sha256:String}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Input{source:PathBuf,uuid:String,offline_attested:bool,disk:Pin,xml:Pin}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Output{destination:PathBuf,source_uuid:String,new_uuid:String,new_name:String,disk:Pin,xml:Pin}
    #[derive(Deserialize)]
    struct Metadata{uuid:String,name:String,disk:String,memory_kib:u64,vcpu:u32}
    fn uuid(s:&str)->bool{
        s.len()==36&&s.bytes().enumerate().all(|(i,b)|if [8,13,18,23].contains(&i){b==b'-'}else{b.is_ascii_digit()||matches!(b,b'a'..=b'f')})
    }
    fn name(s:&str)->bool{
        !s.is_empty()&&s.len()<=64&&s.as_bytes()[0].is_ascii_alphanumeric()&&s.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'-'|b'_'))
    }
    fn pin(path:&Path,p:&Pin,max:u64)->Result<()>{
        if p.bytes==0||p.bytes>max||p.sha256.len()!=64||!p.sha256.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f')){
            return Err("Invalid exact offline package pin".into());
        }
        c::parent(path)?;
        let mut f=fs::OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK).open(path)?;
        let m=f.metadata()?;
        if !m.is_file()||m.uid()!=unsafe{libc::geteuid()}||m.mode()&0o077!=0||m.nlink()!=1||m.len()!=p.bytes{
            return Err("Private bounded ordinary package member required".into());
        }
        let mut buf=Zeroizing::new([0u8;65536]);let mut n=0u64;let mut hash=Sha256::new();
        loop{let k=f.read(&mut buf[..])?;if k==0{break;}
            n+=k as u64;if n>p.bytes{return Err("Package member grew".into());}hash.update(&buf[..k]);}
        if n!=p.bytes||hex::encode(hash.finalize())!=p.sha256{return Err("Package digest mismatch".into());}
        Ok(())
    }
    fn exact_members(dir:&Path)->Result<()>{
        c::private_dir(dir)?;
        let mut names=Vec::new();
        for e in fs::read_dir(dir)?.take(3){let e=e?;names.push(e.file_name().into_string().map_err(|_|"Invalid package filename")?);}
        names.sort();
        if names!=["disk.qcow2","domain.xml"]{return Err("Only exact standalone QCOW2 and domain XML package accepted".into());}
        Ok(())
    }
    fn metadata(path:&Path)->Result<Metadata>{
        let mut cmd=Command::new("/usr/bin/python3");
        cmd.args(["-I","-c",include_str!("inspect.py")]).arg(path);
        let m:Metadata=serde_json::from_slice(&c::run(cmd)?)?;
        if !uuid(&m.uuid)||!name(&m.name)||!c::safe_path(Path::new(&m.disk))||
           !(131072..=67108864).contains(&m.memory_kib)||!(1..=64).contains(&m.vcpu){
            return Err("Unsupported conventional BIOS guest metadata".into());
        }
        Ok(m)
    }
    fn image(path:&Path)->Result<()>{
        let mut info=Command::new("/usr/bin/qemu-img");
        info.args(["info","--output=json","-f","qcow2"]).arg(path);
        let v:serde_json::Value=serde_json::from_slice(&c::run(info)?)?;
        let data=&v["format-specific"]["data"];
        if v["format"]!="qcow2"||v["virtual-size"].as_u64().is_none_or(|n|n==0||n>MAX_DISK)||
           !v["backing-filename"].is_null()||!v["full-backing-filename"].is_null()||
           !v["data-file"].is_null()||!data["data-file"].is_null()||!data["encrypt"].is_null()||
           v["encrypted"].as_bool().unwrap_or(false)||
           v["snapshots"].as_array().is_some_and(|s|!s.is_empty()){
            return Err("Standalone unencrypted QCOW2 without snapshot chain required".into());
        }
        let mut cmd=Command::new("/usr/bin/qemu-img");cmd.args(["check","--output=json","-f","qcow2"]).arg(path);
        let result:serde_json::Value=serde_json::from_slice(&c::run(cmd)?)?;
        for key in ["corruptions","check-errors","leaks"]{
            if result[key].as_u64().unwrap_or(0)!=0{return Err("QCOW2 native check failed".into());}
        }
        Ok(())
    }
    fn state(p:&Input)->Result<()>{
        let mut cmd=Command::new("/usr/bin/virsh");
        cmd.args(["--readonly","--connect","qemu:///system","domstate",&p.uuid]);
        if std::str::from_utf8(&c::run(cmd)?)?.trim()!="shut off"{return Err("VM must be shut off".into());}
        let mut cmd=Command::new("/usr/bin/virsh");
        cmd.args(["--readonly","--connect","qemu:///system","dumpxml","--inactive",&p.uuid]);
        let raw=c::run(cmd)?;
        if raw.len() as u64!=p.xml.bytes||hex::encode(Sha256::digest(&raw))!=p.xml.sha256{
            return Err("Native domain XML does not match pinned offline export".into());
        }
        Ok(())
    }
    fn prove(p:&Input)->Result<Metadata>{
        exact_members(&p.source)?;
        pin(&p.source.join("domain.xml"),&p.xml,MAX_XML)?;
        pin(&p.source.join("disk.qcow2"),&p.disk,MAX_DISK)?;
        let m=metadata(&p.source.join("domain.xml"))?;
        if m.uuid!=p.uuid||Path::new(&m.disk)!=p.source.join("disk.qcow2"){
            return Err("Domain identity or disk path mismatch".into());
        }
        state(p)?;image(&p.source.join("disk.qcow2"))?;Ok(m)
    }
    fn private_store(root:&Path,identity:&Path)->Result<()>{
        c::private_dir(root)?;c::parent(identity)?;
        if identity.starts_with(root){return Err("Identity must remain outside store".into());}
        Ok(())
    }
    pub fn backup(r:Backup)->Result<serde_json::Value>{
        let p:Input=c::profile(&r.profile)?;
        if !uuid(&p.uuid)||!p.offline_attested||r.label.trim().is_empty()||r.label.len()>256{
            return Err("Explicit offline domain and label required".into());
        }
        private_store(&r.root,&r.identity)?;
        if p.source.starts_with(&r.root)||r.root.starts_with(&p.source)||r.identity.starts_with(&p.source){
            return Err("VM package, store and identity must be separated".into());
        }
        diag::observe(Phase::Authorization,Some("libvirt"),||prove(&p))?;
        let store=Store::open(&r.root,&r.identity)?;
        let ns=format!("libvirt/{}",p.uuid);
        let src=Source{namespace:"package".into(),directory:p.source.clone()};
        // Core calls this guard repeatedly during streaming; expensive full
        // hash/native offline verification is required at publication.
        let guard=|final_check:bool|->std::result::Result<(),String>{
            let result=if final_check{prove(&p).map(|_|())}else{exact_members(&p.source)};
            result.map_err(|_|"Offline domain or pinned package changed".into())
        };
        let saved=diag::observe(Phase::BackupInput,Some("libvirt"),||store.backup_in_namespace_mode_guard(
            &r.identity,&r.label,&ns,&[src],BackupKind::Full,None,&guard))?;
        if saved.entries.len()!=2||!store.verify(&r.identity,&saved.id)?.healthy{return Err("Encrypted VM package verification failed".into());}
        diag::record_bytes(Phase::Integrity,Outcome::Success,"libvirt",p.disk.bytes,0);
        Ok(serde_json::json!({"plugin":"libvirt","direction":"b-in","id":saved.id,
            "encrypted":true,"offline_only":true,"native_qcow2_check":true,"stage":"preview"}))
    }
    pub fn restore(r:Restore)->Result<serde_json::Value>{
        let p:Output=c::profile(&r.profile)?;
        if !uuid(&p.source_uuid)||!uuid(&p.new_uuid)||p.source_uuid==p.new_uuid||!name(&p.new_name)||
           r.confirm!=format!("NEW-LIBVIRT-PACKAGE:{}:{}",p.new_uuid,p.destination.display()){
            return Err("Exact new UUID and recovery directory confirmation required".into());
        }
        private_store(&r.root,&r.identity)?;
        let parent=c::parent(&p.destination)?;c::absent(&p.destination)?;
        if p.destination.starts_with(&r.root)||p.destination.starts_with(&r.identity){return Err("Recovery outside store required".into());}
        let store=Store::open(&r.root,&r.identity)?;
        let snapshot=store.load(&r.identity,&r.id)?;
        let ns=format!("libvirt/{}",p.source_uuid);
        let disk=format!("{ns}/package/disk.qcow2");let xml=format!("{ns}/package/domain.xml");
        if snapshot.top_namespace!=ns||snapshot.entries.len()!=2||
           !snapshot.entries.iter().any(|e|e.path==disk&&e.bytes==p.disk.bytes)||
           !snapshot.entries.iter().any(|e|e.path==xml&&e.bytes==p.xml.bytes)||
           !store.verify(&r.identity,&r.id)?.healthy{return Err("Snapshot identity, members or integrity mismatch".into());}
        // Restore plaintext only under the explicitly chosen private
        // destination filesystem. No live libvirt domain mutation here.
        let stage=tempfile::Builder::new().prefix(".mb-libvirt-").tempdir_in(parent)?;
        let restored=stage.path().join("restored");
        diag::observe(Phase::RestoreOutput,Some("libvirt"),||store.restore_many(&r.identity,&r.id,&[disk,xml],&restored))?;
        let package=restored.join(&ns).join("package");
        exact_members(&package)?;
        for member in ["domain.xml","disk.qcow2"]{fs::set_permissions(package.join(member),fs::Permissions::from_mode(0o600))?;}
        pin(&package.join("domain.xml"),&p.xml,MAX_XML)?;
        pin(&package.join("disk.qcow2"),&p.disk,MAX_DISK)?;
        let m=metadata(&package.join("domain.xml"))?;
        if m.uuid!=p.source_uuid{return Err("Source domain mismatch".into());}
        image(&package.join("disk.qcow2"))?;
        // Never replay arbitrary source XML. Construct minimal isolated
        // conventional BIOS definition; source XML preserved for review.
        let new_disk=p.destination.join("disk.qcow2");
        if !c::safe_path(&new_disk){return Err("Invalid new disk path".into());}
        let definition=format!("<domain type='qemu'><name>{}</name><uuid>{}</uuid><memory unit='KiB'>{}</memory><vcpu>{}</vcpu><os><type arch='x86_64'>hvm</type><boot dev='hd'/></os><devices><disk type='file' device='disk'><driver name='qemu' type='qcow2'/><source file='{}'/><target dev='vda' bus='virtio'/></disk></devices></domain>\n",p.new_name,p.new_uuid,m.memory_kib,m.vcpu,new_disk.display());
        let target=package.join("recovered-domain.xml");
        c::write_new(&target,definition.as_bytes())?;
        let mut cmd=Command::new("/usr/bin/virt-xml-validate");cmd.arg(&target).arg("domain");c::run(cmd)?;
        let from=CString::new(package.as_os_str().as_bytes())?;
        let to=CString::new(p.destination.as_os_str().as_bytes())?;
        fs::File::open(&package)?.sync_all()?;
        if unsafe{libc::renameat2(libc::AT_FDCWD,from.as_ptr(),libc::AT_FDCWD,to.as_ptr(),libc::RENAME_NOREPLACE)}!=0{return Err(std::io::Error::last_os_error().into());}
        fs::File::open(parent)?.sync_all()?;
        pin(&p.destination.join("disk.qcow2"),&p.disk,MAX_DISK)?;
        Ok(serde_json::json!({"plugin":"libvirt","direction":"r-out","create_only":true,
            "independent_readback":true,"native_qcow2_check":true,"xml_validated":true,
            "native_define_required":true,"vm_defined":false,"vm_booted":false,"stage":"preview"}))
    }
}
fn execute(role:u32,body:&[u8])->Result<serde_json::Value>{
    #[cfg(target_os="linux")]
    {match role{1=>linux::backup(serde_json::from_slice(body)?),4=>linux::restore(serde_json::from_slice(body)?),_=>Err("Unsupported libvirt role".into())}}
    #[cfg(not(target_os="linux"))]
    {let _=(role,body);Err("Libvirt offline package worker requires Linux".into())}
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
