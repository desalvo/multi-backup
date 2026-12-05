//! FTPS native control/data TLS via the system curl client. No cleartext
//! FTP fallback, arbitrary curl config, redirect, remote writes or deletes.
use crate::{cloud_drive::{backup_digest,private_new_target,private_cipher,create_private_cipher,auth_age,decrypt_pinned_raw},https_object::{encrypt_reader,recover_reader,pinned_copy},
    execution_policy::{ExecutionLimits,ThrottledReader}};
use serde::Deserialize;
use serde_json::{json,Value};
use std::{fs,io::{Read,Write},path::{Path,PathBuf},process::{Command,Stdio}};
use zeroize::{Zeroize,Zeroizing};
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
const MAX:u64=32*1024*1024*1024;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile{pub url:String,pub mode:String,pub credential_file:PathBuf}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Credential{username:String,password:String}
impl Drop for Credential{
    fn drop(&mut self){self.username.zeroize();self.password.zeroize();}
}
fn path_part(s:&str)->bool{
    !s.is_empty()&&s.len()<=128&&!s.contains("..")&&s.as_bytes()[0].is_ascii_alphanumeric()&&
        s.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'.'|b'-'|b'_'))
}
impl Profile{
    pub fn load(path:&Path)->Result<Self>{
        let raw=Zeroizing::new(crate::protected_config::read_owner_only(path,16384)?);
        let p:Self=serde_json::from_slice(&raw)?;p.check()?;Ok(p)
    }
    fn check(&self)->Result<url::Url>{
        let u=url::Url::parse(&self.url).map_err(|_|"Invalid FTPS URL")?;
        if self.url.len()>2048||!matches!((self.mode.as_str(),u.scheme()),("explicit","ftp")|("implicit","ftps"))||
            u.host_str().is_none()||!u.username().is_empty()||u.password().is_some()||u.query().is_some()||
            u.fragment().is_some()||!self.credential_file.is_absolute()||
            !u.path().strip_prefix('/').is_some_and(|s|s.split('/').all(path_part))||
            // URL parsing normalizes dots. Deny them in the original too.
            self.url.contains("/../")||self.url.contains("/./")||self.url.contains('%'){
            return Err("Exact FTPS object URL, explicit/implicit TLS mode and owner-private credential required".into())
        }
        Ok(u)
    }
    fn open(&self,bytes:u64)->Result<std::process::Child>{
        let u=self.check()?;
        let raw=Zeroizing::new(crate::protected_config::read_owner_only(&self.credential_file,8192)?);
        let c:Credential=serde_json::from_slice(&raw)?;
        if c.username.is_empty()||c.username.len()>128||!c.username.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'@'|b'.'|b'-'|b'_'|b'+'))||
            c.password.is_empty()||c.password.len()>512||!c.password.bytes().all(|b|(32..=126).contains(&b)){
            return Err("Invalid private FTPS credential".into())
        }
        let escaped=Zeroizing::new(c.password.replace('\\',"\\\\").replace('"',"\\\""));
        let config=Zeroizing::new(format!("user = \"{}:{}\"\n",c.username,escaped.as_str()));
        let mut cmd=Command::new("curl");
        // -q first disables ~/.curlrc. SSL_REQD encrypts both FTP control
        // and data; no AUTH downgrade, CCC, untrusted certificate or proxy.
        cmd.args(["-q","--config","-","--url",u.as_str(),"--globoff","--proto","=ftp,ftps",
            "--ssl-reqd","--tlsv1.2","--ftp-pasv","--ftp-skip-pasv-ip","--proxy","",
            "--fail","--silent","--show-error","--connect-timeout","20","--max-time","3600",
            "--max-filesize",&bytes.to_string()])
            .env_remove("CURL_CA_BUNDLE").env_remove("SSL_CERT_FILE").env_remove("SSL_CERT_DIR")
            .env_remove("SSLKEYLOGFILE").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        let mut child=cmd.spawn()?;
        let sent=(||->Result<()>{
            child.stdin.take().ok_or("Missing FTPS credential pipe")?.write_all(config.as_bytes())?;Ok(())
        })();
        if sent.is_err(){let _=child.kill();let _=child.wait();sent?;}
        Ok(child)
    }
}
pub fn read(p:Profile,bytes:u64,sha:&str,dest:&Path,recipient:Option<&str>,identity:Option<&Path>,rate:Option<u64>)->Result<Value>{
    if bytes==0||bytes>MAX||(recipient.is_some()==identity.is_some()){return Err("Expected one bounded FTPS read role".into())}
    let sha=backup_digest(sha)?;let parent=private_new_target(dest)?;
    let l=ExecutionLimits{max_transfer_bytes_per_sec:rate,..Default::default()};l.check_host()?;
    let stage=tempfile::tempdir_in(parent)?;let local=stage.path().join("sealed.age");
    let mut child=p.open(bytes)?;
    let result=(||->Result<Value>{
        let reader=ThrottledReader::new(child.stdout.take().ok_or("Missing FTPS data pipe")?,l)?;
        if let Some(recipient)=recipient{
            let (cipher_bytes,cipher_sha)=encrypt_reader(reader,bytes,&sha,recipient,&local)?;
            Ok(json!({"plugin":"ftp-ftps","direction":"b-in","tls_mode":p.mode,"source_bytes":bytes,
                "source_sha256":sha,"ciphertext_bytes":cipher_bytes,"ciphertext_sha256":cipher_sha,"encrypted":true,"stage":"preview"}))
        }else{
            recover_reader(reader,bytes,&sha,identity.ok_or("Missing age identity")?,&local)?;
            Ok(json!({"plugin":"ftp-ftps","direction":"r-in","tls_mode":p.mode,"ciphertext_bytes":bytes,
                "ciphertext_sha256":sha,"age_authenticated":true,"create_only":true,"stage":"preview"}))
        }
    })();
    if result.is_err(){let _=child.kill();}
    let exit=child.wait()?;let receipt=result?;
    if !exit.success(){return Err("FTPS transfer/TLS final status not confirmed".into())}
    fs::hard_link(&local,dest)?;Ok(receipt)
}

