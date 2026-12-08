//! Server-side fixed WORM broker. HTTP clients never supply paths or authority.
//! Local admin provisioning is trusted; same-host IAM separation is not certified.
use multi_backup_core::{dynamic_plugins,dynamic_task::Role,protected_config,s3_vault::{Config,Record}};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{json,Value};
use std::{fs,io::Write,path::{Path,PathBuf},time::Duration};
use std::os::unix::fs::{MetadataExt,PermissionsExt};
use zeroize::Zeroizing;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
const MODULE:&str="anti-ransomware-vault";

#[derive(Clone,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Provision{
    module_root:PathBuf,policy:PathBuf,host:PathBuf,module_digest:String,
    writer_profile:PathBuf,recovery_profile:PathBuf,receipt_dir:PathBuf,timeout_seconds:u64,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Profile{provider:String,access:String,config:PathBuf}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Inner{config:PathBuf,credential:PathBuf}
fn hex_id(id:&str,len:usize)->bool{
    id.len()==len&&id.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))
}
fn private_json<T:DeserializeOwned>(p:&Path)->Result<T>{
    if !p.is_absolute()||fs::canonicalize(p)?!=p{return Err("Canonical private WORM file required".into());}
    let bytes=Zeroizing::new(protected_config::read_owner_only(p,65536)?);
    Ok(serde_json::from_slice(&bytes)?)
}
fn distinct(a:&Path,b:&Path)->bool{!a.starts_with(b)&&!b.starts_with(a)}
fn exact_receipt(r:&Record,id:&str)->bool{
    r.schema==1&&hex_id(id,32)&&r.id==id&&hex_id(&r.sha256,64)&&r.bytes>0&&r.files>0&&
        r.manifest_version.as_deref().is_some_and(|v|!v.is_empty()&&v!="null")&&
        !r.archive_version.is_empty()&&r.archive_version!="null"
}
fn check_recovery(value:&Value,pin:&Record,restore:bool)->Result<()>{
    if value["plugin"]!=MODULE||value["direction"]!="r-in"||value["verified"]!=true||
       value["compliance_locked"]!=true||value["id"]!=pin.id||
       value["sha256"]!=pin.sha256||value["bytes"].as_u64()!=Some(pin.bytes)||
       (if restore{value["create_only"]!=true}else{value["plaintext_published"]!=false}){
        return Err("Signed WORM recovery receipt mismatch".into());
    }
    Ok(())
}
impl Provision{
    pub fn from_env(name:&str,legacy:&str)->Result<Option<Self>>{
        let Some(path)=std::env::var_os(name) else{
            if std::env::var_os(legacy).is_some(){return Err("Static WORM configuration retired; provision signed WORM runtime".into());}
            return Ok(None);
        };
        let p:Self=private_json(Path::new(&path))?;
        p.scope()?;
        Ok(Some(p))
    }
    fn receipt_directory(&self)->Result<()>{
        let m=fs::symlink_metadata(&self.receipt_dir)?;
        let owner=fs::metadata(&self.writer_profile)?.uid();
        if !self.receipt_dir.is_absolute()||fs::canonicalize(&self.receipt_dir)?!=self.receipt_dir||
           !m.is_dir()||m.uid()!=owner||m.permissions().mode()&0o077!=0{
            return Err("Independent owner-only WORM receipt directory required".into());
        }
        Ok(())
    }
    fn profile(&self,p:&Path,access:&str)->Result<(Config,PathBuf)>{
        let outer:Profile=private_json(p)?;
        if outer.provider!=MODULE||outer.access!=access||outer.config==p{return Err("Explicit WORM role required".into());}
        let inner:Inner=private_json(&outer.config)?;
        if inner.credential==inner.config||inner.credential==p||inner.credential==outer.config||
           !inner.credential.is_absolute()||fs::canonicalize(&inner.credential)?!=inner.credential{
            return Err("Independent WORM principal required".into());
        }
        let m=fs::symlink_metadata(&inner.credential)?;
        if !m.is_file()||m.nlink()!=1||m.uid()!=fs::metadata(p)?.uid()||m.permissions().mode()&0o077!=0{
            return Err("Private WORM principal file required".into());
        }
        let cfg:Config=private_json(&inner.config)?;
        cfg.validate()?;
        if cfg.allow_loopback_http_for_testing||!cfg.endpoint.starts_with("https://"){
            return Err("Trusted HTTPS WORM required".into());
        }
        Ok((cfg,inner.credential))
    }
    pub fn scope(&self)->Result<Config>{
        if !hex_id(&self.module_digest,64)||!(1..=1800).contains(&self.timeout_seconds)||
           ![&self.module_root,&self.policy,&self.host].iter().all(|p|p.is_absolute())||
           self.writer_profile==self.recovery_profile{
            return Err("Invalid signed WORM runtime provisioning".into());
        }
        self.receipt_directory()?;
        let (w,wkey)=self.profile(&self.writer_profile,"archive-write")?;
        let (r,rkey)=self.profile(&self.recovery_profile,"recovery-read")?;
        if wkey==rkey||serde_json::to_value(&w)?!=serde_json::to_value(&r)?{
            return Err("Separate writer/recovery files and matching WORM policy required".into());
        }
        Ok(w)
    }
    pub fn require_disjoint(&self,p:&Path)->Result<()>{
        let p=fs::canonicalize(p)?;
        if !distinct(&p,&self.receipt_dir){return Err("WORM receipts must be outside backup source or export tree".into());}
        Ok(())
    }
    fn task(&self,role:Role,request:Value)->Result<Value>{
        let body=serde_json::to_vec(&request)?;
        dynamic_plugins::execute_local_pinned(&self.module_root,&self.policy,MODULE,role,&self.host,&body,
            Duration::from_secs(self.timeout_seconds),&self.module_digest)
    }
    pub fn preflight(&self)->Result<()>{
        let c=self.scope()?;
        for (role,profile) in [(Role::BackupOutput,&self.writer_profile),(Role::RestoreInput,&self.recovery_profile)]{
            let v=self.task(role,json!({"operation":"worm-preflight-v1","profile":profile,
                "confirm":format!("PREFLIGHT-WORM:{}:{}:{}:{}",c.endpoint,c.bucket,c.prefix,role.as_str())}))?;
            if v["plugin"]!=MODULE||v["direction"]!=role.as_str()||v["versioning_enabled"]!=true||
               v["default_compliance_lock"]!=true||v["read_only"]!=true{
                return Err("Signed WORM preflight receipt invalid".into());
            }
        }
        Ok(())
    }
    fn receipt_path(&self,id:&str)->Result<PathBuf>{
        if !hex_id(id,32){return Err("Invalid WORM snapshot ID".into());}
        self.receipt_directory()?;
        Ok(self.receipt_dir.join(format!("{id}.json")))
    }
    fn save(&self,r:&Record)->Result<()>{
        if !exact_receipt(r,&r.id){return Err("Incomplete signed WORM receipt".into());}
        let path=self.receipt_path(&r.id)?;
        let mut f=tempfile::NamedTempFile::new_in(&self.receipt_dir)?;
        f.as_file().set_permissions(fs::Permissions::from_mode(0o600))?;
        serde_json::to_writer_pretty(&mut f,r)?;
        f.write_all(b"\n")?;
        f.as_file().sync_all()?;
        f.persist_noclobber(&path)?;
        fs::File::open(&self.receipt_dir)?.sync_all()?;
        Ok(())
    }
    fn pin(&self,id:&str)->Result<(PathBuf,Record)>{
        let path=self.receipt_path(id)?;
        let pin:Record=private_json(&path)?;
        if !exact_receipt(&pin,id){return Err("Independent WORM receipt invalid".into());}
        Ok((path,pin))
    }
    pub fn backup(&self,source:&Path,expected:&Config)->Result<Record>{
        let c=self.scope()?;
        if serde_json::to_value(&c)?!=serde_json::to_value(expected)?{
            return Err("WORM configuration changed; abort before backup".into());
        }
        self.require_disjoint(source)?;
        let v=self.task(Role::BackupOutput,json!({"profile":self.writer_profile,"source":source,
            "confirm":format!("NEW-WORM:{}:{}:{}",c.endpoint,c.bucket,c.prefix)}))?;
        if v["plugin"]!=MODULE||v["direction"]!="b-out"||v["compliance_locked"]!=true||
           v["writer_received_age_identity"]!=false||v["recovery_verified"]!=false{
            return Err("Invalid WORM writer receipt; reconcile remote objects".into());
        }
        let r:Record=serde_json::from_value(v["record"].clone())?;
        self.save(&r)?;
        Ok(r)
    }
    pub fn verify(&self,id:&str,identity:&Path)->Result<Record>{
        self.scope()?;
        let (receipt,pin)=self.pin(id)?;
        let version=pin.manifest_version.as_deref().ok_or("Missing immutable manifest pin")?;
        let v=self.task(Role::RestoreInput,json!({"operation":"worm-verify-v1","profile":self.recovery_profile,
            "receipt":receipt,"identity":identity,"confirm":format!("VERIFY-WORM:{id}:{version}")}))?;
        check_recovery(&v,&pin,false)?;
        Ok(pin)
    }
    pub fn restore(&self,id:&str,identity:&Path,destination:&Path)->Result<Record>{
        self.scope()?;
        self.require_disjoint(destination.parent().ok_or("New recovery directory required")?)?;
        let (receipt,pin)=self.pin(id)?;
        let v=self.task(Role::RestoreInput,json!({"profile":self.recovery_profile,"receipt":receipt,
            "identity":identity,"destination":destination,"confirm":format!("RECOVER-WORM:{id}:{}",destination.display())}))?;
        check_recovery(&v,&pin,true)?;
        Ok(pin)
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn ids_are_path_safe(){
        assert!(hex_id(&"a".repeat(32),32));
        for id in ["../escape","/absolute","ABC","", "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaG"]{
            assert!(!hex_id(id,32));
        }
    }
    #[test]fn receipt_must_match_exact_id_and_hash(){
        let id="a".repeat(32);
        let pin=Record{schema:1,id:id.clone(),archive_key:"x".into(),archive_version:"v1".into(),
            manifest_version:Some("m1".into()),sha256:"b".repeat(64),bytes:10,files:1,retain_until:"2030-01-01T00:00:00Z".into()};
        assert!(exact_receipt(&pin,&id));
        assert!(!exact_receipt(&pin,&"c".repeat(32)));
        let good=json!({"plugin":MODULE,"direction":"r-in","id":id,"sha256":pin.sha256,
            "bytes":10,"verified":true,"compliance_locked":true,"plaintext_published":false});
        assert!(check_recovery(&good,&pin,false).is_ok());
        assert!(check_recovery(&good,&pin,true).is_err());
        let mut bad=good;bad["bytes"]=json!(11);
        assert!(check_recovery(&bad,&pin,false).is_err());
    }
}
