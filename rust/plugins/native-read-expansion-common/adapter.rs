//! Native read-only provider adapters. No remote mutation, redirects, or
//! fallback. Exact content SHA/length mandatory; scoped credentials operator-owned.
use serde::Deserialize;
use std::{io::Read,path::{Path,PathBuf},time::Duration};
use zeroize::Zeroizing;
use multi_backup_core::{cloud_drive,https_object,protected_config,http_tls};
type Res<T>=crate::Res<T>;
use crate::common as c;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[serde(tag="provider",rename_all="kebab-case")]
enum Source{
 #[serde(rename="b2-native")]
 B2Native{download_host:String,file_id:String,file_name:String,token_file:PathBuf},
 AzureFiles{account:String,share:String,object:String,snapshot:String,etag:String,sas_file:PathBuf},
 OciObject{region:String,namespace:String,bucket:String,object:String,etag:String,par_file:PathBuf},
 Sia{origin:String,bucket:String,object:String,token_file:PathBuf,etag:String},
 #[serde(rename="sia-s3d")]
 SiaS3d{origin:String,bucket:String,object:String,get_url_file:PathBuf,etag:String},
 Mega{home:PathBuf,remote_path:String,ram_stage:PathBuf},
 ProtonDrive{cache_dir:PathBuf,session_bus:PathBuf,remote_path:String,ram_stage:PathBuf},
 #[serde(rename="storj-native")]
 StorjNative{config_dir:PathBuf,access_name:String,bucket:String,object:String,ram_stage:PathBuf},
}
fn part(s:&str)->bool{!s.is_empty()&&s.len()<=128&&s!="."&&s!=".."&&s.as_bytes()[0].is_ascii_alphanumeric()&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b"._-".contains(&b))}
fn key(s:&str)->bool{s.len()<=512&&s.split('/').all(part)}
fn opaque(s:&str)->bool{!s.is_empty()&&s.len()<=4096&&s.bytes().all(|b|b.is_ascii_graphic())}
fn etag(s:&str)->bool{s.len()>=3&&s.len()<=256&&s.starts_with('"')&&s.ends_with('"')&&s[1..s.len()-1].bytes().all(|b|b.is_ascii_graphic()&&b!=b'"')}
fn secret(p:&Path)->Res<Zeroizing<String>>{c::parent(p)?;let raw=Zeroizing::new(protected_config::read_owner_only(p,16384)?);let s=std::str::from_utf8(&raw)?.trim();if !opaque(s){return Err("Invalid private credential".into());}Ok(Zeroizing::new(s.to_owned()))}
fn origin(s:&str)->Res<url::Url>{
 let u=url::Url::parse(s).map_err(|_|"Invalid HTTPS origin")?;
 if u.scheme()!="https"||u.host_str().is_none()||!u.username().is_empty()||u.password().is_some()||u.query().is_some()||u.fragment().is_some()||u.path()!="/"{return Err("Exact HTTPS origin required".into());}Ok(u)
}
fn sas(s:&str)->Res<()>{
 let fields:Vec<_>=url::form_urlencoded::parse(s.as_bytes()).collect();let mut seen=std::collections::BTreeSet::new();
 if fields.iter().any(|(k,_)|!seen.insert(k.to_string())||!matches!(k.as_ref(),"sv"|"st"|"se"|"sr"|"sp"|"spr"|"sig"|"sip"|"si"))||
 !fields.iter().any(|(k,v)|k=="sp"&&v=="r")||!fields.iter().any(|(k,v)|k=="spr"&&v=="https")||
 !fields.iter().any(|(k,v)|k=="sr"&&matches!(v.as_ref(),"f"|"s"))||!fields.iter().any(|(k,v)|k=="sig"&&!v.is_empty())||
 fields.iter().any(|(k,_)|k=="si"){return Err("Explicit HTTPS read-only file/share SAS required".into());}Ok(())
}
fn remote_file(s:&str)->bool{s.strip_prefix('/').is_some_and(key)}
fn read_cli_file(stage:&Path,name:&str,bytes:u64)->Res<Zeroizing<Vec<u8>>>{
 let mut entries=std::fs::read_dir(stage)?;
 let e=entries.next().ok_or("Missing CLI output")??;
 if e.file_name()!=std::ffi::OsStr::new(name)||entries.next().is_some(){return Err("Expected exactly one requested file".into());}
 let mut data=Zeroizing::new(Vec::new());c::open_snapshot(&e.path())?.take(bytes+1).read_to_end(&mut data)?;
 if data.len() as u64!=bytes{return Err("CLI output length mismatch".into());}Ok(data)
}
impl Source{
 fn id(&self)->&'static str{match self{Self::B2Native{..}=>"b2-native",Self::AzureFiles{..}=>"azure-files",Self::OciObject{..}=>"oci-object",Self::Sia{..}|Self::SiaS3d{..}=>"sia",Self::StorjNative{..}=>"storj-native",Self::Mega{..}=>"mega",Self::ProtonDrive{..}=>"proton-drive"}}
 fn check(&self)->Res<()>{
 let ok=match self{
 Self::B2Native{download_host,file_id,file_name,token_file}=>download_host.strip_suffix(".backblazeb2.com").is_some_and(|h|h.strip_prefix('f').is_some_and(|n|!n.is_empty()&&n.len()<=8&&n.bytes().all(|b|b.is_ascii_digit())))&&part(file_id)&&part(file_name)&&token_file.is_absolute(),
 Self::AzureFiles{account,share,object,snapshot,etag:e,sas_file}=> (3..=24).contains(&account.len())&&account.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit())&&part(share)&&key(object)&&!snapshot.is_empty()&&snapshot.len()<=64&&snapshot.bytes().all(|b|b.is_ascii_digit()||b"-:.TZ".contains(&b))&&etag(e)&&sas_file.is_absolute(),
 Self::OciObject{region,namespace,bucket,object,etag:e,par_file}=>part(region)&&part(namespace)&&part(bucket)&&key(object)&&etag(e)&&par_file.is_absolute(),
 Self::Sia{origin:o,bucket,object,token_file,etag:e}=>origin(o).is_ok()&&part(bucket)&&key(object)&&etag(e)&&token_file.is_absolute(),
 Self::SiaS3d{origin:o,bucket,object,get_url_file,etag:e}=>origin(o).is_ok()&&part(bucket)&&key(object)&&etag(e)&&get_url_file.is_absolute(),
 Self::Mega{home,remote_path,ram_stage}=>home.is_absolute()&&ram_stage.is_absolute()&&remote_file(remote_path),
 Self::ProtonDrive{cache_dir,session_bus,remote_path,ram_stage}=>cache_dir.is_absolute()&&session_bus.is_absolute()&&ram_stage.is_absolute()&&remote_file(remote_path),
 Self::StorjNative{config_dir,access_name,bucket,object,ram_stage}=>config_dir.is_absolute()&&part(access_name)&&access_name.len()<=64&&part(bucket)&&key(object)&&ram_stage.is_absolute(),
 };if !ok{return Err("Invalid provider-specific read profile".into());}Ok(())
 }
 fn fetch(&self,bytes:u64)->Res<Zeroizing<Vec<u8>>>{
 self.check()?;
 // Only fixed vendor commands. The operator provisions a dedicated account/session
 // and nonswappable RAM cache. No passwords, public links, recursive flags, or shell.
 if matches!(self,Self::Mega{..}|Self::ProtonDrive{..}){
   let (state,remote,ram)=match self{Self::Mega{home,remote_path,ram_stage}=>(home,remote_path,ram_stage),Self::ProtonDrive{cache_dir,remote_path,ram_stage,..}=>(cache_dir,remote_path,ram_stage),_=>unreachable!()};
   let state_proof=c::ram_proof(state)?;let proof=c::ram_proof(ram)?;
   let stage=tempfile::Builder::new().prefix("mb-e2ee-").tempdir_in(ram)?;
   let mut cmd=std::process::Command::new("/usr/bin/timeout");
   cmd.env_clear().env("PATH","/usr/bin:/bin:/usr/local/bin").args(["--signal=KILL","120"]);
   match self{
    Self::Mega{home,..}=>{cmd.env("HOME",home).arg("/usr/bin/mega-get").arg(remote).arg(stage.path());}
    Self::ProtonDrive{cache_dir,session_bus,..}=>{
      use std::os::unix::fs::{FileTypeExt,MetadataExt};
      let m=std::fs::symlink_metadata(session_bus)?;
      if !c::safe_path(session_bus)||!m.file_type().is_socket()||m.uid()!=unsafe{libc::geteuid()}{return Err("Private local secret-store session bus required".into());}
      cmd.env("HOME",cache_dir).env("PROTON_DRIVE_CACHE_DIR",cache_dir).env("PROTON_DRIVE_CREDENTIALS_STORE","keychain").env("PROTON_DRIVE_LOG_LEVEL","ERROR")
       .env("DBUS_SESSION_BUS_ADDRESS",format!("unix:path={}",session_bus.display())).arg("/usr/local/bin/proton-drive").args(["filesystem","download"]).arg(remote).arg(stage.path());
    }
    _=>unreachable!(),
   }
   c::run_with_limit(cmd,c::MAX)?;
   if c::ram_proof(ram)?!=proof||c::ram_proof(state)?!=state_proof{return Err("RAM stage changed".into());}
   return read_cli_file(stage.path(),remote.rsplit('/').next().ok_or("Missing filename")?,bytes);
 }
 if let Self::StorjNative{config_dir,access_name,bucket,object,ram_stage}=self{
   c::private_dir(config_dir)?;let proof=c::ram_proof(ram_stage)?;
   let stage=tempfile::Builder::new().prefix("mb-uplink-").tempdir_in(ram_stage)?;
   let dest=stage.path().join("object");
   let mut cmd=std::process::Command::new("/usr/bin/timeout");
   cmd.env_clear().env("PATH","/usr/bin:/bin").env("HOME",stage.path()).args(["--signal=KILL","120","/usr/bin/uplink","--config-dir"]).arg(config_dir)
     .args(["--interactive=false","--analytics=false","cp","--access",access_name,"--progress=false"])
     .arg(format!("sj://{bucket}/{object}")).arg(&dest);
   c::run_with_limit(cmd,c::MAX)?;
   if c::ram_proof(ram_stage)?!=proof{return Err("RAM stage changed".into());}
   let mut data=Zeroizing::new(Vec::new());c::open_snapshot(&dest)?.take(bytes+1).read_to_end(&mut data)?;
   if data.len() as u64!=bytes{return Err("Uplink length mismatch".into());}return Ok(data);
 }
 let agent=http_tls::agent_builder().redirects(0).timeout_connect(Duration::from_secs(20)).timeout_read(Duration::from_secs(120)).build();
 let req=match self{
 Self::B2Native{download_host,file_id,token_file,..}=>{
   let token=secret(token_file)?;
   agent.get(&format!("https://{download_host}/b2api/v4/b2_download_file_by_id")).query("fileId",file_id).set("Authorization",&token)
 }
 Self::AzureFiles{account,share,object,snapshot,sas_file,..}=>{
   let token=secret(sas_file)?;sas(&token)?;
   let mut u=Zeroizing::new(format!("https://{account}.file.core.windows.net/{share}/{object}?{}",token.as_str()));
   u.push_str("&sharesnapshot=");u.push_str(&url::form_urlencoded::byte_serialize(snapshot.as_bytes()).collect::<String>());
   agent.get(&u).set("x-ms-version","2021-12-02")
 }
 Self::OciObject{region,namespace,bucket,object,par_file,etag:e}=>{
   let token=secret(par_file)?;
   if !part(&token){return Err("Opaque exact-object PAR token required".into());}
   agent.get(&format!("https://objectstorage.{region}.oraclecloud.com/p/{}/n/{namespace}/b/{bucket}/o/{object}",token.as_str())).set("If-Match",e)
 }
 Self::SiaS3d{origin:o,bucket,object,get_url_file,etag:e}=>{
   let raw=secret(get_url_file)?;
   let p=SiaCreateProfile{origin:o.clone(),bucket:bucket.clone(),object:object.clone(),put_url_file:PathBuf::new(),get_url_file:get_url_file.clone(),conditional_s3d_attested:false};
   let u=p.capability(&raw,false)?;
   agent.get(u.as_str()).set("If-Match",e)
 }
 Self::Sia{origin:o,bucket,object,token_file,etag:e}=>{
   let u=origin(o)?;let token=secret(token_file)?;
   if !token.bytes().all(|b|b.is_ascii_alphanumeric()||b"._-".contains(&b)){return Err("Invalid renterd session token".into());}
   agent.get(&format!("{}api/worker/object/{object}",u.as_str())).query("bucket",bucket).set("Cookie",&format!("renterd_auth={}",token.as_str())).set("If-Match",e)
 }
 _=>return Err("Unsupported read transport".into()),
 }.set("Accept-Encoding","identity");
 let response=req.call().map_err(|_|"Native object GET refused; no redirect or retry")?;
 if response.status()!=200||response.header("Content-Range").is_some()||
 response.header("Content-Encoding").is_some_and(|s|!s.eq_ignore_ascii_case("identity"))||
 response.header("Content-Length").is_some_and(|s|s.parse::<u64>().ok()!=Some(bytes)){return Err("Incomplete native object".into());}
 match self{
 Self::B2Native{file_id,file_name,..}=>if response.header("X-Bz-File-Id")!=Some(file_id.as_str())||response.header("X-Bz-File-Name")!=Some(file_name.as_str()){return Err("B2 identity mismatch".into());},
 Self::AzureFiles{etag:e,..}|Self::OciObject{etag:e,..}|Self::Sia{etag:e,..}|Self::SiaS3d{etag:e,..}=>if response.header("ETag")!=Some(e.as_str()){return Err("Native object version mismatch".into());},
 _=>return Err("Unexpected source".into()),
 }
 let mut data=Zeroizing::new(Vec::new());response.into_reader().take(bytes+1).read_to_end(&mut data)?;
 if data.len() as u64!=bytes{return Err("Native object length mismatch".into());}Ok(data)
 }
}
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct Request{profile:PathBuf,bytes:u64,sha256:String,destination:PathBuf,recipient:Option<String>,identity:Option<PathBuf>}
pub fn execute(id:&str,role:u32,body:&[u8])->Res<serde_json::Value>{
 if matches!(role,2|4)&&id=="oci-object"{return oci_write(role,body);}
 if matches!(role,2|4)&&id=="storj-native"{return storj_write(role,body);}
 if matches!(role,2|4)&&id=="azure-files"{return azure_write(role,body);}
 if matches!(role,2|4)&&id=="b2-native"{return b2_append(role,body);}
 if matches!(role,2|4)&&id=="proton-drive"{return proton_write(role,body);}
 if matches!(role,2|4)&&id=="mega"{return mega_append(role,body);}
 if matches!(role,2|4)&&id=="sia"{return sia_create(role,body);}
 if !matches!(role,1|3){return Err("Native provider writes not implemented".into());}
 let r:Request=serde_json::from_slice(body)?;
 if r.bytes==0||r.bytes>c::MAX{return Err("Bounded native read required".into());}
 let sha=cloud_drive::backup_digest(&r.sha256)?;c::parent(&r.destination)?;cloud_drive::private_new_target(&r.destination)?;
 let p:Source=c::profile(&r.profile)?;if p.id()!=id{return Err("Provider identity mismatch".into());}p.check()?;
 if (role==1&&(r.recipient.is_none()||r.identity.is_some()))||(role==3&&(r.identity.as_ref().is_none_or(|p|!p.is_absolute())||r.recipient.is_some())){return Err("Exact read role credentials required".into());}
 let data=p.fetch(r.bytes)?;https_object::pinned_copy(data.as_slice(),std::io::sink(),r.bytes,&sha)?;
 if role==1{
 let (n,d)=https_object::encrypt_reader(data.as_slice(),r.bytes,&sha,r.recipient.as_deref().ok_or("Missing recipient")?,&r.destination)?;
 Ok(serde_json::json!({"plugin":id,"direction":"b-in","bytes":r.bytes,"sha256":sha,"ciphertext_bytes":n,"ciphertext_sha256":d,"stage":"candidate"}))
 }else{
 https_object::recover_reader(data.as_slice(),r.bytes,&sha,r.identity.as_deref().ok_or("Missing identity")?,&r.destination)?;
 Ok(serde_json::json!({"plugin":id,"direction":"r-in","ciphertext_bytes":r.bytes,"ciphertext_sha256":sha,"age_authenticated":true,"create_only":true,"stage":"candidate"}))
 }
}
// OCI conditional single-object create only, exact object-specific PARs.
// No listing, overwrite, multipart, or blind retry. Actual account race test
// is mandatory before READY. The caller provisions read/write PARs separately.
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct OciWriteProfile{region:String,namespace:String,bucket:String,object:String,write_par_file:PathBuf,read_par_file:PathBuf}
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct OciWriteRequest{profile:PathBuf,archive:PathBuf,identity:PathBuf,bytes:u64,sha256:String,confirm:String}
impl OciWriteProfile{
 fn check(&self,role:u32,confirm:&str)->Res<()>{
 if !part(&self.region)||!part(&self.namespace)||!part(&self.bucket)||!key(&self.object)||
 !self.write_par_file.is_absolute()||!self.read_par_file.is_absolute()||self.write_par_file==self.read_par_file||
 (role==2&&(!self.object.starts_with("archive/")||!self.object.ends_with(".age")))||
 (role==4&&!self.object.starts_with("restored/"))||
 confirm!=format!("NEW-OCI:{}:{}:{}:{}",self.region,self.namespace,self.bucket,self.object){
 return Err("Exact conditional OCI object creation confirmation required".into());}Ok(())
 }
}
fn oci_write(role:u32,body:&[u8])->Res<serde_json::Value>{
 let r:OciWriteRequest=serde_json::from_slice(body)?;
 if r.bytes==0||r.bytes>c::MAX{return Err("OCI bounded object required".into());}
 let sha=cloud_drive::backup_digest(&r.sha256)?;let p:OciWriteProfile=c::profile(&r.profile)?;p.check(role,&r.confirm)?;
 let w=secret(&p.write_par_file)?;let read=secret(&p.read_par_file)?;
 if !part(&w)||!part(&read)||w.as_str()==read.as_str(){return Err("Distinct private exact-object PAR tokens required".into());}
 let data=if role==2{
   let mut b=Zeroizing::new(Vec::new());https_object::pinned_copy(cloud_drive::private_cipher(&r.archive)?,&mut *b,r.bytes,&sha)?;
   // Authenticate exact bytes, not a mutable original path.
   let t=tempfile::tempdir()?;let file=t.path().join("verified.age");
   use std::io::Write;let mut f=cloud_drive::create_private_cipher(&file)?;f.write_all(&b)?;f.sync_all()?;drop(f);
   cloud_drive::auth_age(&file,&r.identity)?;b
 }else{c::decrypt(&r.archive,&r.identity,r.bytes,&sha)?};
 let u=Zeroizing::new(format!("https://objectstorage.{}.oraclecloud.com/p/{}/n/{}/b/{}/o/{}",p.region,w.as_str(),p.namespace,p.bucket,p.object));
 let agent=http_tls::agent_builder().redirects(0).timeout_connect(Duration::from_secs(20)).timeout_read(Duration::from_secs(120)).timeout_write(Duration::from_secs(120)).build();
 let resp=agent.put(u.as_str()).set("If-None-Match","*").set("Content-Type","application/octet-stream")
   .set("Content-Length",&r.bytes.to_string()).send_bytes(&data).map_err(|_|"Conditional OCI create refused or uncertain; inspect target, do not retry blindly")?;
 if !matches!(resp.status(),200|201){return Err("OCI create not confirmed".into());}
 let version=resp.header("ETag").filter(|e|etag(e)).ok_or("Missing created OCI ETag")?.to_owned();
 let source=Source::OciObject{region:p.region,namespace:p.namespace,bucket:p.bucket,object:p.object.clone(),etag:version.clone(),par_file:p.read_par_file};
 let verified=source.fetch(r.bytes)?;https_object::pinned_copy(verified.as_slice(),std::io::sink(),r.bytes,&sha)?;
 Ok(serde_json::json!({"plugin":"oci-object","direction":if role==2{"b-out"}else{"r-out"},"object":p.object,"version":version,"bytes":r.bytes,"sha256":sha,"conditional_create":true,"independent_readback":true,"stage":"candidate"}))
}
// Uplink satellite permissions enforce no overwrite without delete
// authority. Restrict a fresh copy of the named access in a private RAM
// config to read/write, no deletes, no lists and short lifetime. Never
// change the original config. Versioning and a concurrent duplicate race
// must be checked in a real disposable account before READY.
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct StorjWriteProfile{config_dir:PathBuf,access_name:String,bucket:String,object:String,ram_stage:PathBuf}
impl StorjWriteProfile{
 fn check(&self,role:u32,confirm:&str)->Res<()>{
 if !self.config_dir.is_absolute()||!self.ram_stage.is_absolute()||!part(&self.access_name)||self.access_name=="mb-create"||
 !part(&self.bucket)||!key(&self.object)||(role==2&&(!self.object.starts_with("archive/")||!self.object.ends_with(".age")))||
 (role==4&&!self.object.starts_with("restored/"))||confirm!=format!("NEW-STORJ:{}:{}",self.bucket,self.object){
 return Err("Exact new Storj object confirmation required".into());}Ok(())
 }
}
fn uplink(config:&Path,home:&Path)->std::process::Command{
 let mut cmd=std::process::Command::new("/usr/bin/timeout");
 cmd.env_clear().env("PATH","/usr/bin:/bin").env("HOME",home).args(["--signal=KILL","120","/usr/bin/uplink","--config-dir"]).arg(config)
 .args(["--interactive=false","--analytics=false"]);cmd
}
fn storj_write(role:u32,body:&[u8])->Res<serde_json::Value>{
 let r:OciWriteRequest=serde_json::from_slice(body)?;
 if r.bytes==0||r.bytes>c::MAX{return Err("Bounded native object required".into());}
 let sha=cloud_drive::backup_digest(&r.sha256)?;let p:StorjWriteProfile=c::profile(&r.profile)?;p.check(role,&r.confirm)?;
 let proof=c::ram_proof(&p.ram_stage)?;c::private_dir(&p.config_dir)?;
 let stage=tempfile::Builder::new().prefix("mb-storj-create-").tempdir_in(&p.ram_stage)?;
 let config=stage.path().join("config");std::fs::create_dir(&config)?;
 use std::os::unix::fs::PermissionsExt;std::fs::set_permissions(&config,std::fs::Permissions::from_mode(0o700))?;
 let access=Zeroizing::new(protected_config::read_owner_only(&p.config_dir.join("access.json"),1024*1024)?);
 c::write_new(&config.join("access.json"),&access)?;
 let uri=format!("sj://{}/{}",p.bucket,p.object);
 let mut restrict=uplink(&config,stage.path());
 restrict.args(["access","restrict","--access",&p.access_name,"--readonly=false","--disallow-deletes=true","--disallow-lists=true","--disallow-writes=false","--not-after","+10m","--prefix",&uri,"--import-as","mb-create"]);
 // Uplink may print the restricted grant. Never emit its stdout to logs.
 let _secret_output=Zeroizing::new(c::run(restrict)?);
 let data=if role==2{
   let mut b=Zeroizing::new(Vec::new());https_object::pinned_copy(cloud_drive::private_cipher(&r.archive)?,&mut *b,r.bytes,&sha)?;
   let file=stage.path().join("verified.age");c::write_new(&file,&b)?;cloud_drive::auth_age(&file,&r.identity)?;b
 }else{c::decrypt(&r.archive,&r.identity,r.bytes,&sha)?};
 if c::ram_proof(&p.ram_stage)?!=proof{return Err("RAM stage changed".into());}
 let file=stage.path().join("new-object");c::write_new(&file,&data)?;
 let mut send=uplink(&config,stage.path());send.args(["cp","--access","mb-create","--progress=false"]).arg(&file).arg(&uri);
 let _=c::run(send).map_err(|_|"Storj create refused or uncertain; inspect target, do not retry blindly")?;
 let dest=stage.path().join("readback");let mut receive=uplink(&config,stage.path());
 receive.args(["cp","--access","mb-create","--progress=false"]).arg(&uri).arg(&dest);
 let _=c::run_with_limit(receive,c::MAX)?;
 if c::ram_proof(&p.ram_stage)?!=proof{return Err("RAM stage changed".into());}
 https_object::pinned_copy(c::open_snapshot(&dest)?,std::io::sink(),r.bytes,&sha)?;
 Ok(serde_json::json!({"plugin":"storj-native","direction":if role==2{"b-out"}else{"r-out"},"object":p.object,"bytes":r.bytes,"sha256":sha,"restricted_no_delete_grant":true,"independent_readback":true,"stage":"candidate"}))
}
// FileREST 2026-02-06 can create with a body of at most 4 MiB.
// Use a file-scoped service SAS with ONLY create permission: overwriting
// requires write permission. No Put Range, no rename/delete, no fallback.
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct AzureWriteProfile{account:String,share:String,object:String,create_sas_file:PathBuf,read_sas_file:PathBuf}
impl AzureWriteProfile{
 fn check(&self,role:u32,confirm:&str)->Res<()>{
 if !(3..=24).contains(&self.account.len())||!self.account.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit())||!part(&self.share)||!key(&self.object)||
 !self.create_sas_file.is_absolute()||!self.read_sas_file.is_absolute()||self.create_sas_file==self.read_sas_file||
 (role==2&&(!self.object.starts_with("archive/")||!self.object.ends_with(".age")))||
 (role==4&&!self.object.starts_with("restored/"))||confirm!=format!("NEW-AZURE-FILE:{}:{}:{}",self.account,self.share,self.object){
 return Err("Exact create-only Azure FileREST confirmation required".into());}Ok(())
 }
}
fn file_sas(s:&str,permission:&str)->Res<()>{
 let f:Vec<_>=url::form_urlencoded::parse(s.as_bytes()).collect();let mut seen=std::collections::BTreeSet::new();
 if f.iter().any(|(k,_)|!seen.insert(k.to_string())||!matches!(k.as_ref(),"sv"|"st"|"se"|"sr"|"sp"|"spr"|"sig"|"sip"))||
 !f.iter().any(|(k,v)|k=="sp"&&v==permission)||!f.iter().any(|(k,v)|k=="sr"&&v=="f")||
 !f.iter().any(|(k,v)|k=="spr"&&v=="https")||!f.iter().any(|(k,v)|k=="sig"&&!v.is_empty())||
 !f.iter().any(|(k,v)|k=="se"&&!v.is_empty()){
 return Err("Exact file-scoped HTTPS SAS with single required permission and expiration required".into());}Ok(())
}
fn azure_write(role:u32,body:&[u8])->Res<serde_json::Value>{
 let r:OciWriteRequest=serde_json::from_slice(body)?;
 if r.bytes==0||r.bytes>4*1024*1024{return Err("FileREST create-with-data limited to 4 MiB".into());}
 let sha=cloud_drive::backup_digest(&r.sha256)?;let p:AzureWriteProfile=c::profile(&r.profile)?;p.check(role,&r.confirm)?;
 let create=secret(&p.create_sas_file)?;let read=secret(&p.read_sas_file)?;file_sas(&create,"c")?;file_sas(&read,"r")?;
 let data=if role==2{
   let mut b=Zeroizing::new(Vec::new());https_object::pinned_copy(cloud_drive::private_cipher(&r.archive)?,&mut *b,r.bytes,&sha)?;
   let t=tempfile::tempdir()?;let file=t.path().join("verified.age");c::write_new(&file,&b)?;cloud_drive::auth_age(&file,&r.identity)?;b
 }else{c::decrypt(&r.archive,&r.identity,r.bytes,&sha)?};
 let base=format!("https://{}.file.core.windows.net/{}/{}",p.account,p.share,p.object);
 let u=Zeroizing::new(format!("{base}?{}",create.as_str()));
 let agent=http_tls::agent_builder().redirects(0).timeout_connect(Duration::from_secs(20)).timeout_read(Duration::from_secs(120)).timeout_write(Duration::from_secs(120)).build();
 let resp=agent.put(u.as_str()).set("x-ms-version","2026-02-06").set("x-ms-type","file").set("x-ms-content-length",&r.bytes.to_string())
 .set("Content-Length",&r.bytes.to_string()).set("Content-Type","application/octet-stream").send_bytes(&data)
 .map_err(|_|"Azure create refused or uncertain; inspect target, do not retry blindly")?;
 if resp.status()!=201{return Err("Azure create not confirmed".into());}
 let version=resp.header("ETag").filter(|e|etag(e)).ok_or("Missing Azure ETag")?.to_owned();
 let u=Zeroizing::new(format!("{base}?{}",read.as_str()));
 let resp=agent.get(u.as_str()).set("x-ms-version","2026-02-06").set("If-Match",&version).set("Accept-Encoding","identity").call()
 .map_err(|_|"Independent Azure readback failed")?;
 if resp.status()!=200||resp.header("ETag")!=Some(version.as_str())||resp.header("Content-Range").is_some()||
 resp.header("Content-Encoding").is_some_and(|s|!s.eq_ignore_ascii_case("identity"))||
 resp.header("Content-Length").is_some_and(|s|s.parse::<u64>().ok()!=Some(r.bytes)){return Err("Azure pinned readback mismatch".into());}
 https_object::pinned_copy(resp.into_reader(),std::io::sink(),r.bytes,&sha)?;
 Ok(serde_json::json!({"plugin":"azure-files","direction":if role==2{"b-out"}else{"r-out"},"object":p.object,"version":version,"bytes":r.bytes,"sha256":sha,"create_only_sas":true,"independent_readback":true,"stage":"candidate"}))
}
// Native B2 deliberately implements VERSION APPEND, not name create-only.
// A content-addressed name cannot be chosen by the caller and the returned
// file ID is pinned. Compliance retention protects each immutable version.
// No hide/delete/retention shortening or latest-by-name recovery.
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct B2AppendProfile{api_host:String,download_host:String,bucket_id:String,write_token_file:PathBuf,read_token_file:PathBuf,retain_until_ms:u64}
fn b2_host(host:&str,prefix:&str)->bool{
 host.strip_suffix(".backblazeb2.com").and_then(|v|v.strip_prefix(prefix)).is_some_and(|v|!v.is_empty()&&v.len()<=8&&v.bytes().all(|b|b.is_ascii_digit()))
}
fn b2_upload_url(s:&str)->Res<url::Url>{
 let u=url::Url::parse(s).map_err(|_|"Invalid B2 upload URL")?;
 let host=u.host_str().unwrap_or("");
 let ok=host.strip_suffix(".backblaze.com").or_else(||host.strip_suffix(".backblazeb2.com"))
   .is_some_and(|v|v.strip_prefix("pod-").is_some_and(|x|!x.is_empty()&&x.len()<=64&&x.bytes().all(|b|b.is_ascii_digit()||b==b'-')));
 if !ok||u.scheme()!="https"||!u.username().is_empty()||u.password().is_some()||u.port().is_some()||u.query().is_some()||u.fragment().is_some()||
 !u.path().starts_with("/b2api/v4/b2_upload_file/"){return Err("Unapproved native B2 upload origin/path".into());}Ok(u)
}
fn bounded_json(r:ureq::Response)->Res<serde_json::Value>{
 if r.status()!=200{return Err("Unexpected B2 response".into());}
 let mut bytes=Zeroizing::new(Vec::new());r.into_reader().take(65537).read_to_end(&mut bytes)?;
 if bytes.len()>65536{return Err("B2 metadata too large".into());}Ok(serde_json::from_slice(&bytes)?)
}
impl B2AppendProfile{
 fn check(&self,role:u32,sha:&str,confirm:&str,now_ms:u64)->Res<String>{
 let name=if role==2{format!("archive-{sha}.age")}else{format!("restored-{sha}.bin")};
 let min=now_ms.checked_add(7*86400*1000).ok_or("Time overflow")?;
 let max=now_ms.checked_add(365*86400*1000).ok_or("Time overflow")?;
 if !b2_host(&self.api_host,"api")||!b2_host(&self.download_host,"f")||!part(&self.bucket_id)||
 !self.write_token_file.is_absolute()||!self.read_token_file.is_absolute()||self.write_token_file==self.read_token_file||
 self.retain_until_ms<min||self.retain_until_ms>max||confirm!=format!("APPEND-B2:{}:{}:{}",self.bucket_id,name,self.retain_until_ms){
 return Err("Exact B2 immutable version append and compliance retention confirmation required".into());}Ok(name)
 }
}
fn b2_append(role:u32,body:&[u8])->Res<serde_json::Value>{
 let r:OciWriteRequest=serde_json::from_slice(body)?;
 if r.bytes==0||r.bytes>c::MAX{return Err("Bounded B2 version required".into());}
 let sha=cloud_drive::backup_digest(&r.sha256)?;let p:B2AppendProfile=c::profile(&r.profile)?;
 let now=u64::try_from(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_millis())?;
 let name=p.check(role,&sha,&r.confirm,now)?;
 let write=secret(&p.write_token_file)?;let read=secret(&p.read_token_file)?;
 if write.as_str()==read.as_str(){return Err("Distinct scoped read and write tokens required".into());}
 let data=if role==2{
   let mut b=Zeroizing::new(Vec::new());https_object::pinned_copy(cloud_drive::private_cipher(&r.archive)?,&mut *b,r.bytes,&sha)?;
   let t=tempfile::tempdir()?;let file=t.path().join("verified.age");c::write_new(&file,&b)?;cloud_drive::auth_age(&file,&r.identity)?;b
 }else{c::decrypt(&r.archive,&r.identity,r.bytes,&sha)?};
 let agent=http_tls::agent_builder().redirects(0).timeout_connect(Duration::from_secs(20)).timeout_read(Duration::from_secs(120)).timeout_write(Duration::from_secs(120)).build();
 let url=format!("https://{}/b2api/v4/b2_get_upload_url",p.api_host);
 let response=agent.post(&url).set("Authorization",&write).send_json(serde_json::json!({"bucketId":p.bucket_id}))
 .map_err(|_|"B2 get upload URL refused")?;
 let meta=bounded_json(response)?;
 if meta["bucketId"].as_str()!=Some(p.bucket_id.as_str()){return Err("B2 bucket mismatch".into());}
 let upload_url=b2_upload_url(meta["uploadUrl"].as_str().ok_or("Missing upload URL")?)?;
 let token=Zeroizing::new(meta["authorizationToken"].as_str().filter(|v|opaque(v)).ok_or("Missing upload token")?.to_owned());
 // B2 supports SHA1 at end of body. Use the already pinned content and
 // a legacy SHA1 solely for its wire protocol, never for backup integrity.
 let sha1=hex::encode(ring::digest::digest(&ring::digest::SHA1_FOR_LEGACY_USE_ONLY,&data).as_ref());
 let resp=agent.post(upload_url.as_str()).set("Authorization",&token).set("X-Bz-File-Name",&name)
 .set("Content-Type","application/octet-stream").set("Content-Length",&r.bytes.to_string()).set("X-Bz-Content-Sha1",&sha1)
 .set("X-Bz-File-Retention-Mode","compliance").set("X-Bz-File-Retention-Retain-Until-Timestamp",&p.retain_until_ms.to_string())
 .send_bytes(&data).map_err(|_|"B2 version append uncertain; inspect file versions, never retry blindly")?;
 let meta=bounded_json(resp)?;
 let id=meta["fileId"].as_str().filter(|s|part(s)).ok_or("Missing B2 file ID")?.to_owned();
 if meta["bucketId"].as_str()!=Some(p.bucket_id.as_str())||meta["fileName"].as_str()!=Some(name.as_str())||
 meta["contentLength"].as_u64()!=Some(r.bytes)||meta["contentSha1"].as_str()!=Some(sha1.as_str())||meta["action"].as_str()!=Some("upload"){
 return Err("B2 version identity mismatch".into());}
 let resp=agent.get(&format!("https://{}/b2api/v4/b2_download_file_by_id",p.download_host)).query("fileId",&id)
 .set("Authorization",&read).set("Accept-Encoding","identity").call().map_err(|_|"B2 independent version readback failed")?;
 if resp.status()!=200||resp.header("X-Bz-File-Id")!=Some(id.as_str())||resp.header("X-Bz-File-Name")!=Some(name.as_str())||
 resp.header("X-Bz-File-Retention-Mode")!=Some("compliance")||
 resp.header("X-Bz-File-Retention-Retain-Until-Timestamp").and_then(|v|v.parse::<u64>().ok()).is_none_or(|v|v<p.retain_until_ms)||
 resp.header("Content-Range").is_some()||resp.header("Content-Encoding").is_some_and(|s|!s.eq_ignore_ascii_case("identity"))||
 resp.header("Content-Length").is_some_and(|s|s.parse::<u64>().ok()!=Some(r.bytes)){
 return Err("B2 compliance retention or pinned version readback not confirmed".into());}
 https_object::pinned_copy(resp.into_reader(),std::io::sink(),r.bytes,&sha)?;
 Ok(serde_json::json!({"plugin":"b2-native","direction":if role==2{"b-out"}else{"r-out"},"object":name,"file_id":id,"bytes":r.bytes,"sha256":sha,"retention_mode":"compliance","retain_until_ms":p.retain_until_ms,"version_append":true,"create_only_name":false,"independent_readback":true,"stage":"candidate"}))
}
// Proton's official SDK CLI skip strategy never requests replacement.
// Content-addressed names and independent readback are mandatory. The
// receipt means exact content present, NOT proof a new object was created.
// Real concurrent conflict and session isolation tests remain mandatory.
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct ProtonWriteProfile{cache_dir:PathBuf,session_bus:PathBuf,folder:String,ram_stage:PathBuf}
impl ProtonWriteProfile{
 fn path(&self,role:u32,sha:&str,confirm:&str)->Res<(String,String)>{
 let name=if role==2{format!("archive-{sha}.age")}else{format!("restored-{sha}.bin")};
 let path=format!("{}/{}",self.folder,name);
 if !self.cache_dir.is_absolute()||!self.session_bus.is_absolute()||!self.ram_stage.is_absolute()||
 !self.folder.starts_with("/my-files/")||!remote_file(&self.folder)||
 (role==2&&!self.folder.ends_with("/archive"))||(role==4&&!self.folder.ends_with("/restored"))||
 confirm!=format!("PRESENT-PROTON:{path}"){return Err("Exact Proton content-addressed path confirmation required".into());}Ok((name,path))
 }
}
fn proton_write(role:u32,body:&[u8])->Res<serde_json::Value>{
 let r:OciWriteRequest=serde_json::from_slice(body)?;
 if r.bytes==0||r.bytes>c::MAX{return Err("Bounded Proton object required".into());}
 let sha=cloud_drive::backup_digest(&r.sha256)?;let p:ProtonWriteProfile=c::profile(&r.profile)?;
 let (name,path)=p.path(role,&sha,&r.confirm)?;
 let proof=c::ram_proof(&p.ram_stage)?;let cache=c::ram_proof(&p.cache_dir)?;
 use std::os::unix::fs::{FileTypeExt,MetadataExt};
 let m=std::fs::symlink_metadata(&p.session_bus)?;
 if !c::safe_path(&p.session_bus)||!m.file_type().is_socket()||m.uid()!=unsafe{libc::geteuid()}{return Err("Private local secret-store session bus required".into());}
 let stage=tempfile::Builder::new().prefix("mb-proton-create-").tempdir_in(&p.ram_stage)?;
 let data=if role==2{
   let mut b=Zeroizing::new(Vec::new());https_object::pinned_copy(cloud_drive::private_cipher(&r.archive)?,&mut *b,r.bytes,&sha)?;
   let file=stage.path().join("verified.age");c::write_new(&file,&b)?;cloud_drive::auth_age(&file,&r.identity)?;b
 }else{c::decrypt(&r.archive,&r.identity,r.bytes,&sha)?};
 if c::ram_proof(&p.ram_stage)?!=proof||c::ram_proof(&p.cache_dir)?!=cache{return Err("RAM stage changed".into());}
 let file=stage.path().join(&name);c::write_new(&file,&data)?;
 let mut cmd=std::process::Command::new("/usr/bin/timeout");
 cmd.env_clear().env("PATH","/usr/bin:/bin:/usr/local/bin").env("HOME",&p.cache_dir).env("PROTON_DRIVE_CACHE_DIR",&p.cache_dir)
 .env("PROTON_DRIVE_CREDENTIALS_STORE","keychain").env("PROTON_DRIVE_LOG_LEVEL","ERROR")
 .env("DBUS_SESSION_BUS_ADDRESS",format!("unix:path={}",p.session_bus.display()))
 .args(["--signal=KILL","120","/usr/local/bin/proton-drive","filesystem","upload","--file-conflict-strategy","skip","--folder-conflict-strategy","skip","--skip-thumbnails"])
 .arg(&file).arg(&p.folder);
 let _=c::run(cmd).map_err(|_|"Proton upload refused or uncertain; inspect target, do not retry blindly")?;
 let source=Source::ProtonDrive{cache_dir:p.cache_dir.clone(),session_bus:p.session_bus,remote_path:path.clone(),ram_stage:p.ram_stage.clone()};
 let verified=source.fetch(r.bytes)?;https_object::pinned_copy(verified.as_slice(),std::io::sink(),r.bytes,&sha)?;
 if c::ram_proof(&p.ram_stage)?!=proof||c::ram_proof(&p.cache_dir)?!=cache{return Err("RAM stage changed".into());}
 Ok(serde_json::json!({"plugin":"proton-drive","direction":if role==2{"b-out"}else{"r-out"},"object":path,"bytes":r.bytes,"sha256":sha,"exact_content_present":true,"conflict_strategy":"skip","independent_readback":true,"stage":"candidate"}))
}
// MEGA append into a dedicated operator-provisioned writable folder session.
// Fresh random 128-bit suffix generated inside the plugin (never a caller-
// chosen name). This is NOT a server-side atomic exclusion guarantee or WORM.
// A real account collision/permission test is mandatory before qualification.
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct MegaAppendProfile{home:PathBuf,ram_stage:PathBuf,folder:String,append_session_attested:bool}
impl MegaAppendProfile{
 fn check(&self,role:u32,confirm:&str)->Res<()>{
 if !self.home.is_absolute()||!self.ram_stage.is_absolute()||!remote_file(&self.folder)||!self.append_session_attested||
 (role==2&&!self.folder.ends_with("/archive"))||(role==4&&!self.folder.ends_with("/restored"))||
 confirm!=format!("APPEND-MEGA:{}",self.folder){return Err("Dedicated MEGA append folder and explicit confirmation required".into());}Ok(())
 }
}
fn mega_append(role:u32,body:&[u8])->Res<serde_json::Value>{
 let r:OciWriteRequest=serde_json::from_slice(body)?;
 if r.bytes==0||r.bytes>c::MAX{return Err("Bounded MEGA object required".into());}
 let sha=cloud_drive::backup_digest(&r.sha256)?;let p:MegaAppendProfile=c::profile(&r.profile)?;p.check(role,&r.confirm)?;
 let proof=c::ram_proof(&p.ram_stage)?;let home=c::ram_proof(&p.home)?;
 let stage=tempfile::Builder::new().prefix("mb-mega-append-").tempdir_in(&p.ram_stage)?;
 let data=write_data(role,&r,&sha,stage.path())?;
 use ring::rand::{SecureRandom,SystemRandom};
 let mut nonce=[0u8;16];SystemRandom::new().fill(&mut nonce).map_err(|_|"Random name generation failed")?;
 let name=format!("{}-{}-{}.{}",if role==2{"archive"}else{"restored"},sha,hex::encode(nonce),if role==2{"age"}else{"bin"});
 let remote=format!("{}/{}",p.folder,name);
 if c::ram_proof(&p.ram_stage)?!=proof||c::ram_proof(&p.home)?!=home{return Err("RAM stage changed".into());}
 let file=stage.path().join(&name);c::write_new(&file,&data)?;
 let mut cmd=std::process::Command::new("/usr/bin/timeout");
 cmd.env_clear().env("PATH","/usr/bin:/bin").env("HOME",&p.home).args(["--signal=KILL","120","/usr/bin/mega-put"]).arg(&file).arg(format!("{}/",p.folder));
 let _=c::run(cmd).map_err(|_|"MEGA append refused or uncertain; inspect session and target; no blind retry")?;
 let source=Source::Mega{home:p.home.clone(),remote_path:remote.clone(),ram_stage:p.ram_stage.clone()};
 let verified=source.fetch(r.bytes)?;https_object::pinned_copy(verified.as_slice(),std::io::sink(),r.bytes,&sha)?;
 if c::ram_proof(&p.ram_stage)?!=proof||c::ram_proof(&p.home)?!=home{return Err("RAM stage changed".into());}
 Ok(serde_json::json!({"plugin":"mega","direction":if role==2{"b-out"}else{"r-out"},"object":remote,"bytes":r.bytes,"sha256":sha,"random_append_name":true,"atomic_create_only":false,"independent_readback":true,"stage":"candidate"}))
}
fn write_data(role:u32,r:&OciWriteRequest,sha:&str,stage:&Path)->Res<Zeroizing<Vec<u8>>>{
 if role==2{
   let mut b=Zeroizing::new(Vec::new());https_object::pinned_copy(cloud_drive::private_cipher(&r.archive)?,&mut *b,r.bytes,sha)?;
   let file=stage.join("verified.age");c::write_new(&file,&b)?;cloud_drive::auth_age(&file,&r.identity)?;Ok(b)
 }else{c::decrypt(&r.archive,&r.identity,r.bytes,sha)}
}
// Sia Foundation s3d, not the renterd worker overwrite endpoint. Require
// independently provisioned exact short-lived SigV4 capabilities with
// If-None-Match signed into the PUT. The origin is trusted operator config;
// actual s3d atomic conflict and network recovery remain field-test gates.
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct SiaCreateProfile{origin:String,bucket:String,object:String,put_url_file:PathBuf,get_url_file:PathBuf,conditional_s3d_attested:bool}
impl SiaCreateProfile{
 fn check(&self,role:u32,confirm:&str)->Res<()>{
 origin(&self.origin)?;
 if !part(&self.bucket)||!key(&self.object)||!self.conditional_s3d_attested||
 !self.put_url_file.is_absolute()||!self.get_url_file.is_absolute()||self.put_url_file==self.get_url_file||
 (role==2&&(!self.object.starts_with("archive/")||!self.object.ends_with(".age")))||
 (role==4&&!self.object.starts_with("restored/"))||confirm!=format!("NEW-SIA-S3D:{}:{}",self.bucket,self.object){
 return Err("Exact conditional s3d destination and explicit confirmation required".into());}Ok(())
 }
 fn capability(&self,raw:&str,write:bool)->Res<url::Url>{
 let u=url::Url::parse(raw).map_err(|_|"Invalid s3d capability URL")?;
 let base=origin(&self.origin)?;
 if u.scheme()!="https"||u.host_str()!=base.host_str()||u.port_or_known_default()!=base.port_or_known_default()||
 !u.username().is_empty()||u.password().is_some()||u.fragment().is_some()||
 u.path()!=format!("/{}/{}",self.bucket,self.object){return Err("Capability origin or object mismatch".into());}
 let mut q=std::collections::BTreeMap::new();
 for(k,v)in u.query_pairs(){
   if !matches!(k.as_ref(),"X-Amz-Algorithm"|"X-Amz-Credential"|"X-Amz-Date"|"X-Amz-Expires"|"X-Amz-SignedHeaders"|"X-Amz-Signature"|"X-Amz-Security-Token")||
   q.insert(k.into_owned(),v.into_owned()).is_some(){return Err("Unexpected SigV4 query fields".into());}
 }
 let val=|k:&str|q.get(k).map(String::as_str);
 if val("X-Amz-Algorithm")!=Some("AWS4-HMAC-SHA256")||
 val("X-Amz-Credential").is_none_or(|v|!v.ends_with("/s3/aws4_request")||v.len()>512)||
 val("X-Amz-Date").is_none_or(|v|v.len()!=16||!v.ends_with('Z'))||
 val("X-Amz-Expires").and_then(|v|v.parse::<u32>().ok()).is_none_or(|n|n==0||n>600)||
 val("X-Amz-Signature").is_none_or(|v|v.len()!=64||!v.bytes().all(|b|b.is_ascii_hexdigit()))||
 val("X-Amz-SignedHeaders")!=Some(if write{"host;if-none-match"}else{"host"}){
 return Err("Exact short-lived conditional SigV4 capability required".into());}Ok(u)
 }
}
fn sia_create(role:u32,body:&[u8])->Res<serde_json::Value>{
 let r:OciWriteRequest=serde_json::from_slice(body)?;
 if r.bytes==0||r.bytes>c::MAX{return Err("Bounded s3d object required".into());}
 let sha=cloud_drive::backup_digest(&r.sha256)?;let p:SiaCreateProfile=c::profile(&r.profile)?;p.check(role,&r.confirm)?;
 let put=secret(&p.put_url_file)?;let get=secret(&p.get_url_file)?;
 if put.as_str()==get.as_str(){return Err("Separate PUT and GET capabilities required".into());}
 let put=p.capability(&put,true)?;let get=p.capability(&get,false)?;
 let t=tempfile::tempdir()?;let data=write_data(role,&r,&sha,t.path())?;
 let agent=http_tls::agent_builder().redirects(0).timeout_connect(Duration::from_secs(20)).timeout_read(Duration::from_secs(120)).timeout_write(Duration::from_secs(120)).build();
 let resp=agent.put(put.as_str()).set("If-None-Match","*").set("Content-Length",&r.bytes.to_string()).set("Content-Type","application/octet-stream")
   .send_bytes(&data).map_err(|_|"Conditional s3d create refused or uncertain; inspect target, do not retry blindly")?;
 if resp.status()!=200{return Err("s3d create not confirmed".into());}
 let version=resp.header("ETag").filter(|e|etag(e)).ok_or("Missing s3d ETag")?.to_owned();
 let resp=agent.get(get.as_str()).set("If-Match",&version).set("Accept-Encoding","identity").call().map_err(|_|"s3d pinned readback failed")?;
 if resp.status()!=200||resp.header("ETag")!=Some(version.as_str())||resp.header("Content-Range").is_some()||
 resp.header("Content-Encoding").is_some_and(|s|!s.eq_ignore_ascii_case("identity"))||
 resp.header("Content-Length").is_some_and(|s|s.parse::<u64>().ok()!=Some(r.bytes)){return Err("s3d pinned readback mismatch".into());}
 https_object::pinned_copy(resp.into_reader(),std::io::sink(),r.bytes,&sha)?;
 Ok(serde_json::json!({"plugin":"sia","transport":"s3d","direction":if role==2{"b-out"}else{"r-out"},"object":p.object,"version":version,"bytes":r.bytes,"sha256":sha,"conditional_create":true,"independent_readback":true,"stage":"candidate"}))
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn profile_guards(){
 assert!(key("archive/a.age"));for k in ["../a","a?token=x","a%2fb","a//b"]{assert!(!key(k));}
 assert!(etag("\"abc\""));assert!(!etag("W/\"abc\""));
 assert!(sas("sv=2021-12-02&spr=https&sr=f&sp=r&sig=abc").is_ok());
 assert!(sas("sv=2021-12-02&spr=https&sr=f&sp=rw&sig=abc").is_err());
 assert!(sas("spr=https&sr=f&sp=r&sp=w&sig=abc").is_err());
 assert!(remote_file("/my-files/demo.bin"));for bad in ["https://mega.nz/file/a","/../file","/my-files/*","/my-files/","-x"]{assert!(!remote_file(bad));}
 assert!(file_sas("sv=2026-02-06&spr=https&sr=f&sp=c&se=2026-12-05&sig=abc","c").is_ok());
 for bad in ["spr=https&sr=f&sp=cw&se=x&sig=abc","spr=https&sr=s&sp=c&se=x&sig=abc","spr=https&sr=f&sp=c&sig=abc"]{assert!(file_sas(bad,"c").is_err());}
 let storj=StorjWriteProfile{config_dir:"/tmp/config".into(),access_name:"write".into(),bucket:"bucket".into(),object:"archive/x.age".into(),ram_stage:"/tmp/ram".into()};
 assert!(storj.check(2,"NEW-STORJ:bucket:archive/x.age").is_ok());assert!(storj.check(4,"NEW-STORJ:bucket:archive/x.age").is_err());
 assert!(b2_upload_url("https://pod-000-1007-13.backblaze.com/b2api/v4/b2_upload_file/a/b").is_ok());
 for bad in ["https://pod-1.backblaze.com.evil.invalid/b2api/v4/b2_upload_file/a/b","https://pod-1.backblaze.com/other","http://pod-1.backblaze.com/b2api/v4/b2_upload_file/a/b"]{assert!(b2_upload_url(bad).is_err());}
 let proton=ProtonWriteProfile{cache_dir:"/tmp/cache".into(),session_bus:"/run/user/1000/bus".into(),folder:"/my-files/mb/archive".into(),ram_stage:"/tmp/ram".into()};
 assert!(proton.path(2,"abc","PRESENT-PROTON:/my-files/mb/archive/archive-abc.age").is_ok());assert!(proton.path(4,"abc","PRESENT-PROTON:/my-files/mb/archive/restored-abc.bin").is_err());
 let mp=MegaAppendProfile{home:"/tmp/home".into(),ram_stage:"/tmp/ram".into(),folder:"/mb/archive".into(),append_session_attested:true};
 assert!(mp.check(2,"APPEND-MEGA:/mb/archive").is_ok());assert!(mp.check(4,"APPEND-MEGA:/mb/archive").is_err());
 let sp=SiaCreateProfile{origin:"https://localhost:8443/".into(),bucket:"test".into(),object:"archive/x.age".into(),put_url_file:"/tmp/put".into(),get_url_file:"/tmp/get".into(),conditional_s3d_attested:true};
 assert!(sp.check(2,"NEW-SIA-S3D:test:archive/x.age").is_ok());assert!(sp.check(4,"NEW-SIA-S3D:test:archive/x.age").is_err());
 let url=format!("https://localhost:8443/test/archive/x.age?X-Amz-Algorithm=AWS4-HMAC-SHA256&X-Amz-Credential=a%2F20261204%2Fus-east-1%2Fs3%2Faws4_request&X-Amz-Date=20261204T000000Z&X-Amz-Expires=300&X-Amz-SignedHeaders=host%3Bif-none-match&X-Amz-Signature={}","a".repeat(64));
 assert!(sp.capability(&url,true).is_ok());assert!(sp.capability(&url,false).is_err());assert!(sp.capability(&url.replace("localhost","evil.invalid"),true).is_err());assert!(sp.capability(&url.replace("Expires=300","Expires=601"),true).is_err());
 let p=OciWriteProfile{region:"us-phoenix-1".into(),namespace:"ns".into(),bucket:"bucket".into(),object:"archive/x.age".into(),write_par_file:"/tmp/write".into(),read_par_file:"/tmp/read".into()};
 assert!(p.check(2,"NEW-OCI:us-phoenix-1:ns:bucket:archive/x.age").is_ok());assert!(p.check(4,"NEW-OCI:us-phoenix-1:ns:bucket:archive/x.age").is_err());assert!(p.check(2,"WRONG").is_err());
 assert!(origin("https://localhost:8443/").is_ok());assert!(origin("http://localhost/").is_err());
 let valid=[
 serde_json::json!({"provider":"sia-s3d","origin":"https://localhost:8443/","bucket":"test","object":"archive/x.age","get_url_file":"/tmp/key","etag":"\"abc\""}),
 serde_json::json!({"provider":"mega","home":"/tmp/home","remote_path":"/archive/proof.bin","ram_stage":"/tmp/ram"}),
 serde_json::json!({"provider":"proton-drive","cache_dir":"/tmp/cache","session_bus":"/run/user/1000/bus","remote_path":"/my-files/proof.bin","ram_stage":"/tmp/ram"}),
 serde_json::json!({"provider":"b2-native","download_host":"f001.backblazeb2.com","file_id":"4_z123","file_name":"proof.bin","token_file":"/tmp/key"}),
 serde_json::json!({"provider":"azure-files","account":"testaccount","share":"share","object":"a/b","snapshot":"2026-01-01T00:00:00.0000000Z","etag":"\"abc\"","sas_file":"/tmp/key"}),
 serde_json::json!({"provider":"oci-object","region":"us-phoenix-1","namespace":"ns","bucket":"bucket","object":"a/b","etag":"\"abc\"","par_file":"/tmp/key"}),
 serde_json::json!({"provider":"sia","origin":"https://localhost:8443/","bucket":"bucket","object":"a/b","etag":"\"abc\"","token_file":"/tmp/key"}),
 serde_json::json!({"provider":"storj-native","config_dir":"/tmp/config","access_name":"read","bucket":"bucket","object":"a/b","ram_stage":"/tmp/ram"}),
 ];
 for v in valid{let p:Source=serde_json::from_value(v.clone()).unwrap();assert_eq!(p.id(),if v["provider"]=="sia-s3d"{"sia"}else{v["provider"].as_str().unwrap()});assert!(p.check().is_ok());let mut bad=v;bad["extra"]=serde_json::json!(true);assert!(serde_json::from_value::<Source>(bad).is_err());}

 }
}