const UNIQUE_HELPER:&str=include_str!("ftps_unique_helper.py");
pub fn write(p:Profile,archive:&Path,identity:&Path,bytes:u64,sha:&str,confirm:&str,restore:bool,rate:Option<u64>)->Result<Value>{
    let u=p.check()?;
    if p.mode!="explicit"||!cfg!(target_os="linux")||bytes==0||bytes>if restore{8*1024*1024}else{16*1024*1024}{
        return Err("FTPS unique output candidate supports Linux explicit TLS and 8/16 MiB only".into())
    }
    let (parent,prefix)=u.path().rsplit_once('/').ok_or("Missing FTPS parent/prefix")?;
    let directory=if parent.is_empty(){"/"}else{parent};
    let host=u.host_str().ok_or("Missing FTPS host")?;let port=u.port().unwrap_or(21);
    if !path_part(prefix)||(restore&&!prefix.starts_with("restored-"))||(!restore&&(!prefix.starts_with("archive-")||!prefix.ends_with(".age")))||
        confirm!=format!("NEW-FTPS-UNIQUE:{host}:{port}:{directory}:{prefix}"){
        return Err("Explicit FTPS new server-generated filename and exact directory/prefix confirmation required".into())
    }
    let l=ExecutionLimits{max_transfer_bytes_per_sec:rate,..Default::default()};l.check_host()?;
    let sha=backup_digest(sha)?;
    let data=if restore{decrypt_pinned_raw(archive,identity,bytes,&sha)?}else{
        let mut d=Zeroizing::new(Vec::with_capacity(bytes as usize));pinned_copy(private_cipher(archive)?,&mut *d,bytes,&sha)?;
        let temp=tempfile::tempdir()?;let path=temp.path().join("verified.age");
        let mut f=create_private_cipher(&path)?;f.write_all(d.as_slice())?;f.sync_all()?;drop(f);auth_age(&path,identity)?;d
    };
    let raw=Zeroizing::new(crate::protected_config::read_owner_only(&p.credential_file,8192)?);
    let c:Credential=serde_json::from_slice(&raw)?;
    if c.username.is_empty()||c.username.len()>128||!c.username.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'@'|b'.'|b'-'|b'_'|b'+'))||
       c.password.is_empty()||c.password.len()>512||!c.password.bytes().all(|b|(32..=126).contains(&b)){
        return Err("Invalid private FTPS credential".into())
    }
    #[derive(serde::Serialize)]
    struct Request<'a>{host:&'a str,port:u16,directory:&'a str,prefix:&'a str,username:&'a str,password:&'a str,bytes:u64,sha256:&'a str,rate:Option<u64>}
    let request=Zeroizing::new(serde_json::to_vec(&Request{host,port,directory,prefix,username:&c.username,password:&c.password,bytes,sha256:&sha,rate})?);
    let mut child=Command::new("/usr/bin/python3").args(["-I","-c",UNIQUE_HELPER])
        .env_remove("SSL_CERT_FILE").env_remove("SSL_CERT_DIR").env_remove("SSLKEYLOGFILE")
        .env_remove("LD_PRELOAD").env_remove("LD_LIBRARY_PATH").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
    let sent=(||->Result<()>{
        let mut pipe=child.stdin.take().ok_or("Missing FTPS helper pipe")?;
        pipe.write_all(&request)?;pipe.write_all(b"\n")?;pipe.write_all(data.as_slice())?;Ok(())
    })();
    if sent.is_err(){let _=child.kill();let _=child.wait();sent?;}
    let mut response=Vec::new();
    let received=child.stdout.take().ok_or("Missing FTPS receipt")?.take(4097).read_to_end(&mut response);
    if received.is_err()||response.len()>4096{let _=child.kill();}
    let status=child.wait()?;received?;
    if !status.success()||response.len()>4096{return Err("FTPS STOU unique write refused or unconfirmed; never retry blindly".into())}
    let receipt:Value=serde_json::from_slice(&response)?;
    let name=receipt["name"].as_str().filter(|n|path_part(n)&&n.starts_with(prefix)&&*n!=prefix).ok_or("Invalid unique filename")?;
    if receipt["bytes"].as_u64()!=Some(bytes)||receipt["sha256"].as_str()!=Some(sha.as_str()){return Err("FTPS readback receipt mismatch".into())}
    let actual=format!("{}/{}",directory.trim_end_matches('/'),name);
    Ok(json!({"plugin":"ftp-ftps","direction":if restore{"r-out"}else{"b-out"},"remote_path":actual,"requested_prefix":prefix,
        "server_assigned_unique_name":true,"bytes":bytes,"sha256":sha,"encrypted":!restore,"create_only":true,
        "independent_readback":true,"stage":"preview"}))
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn ftps_scope(){
        let mut p=Profile{url:"ftp://localhost:2121/source.bin".into(),mode:"explicit".into(),credential_file:std::env::temp_dir().join("credential")};
        assert!(p.check().is_ok());
        for u in ["ftp://u:p@localhost/a","ftp://localhost/a?token=x","ftp://localhost/../a","ftp://localhost/%2Fa","http://localhost/a"]{
            p.url=u.into();assert!(p.check().is_err(),"{u}");
        }
        p.url="ftps://localhost:990/source.bin".into();assert!(p.check().is_err());p.mode="implicit".into();assert!(p.check().is_ok());
    }
}
