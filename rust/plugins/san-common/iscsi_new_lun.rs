//! Provision, populate and verify one NEW LOCAL TGT iSCSI LUN, never an
//! existing SAN target. Dedicated Linux lab profile: loopback only, root,
//! deterministic ownership (new backing file + new IQN/TID + target listing).
//! Not a general remote SAN or CHAP/multipath implementation.
use multi_backup_core::{chunk_store::{BackupKind,Store},execution_policy::ExecutionLimits};
use serde::{Deserialize,Serialize};
use std::{fs::{self,OpenOptions},
          os::unix::fs::{FileTypeExt,MetadataExt,OpenOptionsExt},
          path::{Path,PathBuf},process::Command,thread,time::Duration};
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[derive(Serialize)]
pub struct Receipt{
    pub provider:&'static str,pub backup_id:String,
    pub target_iqn:String,pub target_id:u32,pub lun:u32,
    pub new_backing_file:String,pub device:String,
    pub bytes:u64,pub sha256:String,
    pub created_new_lun:bool,pub verified_remote_block_readback:bool,
    pub remote_san_certified:bool
}
fn run(bin:&str,args:&[&str])->Result<String>{
    if !matches!(bin,"tgtadm"|"iscsiadm"|"udevadm"|"blockdev"){return Err("Unknown native iSCSI helper".into());}
    let path=["/usr/sbin","/usr/bin","/sbin","/bin"].into_iter().map(|p|Path::new(p).join(bin))
        .find(|p|p.is_file()).ok_or("Required native iSCSI helper unavailable")?;
    let mut cmd=Command::new(path);
    cmd.env_clear().env("PATH","/usr/sbin:/usr/bin:/sbin:/bin").args(args);
    Ok(String::from_utf8(super::common::run(cmd)?)?)
}
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
pub struct Profile{pub backing_dir:PathBuf,pub target_iqn:String,pub target_id:u32}
impl Profile{
    pub fn load(path:&Path)->Result<Self>{
        let raw=zeroize::Zeroizing::new(multi_backup_core::protected_config::read_owner_only(path,16384)?);
        Ok(serde_json::from_slice(&raw)?)
    }
}
fn target_present(listing:&str,iqn:&str,tid:u32)->bool{
    listing.lines().filter_map(|line|line.strip_prefix("Target ")).any(|line|
        line.split_once(": ").is_some_and(|(n,name)|n.parse::<u32>().ok()==Some(tid)||name==iqn))
}
fn target_matches(listing:&str,iqn:&str,tid:u32,backing:&str)->bool{
    let mut matched=false;let mut targets=0;let mut paths=0;
    for line in listing.lines(){
        if let Some(header)=line.strip_prefix("Target "){
            matched=header==format!("{tid}: {iqn}");if matched{targets+=1;}
        }else if matched&&line.trim()==format!("Backing store path: {backing}"){paths+=1;}
    }
    targets==1&&paths==1
}
fn check_id(id:&str,tid:u32)->Result<()>{
    if tid<10000||tid>1_000_000||!id.starts_with("iqn.")||
       id.len()>220||id.len()<12||
       !id.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'.'|b'-'|b'_'|b':'))||
       id.contains(".."){
        return Err("New iSCSI LUN requires unique strict IQN and high dedicated target ID".into());
    }
    Ok(())
}
pub fn create_and_restore(root:&Path,identity:&Path,id:&str,target:&Profile,confirmation:&str,limits:&ExecutionLimits)->Result<Receipt>{
    let iqn=target.target_iqn.as_str();let tid=target.target_id;let backing_dir=target.backing_dir.as_path();
    check_id(iqn,tid)?;
    if unsafe{libc::geteuid()}!=0||confirmation!=format!("NEW-LOCAL-TGT:{iqn}:{tid}:{}",backing_dir.display()){
        return Err("Root and exact new local TGT confirmation required".into());
    }
    limits.check_host()?;
    let root=fs::canonicalize(root)?;
    let backing_dir=fs::canonicalize(backing_dir)?;
    if !backing_dir.is_dir()||backing_dir.starts_with(&root)||
       root.starts_with(&backing_dir)||identity.starts_with(&backing_dir){
        return Err("New target backing directory must be isolated from the encrypted store".into());
    }
    if !fs::symlink_metadata(&backing_dir)?.file_type().is_dir(){
        return Err("Unsafe iSCSI target backing path".into());
    }
    let store=Store::open(&root,identity)?;
    let _gc_guard=store.acquire_plugin_read_lease()?;
    if !store.verify(identity,id)?.healthy{
        return Err("Cannot provision iSCSI target from invalid encrypted backup".into());
    }
    let source=store.load(identity,id)?;
    if source.kind!=BackupKind::Full||source.parent_id.is_some()||
       !source.top_namespace.is_empty()||source.entries.len()!=1{
        return Err("New iSCSI LUN requires exactly one full verified image".into());
    }
    let entry=&source.entries[0];
    let parts:Vec<_>=entry.path.split('/').collect();
    if parts.len()!=3||parts[0]!="iscsi"||
       parts[1].len()<8||parts[1].len()>512||
       !parts[1].bytes().all(|b|b.is_ascii_hexdigit())||
       !parts[2].starts_with("lun_")||!parts[2].ends_with(".raw")||
       entry.bytes==0||entry.bytes%512!=0||entry.bytes>1_099_511_627_776 {
        return Err("Backup manifest does not represent a compatible aligned iSCSI LUN".into());
    }
    let source_iqn=String::from_utf8(hex::decode(parts[1])?)?;
    if !source_iqn.starts_with("iqn.")||source_iqn==iqn{
        return Err("Invalid original iSCSI source IQN".into());
    }
    // No pre-existing backing file or target is accepted, even if empty.
    let base_name=format!("mb-new-lun-{tid}.img");
    let backing=backing_dir.join(base_name);
    let base=backing.to_str().ok_or("Invalid backing file path")?;
    let target_id=tid.to_string();
    let inventory=run("tgtadm",&["--lld","iscsi","--mode","target","--op","show"])?;
    if target_present(&inventory,iqn,tid){return Err("Existing TGT IQN or TID refused".into());}
    let parent=fs::File::open(&backing_dir)?;
    let parent_meta=parent.metadata()?;
    if parent_meta.uid()!=0||parent_meta.mode()&0o077!=0{return Err("Root-private backing directory required".into());}
    let unique=OpenOptions::new().write(true).create_new(true)
        .custom_flags(libc::O_NOFOLLOW|libc::O_CLOEXEC).mode(0o600).open(&backing)?;
    unique.set_len(entry.bytes)?;unique.sync_all()?;parent.sync_all()?;
    let check_backing=||->Result<()>{
        let now=fs::symlink_metadata(&backing_dir)?;let named=fs::symlink_metadata(&backing)?;let opened=unique.metadata()?;
        if now.dev()!=parent_meta.dev()||now.ino()!=parent_meta.ino()||!now.is_dir()||
           !named.is_file()||named.nlink()!=1||named.dev()!=opened.dev()||named.ino()!=opened.ino()||named.len()!=entry.bytes{return Err("Pinned TGT backing changed".into());}Ok(())
    };
    check_backing()?;
    // Retain failed/ambiguous targets for administrator reconciliation.
    // Never delete a target by numeric ID after an uncertain command.
    run("tgtadm",&["--lld","iscsi","--mode","target","--op","new","--tid",&target_id,"--targetname",iqn])?;
    let provision=(||->Result<Receipt>{
        run("tgtadm",&["--lld","iscsi","--mode","logicalunit","--op",
            "new","--tid",&target_id,"--lun","1","-b",base])?;
        run("tgtadm",&["--lld","iscsi","--mode","target","--op","bind",
            "--tid",&target_id,"-I","127.0.0.1"])?;
        // TGT's target show output with --tid is not stable across versions;
        // enumerate the actual native target inventory and match exact new
        // IQN/backing file after successful create_new target operation.
        let listing=run("tgtadm",&["--lld","iscsi","--mode","target",
            "--op","show"])?;
        if !target_matches(&listing,iqn,tid,base){
            return Err("TGT did not confirm exact NEW IQN and private backing file".into());
        }
        run("iscsiadm",&["-m","discovery","-t","sendtargets",
            "-p","127.0.0.1:3260"])?;
        run("iscsiadm",&["-m","node","-T",iqn,"-p","127.0.0.1:3260","--login"])?;
        run("udevadm",&["settle"])?;
        let expected=format!("/dev/disk/by-path/ip-127.0.0.1:3260-iscsi-{iqn}-lun-1");
        let link=Path::new(&expected);
        let mut device=None;
        for _ in 0..35{
            if let Ok(meta)=fs::symlink_metadata(link){
                if meta.file_type().is_symlink(){
                    device=Some(fs::canonicalize(link)?);
                    break;
                }
            }
            thread::sleep(Duration::from_secs(1));
        }
        let device=device.ok_or("New TGT iSCSI LUN did not appear in kernel by-path")?;
        if !device.starts_with("/dev/")||
           !fs::symlink_metadata(&device)?.file_type().is_block_device(){
            return Err("New target did not resolve to a genuine block device".into());
        }
        let dev=device.to_str().ok_or("Non-UTF8 new block device")?;
        if run("blockdev",&["--getro",dev])?.trim()!="0" ||
           run("blockdev",&["--getsize64",dev])?.trim()!=entry.bytes.to_string(){
            return Err("New iSCSI target size/RO bit differs from requested image".into());
        }
        let properties=run("udevadm",&["info","--query=property","--name",dev])?;
        let link_name=link.file_name().and_then(|x|x.to_str()).ok_or("Invalid by-path")?;
        if !properties.lines().any(|s|s==format!("ID_PATH={link_name}")){
            return Err("New iSCSI initiator kernel device ID_PATH mismatch".into());
        }
        let name=device.file_name().and_then(|v|v.to_str()).ok_or("Invalid block name")?;
        let mut output=OpenOptions::new().read(true).write(true)
            .custom_flags(libc::O_EXCL|libc::O_NOFOLLOW|libc::O_CLOEXEC).open(&device)?;
        let pinned=output.metadata()?;
        let expected_sha=crate::fc_snapshot::write_blank(&mut output,&store,identity,entry,limits,|f|{
            check_backing()?;
            crate::fc_snapshot::no_partitions(name)?;
            let m=f.metadata()?;let current=fs::symlink_metadata(&device)?;
            if !m.file_type().is_block_device()||m.rdev()!=pinned.rdev()||current.rdev()!=pinned.rdev()||
               current.ino()!=pinned.ino()||current.dev()!=pinned.dev()||fs::canonicalize(link)?!=device||
               run("blockdev",&["--getro",dev])?.trim()!="0"||
               run("blockdev",&["--getsize64",dev])?.trim()!=entry.bytes.to_string(){
                return Err("New iSCSI block identity changed".into());
            }
            let listing=run("tgtadm",&["--lld","iscsi","--mode","target","--op","show"])?;
            if !target_matches(&listing,iqn,tid,base){return Err("Pinned TGT inventory changed".into());}
            Ok(())
        })?;
        let bytes=entry.bytes;
        Ok(Receipt{provider:"iscsi",backup_id:id.into(),target_iqn:iqn.into(),
            target_id:tid,lun:1,new_backing_file:base.into(),device:expected,
            bytes,sha256:expected_sha,created_new_lun:true,
            verified_remote_block_readback:true,remote_san_certified:false})
    })();
    provision
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn rejected_iqn_or_low_tid(){
        assert!(check_id("iqn.2026-11.test:mb",10001).is_ok());
        assert!(check_id("iqn.bad/../../root",10001).is_err());
        assert!(check_id("iqn.2026-11.test:mb",1).is_err());
    }
    #[test]fn exact_target_inventory(){
        let text="Target 10001: iqn.test:new\n    Backing store path: /private/new.img\nTarget 10002: iqn.test:other\n    Backing store path: /private/other.img\n";
        assert!(target_present(text,"iqn.test:new",90000));
        assert!(target_present(text,"different",10001));
        assert!(target_matches(text,"iqn.test:new",10001,"/private/new.img"));
        assert!(!target_matches(text,"iqn.test:new",10001,"/private/other.img"));
        assert!(!target_matches(text,"iqn.test:new",10002,"/private/new.img"));
    }
    #[test]fn cannot_provision_without_key(){
        let p=Profile{backing_dir:"/tmp".into(),target_iqn:"bad".into(),target_id:2};
        assert!(create_and_restore(Path::new("/none"),Path::new("/none"),"invalid",&p,"wrong",&Default::default()).is_err());
    }
}
