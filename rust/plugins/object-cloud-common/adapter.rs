//! Native bounded Azure Blob and Google Cloud Storage object transport.
//! Conditional create only, exact object identity and independent readback.
//! A provider field test is required before any production qualification.
use crate::{cloud_drive::{backup_digest,private_new_target,private_cipher,create_private_cipher,auth_age,decrypt_pinned_raw},
    https_object::{encrypt_reader,recover_reader,pinned_copy},execution_policy::{ExecutionLimits,ThrottledReader}};
use serde::Deserialize;
use serde_json::{json,Value};
use sha2::{Digest,Sha256};
use std::{io::{Read,Write,Cursor},path::{Path,PathBuf},time::Duration};
use zeroize::Zeroizing;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
const PLAIN:u64=8*1024*1024;const CIPHER:u64=16*1024*1024;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile{
    pub provider:String,pub account:String,pub bucket:String,pub credential_file:PathBuf,
    #[serde(default)]pub azure_emulator_origin:Option<String>,
}
fn component(s:&str)->bool{
    !s.is_empty()&&s.len()<=128&&!s.contains("..")&&s.as_bytes()[0].is_ascii_alphanumeric()&&
    s.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'-'|b'_'|b'.'))
}
fn key(s:&str)->bool{
    !s.is_empty()&&s.len()<=512&&s.split('/').all(component)
}
fn etag(s:&str)->bool{
    s.len()>=3&&s.len()<=256&&s.starts_with('"')&&s.ends_with('"')&&
        s[1..s.len()-1].bytes().all(|b|b!=b'"'&&b.is_ascii_graphic())
}
fn generation(s:&str)->bool{s.len()<=20&&s.parse::<u64>().is_ok_and(|n|n>0)}
fn encode(s:&str)->String{
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect::<String>().replace('+',"%20")
}
impl Profile{
    pub fn load(path:&Path)->Result<Self>{
        let raw=Zeroizing::new(crate::protected_config::read_owner_only(path,16384)?);
        let p:Self=serde_json::from_slice(&raw)?;p.check()?;Ok(p)
    }
    fn check(&self)->Result<()>{
        if !matches!(self.provider.as_str(),"azure-blob"|"gcs")||!component(&self.account)||!component(&self.bucket)||
            !self.credential_file.is_absolute(){return Err("Explicit provider/account/bucket/private credential required".into())}
        if self.provider=="azure-blob"{
            if !(3..=24).contains(&self.account.len())||!self.account.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()){
                return Err("Invalid Azure storage account".into())
            }
            if let Some(origin)=&self.azure_emulator_origin{
                let u=url::Url::parse(origin).map_err(|_|"Invalid Azure emulator origin")?;
                if u.scheme()!="https"||!matches!(u.host_str(),Some("localhost"|"127.0.0.1"))||
                    u.port().is_none()||u.path()!="/"||!u.username().is_empty()||u.password().is_some()||
                    u.query().is_some()||u.fragment().is_some(){
                    return Err("Azure emulator only allows explicit loopback HTTPS origin".into())
                }
            }
        }else if self.azure_emulator_origin.is_some(){return Err("No GCS custom endpoint accepted".into())}
        Ok(())
    }
    fn azure_url(&self,k:&str)->String{
        let prefix=match &self.azure_emulator_origin{
            Some(origin)=>format!("{}/{}",origin.trim_end_matches('/'),self.account),
            None=>format!("https://{}.blob.core.windows.net",self.account)
        };
        format!("{prefix}/{}/{}",self.bucket,k)
    }
    fn confirm(&self,k:&str)->String{
        format!("NEW-OBJECT:{}:{}:{}:{}",self.provider,self.account,self.bucket,k)
    }
}
struct Client{p:Profile,agent:ureq::Agent,credential:Zeroizing<String>}
impl Client{
    fn connect(p:Profile)->Result<Self>{
        p.check()?;
        let raw=Zeroizing::new(crate::protected_config::read_owner_only(&p.credential_file,16384)?);
        let v=std::str::from_utf8(&raw)?.trim();
        if v.is_empty()||!v.bytes().all(|b|b.is_ascii_graphic()){return Err("Invalid private object credential".into())}
        if p.provider=="azure-blob"{
            // SAS must be HTTPS-only, scoped service/user-delegation SAS. No
            // account-wide key, arbitrary query parameter or redirect.
            let fields:Vec<_>=url::form_urlencoded::parse(v.as_bytes()).collect();
            let mut keys=std::collections::BTreeSet::new();
            if fields.iter().any(|(k,_)|!keys.insert(k.to_string())||!matches!(k.as_ref(),
                "sv"|"st"|"se"|"sr"|"sp"|"spr"|"sig"|"sip"|"skoid"|"sktid"|"skt"|"ske"|"sks"|"skv"|"saoid"|"suoid"|"scid"|"ses"))||
                !fields.iter().any(|(k,v)|k=="spr"&&v=="https")||
                !fields.iter().any(|(k,v)|k=="sr"&&matches!(v.as_ref(),"b"|"c"))||
                !fields.iter().any(|(k,v)|k=="sig"&&!v.is_empty())||
                !fields.iter().any(|(k,v)|k=="sp"&&!v.is_empty()&&v.bytes().all(|b|matches!(b,b'r'|b'c'|b'w'|b'l'))){
                return Err("Azure requires HTTPS-only scoped SAS without delete permissions".into())
            }
        }
        let agent=crate::http_tls::agent_builder().redirects(0).timeout_connect(Duration::from_secs(20))
            .timeout_read(Duration::from_secs(180)).timeout_write(Duration::from_secs(180)).build();
        Ok(Self{p,agent,credential:Zeroizing::new(v.to_string())})
    }
    fn azure(&self,method:&str,k:&str)->ureq::Request{
        let u=Zeroizing::new(format!("{}?{}",self.p.azure_url(k),self.credential.as_str()));
        self.agent.request(method,u.as_str()).set("x-ms-version","2021-12-02")
    }
    fn gcs(&self,method:&str,path:&str)->ureq::Request{
        let auth=Zeroizing::new(format!("Bearer {}",self.credential.as_str()));
        self.agent.request(method,&format!("https://storage.googleapis.com{path}"))
            .set("Authorization",auth.as_str()).set("x-goog-user-project",&self.p.account)
    }
    fn get(&self,k:&str,version:&str,bytes:u64)->Result<ureq::Response>{
        if !key(k){return Err("Unsafe object name".into())}
        let r=if self.p.provider=="azure-blob"{
            if !etag(version){return Err("Azure requires exact strong ETag".into())}
            self.azure("GET",k).set("If-Match",version).set("Accept-Encoding","identity").call()
        }else{
            if !generation(version){return Err("GCS requires exact object generation".into())}
            self.gcs("GET",&format!("/storage/v1/b/{}/o/{}?alt=media&generation={version}&ifGenerationMatch={version}",self.p.bucket,encode(k)))
                .set("Accept-Encoding","identity").call()
        }.map_err(|_|"Pinned object GET refused; no redirect/retry")?;
        if r.status()!=200||r.header("Content-Range").is_some()||
            r.header("Content-Encoding").is_some_and(|s|!s.eq_ignore_ascii_case("identity"))||
            r.header("Content-Length").is_some_and(|s|s.parse::<u64>().ok()!=Some(bytes))||
            (self.p.provider=="azure-blob"&&(r.header("ETag")!=Some(version)||r.header("x-ms-blob-type")!=Some("BlockBlob"))){
            return Err("Provider response is not the complete pinned object".into())
        }
        Ok(r)
    }
    fn put(&self,k:&str,data:&[u8],sha:&str,limits:&ExecutionLimits)->Result<String>{
        let bytes=data.len() as u64;
        let version=if self.p.provider=="azure-blob"{
            let r=self.azure("PUT",k).set("If-None-Match","*").set("x-ms-blob-type","BlockBlob")
                .set("Content-Type","application/octet-stream").set("Content-Length",&bytes.to_string())
                .send(ThrottledReader::new(Cursor::new(data),limits.clone())?);
            let r=match r{
                Ok(r) if r.status()==201=>r,
                Err(ureq::Error::Status(409|412,_))=>return Err("Azure object exists; no overwrite".into()),
                _=>return Err("Azure create not confirmed; inspect target before retry".into())
            };
            r.header("ETag").filter(|v|etag(v)).ok_or("Missing created Azure ETag")?.to_owned()
        }else{
            let r=self.gcs("POST",&format!("/upload/storage/v1/b/{}/o?uploadType=media&name={}&ifGenerationMatch=0",self.p.bucket,encode(k)))
                .set("Content-Type","application/octet-stream").set("Content-Length",&bytes.to_string())
                .send(ThrottledReader::new(Cursor::new(data),limits.clone())?);
            let r=match r{
                Ok(r) if matches!(r.status(),200|201)=>r,
                Err(ureq::Error::Status(409|412,_))=>return Err("GCS object exists; no overwrite".into()),
                _=>return Err("GCS create not confirmed; inspect target before retry".into())
            };
            let mut raw=Vec::new();r.into_reader().take(1_048_577).read_to_end(&mut raw)?;
            if raw.len()>1_048_576{return Err("GCS metadata exceeds bound".into())}
            let v:Value=serde_json::from_slice(&raw)?;
            if v["bucket"].as_str()!=Some(self.p.bucket.as_str())||v["name"].as_str()!=Some(k)||
                v["size"].as_str().and_then(|s|s.parse::<u64>().ok())!=Some(bytes){
                return Err("GCS created identity differs".into())
            }
            v["generation"].as_str().filter(|v|generation(v)).ok_or("Missing GCS generation")?.to_owned()
        };
        let r=self.get(k,&version,bytes)?;
        pinned_copy(ThrottledReader::new(r.into_reader(),limits.clone())?,std::io::sink(),bytes,sha)?;
        Ok(version)
    }
}
fn limits(rate:Option<u64>)->Result<ExecutionLimits>{
    let l=ExecutionLimits{max_transfer_bytes_per_sec:rate,..Default::default()};l.check_host()?;Ok(l)
}
pub fn backup(p:Profile,k:&str,version:&str,bytes:u64,sha:&str,recipient:&str,dest:&Path,rate:Option<u64>)->Result<Value>{
    if bytes==0||bytes>PLAIN{return Err("Native object B-In scope is 1..8 MiB".into())}
    let sha=backup_digest(sha)?;private_new_target(dest)?;
    let c=Client::connect(p)?;let l=limits(rate)?;
    let (cipher_bytes,cipher_sha)=encrypt_reader(ThrottledReader::new(c.get(k,version,bytes)?.into_reader(),l)?,bytes,&sha,recipient,dest)?;
    Ok(json!({"plugin":c.p.provider,"direction":"b-in","object":k,"source_version":version,"source_sha256":sha,
        "source_bytes":bytes,"ciphertext_bytes":cipher_bytes,"ciphertext_sha256":cipher_sha,"encrypted":true,"stage":"preview"}))
}
pub fn recover(p:Profile,k:&str,version:&str,bytes:u64,sha:&str,identity:&Path,dest:&Path,rate:Option<u64>)->Result<Value>{
    if bytes==0||bytes>CIPHER{return Err("Native object R-In scope is 1..16 MiB ciphertext".into())}
    let sha=backup_digest(sha)?;private_new_target(dest)?;
    let c=Client::connect(p)?;let l=limits(rate)?;
    recover_reader(ThrottledReader::new(c.get(k,version,bytes)?.into_reader(),l)?,bytes,&sha,identity,dest)?;
    Ok(json!({"plugin":c.p.provider,"direction":"r-in","object":k,"version":version,"ciphertext_sha256":sha,"ciphertext_bytes":bytes,
        "age_authenticated":true,"create_only":true,"stage":"preview"}))
}
pub fn upload(p:Profile,k:&str,archive:&Path,identity:&Path,bytes:u64,sha:&str,confirm:&str,rate:Option<u64>)->Result<Value>{
    if !key(k)||!k.starts_with("archive/")||!k.ends_with(".age")||confirm!=p.confirm(k)||bytes==0||bytes>CIPHER{
        return Err("Exact new archive/*.age object confirmation required".into())
    }
    let sha=backup_digest(sha)?;
    let mut data=Zeroizing::new(Vec::with_capacity(bytes as usize));
    pinned_copy(private_cipher(archive)?,&mut *data,bytes,&sha)?;
    let tmp=tempfile::tempdir()?;let file=tmp.path().join("verified.age");
    let mut f=create_private_cipher(&file)?;f.write_all(data.as_slice())?;f.sync_all()?;drop(f);
    auth_age(&file,identity)?;
    let c=Client::connect(p)?;let l=limits(rate)?;
    let version=c.put(k,data.as_slice(),&sha,&l)?;
    Ok(json!({"plugin":c.p.provider,"direction":"b-out","object":k,"version":version,"ciphertext_bytes":bytes,
        "ciphertext_sha256":sha,"encrypted":true,"create_only":true,"independent_readback":true,"stage":"preview"}))
}
pub fn restore(p:Profile,k:&str,archive:&Path,identity:&Path,bytes:u64,sha:&str,confirm:&str,rate:Option<u64>)->Result<Value>{
    if !key(k)||!k.starts_with("restored/")||confirm!=p.confirm(k)||bytes==0||bytes>PLAIN{
        return Err("Exact new restored/ object confirmation required".into())
    }
    let sha=backup_digest(sha)?;
    let data=decrypt_pinned_raw(archive,identity,bytes,&sha)?;
    let c=Client::connect(p)?;let l=limits(rate)?;
    let version=c.put(k,data.as_slice(),&sha,&l)?;
    Ok(json!({"plugin":c.p.provider,"direction":"r-out","object":k,"version":version,"bytes":bytes,
        "sha256":sha,"create_only":true,"independent_readback":true,"plaintext_spool":false,"stage":"preview"}))
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn object_profile_boundaries(){
        assert!(key("archive/a.age"));assert!(!key("../a"));assert!(!key("a?sig=x"));assert!(!key("a%2fb"));
        assert!(etag("\"abc\""));assert!(!etag("W/\"abc\""));assert!(generation("123"));assert!(!generation("0"));
        let mut p=Profile{provider:"azure-blob".into(),account:"devstoreaccount1".into(),bucket:"test".into(),
            credential_file:std::env::temp_dir().join("sas"),azure_emulator_origin:Some("https://127.0.0.1:10000".into())};
        assert!(p.check().is_ok());p.azure_emulator_origin=Some("https://example.org:10000".into());assert!(p.check().is_err());
    }
}
