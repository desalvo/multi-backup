//! Signed historical tar.gz.age Dropbox upload/recovery. The archive is
//! encrypted before upload; never overwrite or automatically retry a commit.
use crate::{adapter::{common as c,api::{Client,Config}},publication::publish_new};
use multi_backup_core::{archive,dropbox_hash,protected_config,execution_policy::{ExecutionLimits,ThrottledReader},task_progress::{ParallelPlan,Phase}};
use serde::Deserialize;
use serde_json::{json,Value};
use sha2::{Digest,Sha256};
use std::{fs::{self,File,OpenOptions},io::{Read,Write},os::unix::fs::OpenOptionsExt,path::{Path,PathBuf}};
use zeroize::Zeroizing;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
const MAX:u64=32*1024*1024*1024;
const CHUNK:usize=4*1024*1024;
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct Profile{provider:String,access:String,config:PathBuf}
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct Pin{id:String,rev:String,bytes:u64,sha256:String,content_hash:String}
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct Recover{operation:String,profile:PathBuf,pin:Pin,identity:PathBuf,destination:PathBuf,rate:Option<u64>,confirm:String}
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct Upload{operation:String,profile:PathBuf,archive:Option<PathBuf>,source:Option<PathBuf>,recipient:Option<String>,
    identity:PathBuf,remote_path:String,max_bytes:u64,rate:Option<u64>,confirm:String}
