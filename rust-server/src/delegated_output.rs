//! Explicit delegation of administrative output, first bounded POSIX backend.
//! PostgreSQL reserves ciphertext bytes before any write, across replicas.
//! An interrupted or uncertain write retains its quota charge. Never free
//! space automatically, never expose arbitrary paths or the server age key.
use super::{AppState,session,same_origin,secure_headers,audit_actor};
use crate::cluster::Database;
use axum::{body::Body,extract::{State,Path as ApiPath,DefaultBodyLimit},http::{HeaderMap,StatusCode,header},
    response::{IntoResponse,Response},Json};
use base64::Engine;
use serde::Deserialize;
use serde_json::{json,Value};
use sha2::{Sha256,Digest};
use std::{fs,io::{Read,Write,Seek,SeekFrom},path::{Path,PathBuf}};
use futures_util::StreamExt;
use tokio::io::{AsyncReadExt,AsyncWriteExt};
type Res<T>=Result<T,Box<dyn std::error::Error+Send+Sync>>;
const MAX:usize=8*1024*1024;
const MAX_STREAM:u64=32*1024*1024*1024;
fn fail(status:StatusCode,message:&str)->Response{
    secure_headers((status,Json(json!({"error":message}))))
}
fn ok(status:StatusCode,value:Value)->Response{secure_headers((status,Json(value)))}
fn id()->String{uuid::Uuid::new_v4().simple().to_string()}
fn valid_id(s:&str)->bool{s.len()==32&&s.bytes().all(|v|v.is_ascii_hexdigit())}
fn digest(data:&[u8])->String{hex::encode(Sha256::digest(data))}
fn private_dir(p:&Path)->Res<()>{
    let m=fs::symlink_metadata(p)?;
    if !m.is_dir()||m.file_type().is_symlink(){return Err("Expected private ordinary directory".into())}
    #[cfg(unix)]{
        use std::os::unix::fs::PermissionsExt;
        if m.permissions().mode()&0o077!=0{return Err("Output directory must be owner-only".into())}
    }
    Ok(())
}
pub fn configured_root()->Res<Option<PathBuf>>{
    let Some(raw)=std::env::var_os("MULTI_BACKUP_DELEGATED_OUTPUT_ROOT")else{return Ok(None)};
    let p=PathBuf::from(raw);
    if !p.is_absolute(){return Err("Delegated output root must be absolute".into())}
    private_dir(&p)?;
    Ok(Some(fs::canonicalize(p)?))
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GrantRequest{owner:String,plugin:String,quota_bytes:i64,expires_hours:Option<i32>}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Change{quota_bytes:i64,enabled:bool}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Upload{content_base64:String,sha256:String}
fn grant(db:&Database,actor:&str,req:&GrantRequest)->Res<String>{
    if req.owner.is_empty()||req.owner.len()>256||req.owner.chars().any(char::is_control)||
        req.owner.trim()!=req.owner||req.plugin!="posix"||req.quota_bytes<=0||
        req.expires_hours.is_some_and(|v|!(1..=87600).contains(&v)){
        return Err("Invalid or unsupported grant".into())
    }
    let g=id();
    db.connect()?.execute("INSERT INTO mb_delegated_grants
        (grant_id,owner_user,plugin_id,quota_bytes,expires_at,created_by)
        VALUES($1,$2,$3,$4,CASE WHEN $5::integer IS NULL THEN NULL
          ELSE now()+make_interval(hours=>$5) END,$6)",
        &[&g,&req.owner,&req.plugin,&req.quota_bytes,&req.expires_hours,&actor])?;
    Ok(g)
}
fn change(db:&Database,g:&str,req:&Change)->Res<bool>{
    if !valid_id(g)||req.quota_bytes<=0{return Ok(false)}
    Ok(db.connect()?.execute("UPDATE mb_delegated_grants SET quota_bytes=$2,enabled=$3
       WHERE grant_id=$1 AND used_bytes<=$2",&[&g,&req.quota_bytes,&req.enabled])?==1)
}
fn list(db:&Database,actor:&str,admin:bool)->Res<Value>{
    let rows=db.connect()?.query("SELECT grant_id,owner_user,plugin_id,quota_bytes,used_bytes,
        enabled,expires_at::text,(expires_at IS NULL OR expires_at>now()) FROM mb_delegated_grants
        WHERE ($2 OR owner_user=$1) ORDER BY grant_id LIMIT 501",&[&actor,&admin])?;
    Ok(json!({"grants":rows.iter().take(500).map(|r|json!({
        "id":r.get::<_,String>(0),"owner":r.get::<_,String>(1),"plugin":r.get::<_,String>(2),
        "quota_bytes":r.get::<_,i64>(3).to_string(),"used_bytes":r.get::<_,i64>(4).to_string(),
        "enabled":r.get::<_,bool>(5),"expires_at":r.get::<_,Option<String>>(6),
        "not_expired":r.get::<_,bool>(7)
    })).collect::<Vec<_>>(),"truncated":rows.len()>500,"actor_is_admin":admin,"actor_user":actor}))
}
// The conditional UPDATE locks the grant row; competing replicas cannot
// both reserve the same space. Store reservation and object in ONE transaction.
fn reserve(db:&Database,actor:&str,g:&str,bytes:i64,sha:&str)->Res<Option<String>>{
    if !valid_id(g)||bytes<=0||bytes>MAX_STREAM as i64||sha.len()!=64||
        !sha.bytes().all(|v|v.is_ascii_hexdigit()){return Ok(None)}
    let mut client=db.connect()?;let mut tx=client.transaction()?;
    let n=tx.execute("UPDATE mb_delegated_grants SET used_bytes=used_bytes+$3
        WHERE grant_id=$1 AND owner_user=$2 AND enabled
        AND (expires_at IS NULL OR expires_at>now()) AND $3<=quota_bytes-used_bytes",
        &[&g,&actor,&bytes])?;
    if n!=1{return Ok(None)}
    let object=id();
    tx.execute("INSERT INTO mb_delegated_objects(object_id,grant_id,bytes,sha256)
        VALUES($1,$2,$3,$4)",&[&object,&g,&bytes,&sha])?;
    tx.commit()?;
    Ok(Some(object))
}
fn object_dir(root:&Path,g:&str)->Res<PathBuf>{
    if !valid_id(g){return Err("Invalid grant".into())}
    private_dir(root)?;
    let dir=root.join(g);
    let mut builder=fs::DirBuilder::new();
    #[cfg(unix)]{
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    match builder.create(&dir){
        Ok(())=>{},
        Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists=>{},
        Err(e)=>return Err(e.into())
    }
    private_dir(&dir)?;
    Ok(dir)
}
fn write_object(db:&Database,root:&Path,actor:&str,g:&str,data:&[u8],sha:&str)->Res<Option<String>>{
    // An age header is a format check, not cryptographic authentication.
    // The owner retains their private key; ciphertext is never decrypted here.
    if data.len()>MAX||!data.starts_with(b"age-encryption.org/v1\n")||digest(data)!=sha{return Ok(None)}
    let Some(object)=reserve(db,actor,g,data.len() as i64,sha)?else{return Ok(None)};
    let dir=object_dir(root,g)?;
    let path=dir.join(format!("{object}.age"));
    let mut opts=fs::OpenOptions::new();opts.write(true).create_new(true);
    #[cfg(unix)]{use std::os::unix::fs::OpenOptionsExt;opts.mode(0o600);}
    let mut f=opts.open(&path)?;
    f.write_all(data)?;f.sync_all()?;drop(f);
    #[cfg(unix)]{fs::File::open(&dir)?.sync_all()?;}
    let read=fs::read(&path)?;
    if read.len()!=data.len()||digest(&read)!=sha{return Err("Readback mismatch; reservation retained".into())}
    let n=db.connect()?.execute("UPDATE mb_delegated_objects SET complete=true
       WHERE object_id=$1 AND grant_id=$2 AND NOT complete",&[&object,&g])?;
    if n!=1{return Err("Object finalization failed; reservation retained".into())}
    Ok(Some(object))
}
fn read_object(db:&Database,root:&Path,actor:&str,g:&str,o:&str)->Res<Option<Vec<u8>>>{
    if !valid_id(g)||!valid_id(o){return Ok(None)}
    let row=db.connect()?.query_opt("SELECT o.bytes,o.sha256 FROM mb_delegated_objects o
        JOIN mb_delegated_grants g ON g.grant_id=o.grant_id
        WHERE o.grant_id=$1 AND o.object_id=$2 AND g.owner_user=$3 AND o.complete
        AND g.enabled AND (g.expires_at IS NULL OR g.expires_at>now())",&[&g,&o,&actor])?;
    let Some(r)=row else{return Ok(None)};
    let len:i64=r.get(0);let sha:String=r.get(1);
    if len<=0||len>MAX as i64{return Err("Invalid recorded size".into())}
    let dir=root.join(g);private_dir(root)?;private_dir(&dir)?;
    let path=dir.join(format!("{o}.age"));
    let mut opts=fs::OpenOptions::new();opts.read(true);
    #[cfg(unix)]{
        use std::os::unix::fs::OpenOptionsExt;
        // The entire root is private to the trusted server process.
        // No arbitrary caller path or symlink is accepted.
        if !fs::symlink_metadata(&path)?.is_file(){return Err("Invalid object file".into())}
    }
    let f=opts.open(path)?;
    if !f.metadata()?.is_file()||f.metadata()?.len()!=len as u64{return Err("Object size mismatch".into())}
    let mut data=Vec::new();f.take(len as u64+1).read_to_end(&mut data)?;
    if data.len()!=len as usize||digest(&data)!=sha{return Err("Object integrity mismatch".into())}
    Ok(Some(data))
}
async fn context(state:&AppState,h:&HeaderMap,admin:bool,write:bool)->Result<(Database,PathBuf,String),Response>{
    let a=session(h,&state.0).await.ok_or_else(||fail(StatusCode::UNAUTHORIZED,"authentication_required"))?.1;
    if admin&&a.user!=state.0.name{return Err(fail(StatusCode::FORBIDDEN,"admin_required"))}
    if write&&(!same_origin(h,&state.0)||h.get("x-csrf-token").and_then(|v|v.to_str().ok())!=Some(a.csrf.as_str())){
        return Err(fail(StatusCode::FORBIDDEN,"csrf_rejected"))
    }
    if !state.0.security.hardened(){return Err(fail(StatusCode::FORBIDDEN,"hardened_https_required"))}
    if admin&&write&&!state.0.security.recovery_ok(h){return Err(fail(StatusCode::FORBIDDEN,"offline_approval_required"))}
    let db=state.0.cluster.clone().ok_or_else(||fail(StatusCode::SERVICE_UNAVAILABLE,"delegation_requires_pg"))?;
    let root=state.0.delegated_root.clone().ok_or_else(||fail(StatusCode::SERVICE_UNAVAILABLE,"delegated_output_disabled"))?;
    Ok((db,root,a.user))
}
pub async fn grants(State(s):State<AppState>,h:HeaderMap)->Response{
    let (db,_,actor)=match context(&s,&h,false,false).await{Ok(v)=>v,Err(e)=>return e};
    // Admin list is management metadata only, never payload access.
    let admin=actor==s.0.name;
    match tokio::task::spawn_blocking(move||list(&db,&actor,admin)).await{
        Ok(Ok(v))=>ok(StatusCode::OK,v),_=>fail(StatusCode::SERVICE_UNAVAILABLE,"delegation_unavailable")
    }
}
pub async fn create(State(s):State<AppState>,h:HeaderMap,Json(req):Json<GrantRequest>)->Response{
    let (db,_,actor)=match context(&s,&h,true,true).await{Ok(v)=>v,Err(e)=>return e};
    let who=actor.clone();
    match tokio::task::spawn_blocking(move||grant(&db,&actor,&req)).await{
        Ok(Ok(g))=>{audit_actor(&s.0,"delegated_grant_created",&who);ok(StatusCode::CREATED,json!({"id":g}))},
        _=>fail(StatusCode::BAD_REQUEST,"grant_rejected")
    }
}
pub async fn update(State(s):State<AppState>,h:HeaderMap,ApiPath(g):ApiPath<String>,Json(req):Json<Change>)->Response{
    let (db,_,actor)=match context(&s,&h,true,true).await{Ok(v)=>v,Err(e)=>return e};
    match tokio::task::spawn_blocking(move||change(&db,&g,&req)).await{
        Ok(Ok(true))=>{audit_actor(&s.0,"delegated_grant_changed",&actor);ok(StatusCode::OK,json!({"updated":true}))},
        _=>fail(StatusCode::CONFLICT,"grant_change_rejected")
    }
}
pub async fn objects(State(s):State<AppState>,h:HeaderMap,ApiPath(g):ApiPath<String>)->Response{
    let (db,_,actor)=match context(&s,&h,false,false).await{Ok(v)=>v,Err(e)=>return e};
    if !valid_id(&g){return fail(StatusCode::NOT_FOUND,"not_found")}
    let work=move||->Res<Value>{
        let mut c=db.connect()?;
        let rows=c.query("SELECT o.object_id,o.bytes,o.sha256 FROM mb_delegated_objects o
            JOIN mb_delegated_grants g ON g.grant_id=o.grant_id WHERE g.grant_id=$1
            AND g.owner_user=$2 AND g.enabled AND (g.expires_at IS NULL OR g.expires_at>now())
            AND o.complete ORDER BY o.created_at DESC LIMIT 501",&[&g,&actor])?;
        Ok(json!({"objects":rows.iter().take(500).map(|r|json!({"id":r.get::<_,String>(0),
            "bytes":r.get::<_,i64>(1),"sha256":r.get::<_,String>(2)})).collect::<Vec<_>>(),
            "truncated":rows.len()>500}))
    };
    match tokio::task::spawn_blocking(work).await{
        Ok(Ok(v))=>ok(StatusCode::OK,v),_=>fail(StatusCode::SERVICE_UNAVAILABLE,"delegation_unavailable")
    }
}
pub async fn upload(State(s):State<AppState>,h:HeaderMap,ApiPath(g):ApiPath<String>,Json(req):Json<Upload>)->Response{
    let (db,root,actor)=match context(&s,&h,false,true).await{Ok(v)=>v,Err(e)=>return e};
    if req.content_base64.len()>12*1024*1024{return fail(StatusCode::PAYLOAD_TOO_LARGE,"object_too_large")}
    let who=actor.clone();
    let work=move||->Res<Option<String>>{
        let data=base64::engine::general_purpose::STANDARD.decode(req.content_base64)?;
        write_object(&db,&root,&actor,&g,&data,&req.sha256)
    };
    match tokio::task::spawn_blocking(work).await{
        Ok(Ok(Some(o)))=>{audit_actor(&s.0,"delegated_ciphertext_stored",&who);ok(StatusCode::CREATED,json!({"id":o,"stored":true,"age_authenticated":false}))},
        Ok(Ok(None))=>fail(StatusCode::CONFLICT,"grant_quota_or_object_rejected"),
        _=>fail(StatusCode::SERVICE_UNAVAILABLE,"write_failed_reservation_may_be_retained")
    }
}

/// Open and verify the exact stored ciphertext before returning the same
/// descriptor for streaming. The root is private to the service; completed
/// objects are immutable through the application.
fn verified_file(path:&Path,len:u64,sha:&str)->Res<fs::File>{
    if len==0||len>MAX_STREAM||!fs::symlink_metadata(path)?.is_file(){
        return Err("Invalid encrypted object".into())
    }
    let mut f=fs::File::open(path)?;
    if !f.metadata()?.is_file()||f.metadata()?.len()!=len{return Err("Object size mismatch".into())}
    let mut h=Sha256::new();let mut size=0u64;let mut buf=[0u8;65536];
    loop{
        let n=f.read(&mut buf)?;if n==0{break;}
        size=size.checked_add(n as u64).ok_or("Object size overflow")?;
        if size>len{return Err("Object grew".into())}
        h.update(&buf[..n]);
    }
    if size!=len||hex::encode(h.finalize())!=sha{return Err("Object integrity mismatch".into())}
    f.seek(SeekFrom::Start(0))?;Ok(f)
}
fn open_owned(db:&Database,root:&Path,actor:&str,g:&str,o:&str)->Res<Option<(fs::File,u64,String)>>{
    if !valid_id(g)||!valid_id(o){return Ok(None)}
    let row=db.connect()?.query_opt("SELECT o.bytes,o.sha256 FROM mb_delegated_objects o
        JOIN mb_delegated_grants g ON g.grant_id=o.grant_id
        WHERE o.grant_id=$1 AND o.object_id=$2 AND g.owner_user=$3 AND o.complete
        AND g.enabled AND (g.expires_at IS NULL OR g.expires_at>now())",&[&g,&o,&actor])?;
    let Some(r)=row else{return Ok(None)};
    let len:i64=r.get(0);let sha:String=r.get(1);
    if len<=0{return Err("Invalid recorded size".into())}
    let dir=root.join(g);private_dir(root)?;private_dir(&dir)?;
    let f=verified_file(&dir.join(format!("{o}.age")),len as u64,&sha)?;
    Ok(Some((f,len as u64,sha)))
}
/// Durable reservation precedes accepting the body. The object remains
/// incomplete and charged on disconnect, short write, digest mismatch or
/// process death. No automatic release on an uncertain filesystem outcome.
async fn receive_stream(db:Database,root:PathBuf,actor:String,g:String,
                        len:u64,sha:String,body:Body)->Res<Option<String>>{
    if len==0||len>MAX_STREAM||sha.len()!=64||!sha.bytes().all(|v|v.is_ascii_hexdigit())||
        sha.to_ascii_lowercase()!=sha{return Ok(None)}
    let d=db.clone();let group=g.clone();let expected=sha.clone();
    let prepared=tokio::task::spawn_blocking(move||->Res<Option<(String,fs::File,PathBuf)>>{
        let Some(o)=reserve(&d,&actor,&group,len as i64,&expected)?else{return Ok(None)};
        let dir=object_dir(&root,&group)?;
        let path=dir.join(format!("{o}.age"));
        let mut opts=fs::OpenOptions::new();opts.write(true).create_new(true);
        #[cfg(unix)]{use std::os::unix::fs::OpenOptionsExt;opts.mode(0o600);}
        Ok(Some((o,opts.open(&path)?,path)))
    }).await??;
    let Some((o,f,path))=prepared else{return Ok(None)};
    let mut out=tokio::fs::File::from_std(f);
    let mut stream=body.into_data_stream();let mut hash=Sha256::new();let mut size=0u64;
    let mut prefix=Vec::with_capacity(24);
    loop{
        let next=tokio::time::timeout(std::time::Duration::from_secs(60),stream.next()).await?;
        let Some(data)=next else{break};let data=data?;
        size=size.checked_add(data.len() as u64).ok_or("Object size overflow")?;
        if size>len{return Err("Declared object size exceeded; reservation retained".into())}
        if prefix.len()<24{let n=(24-prefix.len()).min(data.len());prefix.extend_from_slice(&data[..n]);}
        out.write_all(&data).await?;hash.update(&data);
    }
    if size!=len||hex::encode(hash.finalize())!=sha||!prefix.starts_with(b"age-encryption.org/v1\n"){
        return Err("Object length, digest or format mismatch; reservation retained".into())
    }
    out.flush().await?;out.sync_all().await?;drop(out);
    let object=o.clone();
    tokio::task::spawn_blocking(move||->Res<()>{
        #[cfg(unix)]{fs::File::open(path.parent().ok_or("Missing object directory")?)?.sync_all()?;}
        let _=verified_file(&path,len,&sha)?;
        let n=db.connect()?.execute("UPDATE mb_delegated_objects SET complete=true
          WHERE object_id=$1 AND grant_id=$2 AND NOT complete",&[&object,&g])?;
        if n!=1{return Err("Uncertain object commit; reservation retained".into())}
        Ok(())
    }).await??;
    Ok(Some(o))
}
pub async fn upload_stream(State(s):State<AppState>,h:HeaderMap,ApiPath(g):ApiPath<String>,body:Body)->Response{
    let (db,root,actor)=match context(&s,&h,false,true).await{Ok(v)=>v,Err(e)=>return e};
    let len=h.get("x-mb-object-bytes").and_then(|v|v.to_str().ok()).and_then(|v|v.parse::<u64>().ok());
    let Some(len)=len else{return fail(StatusCode::BAD_REQUEST,"exact_object_bytes_required")};
    if len==0||len>MAX_STREAM{return fail(StatusCode::PAYLOAD_TOO_LARGE,"object_too_large")}
    if h.get(header::CONTENT_LENGTH).is_some_and(|v|v.to_str().ok().and_then(|v|v.parse::<u64>().ok())!=Some(len)){
        return fail(StatusCode::BAD_REQUEST,"content_length_mismatch")
    }
    let Some(sha)=h.get("x-mb-object-sha256").and_then(|v|v.to_str().ok()).map(str::to_owned)
       else{return fail(StatusCode::BAD_REQUEST,"exact_object_sha256_required")};
    let who=actor.clone();
    match receive_stream(db,root,actor,g,len,sha,body).await{
        Ok(Some(o))=>{audit_actor(&s.0,"delegated_stream_stored",&who);ok(StatusCode::CREATED,json!({"id":o,"stored":true,"age_authenticated":false}))},
        Ok(None)=>fail(StatusCode::CONFLICT,"grant_quota_or_object_rejected"),
        Err(_)=>fail(StatusCode::SERVICE_UNAVAILABLE,"stream_failed_reservation_may_be_retained")
    }
}

pub async fn download(State(s):State<AppState>,h:HeaderMap,ApiPath((g,o)):ApiPath<(String,String)>)->Response{
    let (db,root,actor)=match context(&s,&h,false,false).await{Ok(v)=>v,Err(e)=>return e};
    match tokio::task::spawn_blocking(move||open_owned(&db,&root,&actor,&g,&o)).await{
        Ok(Ok(Some((file,len,sha))))=>{
            let file=tokio::fs::File::from_std(file);
            let stream=futures_util::stream::try_unfold(file,|mut f|async move{
                let mut buf=vec![0u8;65536];let n=f.read(&mut buf).await?;
                if n==0{Ok::<_,std::io::Error>(None)}else{buf.truncate(n);Ok(Some((buf,f)))}
            });
            secure_headers(([(header::CONTENT_TYPE,"application/octet-stream".to_owned()),
                (header::CONTENT_DISPOSITION,"attachment; filename=\"backup.age\"".to_owned()),
                (header::CONTENT_LENGTH,len.to_string()),
                (header::HeaderName::from_static("x-mb-object-sha256"),sha)],
                Body::from_stream(stream)).into_response())
        },
        _=>fail(StatusCode::NOT_FOUND,"object_unavailable")
    }
}
pub fn body_limit()->DefaultBodyLimit{DefaultBodyLimit::max(12*1024*1024)}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    #[ignore="requires disposable genuine PostgreSQL 16"]
    fn real_pg_delegated_stream_over_8mib_and_failed_charge(){
        let db=crate::cluster::live_pg_ci_fixture();
        let temp=tempfile::tempdir().unwrap();
        #[cfg(unix)]{use std::os::unix::fs::PermissionsExt;fs::set_permissions(temp.path(),fs::Permissions::from_mode(0o700)).unwrap();}
        let owner=format!("oidc:{}",id());
        let key=temp.path().join("key");
        assert!(std::process::Command::new("age-keygen").arg("-o").arg(&key).status().unwrap().success());
        let recipient=std::process::Command::new("age-keygen").arg("-y").arg(&key).output().unwrap();
        let recipient=String::from_utf8(recipient.stdout).unwrap();
        let plain=temp.path().join("plain");fs::write(&plain,vec![42u8;9*1024*1024]).unwrap();
        let out=std::process::Command::new("age").args(["-r",recipient.trim()]).arg(&plain).output().unwrap();
        assert!(out.status.success());let data=out.stdout;let sha=digest(&data);let len=data.len() as u64;
        assert!(len>MAX as u64);
        let g=grant(&db,"admin",&GrantRequest{owner:owner.clone(),plugin:"posix".into(),quota_bytes:(len+100) as i64,expires_hours:None}).unwrap();
        let runtime=tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap();
        let chunks=data.chunks(65536).map(|p|Ok::<_,std::io::Error>(p.to_vec())).collect::<Vec<_>>();
        let o=runtime.block_on(receive_stream(db.clone(),temp.path().to_owned(),owner.clone(),g.clone(),len,sha.clone(),
            Body::from_stream(futures_util::stream::iter(chunks)))).unwrap().unwrap();
        let (mut f,n,d)=open_owned(&db,temp.path(),&owner,&g,&o).unwrap().unwrap();
        assert_eq!(n,len);assert_eq!(d,sha);
        let mut actual=Vec::new();f.read_to_end(&mut actual).unwrap();assert_eq!(actual,data);
        let restored=temp.path().join("received.age");fs::write(&restored,actual).unwrap();
        let dec=std::process::Command::new("age").arg("-d").arg("-i").arg(&key).arg(&restored).output().unwrap();
        assert!(dec.status.success());assert_eq!(dec.stdout,fs::read(&plain).unwrap());
        assert!(open_owned(&db,temp.path(),"admin",&g,&o).unwrap().is_none());
        assert!(runtime.block_on(receive_stream(db.clone(),temp.path().to_owned(),owner.clone(),g.clone(),100,"0".repeat(64),Body::from("short"))).is_err());
        assert!(reserve(&db,&owner,&g,1,&sha).unwrap().is_none());
        let rows=db.connect().unwrap().query("SELECT complete FROM mb_delegated_objects WHERE grant_id=$1",&[&g]).unwrap();
        assert_eq!(rows.len(),2);assert_eq!(rows.iter().filter(|r|r.get::<_,bool>(0)).count(),1);
    }
    #[test]
    #[ignore="requires disposable genuine PostgreSQL 16"]
    fn real_pg_delegated_output_quota_and_owner_isolation(){
        let db=crate::cluster::live_pg_ci_fixture();
        let temp=tempfile::tempdir().unwrap();
        #[cfg(unix)]{use std::os::unix::fs::PermissionsExt;fs::set_permissions(temp.path(),fs::Permissions::from_mode(0o700)).unwrap();}
        let owner=format!("oidc:{}",id());
        // Genuine age encrypted file, independent CLI plaintext comparison.
        let key=temp.path().join("key");
        assert!(std::process::Command::new("age-keygen").arg("-o").arg(&key).status().unwrap().success());
        let recipient=std::process::Command::new("age-keygen").arg("-y").arg(&key).output().unwrap();
        assert!(recipient.status.success());
        let recipient=String::from_utf8(recipient.stdout).unwrap();
        let plain=temp.path().join("plain");fs::write(&plain,b"owner data").unwrap();
        let out=std::process::Command::new("age").args(["-r",recipient.trim()]).arg(&plain).output().unwrap();
        assert!(out.status.success());
        let data=out.stdout;let sha=digest(&data);
        let g=grant(&db,"admin",&GrantRequest{owner:owner.clone(),plugin:"posix".into(),quota_bytes:data.len() as i64,expires_hours:Some(1)}).unwrap();
        assert!(write_object(&db,temp.path(),"admin",&g,&data,&sha).unwrap().is_none());
        assert!(write_object(&db,temp.path(),"oidc:other",&g,&data,&sha).unwrap().is_none());
        let barrier=std::sync::Barrier::new(2);
        let results=std::thread::scope(|s|{
            let a=s.spawn(||{barrier.wait();write_object(&db,temp.path(),&owner,&g,&data,&sha).unwrap()});
            let b=s.spawn(||{barrier.wait();write_object(&db,temp.path(),&owner,&g,&data,&sha).unwrap()});
            [a.join().unwrap(),b.join().unwrap()]
        });
        assert_eq!(results.iter().filter(|x|x.is_some()).count(),1);
        let o=results.into_iter().flatten().next().unwrap();
        assert!(read_object(&db,temp.path(),"admin",&g,&o).unwrap().is_none());
        assert!(read_object(&db,temp.path(),"oidc:other",&g,&o).unwrap().is_none());
        let recovered=read_object(&db,temp.path(),&owner,&g,&o).unwrap().unwrap();
        assert_eq!(recovered,data);
        let restore=temp.path().join("recovered.age");fs::write(&restore,recovered).unwrap();
        let dec=std::process::Command::new("age").arg("-d").arg("-i").arg(&key).arg(&restore).output().unwrap();
        assert!(dec.status.success());assert_eq!(dec.stdout,b"owner data");
        assert!(!change(&db,&g,&Change{quota_bytes:1,enabled:true}).unwrap());
        assert!(change(&db,&g,&Change{quota_bytes:data.len() as i64,enabled:false}).unwrap());
        assert!(read_object(&db,temp.path(),&owner,&g,&o).unwrap().is_none());
        assert!(reserve(&db,&owner,&g,1,&sha).unwrap().is_none());
        let rows=list(&db,&owner,false).unwrap();
        assert_eq!(rows["grants"][0]["used_bytes"],data.len().to_string());
        assert_eq!(list(&db,"oidc:other",false).unwrap()["grants"].as_array().unwrap().len(),0);
    }
}
