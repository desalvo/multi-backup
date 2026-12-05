//! Single quiesced application table, native-format logical data export
//! via HTTPS. Exact operator-provided bytes/SHA (from independently
//! generated reference), read-only account, pinned CA, no arbitrary SQL.
//! Restore emits a new .native file; schema and INSERT are operator-owned.
use serde::Deserialize;
use std::path::PathBuf;
use multi_backup_core::dynamic_task::{MAX_REQUEST,encode_receipt};
type Res<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[cfg(target_os="linux")]
#[path="../../database-snapshot-common/linux.rs"]mod common;
#[cfg(target_os="linux")]
mod linux{
 use super::*;use crate::common as c;
 use std::process::Command;use zeroize::Zeroizing;
 use multi_backup_core::protected_config::read_owner_only;
 #[derive(Deserialize)]#[serde(deny_unknown_fields)]
 struct Source{host:String,port:u16,database:String,table:String,username:String,password_file:PathBuf,ca_file:PathBuf,ram_stage:PathBuf,quiesced:bool}
 #[derive(Deserialize)]#[serde(deny_unknown_fields)]
 struct Target{ram_stage:PathBuf,destination:PathBuf}
 #[derive(Deserialize)]#[serde(deny_unknown_fields)]
 struct Backup{profile:PathBuf,recipient:String,destination:PathBuf,bytes:u64,sha256:String}
 #[derive(Deserialize)]#[serde(deny_unknown_fields)]
 struct Restore{profile:PathBuf,archive:PathBuf,identity:PathBuf,bytes:u64,sha256:String,confirm:String}
 fn ident(s:&str)->bool{
    !s.is_empty()&&s.len()<=63&&s.as_bytes()[0].is_ascii_alphabetic()&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'_')
 }
 fn host(s:&str)->bool{
    !s.is_empty()&&s.len()<=253&&s.split('.').all(|l|!l.is_empty()&&l.len()<=63&&l.as_bytes()[0].is_ascii_alphanumeric()&&l.as_bytes()[l.len()-1].is_ascii_alphanumeric()&&l.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'-'))
 }
 fn backup(r:Backup)->Res<serde_json::Value>{
    let p:Source=c::profile(&r.profile)?;
    if !host(&p.host)||p.port==0||![&p.database,&p.table,&p.username].iter().all(|s|ident(s))||
       matches!(p.database.as_str(),"system"|"information_schema"|"INFORMATION_SCHEMA")||!p.quiesced||r.bytes==0||r.bytes>c::MAX{
        return Err("Exact quiesced application table, scoped reader and TLS required".into());
    }
    let proof=c::ram_proof(&p.ram_stage)?;c::parent(&p.password_file)?;c::parent(&p.ca_file)?;c::parent(&r.destination)?;c::absent(&r.destination)?;
    let password=Zeroizing::new(read_owner_only(&p.password_file,1024)?);let pw=std::str::from_utf8(&password)?;
    if pw.is_empty()||pw.chars().any(|c|c.is_control()||matches!(c,'"'|'\\')){return Err("Unsupported password character".into());}
    let ca=read_owner_only(&p.ca_file,1024*1024)?;
    let stage=tempfile::Builder::new().prefix("mb-clickhouse-").tempdir_in(&p.ram_stage)?;
    let config=stage.path().join("credentials");let ca_path=stage.path().join("ca.pem");let file=stage.path().join("table.native");
    let cfg=Zeroizing::new(format!("user = \"{}:{}\"\n",p.username,pw));
    c::write_new(&config,cfg.as_bytes())?;c::write_new(&ca_path,&ca)?;
    // No password in arguments, no ambient curl config/proxy, no redirects.
    // Wait for complete query and verify exact expected native bytes, which
    // also detects HTTP-200 late error text or a partial response.
    let url=format!("https://{}:{}/?wait_end_of_query=1",p.host,p.port);
    let query=format!("SELECT * FROM `{}`.`{}` FORMAT Native",p.database,p.table);
    let mut cmd=Command::new("/usr/bin/curl");
    cmd.env_clear().env("PATH","/usr/bin:/bin").args(["--disable","--silent","--show-error","--fail","--proto","=https","--noproxy","*","--tlsv1.2","--connect-timeout","10","--max-time","60","--max-filesize","8388608"])
       .arg("--config").arg(&config).arg("--cacert").arg(&ca_path).arg("--output").arg(&file).arg("--write-out").arg("%{http_code}")
       .arg("--data-binary").arg(query).arg(url);
    if c::run_with_limit(cmd,c::MAX)?!=b"200"{return Err("Native export HTTP failure".into());}
    if c::ram_proof(&p.ram_stage)?!=proof||c::hash(c::open_snapshot(&file)?)?!=(r.bytes,r.sha256.clone()){
        return Err("Native export changed or expected digest mismatch".into());
    }
    let(bytes,sha256,ciphertext_bytes,ciphertext_sha256)=c::seal(&file,&r.destination,&r.recipient)?;
    if bytes!=r.bytes||sha256!=r.sha256{return Err("Native export integrity mismatch".into());}
    Ok(serde_json::json!({"plugin":"clickhouse","direction":"b-in","bytes":bytes,"sha256":sha256,"ciphertext_bytes":ciphertext_bytes,"ciphertext_sha256":ciphertext_sha256,"native_format":true,"stage":"candidate"}))
 }
 fn restore(r:Restore)->Res<serde_json::Value>{
    let p:Target=c::profile(&r.profile)?;
    if p.destination.extension().and_then(|s|s.to_str())!=Some("native")||r.confirm!=format!("NEW-CLICKHOUSE-NATIVE:{}",p.destination.display()){return Err("Exact new native file confirmation required".into());}
    c::parent(&p.destination)?;c::absent(&p.destination)?;let proof=c::ram_proof(&p.ram_stage)?;
    let data=c::decrypt(&r.archive,&r.identity,r.bytes,&r.sha256)?;
    if c::ram_proof(&p.ram_stage)?!=proof{return Err("RAM stage changed".into());}
    c::publish_file(&p.destination,&data,r.bytes,&r.sha256)?;
    Ok(serde_json::json!({"plugin":"clickhouse","direction":"r-out","bytes":r.bytes,"sha256":r.sha256,"create_only":true,"operator_restore_required":true,"stage":"candidate"}))
 }
 pub fn execute(role:u32,body:&[u8])->Res<serde_json::Value>{match role{1=>backup(serde_json::from_slice(body)?),4=>restore(serde_json::from_slice(body)?),_=>Err("Unsupported ClickHouse role".into())}}
 #[cfg(test)]mod tests{
    #[test]fn query_scope_rejects_injection(){for s in ["","a.b","a`","a;DROP","-a","a b"]{assert!(!super::ident(s));}assert!(super::ident("app_1"));assert!(!super::host("user@host"));assert!(!super::host("localhost:9000"));}
 }
}
fn execute(role:u32,body:&[u8])->Res<serde_json::Value>{
 #[cfg(target_os="linux")]{linux::execute(role,body)}
 #[cfg(not(target_os="linux"))]{let _=(role,body);Err("Linux archive worker required".into())}
}
#[no_mangle]pub extern "C" fn multi_backup_plugin_abi()->u32{1}
#[no_mangle]pub extern "C" fn multi_backup_plugin_probe()->i32{0}
/// # Safety
/// Caller owns valid disjoint input and output buffers.
#[no_mangle]pub unsafe extern "C" fn multi_backup_plugin_execute_v2(role:u32,ptr:*const u8,len:usize,out:*mut u8,cap:usize,out_len:*mut usize)->i32{
 if ptr.is_null()||len==0||len>MAX_REQUEST{return 2;}
 let body=unsafe{std::slice::from_raw_parts(ptr,len)};
 match std::panic::catch_unwind(||execute(role,body)){Ok(Ok(value))=>unsafe{encode_receipt(&value,out,cap,out_len)},_=>3}
}
#[cfg(test)]mod tests{#[test]fn incomplete(){for role in 0..=5{assert!(super::execute(role,b"{}").is_err());}}}