fn hash(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))}
fn token(s:&str)->bool{!s.is_empty()&&s.len()<=256&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b":_-".contains(&b))}
fn pin_valid(p:&Pin)->bool{p.id.starts_with("id:")&&p.id.len()>3&&token(&p.id)&&token(&p.rev)&&p.bytes>0&&p.bytes<=MAX&&hash(&p.sha256)&&hash(&p.content_hash)}
fn separate(paths:&[&Path])->Result<()>{
    for(i,a)in paths.iter().enumerate(){if paths[..i].iter().any(|b|a.starts_with(b)||b.starts_with(a)){return Err("Dropbox protected paths must be disjoint".into());}}
    Ok(())
}
fn secret(path:&Path)->Result<()>{c::parent(path)?;let _raw=Zeroizing::new(protected_config::read_owner_only(path,65536)?);Ok(())}
fn profile(path:&Path,access:&str,others:&[&Path])->Result<Config>{
    let p:Profile=c::profile(path)?;
    if p.provider!="dropbox"||p.access!=access{return Err("Explicit Dropbox archive role profile required".into());}
    c::parent(&p.config)?;let cfg=Config::load(&p.config)?;
    secret(&cfg.token_file)?;
    let mut paths=vec![path,p.config.as_path(),cfg.token_file.as_path()];paths.extend_from_slice(others);separate(&paths)?;
    Ok(cfg)
}
fn copy_bounded(mut reader:impl Read,mut out:impl Write,cap:u64,mut tick:impl FnMut(u64)->Result<()>)->Result<(u64,String)>{
    let mut h=Sha256::new();let mut b=Zeroizing::new([0u8;65536]);let mut n=0u64;
    loop{let k=reader.read(&mut b[..])?;if k==0{break;}n=n.checked_add(k as u64).ok_or("Archive length overflow")?;
        if n>cap{return Err("Archive exceeds approved bound".into());}
        h.update(&b[..k]);out.write_all(&b[..k])?;tick(n)?;}
    out.flush()?;Ok((n,hex::encode(h.finalize())))
}
fn recover(body:&[u8])->Result<Value>{
    let r:Recover=serde_json::from_slice(body)?;
    if r.operation!="dropbox-archive-recover-v1"||!pin_valid(&r.pin)||
        r.confirm!=format!("DROPBOX-RECOVER:{}:{}:{}:{}",r.pin.id,r.pin.rev,r.pin.sha256,r.destination.display()){
        return Err("Exact historical Dropbox receipt and recovery confirmation required".into());
    }
    c::parent(&r.destination)?;c::absent(&r.destination)?;secret(&r.identity)?;
    let cfg=profile(&r.profile,"recovery-read",&[&r.identity,&r.destination])?;
    let limits=ExecutionLimits{max_transfer_bytes_per_sec:r.rate,..Default::default()};limits.check_host()?;
    let client=Client::connect(&cfg)?;
    client.archive_dropbox_member(&cfg,&r.pin.id)?;
    let response=client.recursive_dropbox_download(&cfg,&r.pin.id,&r.pin.rev,r.pin.bytes,&r.pin.content_hash)?;
    let temp=tempfile::tempdir_in(c::parent(&r.destination)?)?;
    let cipher=temp.path().join("download.tar.gz.age");
    let mut out=OpenOptions::new().create_new(true).write(true).mode(0o600).open(&cipher)?;
    let (plan,mut parts)=ParallelPlan::new(Phase::RestoreTransfer,&[r.pin.bytes])?;let mut part=parts.remove(0);
    let (n,digest)=copy_bounded(ThrottledReader::new(response.into_reader(),limits.clone())?,&mut out,r.pin.bytes,|n|{part.update(n)?;Ok(())})?;
    out.sync_all()?;drop(out);
    if n!=r.pin.bytes||digest!=r.pin.sha256||dropbox_hash::hash_file(&cipher)?!=r.pin.content_hash{return Err("Historical Dropbox ciphertext proof mismatch".into());}
    client.archive_dropbox_member(&cfg,&r.pin.id)?;
    plan.finalizing();
    let members=archive::verify(&cipher,&r.identity)?;
    publish_new(&r.destination,|stage|{
        let p=stage.parent().ok_or("Missing restore stage")?.canonicalize()?.join("result");
        if archive::extract(&cipher,&r.identity,&p)?.len()!=members{return Err("Archive member count changed".into());}
        Ok(())
    })?;
    Ok(json!({"plugin":"dropbox","direction":"r-in","operation":r.operation,"provider":"dropbox","id":r.pin.id,"rev":r.pin.rev,
        "bytes":r.pin.bytes,"sha256":r.pin.sha256,"content_hash":r.pin.content_hash,"verified":true,
        "restored_members":members,"create_only_local_restore":true}))
}
fn valid_remote(path:&str)->bool{
    path.starts_with('/')&&path.ends_with(".tar.gz.age")&&path.len()<=1024&&
        path.bytes().all(|b|b.is_ascii_graphic()&&b!=b'\\')&&path.split('/').skip(1).all(|s|!s.is_empty()&&s!="."&&s!="..")
}
fn upload(body:&[u8])->Result<Value>{
    let r:Upload=serde_json::from_slice(body)?;
    if r.operation!="dropbox-archive-upload-v1"||!valid_remote(&r.remote_path)||!(1..=MAX).contains(&r.max_bytes)||
        r.archive.is_some()==r.source.is_some()||r.source.is_some()!=r.recipient.is_some(){
        return Err("Exact bounded Dropbox archive upload required".into());
    }
    let input=r.archive.as_ref().or(r.source.as_ref()).ok_or("Missing archive source")?;
    if r.confirm!=format!("DROPBOX-ARCHIVE:{}:{}",input.display(),r.remote_path){return Err("Exact Dropbox archive upload confirmation required".into());}
    secret(&r.identity)?;
    if r.source.is_some(){c::private_dir(input)?;}else{c::parent(input)?;}
    let cfg=profile(&r.profile,"archive-write",&[&r.identity,input])?;
    let limits=ExecutionLimits{max_transfer_bytes_per_sec:r.rate,..Default::default()};limits.check_host()?;
    let temp=tempfile::tempdir()?;
    let cipher=temp.path().join("sealed.tar.gz.age");
    if let Some(source)=r.source.as_ref(){
        archive::create(source,&cipher,r.recipient.as_deref().ok_or("Missing age recipient")?,"multi-backup/dropbox-output")?;
    }else{
        if !input.to_string_lossy().ends_with(".tar.gz.age"){return Err("Expected encrypted tar.gz.age".into());}
        let f=multi_backup_core::cloud_drive::private_cipher(input)?;
        let mut out=OpenOptions::new().create_new(true).write(true).mode(0o600).open(&cipher)?;
        copy_bounded(f,&mut out,r.max_bytes,|_|Ok(()))?;out.sync_all()?;
    }
    File::open(&cipher)?.sync_all()?;
    let bytes=fs::metadata(&cipher)?.len();
    if bytes==0||bytes>r.max_bytes{return Err("Encrypted archive exceeds approved upload size".into());}
    let (_,sha)=copy_bounded(File::open(&cipher)?,std::io::sink(),bytes,|_|Ok(()))?;
    let content=dropbox_hash::hash_file(&cipher)?;
    archive::verify(&cipher,&r.identity)?;
    publish(&cfg,&cipher,&r.remote_path,bytes,&sha,&content,limits,"b-out",&r.operation)
}
fn publish(cfg:&Config,source:&Path,remote_path:&str,bytes:u64,sha:&str,content:&str,limits:ExecutionLimits,direction:&str,operation:&str)->Result<Value>{
    let client=Client::connect(cfg)?;
    let folder=client.archive_dropbox_target(cfg)?;
    let (parent,name)=remote_path.rsplit_once('/').ok_or("Missing Dropbox archive parent")?;
    if parent.to_lowercase()!=folder{return Err("Dropbox archive destination outside exact approved folder".into());}
    // Use the stable folder ID rather than a mutable user-supplied path.
    let target=format!("{}/{name}",cfg.parent_id);
    let start=client.archive_dropbox_upload_chunk(cfg,"upload_session/start",&json!({"close":false}),&[])?;
    let session=start["session_id"].as_str().filter(|s|!s.is_empty()&&s.len()<512&&s.bytes().all(|b|b.is_ascii_graphic())).ok_or("Invalid Dropbox session")?;
    let (plan,mut parts)=ParallelPlan::new(Phase::SourceReadback,&[bytes,bytes])?;
    let mut sent=parts.remove(0);let mut checked=parts.remove(0);
    let mut reader=ThrottledReader::new(File::open(source)?,limits.clone())?;
    let mut buffer=Zeroizing::new(vec![0u8;CHUNK]);let mut offset=0u64;
    while bytes-offset>CHUNK as u64{
        reader.read_exact(&mut buffer[..])?;
        client.archive_dropbox_upload_chunk(cfg,"upload_session/append_v2",&json!({"cursor":{"session_id":session,"offset":offset},"close":false}),&buffer[..])?;
        offset+=CHUNK as u64;sent.update(offset)?;
    }
    let tail=(bytes-offset) as usize;reader.read_exact(&mut buffer[..tail])?;
    if client.archive_dropbox_target(cfg)?!=folder{return Err("Dropbox archive folder moved before commit".into());}
    let receipt=client.archive_dropbox_upload_chunk(cfg,"upload_session/finish",
        &json!({"cursor":{"session_id":session,"offset":offset},"commit":{"path":target,"mode":"add","autorename":false,"strict_conflict":true,"mute":true}}),&buffer[..tail])?;
    sent.update(bytes)?;
    let id=receipt["id"].as_str().ok_or("Missing committed file ID")?;
    let rev=receipt["rev"].as_str().ok_or("Missing committed revision")?;
    let pin=Pin{id:id.into(),rev:rev.into(),bytes,sha256:sha.to_owned(),content_hash:content.to_owned()};
    if !pin_valid(&pin)||receipt["size"].as_u64()!=Some(bytes)||receipt["content_hash"]!=content||
        receipt["path_lower"].as_str()!=Some(remote_path.to_lowercase().as_str()){
        return Err("Dropbox commit proof mismatch; reconcile target".into());
    }
    client.archive_dropbox_member(cfg,id)?;
    let response=client.recursive_dropbox_download(cfg,id,rev,bytes,&content)?;
    let (n,digest)=copy_bounded(ThrottledReader::new(response.into_reader(),limits.clone())?,std::io::sink(),bytes,|n|{checked.update(n)?;Ok(())})?;
    if n!=bytes||digest!=sha||client.archive_dropbox_target(cfg)?!=folder{return Err("Dropbox independent readback failed; reconcile target".into());}
    client.archive_dropbox_member(cfg,id)?;plan.finalizing();
    Ok(json!({"plugin":"dropbox","direction":direction,"operation":operation,"provider":"dropbox","path":remote_path,"path_display":remote_path,"account_id":cfg.principal_id,
        "id":id,"rev":rev,"bytes":bytes,"sha256":sha,"content_hash":content,"create_only":true,
        "overwrite":false,"metadata_readback_verified":true,"readback_verified":true}))
}
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct PlainProfile{provider:String,access:String,config:PathBuf,ram_stage:PathBuf}
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct PlainRestore{operation:String,profile:PathBuf,archive:PathBuf,archive_bytes:u64,archive_sha256:String,
    identity:PathBuf,remote_path:String,account_id:String,bytes:u64,sha256:String,rate:Option<u64>,confirm:String}
