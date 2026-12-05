//! Native full snapshot streams, not a POSIX copy. No snapshot creation,
//! recursive/incremental sends, receive, destroy or property mutation here.
use crate::{cloud_drive::{backup_digest,private_new_target},https_object::encrypt_reader,execution_policy::{ExecutionLimits,ThrottledReader}};
use serde::Deserialize;
use serde_json::{json,Value};
use std::{fs,path::{Path,PathBuf},process::{Command,Stdio}};
use zeroize::Zeroizing;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
const MAX:u64=32*1024*1024*1024;
#[derive(Deserialize)]
#[serde(deny_unknown_fields,tag="provider",rename_all="lowercase")]
pub enum Profile{
    Zfs{snapshot:String,pool_guid:String,snapshot_guid:String},
    Btrfs{snapshot:PathBuf,filesystem_uuid:String,subvolume_uuid:String,subvolume_id:u64}
}
pub(crate) fn part(s:&str)->bool{
    !s.is_empty()&&s.len()<=128&&!s.starts_with('-')&&!s.starts_with('.')&&!s.contains("..")&&
        s.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'-'|b'_'|b'.'))
}
pub(crate) fn guid(s:&str)->bool{s.len()<=20&&s.parse::<u64>().is_ok_and(|n|n>0)}
pub(crate) fn uuid(s:&str)->bool{
    s.len()==36&&s.bytes().enumerate().all(|(i,b)|if matches!(i,8|13|18|23){b==b'-'}else{b.is_ascii_hexdigit()})
}
pub(crate) fn output(program:&str,args:&[&str])->Result<String>{
    let out=Command::new(program).args(args).env("LC_ALL","C").stdin(Stdio::null()).stderr(Stdio::null()).output()?;
    if !out.status.success()||out.stdout.len()>262144{return Err("Native snapshot identity query failed".into())}
    Ok(String::from_utf8(out.stdout)?)
}
pub(crate) fn btrfs_show(raw:&str)->Result<(String,u64)>{
    let mut uid=None;let mut id=None;
    for line in raw.lines(){
        let line=line.trim();
        if let Some(v)=line.strip_prefix("UUID:"){if uid.replace(v.trim().to_owned()).is_some(){return Err("Ambiguous UUID".into())}}
        if let Some(v)=line.strip_prefix("Subvolume ID:"){if id.replace(v.trim().parse::<u64>()?).is_some(){return Err("Ambiguous ID".into())}}
    }
    Ok((uid.ok_or("Missing subvolume UUID")?,id.ok_or("Missing subvolume ID")?))
}
impl Profile{
    pub fn load(path:&Path)->Result<Self>{
        let raw=Zeroizing::new(crate::protected_config::read_owner_only(path,16384)?);
        let p:Self=serde_json::from_slice(&raw)?;p.validate()?;Ok(p)
    }
    fn validate(&self)->Result<()>{
        if !cfg!(target_os="linux"){return Err("Native snapshot candidate requires Linux".into())}
        match self{
            Self::Zfs{snapshot,pool_guid,snapshot_guid}=>{
                let (dataset,tag)=snapshot.split_once('@').ok_or("Exact ZFS snapshot name required")?;
                if !dataset.contains('/')||!dataset.split('/').all(part)||!part(tag)||snapshot.len()>512||
                    !guid(pool_guid)||!guid(snapshot_guid){return Err("Invalid pinned ZFS snapshot identity".into())}
            },
            Self::Btrfs{snapshot,filesystem_uuid,subvolume_uuid,subvolume_id}=>{
                if !snapshot.is_absolute()||snapshot.parent().is_none()||snapshot.to_str().is_none()||
                    !uuid(filesystem_uuid)||!uuid(subvolume_uuid)||*subvolume_id<256{
                    return Err("Invalid pinned Btrfs snapshot identity".into())
                }
            }
        }
        Ok(())
    }
    fn prove(&self)->Result<()>{
        self.validate()?;
        match self{
            Self::Zfs{snapshot,pool_guid,snapshot_guid}=>{
                let (dataset,_)=snapshot.split_once('@').ok_or("Missing snapshot")?;
                let pool=dataset.split('/').next().ok_or("Missing pool")?;
                if output("zpool",&["get","-H","-o","value","guid",pool])?.trim()!=pool_guid||
                    output("zfs",&["get","-H","-p","-o","value","guid",snapshot])?.trim()!=snapshot_guid||
                    output("zfs",&["get","-H","-o","value","type",dataset])?.trim()!="filesystem"{
                    return Err("ZFS pool/snapshot GUID or filesystem type mismatch".into())
                }
            },
            Self::Btrfs{snapshot,filesystem_uuid,subvolume_uuid,subvolume_id}=>{
                if !fs::symlink_metadata(snapshot)?.is_dir()||snapshot.canonicalize()?!=*snapshot{
                    return Err("Expected exact ordinary canonical snapshot directory".into())
                }
                let s=snapshot.to_str().ok_or("Non-UTF8 snapshot")?;
                let (u,i)=btrfs_show(&output("btrfs",&["subvolume","show",s])?)?;
                let fs=output("findmnt",&["-n","-T",s,"-o","FSTYPE,UUID"])?;
                let fields:Vec<_>=fs.split_whitespace().collect();
                if fields!=["btrfs",filesystem_uuid.as_str()]||!u.eq_ignore_ascii_case(subvolume_uuid)||
                    i!=*subvolume_id||output("btrfs",&["property","get","-ts",s,"ro"])?.trim()!="ro=true"{
                    return Err("Btrfs filesystem UUID, subvolume UUID/ID or native readonly property mismatch".into())
                }
            }
        }
        Ok(())
    }
    fn provider(&self)->&'static str{match self{Self::Zfs{..}=>"zfs",Self::Btrfs{..}=>"btrfs"}}
}
pub fn backup(profile:Profile,bytes:u64,sha:&str,recipient:&str,dest:&Path,rate:Option<u64>)->Result<Value>{
    if bytes==0||bytes>MAX{return Err("Snapshot stream size must be 1 byte..32 GiB".into())}
    let sha=backup_digest(sha)?;let parent=private_new_target(dest)?;
    if let Profile::Btrfs{snapshot,..}=&profile{
        if parent.canonicalize()?.starts_with(snapshot){return Err("Encrypted output cannot be within source snapshot".into())}
    }
    let limits=ExecutionLimits{max_transfer_bytes_per_sec:rate,..Default::default()};limits.check_host()?;
    profile.prove()?;
    let stage=tempfile::tempdir_in(parent)?;let local=stage.path().join("snapshot.age");
    let mut command=match &profile{
        Profile::Zfs{snapshot,..}=>{let mut c=Command::new("zfs");c.args(["send",snapshot]);c},
        Profile::Btrfs{snapshot,..}=>{let mut c=Command::new("btrfs");c.args(["send","--proto","1"]).arg(snapshot);c}
    };
    let mut child=command.env("LC_ALL","C").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
    let result=(||->Result<(u64,String)>{
        let reader=ThrottledReader::new(child.stdout.take().ok_or("Missing native send stream")?,limits)?;
        encrypt_reader(reader,bytes,&sha,recipient,&local)
    })();
    if result.is_err(){let _=child.kill();}
    let status=child.wait()?;let (cipher_bytes,cipher_sha)=result?;
    if !status.success(){return Err("Native snapshot send exited unsuccessfully".into())}
    profile.prove()?;
    fs::hard_link(&local,dest)?;
    Ok(json!({"plugin":profile.provider(),"direction":"b-in","native_full_send":true,"bytes":bytes,
        "sha256":sha,"ciphertext_bytes":cipher_bytes,"ciphertext_sha256":cipher_sha,"encrypted":true,
        "plaintext_spool":false,"create_only":true,"stage":"preview"}))
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn snapshot_identity_rules(){
        assert!(part("snapshot_1"));assert!(!part("-F"));assert!(!part("../x"));
        assert!(guid("18446744073709551615"));assert!(!guid("0"));
        let (u,i)=btrfs_show("snapshot\n UUID: 12345678-1234-1234-1234-123456789abc\n Parent UUID: -\n Subvolume ID: 256\n").unwrap();
        assert!(uuid(&u));assert_eq!(i,256);
        assert!(btrfs_show("UUID: a\nUUID: b\nSubvolume ID: 256").is_err());
    }
}
