//! Native iSCSI LUN read-only snapshot B-In using the kernel initiator.
//! Authenticated device identity, exact WWID, read-only state, SHA256 and
//! bytes are mandatory. No live writable LUN, SCSI write, target login or
//! destructive restore is performed by this source adapter. Mounted archive
//! output has a separate pinned writable-LUN profile.
use serde::{Deserialize,Serialize};
use std::{fs,path::{Path,PathBuf},process::{Command,Stdio}};
const RETIRED:&str="Static iSCSI image execution retired; use approved signed native plugin";

type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[derive(Debug,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Snapshot{
    pub device:String,
    pub target_iqn:String,
    pub lun:u32,
    pub expected_serial:String,
    pub bytes:u64,
    pub sha256:String
}
#[derive(Debug,Serialize)]
pub struct Receipt{
    pub provider:&'static str,pub backup_id:String,
    pub target_iqn:String,pub lun:u32,pub bytes:u64,
    pub encrypted:bool,pub verified:bool,
    pub create_only_local_image:bool,pub iscsi_lun_restore_certified:bool
}
fn valid(s:&str,max:usize)->bool{
    !s.is_empty()&&s.len()<=max&&
    s.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'.'|b'-'|b'_'|b':'))
}
impl Snapshot{
    pub fn load(_: &Path)->Result<Self>{Err(RETIRED.into())}
    fn validate(&self)->Result<()>{
        if !self.target_iqn.starts_with("iqn.") ||
           !valid(&self.target_iqn,220)||!valid(&self.expected_serial,256)||
           self.lun>16_383||self.bytes==0||self.bytes>1_099_511_627_776||
           self.sha256.len()!=64||
           !self.sha256.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))||
           !self.device.starts_with("/dev/disk/by-path/ip-")||
           self.device.contains("..")||self.device.contains("//")||
           !self.device.ends_with(&format!("-iscsi-{}-lun-{}",self.target_iqn,self.lun)){
            return Err("iSCSI requires a pinned kernel by-path IQN/LUN, WWID/serial, size and SHA256".into());
        }
        Ok(())
    }
}
fn command(args:&[&str])->Result<String>{
    let output=Command::new(args[0]).args(&args[1..])
        .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).output()?;
    if !output.status.success()||output.stdout.len()>32_768{
        return Err("iSCSI kernel/block identity preflight failed".into());
    }
    Ok(String::from_utf8(output.stdout)?)
}
fn validate_kernel_mode(s:&Snapshot,read_only:bool)->Result<PathBuf>{
    s.validate()?;
    let path=Path::new(&s.device);
    #[cfg(not(unix))]
    {let _=path;return Err("Native iSCSI block snapshot requires a Linux kernel".into());}
    #[cfg(unix)]
    {
        use std::os::unix::fs::FileTypeExt;
        if !fs::symlink_metadata(path)?.file_type().is_symlink(){
            return Err("iSCSI source must be a genuine kernel by-path symlink".into());
        }
        let dev=fs::canonicalize(path)?;
        let meta=fs::symlink_metadata(&dev)?;
        if !dev.starts_with("/dev/")||!meta.file_type().is_block_device(){
            return Err("iSCSI source did not resolve to a real block device".into());
        }
        let device=dev.to_str().ok_or("Non-UTF8 iSCSI device path")?;
        let props=command(&["udevadm","info","--query=property","--name",device])?;
        let path_name=path.file_name().and_then(|x|x.to_str()).ok_or("Bad iSCSI path")?;
        if !props.lines().any(|line|line==format!("ID_PATH={path_name}")){
            return Err("iSCSI kernel udev path did not match pinned IQN/LUN".into());
        }
        if !props.lines().any(|line|
            line==format!("ID_SERIAL={}",s.expected_serial)||
            line==format!("ID_SCSI_SERIAL={}",s.expected_serial)||
            line==format!("ID_WWN={}",s.expected_serial)){
            return Err("iSCSI kernel device serial/WWID attestation mismatch".into());
        }
        if command(&["blockdev","--getro",device])?.trim()!=if read_only{"1"}else{"0"}{
            return Err("iSCSI LUN access mode differs from the required read-only/writable profile".into());
        }
        if command(&["blockdev","--getsize64",device])?.trim()!=s.bytes.to_string(){
            return Err("iSCSI source block size differs from pinned byte count".into());
        }
        #[cfg(target_os="linux")]{
            let name=dev.file_name().and_then(|n|n.to_str()).ok_or("Missing iSCSI device name")?;
            let sys=Path::new("/sys/class/block").join(name);
            if sys.join("partition").exists()||fs::read_dir(sys.join("holders"))?.next().is_some(){return Err("Partitions and block holders are not accepted".into());}
            // Reject duplicate visible paths to the same pinned serial.
            for other in fs::read_dir("/sys/class/block")?{
                let other=other?;let n=other.file_name();let n=n.to_str().ok_or("Non-UTF8 block name")?;
                if n==name||!n.strip_prefix("sd").is_some_and(|x|!x.is_empty()&&x.bytes().all(|b|b.is_ascii_lowercase())){continue;}
                let p=command(&["udevadm","info","--query=property","--name",&format!("/dev/{n}")])?;
                if p.lines().any(|l|["ID_SERIAL","ID_SCSI_SERIAL","ID_WWN"].iter().any(|k|l==format!("{k}={}",s.expected_serial))){return Err("Duplicate visible iSCSI serial/path".into());}
            }
        }
        Ok(dev)
    }
}
// Terminal source-compatible entrypoints. Only the transport attestation
// needed by the separate pinned device type remains in the core.
pub fn backup(_: &Snapshot,_:&Path,_:&Path,_:&str)->Result<Receipt>{Err(RETIRED.into())}
pub fn restore_new_local(_: &Path,_:&Path,_:&str,_:&Path)->Result<Receipt>{Err(RETIRED.into())}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn invalid_target_and_unfenced_blocker(){
        let c=Snapshot{device:"/tmp/fake".into(),target_iqn:"iqn.2026-11.test:target".into(),
            lun:0,expected_serial:"SERIAL1".into(),bytes:4096,sha256:"a".repeat(64)};
        assert!(c.validate().is_err());
        assert!(validate_kernel_mode(&c,true).is_err());
        assert!(restore_new_local(Path::new("/nonexistent"),Path::new("/none"),
            "invalid",Path::new("/")).is_err());
    }
}

