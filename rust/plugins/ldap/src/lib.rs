//! OpenLDAP MDB offline snapshot / LDIF recovery candidate. Never read or
//! modify the original running slapd database or its configuration.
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
    use std::{fs,io::{Read,Seek,SeekFrom},path::Path,ffi::CString,
        os::unix::{ffi::OsStrExt,fs::{MetadataExt,PermissionsExt}},process::Command};
    use zeroize::Zeroizing;
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Source{ram_stage:PathBuf,snapshot:PathBuf,snapshot_bytes:u64,snapshot_sha256:String,suffix:String}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Target{ram_stage:PathBuf,destination:PathBuf,suffix:String}
    fn suffix(s:&str)->bool{
        let parts:Vec<_>=s.split(',').collect();
        s.len()<=253&&parts.len()>=2&&parts.iter().all(|p|p.strip_prefix("dc=").is_some_and(|v|
            !v.is_empty()&&v.len()<=63&&v.as_bytes()[0].is_ascii_alphanumeric()&&
            v.as_bytes()[v.len()-1].is_ascii_alphanumeric()&&
            v.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||b==b'-')))
    }
    fn config(path:&Path,db:&Path,dn:&str)->Result<()>{
        if !suffix(dn)||!c::safe_path(db){return Err("Only explicit dc= suffix and safe canonical paths supported".into());}
        c::private_dir(db)?;
        // Fixed standard schemas only; never execute arbitrary operator-provided
        // slapd directives, modules, includes, or ACLs.
        let text=format!("include /etc/ldap/schema/core.schema\ninclude /etc/ldap/schema/cosine.schema\ninclude /etc/ldap/schema/inetorgperson.schema\nmodulepath /usr/lib/ldap\nmoduleload back_mdb\ndatabase mdb\nmaxsize 67108864\nsuffix \"{dn}\"\ndirectory {}\n",db.display());
        c::write_new(path,text.as_bytes())
    }
    fn export(config:&Path,ldif:&Path,dn:&str)->Result<()>{
        c::absent(ldif)?;
        let mut cmd=Command::new("/usr/sbin/slapcat");
        cmd.arg("-f").arg(config).arg("-b").arg(dn).arg("-l").arg(ldif);
        c::run(cmd)?;
        fs::set_permissions(ldif,fs::Permissions::from_mode(0o600))?;
        c::open_snapshot(ldif)?;
        Ok(())
    }
    fn import(config:&Path,ldif:&Path,dn:&str)->Result<()>{
        let mut cmd=Command::new("/usr/sbin/slapadd");
        cmd.arg("-f").arg(config).arg("-b").arg(dn).arg("-l").arg(ldif);
        c::run_with_limit(cmd,64*1024*1024)?;
        Ok(())
    }
    fn count(path:&Path)->Result<usize>{
        let mut file=c::open_snapshot(path)?;
        let mut data=Zeroizing::new(Vec::new());
        file.read_to_end(&mut data)?;
        // LDIF entry starts with dn: or dn:: (base64). Never expose DNs.
        let n=data.split(|b|*b==b'\n').filter(|l|l.starts_with(b"dn:")).count();
        if n==0{return Err("Empty LDIF".into());}
        Ok(n)
    }
    pub fn backup(r:Backup)->Result<serde_json::Value>{
        let p:Source=c::profile(&r.profile)?;
        if !suffix(&p.suffix)||p.snapshot.file_name().and_then(|v|v.to_str())!=Some("data.mdb"){
            return Err("Explicit offline data.mdb snapshot and dc suffix required".into());
        }
        let proof=c::ram_proof(&p.ram_stage)?;
        c::parent(&r.destination)?;c::absent(&r.destination)?;
        let mut source=c::open_snapshot(&p.snapshot)?;
        let m=source.metadata()?;
        if m.len()!=p.snapshot_bytes{return Err("Snapshot length mismatch".into());}
        let mut data=Zeroizing::new(Vec::new());
        (&mut source).take(c::MAX+1).read_to_end(&mut data)?;
        let stage=tempfile::Builder::new().prefix("mb-ldap-").tempdir_in(&p.ram_stage)?;
        let db=stage.path().join("db");fs::create_dir(&db)?;fs::set_permissions(&db,fs::Permissions::from_mode(0o700))?;
        let copy=db.join("data.mdb");c::write_new(&copy,&data)?;drop(data);
        let expected=multi_backup_core::cloud_drive::backup_digest(&p.snapshot_sha256)?;
        if c::hash(c::open_snapshot(&copy)?)? !=(p.snapshot_bytes,expected.clone()){
            return Err("Offline snapshot digest mismatch".into());
        }
        source.seek(SeekFrom::Start(0))?;
        if c::hash(source)?!=(p.snapshot_bytes,expected){return Err("Offline snapshot changed".into());}
        let cfg=stage.path().join("slapd.conf");config(&cfg,&db,&p.suffix)?;
        let ldif=stage.path().join("snapshot.ldif");
        diag::observe(Phase::Transfer,Some("ldap"),||export(&cfg,&ldif,&p.suffix))?;
        count(&ldif)?;
        if c::ram_proof(&p.ram_stage)?!=proof{return Err("RAM stage changed".into());}
        let (bytes,sha256,ciphertext_bytes,ciphertext_sha256)=diag::observe(Phase::Verify,Some("ldap"),||c::seal(&ldif,&r.destination,&r.recipient))?;
        diag::record_bytes(Phase::Transfer,Outcome::Success,"ldap",bytes,0);
        Ok(serde_json::json!({"plugin":"ldap","direction":"b-in","bytes":bytes,"sha256":sha256,
            "ciphertext_bytes":ciphertext_bytes,"ciphertext_sha256":ciphertext_sha256,
            "offline_mdb_snapshot":true,"native_ldif":true,"stage":"preview"}))
    }
    pub fn restore(r:Restore)->Result<serde_json::Value>{
        let p:Target=c::profile(&r.profile)?;
        if !suffix(&p.suffix)||r.confirm!=format!("NEW-LDAP-MDB:{}:{}",p.destination.display(),p.suffix){
            return Err("Exact new directory and suffix confirmation required".into());
        }
        let parent=c::parent(&p.destination)?;c::absent(&p.destination)?;
        let proof=c::ram_proof(&p.ram_stage)?;
        let data=diag::observe(Phase::Integrity,Some("ldap"),||c::decrypt(&r.archive,&r.identity,r.bytes,&r.sha256))?;
        let ram=tempfile::Builder::new().prefix("mb-ldap-").tempdir_in(&p.ram_stage)?;
        let ldif=ram.path().join("verified.ldif");c::write_new(&ldif,&data)?;drop(data);
        let entries=count(&ldif)?;
        let stage=tempfile::Builder::new().prefix(".mb-ldap-").tempdir_in(parent)?;
        let db=stage.path().join("db");fs::create_dir(&db)?;fs::set_permissions(&db,fs::Permissions::from_mode(0o700))?;
        let cfg=ram.path().join("slapd.conf");config(&cfg,&db,&p.suffix)?;
        diag::observe(Phase::RestoreOutput,Some("ldap"),||import(&cfg,&ldif,&p.suffix))?;
        // Re-export with independent native slapcat, validate entry count and
        // leave semantic attribute comparison to the service qualification.
        let readback=ram.path().join("readback.ldif");
        export(&cfg,&readback,&p.suffix)?;
        if count(&readback)?!=entries||c::ram_proof(&p.ram_stage)?!=proof{return Err("Native restore verification failed".into());}
        let meta=fs::symlink_metadata(db.join("data.mdb"))?;
        if !meta.is_file()||meta.uid()!=unsafe{libc::geteuid()}||meta.mode()&0o077!=0||meta.len()==0{
            return Err("Invalid restored MDB".into());
        }
        let from=CString::new(db.as_os_str().as_bytes())?;
        let to=CString::new(p.destination.as_os_str().as_bytes())?;
        if unsafe{libc::renameat2(libc::AT_FDCWD,from.as_ptr(),libc::AT_FDCWD,to.as_ptr(),libc::RENAME_NOREPLACE)}!=0{
            return Err(std::io::Error::last_os_error().into());
        }
        fs::File::open(parent)?.sync_all()?;
        Ok(serde_json::json!({"plugin":"ldap","direction":"r-out","bytes":r.bytes,"sha256":r.sha256,
            "age_authenticated":true,"native_ldif_import":true,"entry_count_verified":true,"create_only":true,"stage":"preview"}))
    }
    #[cfg(test)]mod tests{
        #[test]fn suffix_is_not_a_configuration_directive(){
            assert!(super::suffix("dc=example,dc=org"));
            for value in ["dc=x\nmoduleload bad,dc=org","dc=../x,dc=org","cn=admin","dc=x,dc=-org"]{assert!(!super::suffix(value));}
        }
    }
}
fn execute(role:u32,body:&[u8])->Result<serde_json::Value>{
    #[cfg(target_os="linux")]
    {match role{1=>linux::backup(serde_json::from_slice(body)?),4=>linux::restore(serde_json::from_slice(body)?),_=>Err("Unsupported LDAP role".into())}}
    #[cfg(not(target_os="linux"))]
    {let _=(role,body);Err("OpenLDAP MDB snapshot worker candidate requires Linux".into())}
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
