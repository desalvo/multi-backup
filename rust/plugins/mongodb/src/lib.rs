//! MongoDB native logical archive candidate. Explicit TLS, one database,
//! bounded nonswappable RAM staging. R-Out emits a new native archive for
//! an isolated, operator-managed mongorestore; no live overwrite, PITR,
//! consistency under concurrent writes, topology or user/role recovery claim.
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
 use std::{io::Read,path::Path,process::Command};
 use zeroize::Zeroizing;
 use multi_backup_core::{protected_config::read_owner_only,plugin_diagnostics::{self as diag,Phase,Outcome}};
 #[derive(Deserialize)]#[serde(deny_unknown_fields)]
 struct Source{ram_stage:PathBuf,host:String,port:u16,database:String,auth_database:String,
    username:String,password_file:PathBuf,ca_file:PathBuf,quiesced:bool}
 #[derive(Deserialize)]#[serde(deny_unknown_fields)]
 struct Target{ram_stage:PathBuf,destination:PathBuf}
 fn identifier(v:&str)->bool{
    !v.is_empty()&&v.len()<=63&&v.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'_'|b'-'))
 }
 fn host(v:&str)->bool{
    !v.is_empty()&&v.len()<=253&&v.split('.').all(|label|!label.is_empty()&&label.len()<=63&&
      label.as_bytes()[0].is_ascii_alphanumeric()&&label.as_bytes()[label.len()-1].is_ascii_alphanumeric()&&
      label.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'-'))
 }
 fn scope(p:&Source)->Result<()>{
    if !host(&p.host)||p.port==0||!identifier(&p.database)||!identifier(&p.auth_database)||!identifier(&p.username)||
       matches!(p.database.as_str(),"admin"|"local"|"config")||!p.quiesced{
        return Err("Explicit quiesced application database, TLS endpoint and read-only identity required".into());
    }Ok(())
 }
 fn magic(file:&Path)->Result<()>{
    let mut f=c::open_snapshot(file)?;let mut magic=[0;4];f.read_exact(&mut magic)?;
    if u32::from_le_bytes(magic)!=0x8199e26d{return Err("Not a native uncompressed mongodump archive".into());}Ok(())
 }
 pub fn backup(r:Backup)->Result<serde_json::Value>{
    let p:Source=c::profile(&r.profile)?;scope(&p)?;
    let proof=c::ram_proof(&p.ram_stage)?;c::parent(&p.password_file)?;c::parent(&p.ca_file)?;
    c::parent(&r.destination)?;c::absent(&r.destination)?;
    let password=Zeroizing::new(read_owner_only(&p.password_file,1024)?);
    let pw=std::str::from_utf8(&password)?;
    if pw.is_empty()||pw.chars().any(|ch|ch.is_control()){return Err("Invalid private MongoDB password".into());}
    let ca=read_owner_only(&p.ca_file,1024*1024)?;
    let stage=tempfile::Builder::new().prefix("mb-mongodb-").tempdir_in(&p.ram_stage)?;
    let config=stage.path().join("credentials.yaml");let ca_path=stage.path().join("ca.pem");
    // JSON string literal is also valid YAML; do not construct a Value
    // retaining an extra unzeroized copy of the password.
    let quoted=Zeroizing::new(serde_json::to_string(pw)?);
    let yaml=Zeroizing::new(format!("password: {}\n",quoted.as_str()));
    c::write_new(&config,yaml.as_bytes())?;c::write_new(&ca_path,&ca)?;
    let file=stage.path().join("native.archive");
    let uri=format!("mongodb://{}:{}/?directConnection=true&tls=true&authSource={}",p.host,p.port,p.auth_database);
    let mut cmd=Command::new("/usr/bin/mongodump");
    cmd.env_clear().env("PATH","/usr/bin:/bin").arg("--config").arg(&config)
       .arg("--uri").arg(uri).arg("--username").arg(&p.username).arg("--db").arg(&p.database)
       .arg("--sslCAFile").arg(&ca_path).arg(format!("--archive={}",file.display())).arg("--numParallelCollections=1");
    diag::observe(Phase::Transfer,Some("mongodb"),||c::run_with_limit(cmd,c::MAX))?;
    if c::ram_proof(&p.ram_stage)?!=proof{return Err("RAM stage changed".into());}
    magic(&file)?;
    let (bytes,sha256,ciphertext_bytes,ciphertext_sha256)=diag::observe(Phase::Verify,Some("mongodb"),||c::seal(&file,&r.destination,&r.recipient))?;
    diag::record_bytes(Phase::Transfer,Outcome::Success,"mongodb",bytes,0);
    Ok(serde_json::json!({"plugin":"mongodb","direction":"b-in","bytes":bytes,"sha256":sha256,
      "ciphertext_bytes":ciphertext_bytes,"ciphertext_sha256":ciphertext_sha256,
      "native_archive":true,"quiescence_operator_attested":true,"stage":"preview"}))
 }
 pub fn restore(r:Restore)->Result<serde_json::Value>{
    let p:Target=c::profile(&r.profile)?;
    if p.destination.extension().and_then(|s|s.to_str())!=Some("archive")||
       r.confirm!=format!("NEW-MONGODB-ARCHIVE:{}",p.destination.display()){return Err("Exact new archive confirmation required".into());}
    c::parent(&p.destination)?;c::absent(&p.destination)?;
    let proof=c::ram_proof(&p.ram_stage)?;
    let data=diag::observe(Phase::Integrity,Some("mongodb"),||c::decrypt(&r.archive,&r.identity,r.bytes,&r.sha256))?;
    if data.len()<4||data[..4]!=0x8199e26du32.to_le_bytes(){return Err("Native archive magic mismatch".into());}
    if c::ram_proof(&p.ram_stage)?!=proof{return Err("RAM stage changed".into());}
    c::publish_file(&p.destination,&data,r.bytes,&r.sha256)?;
    Ok(serde_json::json!({"plugin":"mongodb","direction":"r-out","bytes":r.bytes,"sha256":r.sha256,
      "native_archive":true,"age_authenticated":true,"create_only":true,"independent_readback":true,
      "operator_restore_required":true,"stage":"preview"}))
 }
 #[cfg(test)]mod tests{
    use super::*;
    #[test]fn no_ambiguous_endpoint_or_admin_scope(){
        for value in ["","localhost:27017","a,b","user@host","-host","a..b","a/b"]{assert!(!host(value));}
        assert!(host("localhost"));assert!(host("mongo.example.org"));
        let mut p=Source{ram_stage:"/ram".into(),host:"localhost".into(),port:27017,database:"admin".into(),
            auth_database:"admin".into(),username:"reader".into(),password_file:"/ram/pw".into(),ca_file:"/ram/ca".into(),quiesced:true};
        assert!(scope(&p).is_err());p.database="app".into();assert!(scope(&p).is_ok());
        p.quiesced=false;assert!(scope(&p).is_err());
    }
 }
}
fn execute(role:u32,body:&[u8])->Result<serde_json::Value>{
 #[cfg(target_os="linux")]
 {match role{1=>linux::backup(serde_json::from_slice(body)?),4=>linux::restore(serde_json::from_slice(body)?),_=>Err("Unsupported MongoDB role".into())}}
 #[cfg(not(target_os="linux"))]
 {let _=(role,body);Err("MongoDB archive worker candidate requires Linux".into())}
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
 #[test]fn rejects_unknown_roles_and_incomplete_requests(){for role in 0..=5{assert!(super::execute(role,b"{}").is_err());}}
}