fn plain_scope(r:&PlainRestore)->Result<()>{
    if r.operation!="dropbox-payload-restore-v1"||!r.archive.to_string_lossy().ends_with(".tar.gz.age")||
        r.archive_bytes==0||r.archive_bytes>MAX||r.bytes==0||r.bytes>1024*1024*1024||
        !hash(&r.archive_sha256)||!hash(&r.sha256)||!r.account_id.starts_with("dbid:")||!token(&r.account_id)||
        !r.remote_path.starts_with('/')||r.remote_path.len()>1024||
        !r.remote_path.bytes().all(|b|b.is_ascii_graphic()&&b!=b'\\')||
        r.remote_path.split('/').skip(1).any(|s|s.is_empty()||s=="."||s=="..")||
        r.confirm!=format!("NEW-DROPBOX-PAYLOAD:{}:{}:{}:{}",r.account_id,r.remote_path,r.archive_sha256,r.sha256){
        return Err("Exact historical payload, account, target and independent pins required".into());
    }
    Ok(())
}
fn plain_restore(body:&[u8])->Result<Value>{
    let r:PlainRestore=serde_json::from_slice(body)?;plain_scope(&r)?;
    c::parent(&r.archive)?;secret(&r.identity)?;
    let p:PlainProfile=c::profile(&r.profile)?;
    if p.provider!="dropbox"||p.access!="payload-restore-write"{return Err("Dedicated historical payload restore writer required".into());}
    c::parent(&p.config)?;let cfg=Config::load(&p.config)?;secret(&cfg.token_file)?;
    if cfg.principal_id!=r.account_id{return Err("Dropbox destination principal mismatch".into());}
    separate(&[&r.profile,&p.config,&cfg.token_file,&p.ram_stage,&r.archive,&r.identity])?;
    let proof=c::ram_proof(&p.ram_stage)?;
    let temp=tempfile::tempdir_in(c::parent(&r.archive)?)?;
    let cipher=temp.path().join("payload.tar.gz.age");
    let mut out=OpenOptions::new().create_new(true).write(true).mode(0o600).open(&cipher)?;
    let input=multi_backup_core::cloud_drive::private_cipher(&r.archive)?;
    multi_backup_core::https_object::pinned_copy(input,&mut out,r.archive_bytes,&r.archive_sha256)?;
    out.sync_all()?;drop(out);
    let inv=archive::list(&cipher,&r.identity)?;
    let files:Vec<_>=inv.iter().filter(|m|!m.directory).collect();
    if files.len()!=1||files[0].bytes!=r.bytes||
        Path::new(&files[0].path).file_name().and_then(|n|n.to_str())!=Some("payload"){
        return Err("Archive must contain exactly the independently pinned payload".into());
    }
    let stage=tempfile::tempdir_in(&p.ram_stage)?;
    let decoded=stage.path().join("decoded");
    if archive::extract(&cipher,&r.identity,&decoded)?!=inv{return Err("Authenticated payload inventory changed".into());}
    let payload=decoded.join(archive::safe_path(&files[0].path)?);
    let f=multi_backup_core::cloud_drive::private_cipher(&payload)?;
    let (bytes,sha)=copy_bounded(f,std::io::sink(),r.bytes,|_|Ok(()))?;
    if bytes!=r.bytes||sha!=r.sha256||c::ram_proof(&p.ram_stage)?!=proof{return Err("Payload or no-swap RAM identity differs".into());}
    let content=dropbox_hash::hash_file(&payload)?;
    let limits=ExecutionLimits{max_transfer_bytes_per_sec:r.rate,..Default::default()};limits.check_host()?;
    let mut v=publish(&cfg,&payload,&r.remote_path,bytes,&sha,&content,limits,"r-out",&r.operation)?;
    if c::ram_proof(&p.ram_stage)?!=proof{return Err("RAM identity changed; reconcile remote target".into());}
    v["archive_sha256"]=json!(r.archive_sha256);v["plaintext_disk_spool"]=json!(false);Ok(v)
}
pub(crate) fn run(role:u32,body:&[u8])->Result<Value>{
    let value:Value=serde_json::from_slice(body)?;
    match(value["operation"].as_str(),role){
        (Some("dropbox-archive-recover-v1"),3)=>recover(body),
        (Some("dropbox-archive-upload-v1"),2)=>upload(body),
        (Some("dropbox-payload-restore-v1"),4)=>plain_restore(body),
        _=>Err("Wrong signed Dropbox archive operation/role".into())
    }
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn archive_bounds_and_roles(){
        assert!(!valid_remote("/folder/../x.tar.gz.age"));assert!(valid_remote("/folder/x.tar.gz.age"));
        assert!(run(1,br#"{"operation":"dropbox-archive-recover-v1"}"#).is_err());
        assert!(run(3,br#"{"operation":"dropbox-archive-upload-v1"}"#).is_err());
        for role in 0..=5{assert!(run(role,br#"{"operation":"dropbox-payload-restore-v1"}"#).is_err());}
        assert!(copy_bounded(&b"abc"[..],std::io::sink(),2,|_|Ok(())).is_err());
        assert_eq!(copy_bounded(&b"abc"[..],std::io::sink(),3,|_|Ok(())).unwrap().0,3);
    }
}
