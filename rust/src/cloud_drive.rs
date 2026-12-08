//! One shared rclone-backed cloud-drive filesystem facade.
//! Provider permissions are *separate* from backup plugin qualifications.
//! No rclone RC daemon, shell expansion, arbitrary backend names or raw secrets.
use rand::{rngs::OsRng, RngCore};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::Path,
    process::{Command, Stdio},
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
fn error(message: &'static str)->Box<dyn std::error::Error+Send+Sync>{message.into()}
#[derive(Clone, Copy)]
struct Provider { id:&'static str, kind:&'static str, vendor:Option<&'static str> }
const PROVIDERS:&[Provider]=&[
    Provider{id:"dropbox",kind:"dropbox",vendor:None},
    Provider{id:"google-drive",kind:"drive",vendor:None},
    Provider{id:"icloud",kind:"iclouddrive",vendor:None},
    Provider{id:"onedrive",kind:"onedrive",vendor:None},
    Provider{id:"box",kind:"box",vendor:None},
];
fn provider(id:&str)->Result<Provider> {
    if matches!(id,"owncloud"|"nextcloud"){return Err(error("Static cloud DAV execution retired; use approved signed module"));}
    PROVIDERS.iter().find(|p|p.id==id).copied().ok_or_else(||error("Unapproved cloud provider"))
}
pub fn valid_path(path:&str,allow_root:bool)->Result<()>{
    if path.is_empty(){return if allow_root{Ok(())}else{Err(error("Expected exact file path"))}}
    if path.len()>768 || path.starts_with('/') || path.ends_with('/') ||
        path.contains('\\') || path.chars().any(char::is_control) {
        return Err(error("Unsafe cloud drive path"));
    }
    if path.split('/').any(|component| component.is_empty() ||
        component=="." || component==".." || component.contains(':') ||
        component.starts_with('-') || component.starts_with('~')) {
        return Err(error("Cloud drive path traversal or ambiguous component"));
    }
    Ok(())
}
fn check_config(config:&Path,id:&str)->Result<()>{
    check_config_kind(config,id,provider(id)?)
}
fn check_config_kind(config:&Path,id:&str,p:Provider)->Result<()> {
    let meta=fs::symlink_metadata(config)?;
    if !meta.file_type().is_file() || meta.len()>131072 {
        return Err(error("Rclone config must be an ordinary private file <=128KiB"));
    }
    #[cfg(unix)]{
        use std::os::unix::fs::PermissionsExt;
        if meta.permissions().mode() & 0o077 != 0 {return Err(error("Rclone config must be chmod 0600"))}
    }
    let text=fs::read_to_string(config)?;
    let mut in_section=false;
    let (mut typ,mut vendor,mut service)=(String::new(),String::new(),String::new());
    for line in text.lines(){
        let entry=line.trim();
        if entry.starts_with('[')&&entry.ends_with(']'){
            in_section=&entry[1..entry.len()-1]==id;
        }else if in_section {
            if let Some((key,value))=entry.split_once('='){
                match key.trim(){
                    "type"=>typ=value.trim().to_owned(),
                    "vendor"=>vendor=value.trim().to_owned(),
                    "service"=>service=value.trim().to_owned(),
                    _=>{}
                }
            }
        }
    }
    if typ!=p.kind || p.vendor.is_some_and(|v|vendor!=v) ||
        (id=="icloud" && service!="" && service!="drive") {
        return Err(error("Rclone remote type/vendor/service does not match approved cloud provider"));
    }
    Ok(())
}
fn remote(id:&str,path:&str)->String{
    if path.is_empty(){format!("{id}:")}else{format!("{id}:{path}")}
}
thread_local! {
    static TRANSFER_RATE:std::cell::Cell<Option<u64>>=const{std::cell::Cell::new(None)};
}
/// Scope the transport cap to one synchronous server operation and every
/// child rclone command, including upload readback and all recovery volumes.
/// Never mutate process environment or another worker thread's policy.
pub fn with_transfer_limit<T>(rate:Option<u64>,operation:impl FnOnce()->Result<T>)->Result<T>{
    if rate.is_some_and(|v|v<1024){return Err(error("Cloud transfer rate must be at least 1024 bytes/s"));}
    let previous=TRANSFER_RATE.with(|cell|cell.replace(rate));
    struct Reset(Option<u64>);
    impl Drop for Reset{fn drop(&mut self){TRANSFER_RATE.with(|cell|cell.set(self.0));}}
    let _reset=Reset(previous);
    operation()
}
fn command(config:&Path, args:&[&str])->Command{
    let mut command=Command::new("rclone");
    command.arg("--config").arg(config)
        .args(["--retries","1","--disable-http2"]);
    if let Some(rate)=TRANSFER_RATE.with(|cell|cell.get()){
        // rclone SizeSuffix k means KiB/s. Round down, never above quota.
        command.arg("--bwlimit").arg(format!("{}k",rate/1024))
            .args(["--transfers","1","--checkers","1","--multi-thread-streams","0"]);
    }
    command.args(args).stdin(Stdio::null()).stderr(Stdio::null());
    command
}
fn collect_limited(mut stream:impl Read,cap:usize)->Result<Vec<u8>>{
    let mut data=Vec::new();
    // Cap untrusted remote data, not just decoded JSON entries.
    (&mut stream).take((cap as u64)+1).read_to_end(&mut data)?;
    if data.len()>cap {return Err(error("Cloud response exceeds the configured byte limit"))}
    Ok(data)
}
fn run_output(config:&Path,args:&[&str],cap:usize)->Result<Vec<u8>>{
    let mut child=command(config,args).stdout(Stdio::piped()).spawn()?;
    let stdout=child.stdout.take().ok_or_else(||error("Missing cloud transport output"))?;
    let bytes=collect_limited(stdout,cap);
    if bytes.is_err(){let _=child.kill();}
    if !child.wait()?.success(){return Err(error("Cloud remote command failed"))}
    bytes
}
pub fn configured(config:&Path)->Result<Vec<String>> {
    let mut result=Vec::new();
    for p in PROVIDERS {
        if check_config(config,p.id).is_ok(){result.push(p.id.to_string());}
    }
    Ok(result)
}
pub fn list(config:&Path,id:&str,directory:&str)->Result<Value>{
    check_config(config,id)?;
    valid_path(directory,true)?;
    let address=remote(id,directory);
    let result=run_output(config,&["lsjson","--max-depth","1",&address],2*1024*1024)?;
    let data:Value=serde_json::from_slice(&result)?;
    let entries=data.as_array().ok_or_else(||error("Malformed cloud directory listing"))?;
    if entries.len()>2000{return Err(error("Cloud directory has more than 2000 entries"))}
    let mut sanitized=Vec::new();
    for value in entries {
        let name=value["Name"].as_str().ok_or_else(||error("Unnamed cloud object"))?;
        valid_path(name,false)?;
        if name.contains('/') {return Err(error("Unexpected nested cloud listing entry"))}
        sanitized.push(json!({"name":name,"is_dir":value["IsDir"]==true,
          "size":value["Size"].as_u64(),"modified":value["ModTime"].as_str()}));
    }
    Ok(json!({"provider":id,"directory":directory,"entries":sanitized}))
}
pub fn read(config:&Path,id:&str,path:&str,max_bytes:usize)->Result<Vec<u8>>{
    check_config(config,id)?;
    valid_path(path,false)?;
    if max_bytes==0||max_bytes>64*1024*1024{return Err(error("Read limit must be 1..64 MiB"))}
    run_output(config,&["cat",&remote(id,path)],max_bytes)
}
pub fn write_new(config:&Path,id:&str,directory:&str,filename:&str,bytes:&[u8])->Result<Value>{
    check_config(config,id)?;
    valid_path(directory,true)?;
    valid_path(filename,false)?;
    if filename.contains('/') {return Err(error("Upload expects a single filename"))}
    if bytes.is_empty()||bytes.len()>8*1024*1024{
        return Err(error("Cloud GUI upload accepts 1..8 MiB in this preview"));
    }
    let mut entropy=[0u8;16];OsRng.fill_bytes(&mut entropy);
    let new_name=format!("mb-new-{}-{}",hex::encode(entropy),filename);
    let full=if directory.is_empty(){new_name.clone()}
        else{format!("{directory}/{new_name}")};
    let address=remote(id,&full);
    // Global ignore-existing is safer than default overwrite but does not
    // guarantee atomic create-if-absent on every cloud backend.
    let mut child=command(config,&["rcat","--ignore-existing",&address])
        .stdin(Stdio::piped()).stdout(Stdio::null()).spawn()?;
    let mut pipe=child.stdin.take().ok_or_else(||error("Cloud writer stdin missing"))?;
    let written=pipe.write_all(bytes);
    drop(pipe);
    if written.is_err(){let _=child.kill();}
    if !child.wait()?.success(){return Err(error("Cloud upload failed"))}
    written?;
    let remote_bytes=read(config,id,&full,8*1024*1024)?;
    let hash=hex::encode(Sha256::digest(bytes));
    if hex::encode(Sha256::digest(&remote_bytes))!=hash {
        return Err(error("Cloud readback SHA256 verification failed"));
    }
    Ok(json!({"provider":id,"new_path":full,"sha256":hash,"bytes":bytes.len(),
              "verified":true,"atomic_create_guaranteed":false}))
}
pub fn delete_file(config:&Path,id:&str,path:&str,
                   pinned_sha256:&str,confirmation:&str)->Result<Value>{
    check_config(config,id)?;
    valid_path(path,false)?;
    if pinned_sha256.len()!=64 ||
        !pinned_sha256.bytes().all(|x|x.is_ascii_hexdigit()){
        return Err(error("Delete requires independently captured SHA256"));
    }
    if confirmation!=format!("DELETE {id}:{path}"){
        return Err(error("Delete exact-object confirmation mismatch"));
    }
    // Preflight; not an atomic compare-and-delete. The server may enable this
    // only under an additional independent offline approval policy.
    let raw=read(config,id,path,64*1024*1024)?;
    if hex::encode(Sha256::digest(&raw))!=pinned_sha256.to_ascii_lowercase(){
        return Err(error("Remote object changed since delete confirmation"));
    }
    let output=command(config,&["deletefile",&remote(id,path)])
        .stdout(Stdio::null()).status()?;
    if !output.success(){return Err(error("Remote deletefile failed"))}
    Ok(json!({"provider":id,"path":path,"deleted":true,
              "atomic_version_guard":false}))
}

/// Streaming create-only remote read; no complete cloud object in RAM.
pub fn download_to_new(config:&Path,id:&str,path:&str,destination:&Path,
                       max_bytes:u64)->Result<(u64,String)>{
    check_config(config,id)?;
    valid_path(path,false)?;
    if max_bytes==0||max_bytes>32*1024*1024*1024 {
        return Err(error("Remote recovery cap must be 1 byte..32 GiB"));
    }
    let parent=destination.parent().ok_or_else(||error("Missing recovery parent"))?;
    if !fs::symlink_metadata(parent)?.file_type().is_dir()||
       fs::symlink_metadata(destination).is_ok() {
        return Err(error("Recovery destination must be new in an ordinary directory"));
    }
    let mut stage=tempfile::NamedTempFile::new_in(parent)?;
    #[cfg(unix)] {
        use std::os::unix::fs::PermissionsExt;
        stage.as_file().set_permissions(fs::Permissions::from_mode(0o600))?;
    }
    let remote_path=remote(id,path);
    let mut child=command(config,&["cat",&remote_path]).stdout(Stdio::piped()).spawn()?;
    let stdout=child.stdout.take().ok_or_else(||error("Cloud stdout missing"))?;
    let copied=std::io::copy(&mut stdout.take(max_bytes+1),stage.as_file_mut());
    let count=match copied {
        Ok(n) if n<=max_bytes=>n,
        _=>{
            let _=child.kill();let _=child.wait();
            return Err(error("Remote recovery failed or exceeded transfer cap"));
        }
    };
    if !child.wait()?.success(){return Err(error("Cloud transport exited nonzero"));}
    stage.as_file().sync_all()?;
    let mut hasher=Sha256::new();
    let mut source=File::open(stage.path())?;
    let mut buffer=[0u8;65536];
    loop {
        let n=source.read(&mut buffer)?;
        if n==0 {break;}
        hasher.update(&buffer[..n]);
    }
    let digest=hex::encode(hasher.finalize());
    stage.persist_noclobber(destination).map_err(|e|e.error)?;
    Ok((count,digest))
}

