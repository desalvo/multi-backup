//! Signed HDFS read roles and isolated native write candidates.
//! Broker still denies write roles until exact signed qualification.
use multi_backup_core::dynamic_task::{MAX_REQUEST,encode_receipt};
use serde_json::Value;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[cfg(target_os="linux")]
#[path="../../database-snapshot-common/linux.rs"]mod common;
#[cfg(target_os="linux")]
mod write;
#[cfg(target_os="linux")]
mod linux{
    use super::*;
    use crate::common as c;
    use multi_backup_core::{cloud_drive,https_object,protected_config,plugin_diagnostics::{self as diag,Phase}};
    use serde::Deserialize;
    use serde_json::json;
    use sha2::{Digest,Sha256};
    use std::{fs::{self,File},io::Cursor,path::{Path,PathBuf},process::{Command,Stdio}};
    use zeroize::Zeroizing;
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Profile{
        provider:String,access:String,namenode:String,port:u16,realm:String,kdc:String,
        principal:String,cache:PathBuf,cache_sha256:String,ram_stage:PathBuf,
        #[serde(default)]service_host:Option<String>
    }
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Request{profile:PathBuf,remote:String,bytes:u64,sha256:String,destination:PathBuf,
        recipient:Option<String>,identity:Option<PathBuf>}
    fn fqdn(v:&str)->bool{
        v.len()<=253&&v.contains('.')&&v.split('.').all(|s|!s.is_empty()&&s.len()<=63&&
            s.as_bytes()[0].is_ascii_alphanumeric()&&s.as_bytes()[s.len()-1].is_ascii_alphanumeric()&&
            s.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||b==b'-'))
    }
    fn realm(v:&str)->bool{v.len()<=253&&v.contains('.')&&v.split('.').all(|s|!s.is_empty()&&s.len()<=63&&
        s.bytes().all(|b|b.is_ascii_uppercase()||b.is_ascii_digit()||b==b'-'))}
    fn account(v:&str)->bool{!v.is_empty()&&v.len()<=64&&v.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'_'|b'-'|b'.'))}
    fn valid_profile(p:&Profile,role:u32)->Result<()>{
        if p.provider!="hdfs"||p.access!=(match role{1=>"backup-read",3=>"recovery-read",_=>return Err("HDFS read roles only".into())})||
            !fqdn(&p.namenode)||!fqdn(&p.kdc)||p.port==0||!realm(&p.realm)||
            !p.principal.split_once('@').is_some_and(|(user,r)|account(user)&&r==p.realm){
            return Err("Explicit HDFS NameNode, realm, KDC and role identity required".into());
        }
        // A loopback-only integration fixture uses hdfs/localhost as its
        // real Kerberos SPN while the transport endpoint is 127.0.0.1.
        // No production endpoint may silently select a different SPN.
        if p.service_host.as_deref().is_some_and(|h|h!=p.namenode.as_str()&&!(p.namenode=="127.0.0.1"&&h=="localhost")){
            return Err("HDFS service host differs from pinned NameNode".into());
        }
        cloud_drive::backup_digest(&p.cache_sha256)?;Ok(())
    }
    fn valid_request(r:&Request,role:u32)->Result<()>{
        let path=r.remote.strip_prefix("hdfs:").ok_or("Exact hdfs: remote required")?;
        if path.is_empty()||path.len()>768||path.split('/').any(|s|s.is_empty()||s=="."||s==".."||
            !s.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'.'|b'_'|b'-')))||
            r.bytes==0||r.bytes>if role==1{8*1024*1024}else{16*1024*1024}{
            return Err("Unsafe or oversized HDFS object".into());
        }
        cloud_drive::backup_digest(&r.sha256)?;
        match role{
            1 if r.recipient.is_some()&&r.identity.is_none()=>Ok(()),
            3 if r.recipient.is_none()&&r.identity.is_some()&&path.ends_with(".age")=>Ok(()),
            _=>Err("HDFS read role/credential mismatch".into())
        }
    }
    fn run_read(p:&Profile,cache:&[u8],r:&Request,sha:&str)->Result<Zeroizing<Vec<u8>>>{
        let proof=c::ram_proof(&p.ram_stage)?;
        let stage=tempfile::Builder::new().prefix("mb-hdfs-").tempdir_in(&p.ram_stage)?;
        let ticket=stage.path().join("ccache");let krb=stage.path().join("krb5.conf");let cfg=stage.path().join("rclone.conf");
        c::write_new(&ticket,cache)?;
        // Generate rather than load arbitrary INI options, realms or includes.
        c::write_new(&krb,format!("[libdefaults]\n default_realm = {}\n dns_lookup_kdc = false\n dns_lookup_realm = false\n rdns = false\n forwardable = false\n[realms]\n {} = {{\n kdc = {}\n }}\n",p.realm,p.realm,p.kdc).as_bytes())?;
        c::write_new(&cfg,format!("[hdfs]\ntype = hdfs\nnamenode = {}:{}\nservice_principal_name = hdfs/{}\ndata_transfer_protection = privacy\n",p.namenode,p.port,p.service_host.as_deref().unwrap_or(&p.namenode)).as_bytes())?;
        let cache_name=format!("FILE:{}",ticket.display());
        let mut list=Command::new("/usr/bin/klist");list.env_clear().env("LC_ALL","C").env("KRB5_CONFIG",&krb)
            .arg("-c").arg(&cache_name);
        let info=Zeroizing::new(c::run(list)?);
        let principal=std::str::from_utf8(&info)?.lines().filter_map(|s|s.strip_prefix("Default principal: ")).collect::<Vec<_>>();
        if principal.as_slice()!=[p.principal.as_str()]{return Err("Kerberos cache principal mismatch".into());}
        let mut valid=Command::new("/usr/bin/klist");valid.env_clear().env("LC_ALL","C").env("KRB5_CONFIG",&krb)
            .arg("-s").arg("-c").arg(&cache_name);
        c::run(valid)?;
        let mut child=Command::new("/usr/bin/rclone").env_clear().env("LC_ALL","C").env("PATH","/usr/bin:/bin")
            .env("HOME",stage.path()).env("KRB5_CONFIG",&krb).env("KRB5CCNAME",&cache_name)
            .arg("--config").arg(&cfg).args(["--contimeout","10s","--timeout","30s","--retries","1","--low-level-retries","1","cat",&r.remote])
            .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
        let mut data=Zeroizing::new(Vec::with_capacity(r.bytes as usize));
        let result=match child.stdout.take(){Some(out)=>https_object::pinned_copy(out,&mut *data,r.bytes,sha),
            None=>Err("Missing HDFS read stream".into())};
        if result.is_err(){let _=child.kill();}
        let status=child.wait()?;result?;
        if !status.success()||c::ram_proof(&p.ram_stage)?!=proof{return Err("HDFS read or private RAM stage failed".into());}
        Ok(data)
    }
    pub fn run(role:u32,body:&[u8])->Result<Value>{
        let r:Request=serde_json::from_slice(body)?;valid_request(&r,role)?;
        let dir=c::parent(&r.destination)?;c::absent(&r.destination)?;cloud_drive::private_new_target(&r.destination)?;
        let p:Profile=c::profile(&r.profile)?;valid_profile(&p,role)?;
        if p.cache==r.profile||p.cache==r.destination||r.profile==r.destination||
            r.identity.as_ref().is_some_and(|i|i==&p.cache||i==&r.profile||i==&r.destination){
            return Err("Distinct role-specific protected HDFS inputs required".into());
        }
        c::parent(&p.cache)?;let cache=Zeroizing::new(protected_config::read_owner_only(&p.cache,1024*1024)?);
        if hex::encode(Sha256::digest(cache.as_slice()))!=cloud_drive::backup_digest(&p.cache_sha256)?{
            return Err("Pinned Kerberos cache digest mismatch".into());
        }
        if let Some(i)=r.identity.as_deref(){c::parent(i)?;let _key=Zeroizing::new(protected_config::read_owner_only(i,65536)?);}
        let sha=cloud_drive::backup_digest(&r.sha256)?;
        let data=diag::observe(Phase::Transfer,Some("hdfs"),||run_read(&p,&cache,&r,&sha))?;
        let second=diag::observe(Phase::Verify,Some("hdfs"),||run_read(&p,&cache,&r,&sha))?;
        if data.as_slice()!=second.as_slice(){return Err("Independent HDFS read differs".into());}drop(second);
        let stage=tempfile::tempdir_in(dir)?;let sealed=stage.path().join("sealed.age");
        let (cipher_bytes,cipher_sha)=if role==1{
            https_object::encrypt_reader(Cursor::new(data.as_slice()),r.bytes,&sha,r.recipient.as_deref().ok_or("Missing recipient")?,&sealed)?
        }else{
            https_object::recover_reader(Cursor::new(data.as_slice()),r.bytes,&sha,r.identity.as_deref().ok_or("Missing identity")?,&sealed)?;
            (r.bytes,sha)
        };
        File::open(&sealed)?.sync_all()?;fs::hard_link(&sealed,&r.destination)?;File::open(dir)?.sync_all()?;
        Ok(json!({"plugin":"hdfs","direction":if role==1{"b-in"}else{"r-in"},"ciphertext_bytes":cipher_bytes,
            "ciphertext_sha256":cipher_sha,"encrypted":true,"age_authenticated":role==3,"independent_readback":true,
            "kerberos_privacy_required":true,"remote_modified":false,"create_only_local":true}))
    }
    #[cfg(test)]mod tests{
        use super::*;
        #[test]fn strict_role_and_kerberos_identity(){
            let mut p:Profile=serde_json::from_value(json!({"provider":"hdfs","access":"backup-read",
              "namenode":"nn.example.invalid","port":8020,"realm":"EXAMPLE.INVALID","kdc":"kdc.example.invalid",
              "principal":"backup@EXAMPLE.INVALID","cache":"/private/cache","cache_sha256":"a".repeat(64),"ram_stage":"/private/ram"})).unwrap();
            assert!(valid_profile(&p,1).is_ok());assert!(valid_profile(&p,3).is_err());
            p.service_host=Some("localhost".into());assert!(valid_profile(&p,1).is_err());
            p.namenode="127.0.0.1".into();assert!(valid_profile(&p,1).is_ok());
            p.namenode="nn.example.invalid".into();p.service_host=None;
            p.namenode="nn.example.invalid\nusername=root".into();assert!(valid_profile(&p,1).is_err());
            p.namenode="nn.example.invalid".into();p.principal="backup@OTHER.INVALID".into();assert!(valid_profile(&p,1).is_err());
            let mut r:Request=serde_json::from_value(json!({"profile":"/x/p","remote":"hdfs:folder/a.age","bytes":3,
                "sha256":"a".repeat(64),"destination":"/x/new.age","recipient":"age1example"})).unwrap();
            assert!(valid_request(&r,1).is_ok());assert!(valid_request(&r,2).is_err());
            r.remote="hdfs:../a.age".into();assert!(valid_request(&r,1).is_err());
        }
    }
}
fn execute(role:u32,body:&[u8])->Result<Value>{
    #[cfg(target_os="linux")]{match role{1|3=>linux::run(role,body),2|4=>write::run(role,body),_=>Err("Unsupported HDFS role".into())}}
    #[cfg(not(target_os="linux"))]{let _=body;Err("Signed HDFS candidate requires Linux".into())}
}
#[no_mangle]pub extern "C" fn multi_backup_plugin_abi()->u32{1}
#[no_mangle]pub extern "C" fn multi_backup_plugin_probe()->i32{0}
/// # Safety
/// Caller owns valid disjoint request and receipt buffers.
#[no_mangle]pub unsafe extern "C" fn multi_backup_plugin_execute_v2(role:u32,ptr:*const u8,len:usize,out:*mut u8,cap:usize,out_len:*mut usize)->i32{
    if ptr.is_null()||len==0||len>MAX_REQUEST{return 2;}
    let body=unsafe{std::slice::from_raw_parts(ptr,len)};
    match std::panic::catch_unwind(||execute(role,body)){
        Ok(Ok(value))=>unsafe{encode_receipt(&value,out,cap,out_len)},_=>3
    }
}
#[cfg(test)]mod tests{#[test]fn reject_empty_and_unsupported_roles(){for role in 0..=5{assert!(super::execute(role,b"{}").is_err());}}}
