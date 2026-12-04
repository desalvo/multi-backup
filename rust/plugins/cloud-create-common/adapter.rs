//! Shared bounded exact-object orchestration; provider API stays in its module.
//! No fallback, deletion, redirects, or automatic retry after uncertain upload.
use serde_json::Value;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[cfg(target_os="linux")]
#[path="../database-snapshot-common/linux.rs"]mod common;
#[cfg(target_os="linux")]
pub(crate) mod linux{
    use super::*;
    use crate::adapter::common as c;
    use multi_backup_core::{cloud_drive,https_object,protected_config,plugin_diagnostics::{self as diag,Phase}};
    use serde::Deserialize;
    use serde_json::json;
    use std::{fs::{self,File},io::{Cursor,Read,Write},path::{Path,PathBuf},time::Duration};
    use zeroize::Zeroizing;
    use rand::RngCore;
    pub(crate) const MAX_META:u64=1024*1024;
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Profile{provider:String,access:String,config:PathBuf,token_file:PathBuf}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    pub(crate) struct Request{profile:PathBuf,pub(crate) name:String,pub(crate) id:Option<String>,
        pub(crate) version:Option<String>,pub(crate) bytes:u64,pub(crate) sha256:String,
        destination:Option<PathBuf>,archive:Option<PathBuf>,identity:Option<PathBuf>,
        recipient:Option<String>,pub(crate) confirm:Option<String>}
    #[derive(Clone,Debug,PartialEq,Eq)]
    pub(crate) struct Object{pub(crate) id:String,pub(crate) version:String,pub(crate) name:String,pub(crate) bytes:u64}
    pub(crate) trait Provider:Sized{
        fn connect(config:&[u8],token:&str,write:bool)->Result<Self>;
        fn confirmation(&self,name:&str)->String;
        fn lookup(&self,name:&str,id:Option<&str>)->Result<Option<Object>>;
        fn download(&self,o:&Object)->Result<ureq::Response>;
        fn create(&self,name:&str,data:&[u8])->Result<Object>;
    }
    pub(crate) fn agent()->ureq::Agent{
        multi_backup_core::http_tls::agent_builder().timeout_connect(Duration::from_secs(15))
            .timeout_read(Duration::from_secs(40)).timeout_write(Duration::from_secs(40)).redirects(0).build()
    }
    pub(crate) fn json_response(r:ureq::Response)->Result<Value>{
        if r.status()!=200&&r.status()!=201{return Err("Unexpected provider API response status".into());}
        let mut raw=Zeroizing::new(Vec::new());
        r.into_reader().take(MAX_META+1).read_to_end(&mut *raw)?;
        if raw.len() as u64>MAX_META{return Err("Provider response exceeds metadata limit".into());}
        Ok(serde_json::from_slice(&raw)?)
    }
    pub(crate) fn name_ok(s:&str)->bool{
        !s.is_empty()&&s.len()<=150&&!s.starts_with('.')&&!s.contains("..")&&
            s.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'.'|b'-'|b'_'))
    }
    pub(crate) fn opaque(s:&str)->bool{
        !s.is_empty()&&s.len()<=256&&s.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'-'|b'_'|b'.'))
    }
    pub(crate) fn number(s:&str)->Option<u64>{
        if s.is_empty()||s.len()>20||s.starts_with('0')||!s.bytes().all(|b|b.is_ascii_digit()){return None;}
        s.parse::<u64>().ok().filter(|v|*v>0)
    }
    fn valid(r:&Request,role:u32)->Result<()>{
        if !name_ok(&r.name)||r.bytes==0||r.bytes>if matches!(role,1|4){8*1024*1024}else{16*1024*1024}{
            return Err("Invalid exact bounded cloud object".into());}
        cloud_drive::backup_digest(&r.sha256)?;
        let read=r.id.as_deref().is_some_and(opaque)&&r.version.as_deref().is_some_and(opaque)&&r.destination.is_some()&&r.archive.is_none()&&r.confirm.is_none();
        let write=r.id.is_none()&&r.version.is_none()&&r.destination.is_none()&&r.archive.is_some()&&r.identity.is_some()&&r.recipient.is_none()&&r.confirm.is_some();
        let ok=match role{
            1=>read&&r.recipient.is_some()&&r.identity.is_none(),
            3=>read&&r.recipient.is_none()&&r.identity.is_some()&&r.name.ends_with(".age"),
            2=>write&&r.name.starts_with("archive-")&&r.name.ends_with(".age"),
            4=>write&&r.name.starts_with("restored-"),
            _=>false
        };
        if !ok{return Err("Invalid provider role or request shape".into());}
        let paths=[Some(&r.profile),r.archive.as_ref(),r.identity.as_ref(),r.destination.as_ref()];
        for (i,p) in paths.iter().enumerate(){if let Some(p)=p{
            if paths[..i].iter().flatten().any(|q|q==p){return Err("Protected task paths must be distinct".into());}
        }}
        Ok(())
    }
    fn secret(path:&Path,cap:usize)->Result<Zeroizing<Vec<u8>>>{
        c::parent(path)?;Ok(Zeroizing::new(protected_config::read_owner_only(path,cap as _)?))
    }
    pub(crate) fn multipart(fields:&[(&str,&str)],name:&str,data:&[u8])->Result<(String,Zeroizing<Vec<u8>>)>{
        if !name_ok(name){return Err("Invalid multipart filename".into());}
        let mut nonce=[0u8;24];rand::thread_rng().fill_bytes(&mut nonce);
        let boundary=format!("mb-{}",hex::encode(nonce));
        if data.windows(boundary.len()).any(|x|x==boundary.as_bytes()){return Err("Multipart collision".into());}
        let mut body=Zeroizing::new(Vec::new());
        for (key,value) in fields{
            if !name_ok(key)||value.chars().any(char::is_control)||value.contains(&boundary){return Err("Invalid multipart field".into());}
            body.extend_from_slice(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{key}\"\r\n\r\n{value}\r\n").as_bytes());
        }
        body.extend_from_slice(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\nContent-Type: application/octet-stream\r\n\r\n").as_bytes());
        body.extend_from_slice(data);body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
        Ok((format!("multipart/form-data; boundary={boundary}"),body))
    }
    fn exact<P:Provider>(p:&P,o:&Object,sha:&str,out:impl Write)->Result<()>{
        let r=p.download(o)?;
        if r.status()!=200||r.header("Content-Range").is_some()||
           r.header("Content-Encoding").is_some_and(|s|!s.eq_ignore_ascii_case("identity"))||
           r.header("Content-Length").is_some_and(|s|s.parse::<u64>().ok()!=Some(o.bytes)){
            return Err("Expected exact complete unencoded provider object".into());
        }
        https_object::pinned_copy(r.into_reader(),out,o.bytes,sha)?;
        if p.lookup(&o.name,Some(&o.id))?.as_ref()!=Some(o){return Err("Provider object changed during transfer".into());}
        Ok(())
    }
    pub(crate) fn run<P:Provider>(id:&str,role:u32,body:&[u8])->Result<Value>{
        let r:Request=serde_json::from_slice(body)?;valid(&r,role)?;
        let p:Profile=c::profile(&r.profile)?;
        let access=match role{1=>"backup-read",2=>"archive-write",3=>"recovery-read",4=>"restore-write",_=>return Err("Unknown role".into())};
        if p.provider!=id||p.access!=access||p.config==p.token_file||
           [&r.profile].into_iter().chain(r.destination.iter()).chain(r.archive.iter()).chain(r.identity.iter())
               .any(|x|x==&p.config||x==&p.token_file){
            return Err("Distinct role-specific config and token required".into());
        }
        let cfg=secret(&p.config,16384)?;let token=secret(&p.token_file,4096)?;
        let token=std::str::from_utf8(&token)?.trim_end_matches(['\r','\n']);
        if token.is_empty()||!token.bytes().all(|b|b.is_ascii_graphic()){return Err("Invalid private API token".into());}
        if let Some(key)=r.identity.as_deref(){let _key=secret(key,65536)?;}
        let sha=cloud_drive::backup_digest(&r.sha256)?;
        let write=matches!(role,2|4);
        // Validate local inputs before connecting to any remote service.
        if let Some(dest)=r.destination.as_deref(){c::parent(dest)?;c::absent(dest)?;cloud_drive::private_new_target(dest)?;}
        let data=if write{
            let archive=r.archive.as_deref().ok_or("Missing archive")?;let key=r.identity.as_deref().ok_or("Missing key")?;
            c::parent(archive)?;
            if archive.extension().and_then(|v|v.to_str())!=Some("age"){return Err("Expected encrypted age archive".into());}
            if role==4{Some(cloud_drive::decrypt_pinned_raw(archive,key,r.bytes,&sha)?)}else{
                let mut data=Zeroizing::new(Vec::with_capacity(r.bytes as usize));
                https_object::pinned_copy(cloud_drive::private_cipher(archive)?,&mut *data,r.bytes,&sha)?;
                let stage=tempfile::tempdir_in(c::parent(archive)?)?;let verified=stage.path().join("verified.age");
                let mut f=cloud_drive::create_private_cipher(&verified)?;f.write_all(&data)?;f.sync_all()?;drop(f);
                cloud_drive::auth_age(&verified,key)?;Some(data)
            }
        }else{None};
        let remote=diag::observe(Phase::Authorization,Some(id),||P::connect(&cfg,token,write))?;
        if !write{
            let o=remote.lookup(&r.name,r.id.as_deref())?.ok_or("Pinned object not found")?;
            if Some(o.id.as_str())!=r.id.as_deref()||Some(o.version.as_str())!=r.version.as_deref()||o.bytes!=r.bytes||o.name!=r.name{
                return Err("Pinned provider identity/version/size differs".into());
            }
            let mut data=Zeroizing::new(Vec::with_capacity(r.bytes as usize));
            diag::observe(Phase::Transfer,Some(id),||exact(&remote,&o,&sha,&mut *data))?;
            diag::observe(Phase::Verify,Some(id),||exact(&remote,&o,&sha,std::io::sink()))?;
            let dest=r.destination.as_deref().ok_or("Missing destination")?;
            let parent=c::parent(dest)?;let stage=tempfile::tempdir_in(parent)?;let sealed=stage.path().join("sealed.age");
            let (n,d)=if role==1{
                https_object::encrypt_reader(Cursor::new(data.as_slice()),r.bytes,&sha,r.recipient.as_deref().ok_or("Missing recipient")?,&sealed)?
            }else{
                https_object::recover_reader(Cursor::new(data.as_slice()),r.bytes,&sha,r.identity.as_deref().ok_or("Missing identity")?,&sealed)?;
                (r.bytes,sha)
            };
            File::open(&sealed)?.sync_all()?;fs::hard_link(&sealed,dest)?;File::open(parent)?.sync_all()?;
            Ok(json!({"plugin":id,"direction":if role==1{"b-in"}else{"r-in"},"ciphertext_bytes":n,"ciphertext_sha256":d,
                "encrypted":true,"age_authenticated":role==3,"independent_readback":true,"create_only_local":true}))
        }else{
            if r.confirm.as_deref()!=Some(remote.confirmation(&r.name).as_str())||remote.lookup(&r.name,None)?.is_some(){
                return Err("Exact new target confirmation and absent remote name required".into());}
            let o=diag::observe(Phase::RequestPut,Some(id),||remote.create(&r.name,data.as_ref().ok_or("Missing verified data")?))?;
            // If provider renames on collision, publication is NOT accepted.
            // No deletion or retry of uncertain data; reconcile manually.
            if o.name!=r.name||o.bytes!=r.bytes||!opaque(&o.id)||!opaque(&o.version){
                return Err("Unexpected created object identity; inspect remote target".into());
            }
            if remote.lookup(&r.name,Some(&o.id))?.as_ref()!=Some(&o){return Err("Created object metadata mismatch".into());}
            diag::observe(Phase::Verify,Some(id),||exact(&remote,&o,&sha,std::io::sink()))?;
            Ok(json!({"plugin":id,"direction":if role==2{"b-out"}else{"r-out"},"id":o.id,"version":o.version,
                "bytes":r.bytes,"sha256":sha,"encrypted":role==2,"create_only":true,"readback_verified":true}))
        }
    }
    #[cfg(test)]mod tests{
        use super::*;
        #[test]fn exact_names_and_multipart(){assert!(name_ok("archive-one.age"));assert!(!name_ok("../one"));assert!(!name_ok("x\r\ny"));
            let (_,body)=multipart(&[("replace","0")],"archive-one.age",b"fixture").unwrap();
            assert!(body.windows(7).any(|s|s==b"fixture"));assert!(multipart(&[("replace","0\r\n")],"a",b"f").is_err());}
        #[test]fn exact_numeric_id(){assert_eq!(number("123"),Some(123));for n in ["0","01","-1","1.2","18446744073709551616"]{assert!(number(n).is_none());}}
    }
}
pub fn execute(id:&str,role:u32,body:&[u8])->Result<Value>{
    #[cfg(target_os="linux")]{linux::run::<crate::provider::Client>(id,role,body)}
    #[cfg(not(target_os="linux"))]{let _=(id,role,body);Err("Signed cloud task requires Linux".into())}
}
