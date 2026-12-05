//! Bounded signed native HDFS write candidate; production qualification pending.
//! Trusted local Hadoop distribution and pinned helper JAR, exact role
//! profile, Kerberos privacy, age/SHA verification and exclusive NameNode create.
use crate::{common as c,Result};
use multi_backup_core::{cloud_drive,https_object,protected_config,plugin_diagnostics::{self as diag,Phase}};
use serde::Deserialize;
use serde_json::{json,Value};
use sha2::{Digest,Sha256};
use std::{fs,io::{Read,Write},os::unix::fs::{MetadataExt,PermissionsExt,OpenOptionsExt},path::{Path,PathBuf},process::{Command,Stdio}};
use zeroize::Zeroizing;
const CLEAR:u64=8*1024*1024;
const CIPHER:u64=16*1024*1024;
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct Profile{provider:String,access:String,namenode:String,port:u16,realm:String,kdc:String,
 principal:String,cache:PathBuf,cache_sha256:String,ram_stage:PathBuf,
 hadoop:PathBuf,java_home:PathBuf,helper:PathBuf,helper_sha256:String}
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct Request{profile:PathBuf,remote:String,archive:PathBuf,identity:PathBuf,
 bytes:u64,sha256:String,cipher_bytes:u64,cipher_sha256:String,confirm:String}
