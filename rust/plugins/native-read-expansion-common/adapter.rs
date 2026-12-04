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
impl Source{
 fn id(&self)->&'static str{match self{Self::B2Native{..}=>"b2-native",Self::AzureFiles{..}=>"azure-files",Self::OciObject{..}=>"oci-object",Self::Sia{..}=>"sia",Self::StorjNative{..}=>"storj-native"}}
 fn check(&self)->Res<()>{
 let ok=match self{
 Self::B2Native{download_host,file_id,file_name,token_file}=>download_host.strip_suffix(".backblazeb2.com").is_some_and(|h|h.strip_prefix('f').is_some_and(|n|!n.is_empty()&&n.len()<=8&&n.bytes().all(|b|b.is_ascii_digit())))&&part(file_id)&&part(file_name)&&token_file.is_absolute(),
 Self::AzureFiles{account,share,object,snapshot,etag:e,sas_file}=> (3..=24).contains(&account.len())&&account.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit())&&part(share)&&key(object)&&!snapshot.is_empty()&&snapshot.len()<=64&&snapshot.bytes().all(|b|b.is_ascii_digit()||b"-:.TZ".contains(&b))&&etag(e)&&sas_file.is_absolute(),
 Self::OciObject{region,namespace,bucket,object,etag:e,par_file}=>part(region)&&part(namespace)&&part(bucket)&&key(object)&&etag(e)&&par_file.is_absolute(),
 Self::Sia{origin:o,bucket,object,token_file,etag:e}=>origin(o).is_ok()&&part(bucket)&&key(object)&&etag(e)&&token_file.is_absolute(),
 Self::StorjNative{config_dir,access_name,bucket,object,ram_stage}=>config_dir.is_absolute()&&part(access_name)&&access_name.len()<=64&&part(bucket)&&key(object)&&ram_stage.is_absolute(),
 };if !ok{return Err("Invalid provider-specific read profile".into());}Ok(())
 }
 fn fetch(&self,bytes:u64)->Res<Zeroizing<Vec<u8>>>{
 self.check()?;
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
 Self::AzureFiles{etag:e,..}|Self::OciObject{etag:e,..}|Self::Sia{etag:e,..}=>if response.header("ETag")!=Some(e.as_str()){return Err("Native object version mismatch".into());},
 _=>return Err("Unexpected source".into()),
 }
 let mut data=Zeroizing::new(Vec::new());response.into_reader().take(bytes+1).read_to_end(&mut data)?;
 if data.len() as u64!=bytes{return Err("Native object length mismatch".into());}Ok(data)
 }
}
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct Request{profile:PathBuf,bytes:u64,sha256:String,destination:PathBuf,recipient:Option<String>,identity:Option<PathBuf>}
pub fn execute(id:&str,role:u32,body:&[u8])->Res<serde_json::Value>{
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
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn profile_guards(){
 assert!(key("archive/a.age"));for k in ["../a","a?token=x","a%2fb","a//b"]{assert!(!key(k));}
 assert!(etag("\"abc\""));assert!(!etag("W/\"abc\""));
 assert!(sas("sv=2021-12-02&spr=https&sr=f&sp=r&sig=abc").is_ok());
 assert!(sas("sv=2021-12-02&spr=https&sr=f&sp=rw&sig=abc").is_err());
 assert!(sas("spr=https&sr=f&sp=r&sp=w&sig=abc").is_err());
 assert!(origin("https://localhost:8443/").is_ok());assert!(origin("http://localhost/").is_err());
 let valid=[
 serde_json::json!({"provider":"b2-native","download_host":"f001.backblazeb2.com","file_id":"4_z123","file_name":"proof.bin","token_file":"/tmp/key"}),
 serde_json::json!({"provider":"azure-files","account":"testaccount","share":"share","object":"a/b","snapshot":"2026-01-01T00:00:00.0000000Z","etag":"\"abc\"","sas_file":"/tmp/key"}),
 serde_json::json!({"provider":"oci-object","region":"us-phoenix-1","namespace":"ns","bucket":"bucket","object":"a/b","etag":"\"abc\"","par_file":"/tmp/key"}),
 serde_json::json!({"provider":"sia","origin":"https://localhost:8443/","bucket":"bucket","object":"a/b","etag":"\"abc\"","token_file":"/tmp/key"}),
 serde_json::json!({"provider":"storj-native","config_dir":"/tmp/config","access_name":"read","bucket":"bucket","object":"a/b","ram_stage":"/tmp/ram"}),
 ];
 for v in valid{let p:Source=serde_json::from_value(v.clone()).unwrap();assert_eq!(p.id(),v["provider"].as_str().unwrap());assert!(p.check().is_ok());let mut bad=v;bad["extra"]=serde_json::json!(true);assert!(serde_json::from_value::<Source>(bad).is_err());}

 }
}