#[cfg(target_os="linux")]
#[derive(Debug,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IscsiDevice{
    pub device:String,pub target_iqn:String,pub lun:u32,pub expected_serial:String,pub bytes:u64
}
#[cfg(target_os="linux")]
impl IscsiDevice{
    pub(crate) fn attest_mount(&self)->Result<String>{
        use std::os::unix::fs::{FileTypeExt,MetadataExt,OpenOptionsExt};
        let s=Snapshot{device:self.device.clone(),target_iqn:self.target_iqn.clone(),lun:self.lun,
            expected_serial:self.expected_serial.clone(),bytes:self.bytes,sha256:"0".repeat(64)};
        let dev=validate_kernel_mode(&s,false)?;
        let name=dev.file_name().and_then(|n|n.to_str()).ok_or("Missing iSCSI block name")?;
        let f=fs::OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_CLOEXEC|libc::O_NONBLOCK).open(&dev)?;
        let m=f.metadata()?;
        if !m.file_type().is_block_device()||validate_kernel_mode(&s,false)?!=dev{return Err("iSCSI identity changed".into());}
        let num=format!("{}:{}",libc::major(m.rdev()),libc::minor(m.rdev()));
        if fs::read_to_string(Path::new("/sys/class/block").join(name).join("dev"))?.trim()!=num{
            return Err("iSCSI descriptor differs from kernel device number".into());
        }
        Ok(num)
    }
}