fn host(s:&str)->bool{
 s.len()<=253&&s.contains('.')&&s.split('.').all(|v|!v.is_empty()&&v.len()<=63&&v.as_bytes()[0].is_ascii_alphanumeric()&&v.as_bytes()[v.len()-1].is_ascii_alphanumeric()&&v.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||b==b'-'))
}
fn realm(s:&str)->bool{s.len()<=253&&s.contains('.')&&s.split('.').all(|v|!v.is_empty()&&v.len()<=63&&v.bytes().all(|b|b.is_ascii_uppercase()||b.is_ascii_digit()||b==b'-'))}
fn valid(p:&Profile,r:&Request,role:u32)->Result<String>{
 let (access,prefix)=match role{2=>("archive-write","archive-"),4=>("restore-write","restored-"),_=>return Err("Invalid write role".into())};
 // The disposable upstream integration image has a genuine
 // hdfs/localhost SPN. Only an explicitly loopback KDC permits that name.
 let valid_name=host(&p.namenode)||(p.namenode=="localhost"&&p.kdc=="127.0.0.1");
 if p.provider!="hdfs"||p.access!=access||!valid_name||!host(&p.kdc)||p.port==0||!realm(&p.realm)||
 !p.principal.split_once('@').is_some_and(|(u,v)|v==p.realm&&!u.is_empty()&&u.len()<=64&&u.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'_'|b'-'|b'.'))){
  return Err("Explicit role-specific Kerberos HDFS profile required".into());
 }
 let path=r.remote.strip_prefix("hdfs:").ok_or("Exact hdfs: remote required")?;
 if path.len()>768||path.split('/').any(|v|v.is_empty()||v=="."||v==".."||!v.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'.'|b'_'|b'-')))||
 !path.rsplit('/').next().is_some_and(|n|n.starts_with(prefix)&&(role!=2||n.ends_with(".age")))||
 r.bytes==0||r.bytes>CLEAR||r.cipher_bytes==0||r.cipher_bytes>CIPHER||
 r.archive.extension().and_then(|x|x.to_str())!=Some("age"){
  return Err("Exact new bounded HDFS archive or restore target required".into());
 }
 for hash in [&r.sha256,&r.cipher_sha256,&p.cache_sha256,&p.helper_sha256]{cloud_drive::backup_digest(hash)?;}
 let inputs=[&r.profile,&r.archive,&r.identity,&p.cache,&p.helper];
 for (i,x) in inputs.iter().enumerate(){if !c::safe_path(x)||inputs[..i].contains(x){return Err("Distinct private inputs required".into());}}
 let uri=format!("hdfs://{}:{}/{}",p.namenode,p.port,path);
 if r.confirm!=format!("NEW-HDFS:{}:{}:{}",access,p.principal,uri){return Err("Exact HDFS target confirmation required".into());}
 Ok(uri)
}
// Only an administrator-installed distribution; no user-supplied executable
// in a writable tree. Root must maintain trusted Hadoop/JDK dependencies.
fn trusted(path:&Path,dir:bool,executable:bool)->Result<()>{
 if !c::safe_path(path)||path.canonicalize()?!=path{return Err("Canonical trusted installation path required".into());}
 for (i,p) in path.ancestors().enumerate(){
  let m=fs::symlink_metadata(p)?;
  if m.uid()!=0||m.mode()&0o022!=0||(if i==0&&!dir{!m.is_file()||(executable&&m.mode()&0o111==0)}else{!m.is_dir()}){
   return Err("Root-owned non-writable Hadoop/JDK/helper installation required".into());
  }
 }Ok(())
}
// Executable helper code is installed by the administrator, not supplied by
// the task owner. Pin actual open-file bytes and reject symlinks/hardlinks.
fn trusted_helper(path:&Path,sha:&str)->Result<Zeroizing<Vec<u8>>>{
 const LIMIT:u64=4*1024*1024;
 if path.extension().and_then(|v|v.to_str())!=Some("jar"){return Err("Expected trusted JAR".into());}
 trusted(path,false,false)?;
 let mut f=fs::OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK|libc::O_CLOEXEC).open(path)?;
 let m=f.metadata()?;
 if !m.is_file()||m.uid()!=0||m.mode()&0o022!=0||m.nlink()!=1||m.len()==0||m.len()>LIMIT{
  return Err("Invalid trusted HDFS helper".into());
 }
 let mut bytes=Zeroizing::new(Vec::new());
 (&mut f).take(LIMIT+1).read_to_end(&mut *bytes)?;
 if bytes.len() as u64!=m.len()||hex::encode(Sha256::digest(bytes.as_slice()))!=cloud_drive::backup_digest(sha)?{
  return Err("Trusted HDFS helper digest differs".into());
 }
 Ok(bytes)
}
fn pinned(path:&Path,limit:u64,sha:&str)->Result<Zeroizing<Vec<u8>>>{
 c::parent(path)?;let data=Zeroizing::new(protected_config::read_owner_only(path,limit)?);
 if hex::encode(Sha256::digest(data.as_slice()))!=cloud_drive::backup_digest(sha)?{return Err("Pinned input hash differs".into());}
 Ok(data)
}
fn config(p:&Profile,dir:&Path)->Result<()>{
 c::write_new(&dir.join("krb5.conf"),format!("[libdefaults]\n default_realm = {}\n dns_lookup_kdc = false\n dns_lookup_realm = false\n rdns = false\n forwardable = false\n[realms]\n {} = {{\n kdc = {}\n }}\n",p.realm,p.realm,p.kdc).as_bytes())?;
 // Keep Hadoop diagnostics out of the byte-only stdout readback channel.
 c::write_new(&dir.join("log4j.properties"),b"log4j.rootLogger=ERROR,console\nlog4j.appender.console=org.apache.log4j.ConsoleAppender\nlog4j.appender.console.Target=System.err\nlog4j.appender.console.layout=org.apache.log4j.PatternLayout\nlog4j.appender.console.layout.ConversionPattern=%p %c - %m%n\n")?;
 c::write_new(&dir.join("core-site.xml"),b"<configuration><property><name>hadoop.security.authentication</name><value>kerberos</value></property><property><name>hadoop.rpc.protection</name><value>privacy</value></property><property><name>ipc.client.fallback-to-simple-auth-allowed</name><value>false</value></property></configuration>")?;
 c::write_new(&dir.join("hdfs-site.xml"),format!("<configuration><property><name>dfs.namenode.kerberos.principal</name><value>hdfs/{}@{}</value></property><property><name>dfs.datanode.kerberos.principal</name><value>hdfs/_HOST@{}</value></property><property><name>dfs.data.transfer.protection</name><value>privacy</value></property><property><name>dfs.encrypt.data.transfer.cipher.suites</name><value>AES/CTR/NoPadding</value></property></configuration>",p.namenode,p.realm,p.realm).as_bytes())?;
 Ok(())
}
pub fn run(role:u32,body:&[u8])->Result<Value>{
 // Only typed bounded telemetry, never a secret, path or native error.
 let (r,p)=diag::observe(Phase::Authorization,Some("hdfs"),||->Result<_>{
  let r:Request=serde_json::from_slice(body)?;let p:Profile=c::profile(&r.profile)?;
  Ok((r,p))
 })?;
 let uri=diag::observe(Phase::Verify,Some("hdfs"),||valid(&p,&r,role))?;
 diag::observe(Phase::ModuleProbe,Some("hdfs"),||->Result<()>{
  trusted(&p.hadoop,false,true)?;trusted(&p.java_home,true,false)?;trusted(&p.helper,false,false)?;Ok(())
 })?;
 let (proof,stage,cipher)=diag::observe(Phase::Launch,Some("hdfs"),||->Result<_>{
  let proof=c::ram_proof(&p.ram_stage)?;
  let stage=tempfile::Builder::new().prefix("mb-hdfs-write-").tempdir_in(&p.ram_stage)?;
  let dir=stage.path();
  fs::set_permissions(dir,fs::Permissions::from_mode(0o700))?;
  c::private_dir(dir)?;
  let cache=pinned(&p.cache,1024*1024,&p.cache_sha256)?;
  let jar=trusted_helper(&p.helper,&p.helper_sha256)?;
  c::parent(&r.identity)?;let key=Zeroizing::new(protected_config::read_owner_only(&r.identity,65536)?);
  let cipher=pinned(&r.archive,CIPHER,&r.cipher_sha256)?;
  if cipher.len() as u64!=r.cipher_bytes{return Err("Ciphertext length differs".into());}
  for (name,data) in [("ccache",cache.as_slice()),("helper.jar",jar.as_slice()),("key",key.as_slice()),("source.age",cipher.as_slice())]{c::write_new(&dir.join(name),data)?;}
  config(&p,dir)?;
  Ok((proof,stage,cipher))
 })?;
 let dir=stage.path();
 let cache_name=format!("FILE:{}",dir.join("ccache").display());
 let klist=|silent:bool|{let mut cmd=Command::new("/usr/bin/klist");cmd.env_clear().env("LC_ALL","C").env("KRB5_CONFIG",dir.join("krb5.conf"));if silent{cmd.arg("-s");}cmd.arg("-c").arg(&cache_name);cmd};
 diag::observe(Phase::Verify,Some("hdfs"),||->Result<()>{
  let info=Zeroizing::new(c::run(klist(false))?);
  let principals=std::str::from_utf8(&info)?.lines().filter_map(|s|s.strip_prefix("Default principal: ")).collect::<Vec<_>>();
  if principals.as_slice()!=[p.principal.as_str()]{return Err("Pinned ticket principal differs".into());}
  c::run(klist(true))?;Ok(())
 })?;
 let plain=diag::observe(Phase::Integrity,Some("hdfs"),||->Result<_>{
 let mut age=Command::new("/usr/bin/timeout").env_clear().env("PATH","/usr/bin:/bin").args(["--kill-after=5s","60s","/usr/bin/age","-d","-i"]).arg(dir.join("key")).arg(dir.join("source.age")).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
 let mut plain=Zeroizing::new(Vec::new());
 let checked=match age.stdout.take(){Some(out)=>https_object::pinned_copy(out,&mut *plain,r.bytes,&cloud_drive::backup_digest(&r.sha256)?),None=>Err("Missing age plaintext".into())};
 // The bounded timeout owns its child process group; reap it even on a
 // failed stream check instead of killing only the timeout supervisor.
 let status=age.wait()?;checked?;if !status.success(){return Err("Age authentication failed".into());}
 Ok(plain)
 })?;
 let (data,sha)=if role==2{(cipher.as_slice(),cloud_drive::backup_digest(&r.cipher_sha256)?)}else{(plain.as_slice(),cloud_drive::backup_digest(&r.sha256)?)};
 let bytes=data.len() as u64;
 let command=|action:&str|{
  let mut cmd=Command::new("/usr/bin/timeout");cmd.env_clear().env("PATH","/usr/bin:/bin").env("LC_ALL","C")
  .env("HOME",dir).env("HADOOP_ROOT_LOGGER","ERROR,console").env("JAVA_HOME",&p.java_home).env("HADOOP_CONF_DIR",dir).env("KRB5_CONFIG",dir.join("krb5.conf")).env("KRB5CCNAME",&cache_name)
  // Java GSS does not consistently honor MIT's KRB5_CONFIG. Pin the
  // same generated configuration explicitly for the trusted JVM too.
  .env("HADOOP_OPTS",format!("-Djava.security.krb5.conf={}",dir.join("krb5.conf").display()))
  .args(["--kill-after=5s","90s"]).arg(&p.hadoop).arg("jar").arg(dir.join("helper.jar"))
  .args(["MultiBackupHdfsWrite",action,&uri,&p.principal,&bytes.to_string(),if role==2{"archive"}else{"restore"}]).stderr(Stdio::null());cmd
 };
 if c::ram_proof(&p.ram_stage)?!=proof{return Err("RAM stage changed".into());}
 diag::observe(Phase::RequestPut,Some("hdfs"),||->Result<()>{
 let mut child=command("write").stdin(Stdio::piped()).stdout(Stdio::null()).spawn()?;
 let sent=(||->Result<()>{let mut out=child.stdin.take().ok_or("Missing Hadoop input")?;out.write_all(data)?;Ok(())})();
 // The input pipe is closed above; wait for the bounded supervisor.
 let status=child.wait()?;sent?;if !status.success(){return Err("Exclusive native HDFS create rejected or uncertain; inspect target, do not retry blindly".into());}
 Ok(())
 })?;
 diag::observe(Phase::RequestGet,Some("hdfs"),||->Result<()>{
 let mut child=command("read").stdin(Stdio::null()).stdout(Stdio::piped()).spawn()?;
 let read=match child.stdout.take(){Some(out)=>https_object::pinned_copy(out,std::io::sink(),bytes,&sha),None=>Err("Missing readback".into())};
 // A failed bounded copy closes the pipe. Do not kill only the timeout
 // wrapper (which can orphan Java and keep the private RAM mount busy).
 let status=child.wait()?;
 diag::observe(Phase::Integrity,Some("hdfs"),||read)?;
 diag::observe(Phase::Verify,Some("hdfs"),||->Result<()>{
  if !status.success()||c::ram_proof(&p.ram_stage)?!=proof{return Err("Native HDFS readback or RAM proof failed".into());}Ok(())
 })?;
 Ok(())
 })?;
 Ok(json!({"plugin":"hdfs","direction":if role==2{"b-out"}else{"r-out"},"target":uri,"bytes":bytes,"sha256":sha,"create_only":true,"independent_remote_readback":true,"kerberos_privacy_required":true,"stage":"candidate"}))
}
#[cfg(test)]mod tests{
 use super::*;
 // Hosted fixture only, read-only exact request authorization preflight.
 // This test never executes a Hadoop helper or touches a remote object.
 #[test]#[ignore="requires disposable HDFS candidate profile"]fn hosted_candidate_authorization(){
  assert_eq!(std::env::var("GITHUB_ACTIONS").as_deref(),Ok("true"));
  assert_eq!(std::env::var("RUNNER_ENVIRONMENT").as_deref(),Ok("github-hosted"));
  let request=PathBuf::from(std::env::var("MB_HDFS_CANDIDATE_REQUEST").expect("fixture request"));
  let role=match std::env::var("MB_HDFS_CANDIDATE_ROLE").as_deref(){Ok("b-out")=>2,Ok("r-out")=>4,_=>panic!("invalid fixture role")};
  let body=Zeroizing::new(protected_config::read_owner_only(&request,16384).expect("private request"));
  let r:Request=serde_json::from_slice(&body).expect("request schema");
  let p:Profile=c::profile(&r.profile).expect("private profile schema");
  assert!(valid(&p,&r,role).is_ok(),"scope/confirmation/path/digest preflight");
  assert!(trusted(&p.hadoop,false,true).is_ok(),"trusted Hadoop ancestry preflight");
  assert!(trusted(&p.java_home,true,false).is_ok(),"trusted JVM ancestry preflight");
  assert!(trusted_helper(&p.helper,&p.helper_sha256).is_ok(),"trusted helper preflight");
  println!("PASS exact hosted HDFS write candidate request and installation authorization");
 }
 #[test]fn untrusted_helper_rejected(){
  let dir=tempfile::tempdir().unwrap();let jar=dir.path().join("helper.jar");
  fs::write(&jar,b"fixture").unwrap();
  assert!(trusted_helper(&jar,&hex::encode(Sha256::digest(b"fixture"))).is_err());
 }
 #[test]fn write_roles_deny_wrong_scope_and_target(){
  let mut p:Profile=serde_json::from_value(json!({"provider":"hdfs","access":"archive-write","namenode":"nn.example.org","port":8020,"realm":"EXAMPLE.ORG","kdc":"kdc.example.org","principal":"writer@EXAMPLE.ORG","cache":"/x/cache","cache_sha256":"a".repeat(64),"ram_stage":"/x/ram","hadoop":"/opt/hadoop/bin/hadoop","java_home":"/opt/java","helper":"/x/helper.jar","helper_sha256":"b".repeat(64)})).unwrap();
  let mut r:Request=serde_json::from_value(json!({"profile":"/x/profile","remote":"hdfs:backup/archive-a.age","archive":"/x/a.age","identity":"/x/key","bytes":3,"sha256":"c".repeat(64),"cipher_bytes":100,"cipher_sha256":"d".repeat(64),"confirm":"NEW-HDFS:archive-write:writer@EXAMPLE.ORG:hdfs://nn.example.org:8020/backup/archive-a.age"})).unwrap();
  assert!(valid(&p,&r,2).is_ok());assert!(valid(&p,&r,4).is_err());
  r.remote="hdfs:../archive-a.age".into();assert!(valid(&p,&r,2).is_err());
  r.remote="hdfs:backup/archive-a.age".into();r.cipher_bytes=CIPHER+1;assert!(valid(&p,&r,2).is_err());
  r.cipher_bytes=100;r.identity=r.archive.clone();assert!(valid(&p,&r,2).is_err());
  r.identity="/x/key".into();p.access="restore-write".into();assert!(valid(&p,&r,2).is_err());
  r.remote="hdfs:backup/restored-a.bin".into();r.confirm="NEW-HDFS:restore-write:writer@EXAMPLE.ORG:hdfs://nn.example.org:8020/backup/restored-a.bin".into();assert!(valid(&p,&r,4).is_ok());
 }
}
