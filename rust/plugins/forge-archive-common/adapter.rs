//! Import an already-produced, quiescent, trusted service-native archive.
//! Does not invoke service commands, extract archive members or restore a
//! running forge. The exact independently supplied hash is mandatory.
use crate::{PROVIDER,EXTENSION,validate_archive};
use crate::common as c;
use serde::Deserialize;
use std::{io::Read,path::PathBuf};
use zeroize::Zeroizing;
type Res<T>=c::Result<T>;
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct Source{source:PathBuf,ram_stage:PathBuf,bytes:u64,sha256:String,quiesced:bool}
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct Target{ram_stage:PathBuf,destination:PathBuf}
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct Backup{profile:PathBuf,recipient:String,destination:PathBuf}
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct Restore{profile:PathBuf,archive:PathBuf,identity:PathBuf,bytes:u64,sha256:String,confirm:String}
fn suffix(p:&std::path::Path)->bool{p.extension().and_then(|s|s.to_str())==Some(EXTENSION)}
fn validate_name(s:&str)->bool{
 let s=s.strip_suffix('/').unwrap_or(s);
 !s.is_empty()&&s.len()<=1024&&!s.starts_with('/')&&!s.contains('\\')&&
 s.split('/').all(|c|!c.is_empty()&&c!="."&&c!=".."&&!c.contains(':')&&!c.chars().any(|v|v.is_control()))
}
pub(crate) fn safe_member(s:&str)->bool{validate_name(s)}
fn backup(r:Backup)->Res<serde_json::Value>{
 let p:Source=c::profile(&r.profile)?;
 if !p.quiesced||!suffix(&p.source)||p.bytes==0||p.bytes>c::MAX{return Err("Quiescent bounded native archive required".into());}
 let proof=c::ram_proof(&p.ram_stage)?;c::parent(&r.destination)?;c::absent(&r.destination)?;
 let mut data=Zeroizing::new(Vec::new());
 c::open_snapshot(&p.source)?.take(c::MAX+1).read_to_end(&mut data)?;
 if data.len() as u64!=p.bytes{return Err("Native archive length mismatch".into());}
 use sha2::{Digest,Sha256};
 if hex::encode(Sha256::digest(&*data))!=p.sha256{return Err("Native archive hash mismatch".into());}
 validate_archive(&data)?;
 let stage=tempfile::Builder::new().prefix("mb-forge-").tempdir_in(&p.ram_stage)?;
 let path=stage.path().join("archive");c::write_new(&path,&data)?;
 if c::ram_proof(&p.ram_stage)?!=proof{return Err("RAM stage changed".into());}
 let (bytes,sha256,ciphertext_bytes,ciphertext_sha256)=c::seal(&path,&r.destination,&r.recipient)?;
 Ok(serde_json::json!({"plugin":PROVIDER,"direction":"b-in","bytes":bytes,"sha256":sha256,"ciphertext_bytes":ciphertext_bytes,"ciphertext_sha256":ciphertext_sha256,"native_archive_import":true,"operator_quiescence_attested":true,"stage":"candidate"}))
}
fn restore(r:Restore)->Res<serde_json::Value>{
 let p:Target=c::profile(&r.profile)?;
 if !suffix(&p.destination)||r.confirm!=format!("NEW-{}-ARCHIVE:{}",PROVIDER.to_ascii_uppercase(),p.destination.display()){return Err("Exact new native archive confirmation required".into());}
 c::parent(&p.destination)?;c::absent(&p.destination)?;
 let proof=c::ram_proof(&p.ram_stage)?;
 let data=c::decrypt(&r.archive,&r.identity,r.bytes,&r.sha256)?;
 validate_archive(&data)?;
 if c::ram_proof(&p.ram_stage)?!=proof{return Err("RAM stage changed".into());}
 c::publish_file(&p.destination,&data,r.bytes,&r.sha256)?;
 Ok(serde_json::json!({"plugin":PROVIDER,"direction":"r-out","bytes":r.bytes,"sha256":r.sha256,"native_archive":true,"create_only":true,"operator_restore_required":true,"stage":"candidate"}))
}
pub fn execute(role:u32,body:&[u8])->Res<serde_json::Value>{
 match role{1=>backup(serde_json::from_slice(body)?),4=>restore(serde_json::from_slice(body)?),_=>Err("Unsupported forge archive role".into())}
}
