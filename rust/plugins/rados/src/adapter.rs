//! Native RADOS, using the system librados Python binding with an embedded
//! fixed helper. No shell, S3 gateway, unconditional object update or delete.
use crate::{cloud_drive::{backup_digest,private_new_target,private_cipher,create_private_cipher,auth_age,decrypt_pinned_raw},
    https_object::{encrypt_reader,recover_reader,pinned_copy}};
use serde::Deserialize;
use serde_json::{json,Value};
use std::{io::{Read,Write,Cursor},net::{Ipv4Addr,SocketAddrV4},path::{Path,PathBuf},process::{Command,Stdio}};
use zeroize::Zeroizing;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
const PLAIN:u64=8*1024*1024;const CIPHER:u64=16*1024*1024;
const HELPER:&str=include_str!("rados_object_helper.py");
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile{pub fsid:String,pub pool:String,pub pool_id:i64,pub namespace:String,pub client:String,pub monitors:Vec<String>,pub key_file:PathBuf}
fn part(s:&str)->bool{
    !s.is_empty()&&s.len()<=128&&!s.contains("..")&&s.as_bytes()[0].is_ascii_alphanumeric()&&
        s.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'-'|b'_'|b'.'))
}
fn key(s:&str)->bool{!s.is_empty()&&s.len()<=512&&s.split('/').all(part)}
fn uuid(s:&str)->bool{s.len()==36&&s.bytes().enumerate().all(|(i,b)|if matches!(i,8|13|18|23){b==b'-'}else{b.is_ascii_hexdigit()})}
fn monitor(s:&str)->bool{
    s.strip_prefix("v2:").and_then(|v|v.parse::<SocketAddrV4>().ok())
        .is_some_and(|a|a.port()>0&&*a.ip()!=Ipv4Addr::UNSPECIFIED&&!a.ip().is_multicast())
}
impl Profile{
    pub fn load(path:&Path)->Result<Self>{
        let raw=Zeroizing::new(crate::protected_config::read_owner_only(path,16384)?);
        let p:Self=serde_json::from_slice(&raw)?;p.check()?;Ok(p)
    }
    fn check(&self)->Result<()>{
        if !cfg!(target_os="linux")||!uuid(&self.fsid)||!part(&self.pool)||self.pool_id<0||
            !part(&self.namespace)||!self.client.strip_prefix("client.").is_some_and(part)||self.client=="client.admin"||
            self.monitors.is_empty()||self.monitors.len()>5||!self.monitors.iter().all(|s|monitor(s))||!self.key_file.is_absolute(){
            return Err("Linux exact FSID/pool ID/nonempty namespace/non-admin CephX client and explicit v2 IPv4 monitors required".into())
        }
        Ok(())
    }
    fn confirm(&self,n:&str)->String{format!("NEW-RADOS:{}:{}:{}:{}",self.fsid,self.pool_id,self.namespace,n)}
    fn operation(&self,object:&str,version:Option<u64>,bytes:u64,sha:&str,payload:Option<&[u8]>)->Result<(u64,Zeroizing<Vec<u8>>)>{
        self.check()?;
        if !key(object)||bytes==0||bytes>CIPHER||(version.is_some()==payload.is_some())||version==Some(0){
            return Err("Exact RADOS object version or atomic new-object operation required".into())
        }
        let raw=Zeroizing::new(crate::protected_config::read_owner_only(&self.key_file,1024)?);
        let secret=std::str::from_utf8(&raw)?.trim();
        if secret.is_empty()||secret.len()>512||!secret.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'+'|b'/'|b'=')){
            return Err("Expected private raw CephX key".into())
        }
        // Avoid retaining a serde_json::Value containing the private key.
        #[derive(serde::Serialize)]
        struct Request<'a>{
            fsid:&'a str,pool:&'a str,pool_id:i64,namespace:&'a str,client:&'a str,monitors:&'a [String],
            key:&'a str,object:&'a str,version:Option<u64>,bytes:u64,sha256:&'a str,operation:&'a str
        }
        let hdr=Zeroizing::new(serde_json::to_vec(&Request{fsid:&self.fsid,pool:&self.pool,pool_id:self.pool_id,
            namespace:&self.namespace,client:&self.client,monitors:&self.monitors,key:secret,object,version,bytes,
            sha256:sha,operation:if payload.is_some(){"create"}else{"read"}})?);
        let mut c=Command::new("/usr/bin/python3");
        c.args(["-I","-c",HELPER]).env_remove("CEPH_ARGS").env_remove("CEPH_CONF").env_remove("CEPH_KEYRING")
            .env_remove("CEPH_KEY").env_remove("LD_PRELOAD").env_remove("LD_LIBRARY_PATH")
            .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        let mut child=c.spawn()?;
        let sent=(||->Result<()>{
            let mut pipe=child.stdin.take().ok_or("Missing librados pipe")?;
            pipe.write_all(&hdr)?;pipe.write_all(b"\n")?;
            if let Some(data)=payload{pipe.write_all(data)?;}Ok(())
        })();
        if sent.is_err(){let _=child.kill();let _=child.wait();sent?;}
        let mut out=Zeroizing::new(Vec::new());
        let received=(||->Result<()>{
            let pipe=child.stdout.take().ok_or("Missing librados receipt")?;
            pipe.take(CIPHER+4097).read_to_end(&mut out)?;
            if out.len() as u64>CIPHER+4096{return Err("RADOS response exceeds bound".into())}
            Ok(())
        })();
        if received.is_err(){let _=child.kill();}
        let exit=child.wait()?;received?;
        if !exit.success(){return Err("RADOS operation refused or unconfirmed; never retry a write blindly".into())}
        let split=out.iter().position(|b|*b==b'\n').filter(|n|*n<=4096).ok_or("Missing RADOS receipt")?;
        let receipt:Value=serde_json::from_slice(&out[..split])?;
        let v=receipt["version"].as_u64().filter(|v|*v>0).ok_or("Missing object version")?;
        if receipt["bytes"].as_u64()!=Some(bytes)||receipt["sha256"].as_str()!=Some(sha)||version.is_some_and(|w|w!=v){
            return Err("RADOS pinned receipt mismatch".into())
        }
        let data=Zeroizing::new(out[split+1..].to_vec());
        if payload.is_some(){if !data.is_empty(){return Err("Unexpected write response body".into())}}
        else{pinned_copy(data.as_slice(),std::io::sink(),bytes,sha)?;}
        Ok((v,data))
    }
}
pub fn read(p:Profile,object:&str,version:u64,bytes:u64,sha:&str,dest:&Path,recipient:Option<&str>,identity:Option<&Path>,rate:Option<u64>)->Result<Value>{
    let importing=recipient.is_some();
    if importing==identity.is_some()||bytes==0||bytes>if importing{PLAIN}else{CIPHER}{return Err("Bounded single RADOS object role required".into())}
    // Transfer rate is intentionally not exposed as network QoS: librados
    // returns the complete bounded object in memory before age processing.
    if rate.is_some(){return Err("RADOS bounded atomic object transport has no network pacing yet".into())}
    let sha=backup_digest(sha)?;private_new_target(dest)?;
    let (version,data)=p.operation(object,Some(version),bytes,&sha,None)?;
    let reader=Cursor::new(data.as_slice());
    if let Some(recipient)=recipient{
        let (cipher_bytes,cipher_sha)=encrypt_reader(reader,bytes,&sha,recipient,dest)?;
        Ok(json!({"plugin":"rados","direction":"b-in","object":object,"version":version,"source_sha256":sha,
            "source_bytes":bytes,"ciphertext_bytes":cipher_bytes,"ciphertext_sha256":cipher_sha,"encrypted":true,"stage":"preview"}))
    }else{
        recover_reader(reader,bytes,&sha,identity.ok_or("Missing age identity")?,dest)?;
        Ok(json!({"plugin":"rados","direction":"r-in","object":object,"version":version,"ciphertext_sha256":sha,
            "ciphertext_bytes":bytes,"age_authenticated":true,"create_only":true,"stage":"preview"}))
    }
}
pub fn write(p:Profile,object:&str,archive:&Path,identity:&Path,bytes:u64,sha:&str,confirm:&str,restore:bool,rate:Option<u64>)->Result<Value>{
    if !key(object)||confirm!=p.confirm(object)||bytes==0||bytes>if restore{PLAIN}else{CIPHER}||
        (restore&&!object.starts_with("restored/"))||(!restore&&(!object.starts_with("archive/")||!object.ends_with(".age"))){
        return Err("Exact new RADOS object/pool/namespace confirmation required".into())
    }
    if rate.is_some(){return Err("RADOS bounded atomic object transport has no network pacing yet".into())}
    let sha=backup_digest(sha)?;
    let data=if restore{decrypt_pinned_raw(archive,identity,bytes,&sha)?}else{
        let mut data=Zeroizing::new(Vec::with_capacity(bytes as usize));
        pinned_copy(private_cipher(archive)?,&mut *data,bytes,&sha)?;
        let tmp=tempfile::tempdir()?;let path=tmp.path().join("verified.age");
        let mut f=create_private_cipher(&path)?;f.write_all(data.as_slice())?;f.sync_all()?;drop(f);auth_age(&path,identity)?;data
    };
    let (version,_)=p.operation(object,None,bytes,&sha,Some(data.as_slice()))?;
    Ok(json!({"plugin":"rados","direction":if restore{"r-out"}else{"b-out"},"object":object,"version":version,
        "bytes":bytes,"sha256":sha,"encrypted":!restore,"atomic_exclusive_create":true,"independent_readback":true,"stage":"preview"}))
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn rados_scope_guards(){
        assert!(monitor("v2:127.0.0.1:3300"));assert!(!monitor("v1:127.0.0.1:6789"));assert!(!monitor("v2:0.0.0.0:3300"));
        assert!(key("archive/x.age"));assert!(!key("../x"));assert!(!key("x?y"));
        assert!(uuid("01234567-89ab-cdef-0123-456789abcdef"));
    }
}