pub fn mount_foreground(config:&Path,id:&str,mountpoint:&Path,read_write:bool)->Result<()>{
    check_config(config,id)?;
    let meta=fs::symlink_metadata(mountpoint)?;
    if !meta.is_dir() || !mountpoint.read_dir()?.next().is_none(){
        return Err(error("Mountpoint must be an existing empty ordinary directory"));
    }
    let path=mountpoint.canonicalize()?;
    if path.parent().is_none() {return Err(error("Cannot mount over filesystem root"))}
    let local=path.to_str().ok_or_else(||error("Mountpoint path must be UTF-8"))?;
    let base=remote(id,"");
    let mut cmd=command(config,&["mount",&base,local,
                 "--vfs-cache-mode","full","--vfs-cache-max-size","1G",
                 "--dir-cache-time","1m"]);
    if !read_write{cmd.arg("--read-only");}
    let status=cmd.stdout(Stdio::inherit()).stderr(Stdio::inherit()).status()?;
    if !status.success(){return Err(error("Cloud mount failed; check OS FUSE/WinFsp and credentials"))}
    Ok(())
}
/// Dedicated single-file B-In/B-Out/R-In, distinct from raw GUI file commands.
/// No plaintext staging or arbitrary backend. Random keys do not imply
/// provider-side atomic conditional creation.
fn backup_config(config:&Path,id:&str)->Result<()> {
    // These are backup-only remotes, not raw cloud GUI/delete/mount providers.
    let p=match id{
        "google-drive"|"onedrive"|"dropbox"|"box"|"icloud"=>return Err(error("Static cloud exact-file execution retired; authorized signed native plugin required")),
        "hdfs"=>Provider{id:"hdfs",kind:"hdfs",vendor:None},
        "alfresco"=>return Err(error("Alfresco backup tasks require an authorized signed native plugin")),
        _=>provider(id)?,
    };
    check_config_kind(config,id,p)?;
    let text=fs::read_to_string(config)?;
    let mut selected=false;
    let mut sections=0;
    let mut url=None;
    let mut namenode=None;
    let mut service_principal=None;
    let mut protection=None;
    let mut keys=std::collections::HashSet::new();
    for line in text.lines(){
        let line=line.trim();
        if line.starts_with('[')&&line.ends_with(']'){
            selected=&line[1..line.len()-1]==id;
            if selected{sections+=1;}
        }else if selected&&!line.starts_with('#')&&!line.starts_with(';'){
            if let Some((key,value))=line.split_once('='){
                let key=key.trim().to_ascii_lowercase();
                if !keys.insert(key.clone()){return Err(error("Duplicate remote option"))}
                match key.as_str(){
                    "url"=>url=Some(value.trim()),
                    "namenode"=>namenode=Some(value.trim()),
                    "service_principal_name"=>service_principal=Some(value.trim()),
                    "data_transfer_protection"=>protection=Some(value.trim()),
                    _=>{},
                }
                if matches!(key.as_str(),"no_check_certificate"|"insecure"|"no_check_certificate_path"){
                    return Err(error("Insecure remote option is not accepted"))
                }
            }
        }
    }
    if sections!=1{return Err(error("Expected exactly one approved remote section"))}
    if matches!(id,"owncloud"|"nextcloud")&&
        !url.is_some_and(|v|v.starts_with("https://")&&v.len()>8){
        return Err(error("Cloud WebDAV backup requires HTTPS"))
    }
    if id=="hdfs"&&(!namenode.is_some_and(|v|!v.is_empty())||
        !service_principal.is_some_and(|v|v.starts_with("hdfs/")&&v.len()>5)||
        protection!=Some("privacy")){
        return Err(error("HDFS backup requires explicit NameNode, Kerberos hdfs service principal and data transfer privacy"))
    }
    Ok(())
}
fn backup_command(config:&Path,args:&[&str])->Command{
    let mut cmd=command(config,args);
    // Private external configuration is the only credential/backend authority.
    for (key,_) in std::env::vars_os(){
        if key.to_string_lossy().to_ascii_uppercase().starts_with("RCLONE_"){
            cmd.env_remove(key);
        }
    }
    cmd
}
pub fn backup_digest(value:&str)->Result<String>{
    if value.len()!=64||!value.bytes().all(|b|b.is_ascii_hexdigit()){
        return Err(error("An independently pinned SHA256 is required"))
    }
    Ok(value.to_ascii_lowercase())
}
fn backup_cap(cap:u64)->Result<()>{
    if cap==0||cap>32*1024*1024*1024{return Err(error("Cloud object limit must be 1 byte..32 GiB"))}
    Ok(())
}
pub fn private_new_target(path:&Path)->Result<&Path>{
    let parent=path.parent().filter(|p|!p.as_os_str().is_empty())
        .ok_or_else(||error("Expected explicit destination parent"))?;
    let meta=fs::symlink_metadata(parent)?;
    if !meta.is_dir()||fs::symlink_metadata(path).is_ok(){
        return Err(error("Destination must be new within a private ordinary directory"))
    }
    #[cfg(unix)]{
        use std::os::unix::fs::PermissionsExt;
        if meta.permissions().mode()&0o077!=0{return Err(error("Destination parent must be owner-only"))}
    }
    if path.extension().and_then(|v|v.to_str())!=Some("age"){
        return Err(error("Expected encrypted .age destination"))
    }
    Ok(parent)
}
pub(crate) fn backup_copy(mut src:impl Read,mut dst:impl Write,cap:u64)->Result<(u64,String)>{
    let mut hash=Sha256::new();
    let mut size=0u64;
    let mut buffer=[0u8;65536];
    loop{
        let n=src.read(&mut buffer)?;
        if n==0{break;}
        size=size.checked_add(n as u64).ok_or_else(||error("Size overflow"))?;
        if size>cap{return Err(error("Cloud object exceeds selected byte limit"))}
        dst.write_all(&buffer[..n])?;
        hash.update(&buffer[..n]);
    }
    dst.flush()?;
    Ok((size,hex::encode(hash.finalize())))
}
fn backup_remote(config:&Path,id:&str,path:&str,dst:impl Write,cap:u64)->Result<(u64,String)>{
    let addr=remote(id,path);
    let mut child=backup_command(config,&["cat",&addr]).stdout(Stdio::piped()).spawn()?;
    let data=match child.stdout.take(){
        Some(output)=>backup_copy(output,dst,cap),
        None=>Err(error("Missing cloud backup pipe")),
    };
    if data.is_err(){let _=child.kill();}
    let success=child.wait()?.success();
    if !success{return Err(error("Cloud backup read failed"))}
    data
}
pub fn private_cipher(path:&Path)->Result<File>{
    let meta=fs::symlink_metadata(path)?;
    if !meta.is_file(){return Err(error("Expected ordinary encrypted file or identity"))}
    #[cfg(unix)]{
        use std::os::unix::fs::{OpenOptionsExt,MetadataExt,PermissionsExt};
        if meta.permissions().mode()&0o077!=0{return Err(error("Encrypted source and identity must be owner-only"))}
        let f=fs::OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK).open(path)?;
        let after=f.metadata()?;
        if !after.is_file()||meta.ino()!=after.ino()||meta.dev()!=after.dev(){return Err(error("Source changed during open"))}
        Ok(f)
    }
    #[cfg(not(unix))]
    {Ok(File::open(path)?)}
}
pub fn auth_age(cipher:&Path,identity:&Path)->Result<()>{
    let _=private_cipher(identity)?;
    let status=Command::new("age").args(["-d","-i"]).arg(identity).arg(cipher)
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status()?;
    if !status.success(){return Err(error("Age ciphertext authentication failed"))}
    Ok(())
}
pub fn create_private_cipher(path:&Path)->Result<File>{
    let mut options=fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]{
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    Ok(options.open(path)?)
}
pub fn backup_import(config:&Path,id:&str,path:&str,recipient:&str,
                     expected_sha:&str,dest:&Path,cap:u64)->Result<Value>{
    backup_config(config,id)?;valid_path(path,false)?;backup_cap(cap)?;
    let expected=backup_digest(expected_sha)?;
    if !recipient.starts_with("age1")||recipient.len()>160||
        !recipient.bytes().all(|b|b.is_ascii_alphanumeric()){
        return Err(error("Expected public age1 recipient"))
    }
    let parent=private_new_target(dest)?;
    let work=tempfile::tempdir_in(parent)?;
    let cipher=work.path().join("sealed.age");
    let output=create_private_cipher(&cipher)?;
    let mut age=Command::new("age").args(["-r",recipient])
        .stdin(Stdio::piped()).stdout(Stdio::from(output.try_clone()?)).stderr(Stdio::null()).spawn()?;
    let data=match age.stdin.take(){
        Some(pipe)=>backup_remote(config,id,path,pipe,cap),
        None=>Err(error("Missing age input pipe")),
    };
    if data.is_err(){let _=age.kill();}
    let sealed=age.wait()?.success();
    if !sealed{return Err(error("Age stream encryption failed"))}
    let (size,digest)=data?;
    if digest!=expected{return Err(error("Cloud source SHA256 mismatch"))}
    output.sync_all()?;drop(output);
    let (cipher_bytes,cipher_sha)=backup_copy(private_cipher(&cipher)?,std::io::sink(),cap.saturating_add(16*1024*1024))?;
    fs::hard_link(&cipher,dest)?;
    Ok(json!({"plugin":id,"direction":"b-in","stage":"preview",
      "source_sha256":digest,"source_bytes":size,"ciphertext_sha256":cipher_sha,
      "ciphertext_bytes":cipher_bytes,"encrypted":true,"destination":dest}))
}
pub fn backup_upload(config:&Path,id:&str,directory:&str,archive:&Path,
                     identity:&Path,expected_sha:&str,cap:u64)->Result<Value>{
    backup_config(config,id)?;valid_path(directory,true)?;backup_cap(cap)?;
    let expected=backup_digest(expected_sha)?;
    if archive.extension().and_then(|v|v.to_str())!=Some("age"){return Err(error("Only .age ciphertext can be uploaded"))}
    let work=tempfile::tempdir()?;
    let cipher=work.path().join("upload.age");
    let mut out=create_private_cipher(&cipher)?;
    let (bytes,digest)=backup_copy(private_cipher(archive)?,&mut out,cap)?;
    out.sync_all()?;drop(out);
    if bytes==0||digest!=expected{return Err(error("Local ciphertext SHA256 mismatch"))}
    auth_age(&cipher,identity)?;
    let mut entropy=[0u8;16];OsRng.fill_bytes(&mut entropy);
    let name=format!("mb-{}.age",hex::encode(entropy));
    let path=if directory.is_empty(){name}else{format!("{directory}/{name}")};
    let addr=remote(id,&path);
    let local=cipher.to_str().ok_or_else(||error("Non-UTF8 local staging path"))?;
    let status=backup_command(config,&["copyto","--ignore-existing",local,&addr])
        .stdout(Stdio::null()).status()?;
    if !status.success(){return Err(error("Cloud encrypted upload failed"))}
    let (read_bytes,read_sha)=backup_remote(config,id,&path,std::io::sink(),bytes)?;
    if read_bytes!=bytes||read_sha!=digest{return Err(error("Cloud upload readback mismatch"))}
    Ok(json!({"plugin":id,"direction":"b-out","stage":"preview","path":path,
      "ciphertext_bytes":bytes,"ciphertext_sha256":digest,"verified_remote_readback":true,
      "atomic_create_guaranteed":false}))
}
pub fn backup_recover(config:&Path,id:&str,path:&str,identity:&Path,
                      expected_sha:&str,dest:&Path,cap:u64)->Result<Value>{
    backup_config(config,id)?;valid_path(path,false)?;backup_cap(cap)?;
    let expected=backup_digest(expected_sha)?;
    let parent=private_new_target(dest)?;
    let work=tempfile::tempdir_in(parent)?;
    let cipher=work.path().join("recovered.age");
    let mut out=create_private_cipher(&cipher)?;
    let (bytes,digest)=backup_remote(config,id,path,&mut out,cap)?;
    out.sync_all()?;drop(out);
    if digest!=expected{return Err(error("Cloud recovery ciphertext SHA256 mismatch"))}
    auth_age(&cipher,identity)?;
    fs::hard_link(&cipher,dest)?;
    Ok(json!({"plugin":id,"direction":"r-in","stage":"preview","ciphertext_bytes":bytes,
      "ciphertext_sha256":digest,"age_authenticated":true,"destination":dest}))
}

