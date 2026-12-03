//! Ciphertext snapshot archive transport on a pinned native filesystem.
//! No native receive here; no overwrite, mount, snapshot or retention mutation.
use crate::{cloud_drive::{backup_digest,private_cipher,private_new_target,auth_age},https_object::{recover_reader,pinned_copy},
    execution_policy::{ExecutionLimits,ThrottledReader}};
use serde::Deserialize;
use serde_json::{json,Value};
use std::{fs::{self,File,OpenOptions},path::{Path,PathBuf}};
use zeroize::Zeroizing;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
const MAX:u64=32*1024*1024*1024+16*1024*1024;
#[derive(Deserialize)]
#[serde(deny_unknown_fields,tag="provider",rename_all="lowercase")]
pub enum Profile{
    Zfs{dataset:String,pool_guid:String,dataset_guid:String,root:PathBuf,archive_dev:u64,archive_ino:u64},
    Btrfs{root:PathBuf,filesystem_uuid:String,subvolume_uuid:String,subvolume_id:u64,archive_dev:u64,archive_ino:u64}
}
fn name(s:&str)->bool{
    s.starts_with("snapshot-")&&s.ends_with(".age")&&s.len()>13&&s.len()<=150&&!s.contains("..")&&
        s.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'.'|b'-'|b'_'))
}
impl Profile{
    pub fn load(path:&Path)->Result<Self>{
        let raw=Zeroizing::new(crate::protected_config::read_owner_only(path,16384)?);
        let p:Self=serde_json::from_slice(&raw)?;p.prove()?;Ok(p)
    }
    fn root(&self)->&Path{match self{Self::Zfs{root,..}|Self::Btrfs{root,..}=>root}}
    fn provider(&self)->&'static str{match self{Self::Zfs{..}=>"zfs",Self::Btrfs{..}=>"btrfs"}}
    fn inode(&self)->(u64,u64){match self{Self::Zfs{archive_dev,archive_ino,..}|Self::Btrfs{archive_dev,archive_ino,..}=>(*archive_dev,*archive_ino)}}
    fn identity(&self)->String{match self{
        Self::Zfs{pool_guid,dataset_guid,..}=>format!("{pool_guid}:{dataset_guid}"),
        Self::Btrfs{filesystem_uuid,subvolume_uuid,..}=>format!("{filesystem_uuid}:{subvolume_uuid}")
    }}
    fn confirmation(&self,n:&str)->String{let(d,i)=self.inode();format!("NEW-SNAPSHOT-ARCHIVE:{}:{}:{d}:{i}:{n}",self.provider(),self.identity())}
    fn prove(&self)->Result<PathBuf>{
        use crate::snapshot_send::{part,guid,uuid,output,btrfs_show};
        let root=self.root();
        if !cfg!(target_os="linux")||!root.is_absolute()||root==Path::new("/")||root.canonicalize()?!=root{
            return Err("Exact canonical native filesystem archive root required".into())
        }
        let r=root.to_str().ok_or("Non-UTF8 native root")?;
        match self{
            Self::Zfs{dataset,pool_guid,dataset_guid,..}=>{
                if !dataset.contains('/')||!dataset.split('/').all(part)||!guid(pool_guid)||!guid(dataset_guid){
                    return Err("Expected exact ZFS dataset/pool GUIDs".into())
                }
                let pool=dataset.split('/').next().ok_or("Missing ZFS pool")?;
                if output("zpool",&["get","-H","-o","value","guid",pool])?.trim()!=pool_guid||
                   output("zfs",&["get","-H","-p","-o","value","guid",dataset])?.trim()!=dataset_guid||
                   output("zfs",&["get","-H","-o","value","type",dataset])?.trim()!="filesystem"||
                   output("zfs",&["get","-H","-o","value","mountpoint",dataset])?.trim()!=r||
                   output("findmnt",&["-n","-M",r,"-o","FSTYPE,SOURCE"])?.split_whitespace().collect::<Vec<_>>()!=["zfs",dataset.as_str()]{
                    return Err("ZFS native mounted dataset identity not proven".into())
                }
            },
            Self::Btrfs{filesystem_uuid,subvolume_uuid,subvolume_id,..}=>{
                if !uuid(filesystem_uuid)||!uuid(subvolume_uuid)||*subvolume_id<256{return Err("Invalid Btrfs archive subvolume identity".into())}
                let (u,i)=btrfs_show(&output("btrfs",&["subvolume","show",r])?)?;
                let f=output("findmnt",&["-n","-T",r,"-o","FSTYPE,UUID"])?;
                if f.split_whitespace().collect::<Vec<_>>()!=["btrfs",filesystem_uuid.as_str()]||!u.eq_ignore_ascii_case(subvolume_uuid)||i!=*subvolume_id{
                    return Err("Btrfs exact filesystem/subvolume identity not proven".into())
                }
            }
        }
        let archive=root.join("multi-backup-archives");
        if archive.canonicalize()?!=archive{return Err("No symlink archive namespace".into())}
        #[cfg(unix)]{
            use std::os::unix::fs::MetadataExt;
            let m=fs::symlink_metadata(&archive)?;
            let r=fs::metadata(root)?;
            if !m.is_dir()||m.uid()!=unsafe{libc::geteuid()}||m.mode()&0o077!=0||
               (m.dev(),m.ino())!=self.inode()||m.dev()!=r.dev(){
                return Err("Archive namespace device/inode/owner not proven".into())
            }
        }
        Ok(archive)
    }
}
#[cfg(target_os="linux")]
struct Mounted{p:Profile,dir:File,root:PathBuf}
#[cfg(target_os="linux")]
impl Mounted{
    fn open(p:Profile)->Result<Self>{
        use std::os::{fd::AsRawFd,unix::fs::{OpenOptionsExt,MetadataExt}};
        let path=p.prove()?;
        let dir=OpenOptions::new().read(true).custom_flags(libc::O_DIRECTORY|libc::O_NOFOLLOW).open(path)?;
        let m=dir.metadata()?;
        if (m.dev(),m.ino())!=p.inode(){return Err("Archive mount changed".into())}
        p.prove()?;
        let root=PathBuf::from(format!("/proc/self/fd/{}",dir.as_raw_fd()));
        Ok(Self{p,dir,root})
    }
    fn recheck(&self)->Result<()>{self.p.prove()?;Ok(())}
    fn separate(&self,path:&Path)->Result<()>{
        let parent=path.parent().ok_or("Explicit local parent required")?.canonicalize()?;
        if parent.starts_with(self.p.root())||self.p.root().starts_with(path){return Err("Local key/archive/destination must be separate from native repository".into())}
        Ok(())
    }
}
#[cfg(target_os="linux")]
pub fn upload(p:Profile,n:&str,archive:&Path,identity:&Path,bytes:u64,sha:&str,confirm:&str,rate:Option<u64>)->Result<Value>{
    use std::os::unix::fs::OpenOptionsExt;
    if !name(n)||bytes==0||bytes>MAX||confirm!=p.confirmation(n){return Err("Exact new native archive confirmation required".into())}
    let sha=backup_digest(sha)?;let m=Mounted::open(p)?;
    m.separate(archive)?;m.separate(identity)?;
    let limits=ExecutionLimits{max_transfer_bytes_per_sec:rate,..Default::default()};limits.check_host()?;
    // Verify a private stable copy before any remote write. Only ciphertext staged.
    let stage=tempfile::tempdir()?;let local=stage.path().join("verified.age");
    recover_reader(private_cipher(archive)?,bytes,&sha,identity,&local)?;
    m.recheck()?;
    let target=m.root.join(n);
    let mut out=OpenOptions::new().write(true).create_new(true).mode(0o600).open(&target)?;
    pinned_copy(ThrottledReader::new(private_cipher(&local)?,limits.clone())?,&mut out,bytes,&sha)?;
    out.sync_all()?;drop(out);m.dir.sync_all()?;
    pinned_copy(ThrottledReader::new(private_cipher(&target)?,limits)?,std::io::sink(),bytes,&sha)?;
    m.recheck()?;
    Ok(json!({"plugin":m.p.provider(),"direction":"b-out","filename":n,"ciphertext_bytes":bytes,"ciphertext_sha256":sha,
        "encrypted":true,"create_only":true,"independent_readback":true,"stage":"preview"}))
}
#[cfg(target_os="linux")]
pub fn recover(p:Profile,n:&str,identity:&Path,bytes:u64,sha:&str,dest:&Path,rate:Option<u64>)->Result<Value>{
    if !name(n)||bytes==0||bytes>MAX{return Err("Pinned native archive required".into())}
    let sha=backup_digest(sha)?;let parent=private_new_target(dest)?;
    let m=Mounted::open(p)?;m.separate(identity)?;m.separate(dest)?;
    let l=ExecutionLimits{max_transfer_bytes_per_sec:rate,..Default::default()};l.check_host()?;
    let stage=tempfile::tempdir_in(parent)?;let local=stage.path().join("verified.age");
    recover_reader(ThrottledReader::new(private_cipher(&m.root.join(n))?,l)?,bytes,&sha,identity,&local)?;
    m.recheck()?;fs::hard_link(&local,dest)?;
    Ok(json!({"plugin":m.p.provider(),"direction":"r-in","filename":n,"ciphertext_bytes":bytes,"ciphertext_sha256":sha,
        "age_authenticated":true,"create_only":true,"stage":"preview"}))
}
#[cfg(not(target_os="linux"))]
pub fn upload(_:Profile,_:&str,_:&Path,_:&Path,_:u64,_:&str,_:&str,_:Option<u64>)->Result<Value>{Err("Native archive transport requires Linux".into())}
#[cfg(not(target_os="linux"))]
pub fn recover(_:Profile,_:&str,_:&Path,_:u64,_:&str,_:&Path,_:Option<u64>)->Result<Value>{Err("Native archive transport requires Linux".into())}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn archive_names(){assert!(name("snapshot-full.age"));assert!(!name("../snapshot-full.age"));assert!(!name("snapshot-.age"));}
}
