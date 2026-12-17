//! Bounded signed Dropbox tree backup with exact account/folder scope.
//! Existing archive/manifest layout, separate signed checkpoint authority.
use crate::adapter::{common as c,api::{Client,Config}};
use multi_backup_core::{archive,dropbox_hash,journal,protected_config,utc_time,
    execution_policy::{ExecutionLimits,ThrottledReader},task_progress::{ParallelPlan,Phase}};
use serde::Deserialize;
use serde_json::{json,Value};
use sha2::{Digest,Sha256};
use std::{collections::HashSet,fs::{self,File,OpenOptions},io::{Read,Write},os::{fd::AsRawFd,unix::fs::{OpenOptionsExt,PermissionsExt}},path::{Path,PathBuf}};
use zeroize::Zeroizing;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct Profile{provider:String,access:String,config:PathBuf,ram_stage:PathBuf}
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct Request{operation:String,profile:PathBuf,output:PathBuf,remote_path:String,recipient:String,resume:bool,
    max_entries:usize,max_file_bytes:u64,max_total_bytes:u64,rate:Option<u64>,confirm:String}
fn hash(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))}
fn sha_file(p:&Path)->Result<String>{
    let f=OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK).open(p)?;
    let m=f.metadata()?;
    use std::os::unix::fs::MetadataExt;
    if !m.is_file()||m.uid()!=unsafe{libc::geteuid()}||m.nlink()!=1||m.mode()&0o077!=0{return Err("Unsafe private encrypted object".into());}
    let mut f=f;let mut h=Sha256::new();let mut b=[0u8;65536];
    loop{let n=f.read(&mut b)?;if n==0{break;}h.update(&b[..n]);}
    Ok(hex::encode(h.finalize()))
}
fn child_dir(p:&Path)->Result<()>{
    if !p.exists(){fs::create_dir(p)?;fs::set_permissions(p,fs::Permissions::from_mode(0o700))?;}
    c::private_dir(p)
}
fn atomic_new(p:&Path,v:&Value)->Result<()>{
    let parent=c::parent(p)?;c::absent(p)?;
    let mut t=tempfile::NamedTempFile::new_in(parent)?;
    serde_json::to_writer(&mut t,v)?;t.write_all(b"\n")?;t.as_file().sync_all()?;
    t.persist_noclobber(p)?;File::open(parent)?.sync_all()?;Ok(())
}
fn read_json(p:&Path)->Result<Value>{
    let raw=Zeroizing::new(protected_config::read_owner_only(p,65536)?);Ok(serde_json::from_slice(&raw)?)
}
fn same_or_nested(a:&Path,b:&Path)->bool{a.starts_with(b)||b.starts_with(a)}
fn fields(r:&Request)->Result<()>{
    if r.operation!="dropbox-tree-backup-v1"||!(1..=10000).contains(&r.max_entries)||
        !(1..=1024*1024*1024).contains(&r.max_file_bytes)||r.max_total_bytes<r.max_file_bytes||r.max_total_bytes>1024*1024*1024*1024||
        !r.remote_path.starts_with('/')||r.remote_path.len()>1024||r.remote_path.chars().any(char::is_control)||
        r.remote_path.split('/').skip(1).any(|s|s.is_empty()||s=="."||s=="..")||
        !multi_backup_core::age_format::recipient_with_legacy(&r.recipient,r.recipient.starts_with("age1")&&r.recipient.len()>=24&&r.recipient.len()<=160&&
        r.recipient.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit())){
        return Err("Invalid bounded Dropbox recursive request".into());
    }Ok(())
}
fn text<'a>(v:&'a Value,k:&str)->Result<&'a str>{
    v[k].as_str().filter(|s|!s.is_empty()&&s.len()<=4096&&!s.chars().any(char::is_control)).ok_or_else(||"Invalid Dropbox listing field".into())
}
fn object_key(id:&str,rev:&str)->String{
    let mut h=Sha256::new();h.update(id.as_bytes());h.update([0]);h.update(rev.as_bytes());hex::encode(h.finalize())
}
fn listing(client:&Client,cfg:&Config,r:&Request,root:&str)->Result<(Vec<Value>,u64)>{
    let mut cursor=None;let mut cursors=HashSet::new();let mut paths=HashSet::new();let mut ids=HashSet::new();
    let mut entries=Vec::new();let mut total=0u64;let prefix=format!("{root}/");
    for _ in 0..=r.max_entries{
        let page=client.recursive_dropbox_page(cfg,cursor.as_deref())?;
        let items=page["entries"].as_array().ok_or("Missing Dropbox listing")?;
        if entries.len().saturating_add(items.len())>r.max_entries{return Err("Dropbox recursive entry limit exceeded".into());}
        for item in items{
            let path=text(item,"path_lower")?;let display=text(item,"path_display")?;
            if !path.starts_with(&prefix)||path[prefix.len()..].split('/').any(|p|p.is_empty()||p=="."||p=="..")||
                display.to_lowercase()!=path||!paths.insert(path.to_owned())||!ids.insert(text(item,"id")?.to_owned()){
                return Err("Dropbox listing escaped approved folder or contains duplicate identity".into());
            }
            match item[".tag"].as_str(){
                Some("folder")=>entries.push(json!({"kind":"folder","path":display})),
                Some("file")=>{
                    let id=text(item,"id")?;let rev=text(item,"rev")?;
                    let bytes=item["size"].as_u64().ok_or("Missing Dropbox length")?;
                    let digest=text(item,"content_hash")?;
                    if !id.starts_with("id:")||id.len()>256||rev.len()>256||!hash(digest)||bytes>r.max_file_bytes{
                        return Err("Invalid bounded Dropbox file metadata".into());
                    }
                    total=total.checked_add(bytes).ok_or("Dropbox total overflow")?;
                    if total>r.max_total_bytes{return Err("Dropbox recursive byte limit exceeded".into());}
                    let key=object_key(id,rev);
                    entries.push(json!({"kind":"file","id":id,"rev":rev,"path":display,"bytes":bytes,
                        "content_hash":digest,"encrypted_object":format!("objects/{}/{}.tar.gz.age",&key[..2],key)}));
                }
                _=>return Err("Unsupported Dropbox listing entry".into()),
            }
        }
        match page["has_more"].as_bool(){
            Some(false)=>{entries.sort_by(|a,b|a["path"].as_str().cmp(&b["path"].as_str()));return Ok((entries,total));}
            Some(true)=>{
                let next=page["cursor"].as_str().filter(|s|!s.is_empty()&&s.len()<=16384).ok_or("Invalid Dropbox cursor")?;
                if !cursors.insert(next.to_owned()){return Err("Repeated Dropbox cursor".into());}
                cursor=Some(next.to_owned());
            }
            None=>return Err("Missing Dropbox pagination state".into()),
        }
    }
    Err("Dropbox pagination bound exceeded".into())
}
fn receipt_path(target:&Path)->PathBuf{PathBuf::from(format!("{}.signed.json",target.display()))}
fn verified(target:&Path,entry:&Value,scope:&str)->Result<bool>{
    let receipt=receipt_path(target);
    if !target.exists()&&!receipt.exists(){return Ok(false);}
    let pin=read_json(&receipt)?;
    if pin["schema"]!=1||pin["scope"]!=scope||pin["entry"]!=*entry||pin["ciphertext_sha256"]!=sha_file(target)?{
        return Err("Existing Dropbox object lacks matching signed-scope evidence; reconcile, never overwrite".into());
    }
    let side=PathBuf::from(format!("{}.sha256",target.display()));
    let raw=protected_config::read_owner_only(&side,512)?;
    if std::str::from_utf8(&raw)?.trim_end()!=format!("{}  {}",pin["ciphertext_sha256"].as_str().ok_or("Missing digest")?,target.file_name().unwrap().to_string_lossy()){
        return Err("Dropbox encrypted object sidecar mismatch".into());
    }
    Ok(true)
}
pub(crate) fn run(role:u32,body:&[u8])->Result<Value>{
    if role!=1{return Err("Recursive Dropbox backup requires B-In".into());}
    let r:Request=serde_json::from_slice(body)?;fields(&r)?;
    c::private_dir(&r.output)?;
    let p:Profile=c::profile(&r.profile)?;
    if p.provider!="dropbox"||p.access!="recursive-backup-read"||p.config==r.profile{return Err("Explicit recursive Dropbox read-only profile required".into());}
    c::parent(&p.config)?;let cfg=Config::load(&p.config)?;
    c::parent(&cfg.token_file)?;
    if cfg.token_file==r.profile||cfg.token_file==p.config{return Err("Separate private OAuth token required".into());}
    for path in [&r.profile,&p.config,&cfg.token_file,&p.ram_stage]{
        if same_or_nested(&r.output,path){return Err("Dropbox output and authority/RAM stage must be disjoint".into());}
    }
    for path in [&r.profile,&p.config,&cfg.token_file]{if same_or_nested(&p.ram_stage,path){return Err("Separate Dropbox RAM stage required".into());}}
    let ram=c::ram_proof(&p.ram_stage)?;
    let expected=format!("DROPBOX-TREE:{}:{}:{}:{}:{}",cfg.principal_id,cfg.parent_id,r.remote_path,r.output.display(),r.recipient);
    if r.confirm!=expected{return Err("Exact recursive Dropbox scope confirmation required".into());}
    let limits=ExecutionLimits{max_transfer_bytes_per_sec:r.rate,..Default::default()};limits.check_host()?;
    let client=Client::connect(&cfg)?;
    let root=client.recursive_dropbox_folder(&cfg)?;
    if root!=r.remote_path.to_lowercase(){return Err("Dropbox folder differs from approved path".into());}
    let (entries,total)=listing(&client,&cfg,&r,&root)?;
    if client.recursive_dropbox_folder(&cfg)?!=root{return Err("Dropbox folder moved during enumeration".into());}
    let scope=journal::config_hash(&json!({"provider":"dropbox","principal":cfg.principal_id,"folder":cfg.parent_id,
        "output":r.output,"recipient":r.recipient,"remote_path":r.remote_path}));
    let state=r.output.join(".state");child_dir(&state)?;
    let lock=OpenOptions::new().read(true).write(true).create(true).mode(0o600).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK).open(state.join("dropbox-signed.lock"))?;
    if !lock.metadata()?.is_file()||unsafe{libc::flock(lock.as_raw_fd(),libc::LOCK_EX|libc::LOCK_NB)}!=0{return Err("Another Dropbox signed session owns this store".into());}
    let active=state.join("dropbox-signed-active.json");
    let list_hash=journal::config_hash(&json!(entries));
    let name=if r.resume{
        let old=read_json(&active)?;
        if old["scope"]!=scope||old["listing_sha256"]!=list_hash||old["schema"]!=1{return Err("Dropbox resume scope or exact listing changed".into());}
        let n=text(&old,"manifest_name")?;
        if n.len()!=33||!n.is_ascii()||!n.ends_with(".tar.gz.age")||!n[..22].bytes().all(|b|b.is_ascii_digit()||matches!(b,b'T'|b'Z')){return Err("Unsafe Dropbox checkpoint name".into());}
        n.to_owned()
    }else{
        let n=format!("{}.tar.gz.age",utc_time::compact_micros(utc_time::now()));
        atomic_new(&active,&json!({"schema":1,"scope":scope,"listing_sha256":list_hash,"manifest_name":n}))?;n
    };
    let base=r.output.join("dropbox");child_dir(&base)?;
    let objects=base.join("objects");child_dir(&objects)?;
    let manifests=base.join("manifests");child_dir(&manifests)?;
    let mut pending=Vec::new();let mut reused=0usize;let mut transferred=0u64;
    let mut folders=0usize;
    for entry in &entries{
        if entry["kind"]=="folder"{folders+=1;continue;}
        let target=base.join(text(entry,"encrypted_object")?);child_dir(target.parent().ok_or("Missing object parent")?)?;
        if verified(&target,entry,&scope)?{reused+=1;}else{pending.push((target,entry));}
    }
    let planned=pending.iter().try_fold(0u64,|sum,(_,e)|sum.checked_add(e["bytes"].as_u64().unwrap())).ok_or("Dropbox transfer total overflow")?;
    let mut telemetry=if planned>0{let (plan,mut parts)=ParallelPlan::new(Phase::SourceTransfer,&[planned])?;Some((plan,parts.remove(0)))}else{None};
    for (target,entry) in &pending{
        if c::ram_proof(&p.ram_stage)?!=ram{return Err("Dropbox RAM stage changed".into());}
        let tmp=tempfile::tempdir_in(&p.ram_stage)?;
        let payload=tmp.path().join("payload");
        let bytes=entry["bytes"].as_u64().unwrap();let digest=text(entry,"content_hash")?;
        let response=client.recursive_dropbox_download(&cfg,text(entry,"id")?,text(entry,"rev")?,bytes,digest)?;
        let mut reader=ThrottledReader::new(response.into_reader(),limits.clone())?;
        let mut out=OpenOptions::new().write(true).create_new(true).mode(0o600).open(&payload)?;
        let mut buf=Zeroizing::new([0u8;65536]);let mut n=0u64;
        loop{
            let k=reader.read(&mut buf[..])?;if k==0{break;}
            n=n.checked_add(k as u64).ok_or("Dropbox length overflow")?;
            if n>bytes{return Err("Dropbox content exceeded pinned length".into());}
            out.write_all(&buf[..k])?;
            if let Some((_,part))=telemetry.as_mut(){part.update(transferred+n)?;}
        }
        out.sync_all()?;drop(out);
        if n!=bytes||dropbox_hash::hash_file(&payload)?!=digest||c::ram_proof(&p.ram_stage)?!=ram{
            return Err("Dropbox revision failed size/content-hash or RAM proof".into());
        }
        archive::create(tmp.path(),target,&r.recipient,"multi-backup/dropbox")?;
        File::open(target)?.sync_all()?;
        let cipher=sha_file(target)?;
        atomic_new(&receipt_path(target),&json!({"schema":1,"scope":scope,"entry":entry,"ciphertext_sha256":cipher}))?;
        if !verified(target,entry,&scope)?{return Err("Dropbox encrypted object not durable".into());}
        transferred+=bytes;
    }
    if let Some((plan,_))=&telemetry{plan.finalizing();}
    if client.recursive_dropbox_folder(&cfg)?!=root{return Err("Dropbox folder moved during backup".into());}
    let (after,_)=listing(&client,&cfg,&r,&root)?;
    if journal::config_hash(&json!(after))!=list_hash{return Err("Dropbox source listing changed; no manifest certified".into());}
    let counts=json!({"files_seen":pending.len()+reused,"saved":pending.len(),"reused":reused,"folders":folders,"errors":0});
    let manifest=json!({"schema":1,"backend":"dropbox","created_utc":name.trim_end_matches(".tar.gz.age"),"counts":counts,
        "entries":entries,"retention":"append-only; no remote delete/purge APIs"});
    let raw=Zeroizing::new(serde_json::to_vec_pretty(&manifest)?);
    if raw.len()>16*1024*1024||c::ram_proof(&p.ram_stage)?!=ram{return Err("Dropbox manifest or RAM stage exceeded bound".into());}
    let tmp=tempfile::tempdir_in(&p.ram_stage)?;
    fs::write(tmp.path().join("manifest.json"),&*raw)?;
    let target=manifests.join(&name);
    archive::create(tmp.path(),&target,&r.recipient,"multi-backup/dropbox")?;
    File::open(&target)?.sync_all()?;File::open(&manifests)?.sync_all()?;
    let manifest_sha=sha_file(&target)?;
    fs::remove_file(&active)?;File::open(&state)?.sync_all()?;
    Ok(json!({"plugin":"dropbox","direction":"b-in","operation":r.operation,"backend":"dropbox",
        "manifest":target,"manifest_sha256":manifest_sha,"listing_sha256":list_hash,"scope":scope,
        "counts":counts,"source_bytes":total,"transferred_bytes":transferred,"source_unchanged":true,
        "encrypted":true,"remote_modified":false,"plaintext_disk_spool":false}))
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn recursive_role_and_request_limits(){
        assert!(run(2,b"{}").unwrap_err().to_string().contains("requires B-In"));
        let mut r:Request=serde_json::from_value(json!({"operation":"dropbox-tree-backup-v1","profile":"/p","output":"/o","remote_path":"/approved",
            "recipient":"age1qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqq","resume":false,"max_entries":10,"max_file_bytes":1024,"max_total_bytes":4096,"confirm":"x"})).unwrap();
        assert!(fields(&r).is_ok());r.max_entries=10001;assert!(fields(&r).is_err());
        assert_ne!(object_key("id:a","bc"),object_key("id:ab","c"));
    }
}