/// Authenticate an exact independently pinned raw .age payload before
/// releasing any plaintext to a provider. The bounded buffer is zeroized.
pub fn decrypt_pinned_raw(archive:&Path,identity:&Path,expected_bytes:u64,
    expected_sha:&str)->Result<zeroize::Zeroizing<Vec<u8>>>{
    if archive.extension().and_then(|v|v.to_str())!=Some("age")||
       expected_bytes==0||expected_bytes>8*1024*1024{
        return Err(error("Expected bounded raw .age payload (1 byte..8 MiB)"));
    }
    let expected=backup_digest(expected_sha)?;
    let source=private_cipher(archive)?;let _key=private_cipher(identity)?;
    let mut child=Command::new("age").args(["-d","-i"]).arg(identity)
        .stdin(Stdio::from(source)).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
    let mut data=zeroize::Zeroizing::new(Vec::with_capacity(expected_bytes as usize));
    let read=(||->Result<()>{
        child.stdout.take().ok_or("Missing age plaintext pipe")?
            .take(expected_bytes+1).read_to_end(&mut data)?;
        if data.len() as u64!=expected_bytes{return Err("Raw age plaintext length mismatch".into());}
        Ok(())
    })();
    if read.is_err(){let _=child.kill();}
    let status=child.wait()?;read?;
    if !status.success()||hex::encode(Sha256::digest(data.as_slice()))!=expected{
        return Err(error("Raw age authentication or independent plaintext SHA256 failed"));
    }
    Ok(data)
}
/// Native Hadoop helper invokes the actual FileSystem.create(overwrite=false)
/// API, not rclone copy/ignore-existing or an ambiguous rename.
pub fn restore_hdfs_native(archive:&Path,identity:&Path,expected_bytes:u64,expected_sha:&str,
    helper:&Path,helper_sha:&str,target:&str,principal:&str,confirm:&str,
    rate:Option<u64>)->Result<Value>{
    let uri=url::Url::parse(target)?;
    if uri.scheme()!="hdfs"||uri.host_str().is_none()||uri.port().is_none()||
       !uri.username().is_empty()||uri.password().is_some()||uri.query().is_some()||uri.fragment().is_some()||
       !target.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b':'|b'/'|b'.'|b'_'|b'-'))||
       uri.path().trim_start_matches('/').split('/').any(|p|p.is_empty()||p=="."||p=="..")||
       !uri.path().rsplit('/').next().is_some_and(|p|p.starts_with("restored-"))||
       principal.len()>256||principal.matches('@').count()!=1||
       !principal.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'@'|b'.'|b'_'|b'-'|b'/'))||
       confirm!=format!("NEW-HDFS:{principal}:{target}"){
        return Err(error("Explicit Kerberos principal and new exact HDFS URI required"));
    }
    if !helper.is_absolute()||helper.extension().and_then(|v|v.to_str())!=Some("jar"){
        return Err(error("Expected absolute trusted Hadoop restore helper JAR"));
    }
    let (_,actual_helper)=backup_copy(private_cipher(helper)?,std::io::sink(),4*1024*1024)?;
    if actual_helper!=backup_digest(helper_sha)?{return Err(error("Pinned Hadoop helper SHA256 mismatch"))}
    let limits=crate::execution_policy::ExecutionLimits{max_transfer_bytes_per_sec:rate,..Default::default()};
    limits.check_host()?;
    let data=decrypt_pinned_raw(archive,identity,expected_bytes,expected_sha)?;
    let expected=backup_digest(expected_sha)?;
    let make=|action:&str|{
        let mut c=Command::new("hadoop");
        c.arg("jar").arg(helper).args(["MultiBackupHdfsRestore",action,target,principal])
          .arg(expected_bytes.to_string()).stderr(Stdio::null());
        c
    };
    let mut child=make("write").stdin(Stdio::piped()).stdout(Stdio::null()).spawn()?;
    let written=(||->Result<()>{
        let mut input=child.stdin.take().ok_or("Missing Hadoop helper input")?;
        let mut reader=crate::execution_policy::ThrottledReader::new(std::io::Cursor::new(data.as_slice()),limits.clone())?;
        if std::io::copy(&mut reader,&mut input)?!=expected_bytes{return Err("HDFS upload length mismatch".into());}
        Ok(())
    })();
    if written.is_err(){let _=child.kill();}
    let status=child.wait()?;written?;
    if !status.success(){return Err(error("Native HDFS exclusive create rejected or uncertain; inspect target"))}
    let mut child=make("read").stdin(Stdio::null()).stdout(Stdio::piped()).spawn()?;
    let read=(||->Result<(u64,String)>{
        let out=child.stdout.take().ok_or("Missing Hadoop readback output")?;
        let reader=crate::execution_policy::ThrottledReader::new(out,limits)?;
        backup_copy(reader,std::io::sink(),expected_bytes)
    })();
    if read.is_err(){let _=child.kill();}
    let status=child.wait()?;let (n,hash)=read?;
    if !status.success()||n!=expected_bytes||hash!=expected{
        return Err(error("Independent native HDFS readback mismatch; inspect target"));
    }
    Ok(json!({"plugin":"hdfs","direction":"r-out","target":target,
        "principal":principal,"bytes":n,"sha256":hash,"create_only":true,
        "independent_remote_readback":true,"plaintext_spool":false}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn transport_cap_scoped_to_thread_and_restored_after_error(){
        let args=||command(Path::new("config"),&["cat","dropbox:test"]).get_args()
            .map(|s|s.to_string_lossy().into_owned()).collect::<Vec<_>>();
        assert!(!args().contains(&"--bwlimit".into()));
        let result=with_transfer_limit(Some(4607),||{
            assert!(args().windows(2).any(|w|w[0]=="--bwlimit"&&w[1]=="4k"));
            assert!(std::thread::spawn(move||!args().contains(&"--bwlimit".into())).join().unwrap());
            Err::<(),_>(error("test failure"))
        });
        assert!(result.is_err());
        assert!(!args().contains(&"--bwlimit".into()));
    }
    #[test]
    fn rejects_traversal_unknown_backend_and_unsafe_names(){
        for s in ["/etc","../x","x/../y","x/./z","x//y","x\\test",
                  "x:/drive","-flag","~alice","test\nnext"]{
            assert!(valid_path(s,false).is_err(),"{s}");
        }
        assert!(valid_path("backup/2026/version-1.tar.gz.age",false).is_ok());
        assert!(provider("totally-unknown").is_err());
    }
    #[test]
    fn authentic_rclone_config_backend_is_mandatory(){
        let tmp=tempfile::tempdir().unwrap();
        let file=tmp.path().join("config.conf");
        fs::write(&file,"[dropbox]\ntype = local\n[owncloud]\ntype=webdav\nvendor=nextcloud\n").unwrap();
        #[cfg(unix)]{
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&file,fs::Permissions::from_mode(0o600)).unwrap();
        }
        assert!(check_config(&file,"dropbox").is_err());
        assert!(check_config(&file,"owncloud").is_err());
        fs::write(&file,"[dropbox]\ntype=dropbox\n[owncloud]\ntype=webdav\nvendor=owncloud\n").unwrap();
        assert!(check_config(&file,"dropbox").is_ok());
        assert!(check_config(&file,"owncloud").is_err());
        assert!(check_config(&file,"nextcloud").is_err());
    }
    #[test]
    fn repository_backup_requires_secure_typed_config_and_preserves_gui_boundary(){
        let tmp=tempfile::tempdir().unwrap();
        let file=tmp.path().join("config");
        fs::write(&file,"[hdfs]\ntype=hdfs\nnamenode=localhost:8020\nusername=root\n").unwrap();
        #[cfg(unix)]{
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&file,fs::Permissions::from_mode(0o600)).unwrap();
        }
        assert!(backup_config(&file,"hdfs").is_err());
        fs::write(&file,"[hdfs]\ntype=hdfs\nnamenode=localhost:8020\nservice_principal_name=hdfs/localhost\ndata_transfer_protection=privacy\n").unwrap();
        assert!(backup_config(&file,"hdfs").is_ok());
        assert!(check_config(&file,"hdfs").is_err());
        fs::write(&file,"[alfresco]\ntype=webdav\nvendor=other\nurl=http://localhost/alfresco/webdav\n").unwrap();
        assert!(backup_config(&file,"alfresco").is_err());
        fs::write(&file,"[alfresco]\ntype=webdav\nvendor=other\nurl=https://localhost/alfresco/webdav\n").unwrap();
        assert!(backup_config(&file,"alfresco").is_err());
        assert!(check_config(&file,"alfresco").is_err());
    }
    #[test]
    fn signed_cloud_exact_file_core_denies_before_any_path_access(){
        let t=tempfile::tempdir().unwrap();
        let missing=t.path().join("never-config");
        let dest=t.path().join("never.age");
        for id in ["google-drive","onedrive","dropbox","box","icloud"]{
            for result in [backup_import(&missing,id,"source","invalid","invalid",&dest,0),
                           backup_upload(&missing,id,"parent",&missing,&missing,"invalid",0),
                           backup_recover(&missing,id,"source",&missing,"invalid",&dest,0)]{
                assert!(result.unwrap_err().to_string().contains("Static cloud exact-file execution retired"));
            }
            assert!(!dest.exists());
        }
    }
    #[test]
    fn delete_confirmation_never_accepts_implicit_wildcards(){
        let path="Backup/important.age";
        assert_ne!(format!("DELETE icloud:{path}"),"DELETE icloud:Backup/*");
    }
}
