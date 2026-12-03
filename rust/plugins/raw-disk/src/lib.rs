//! Offline raw disk acquisition; never writes to a block device.
use serde::Deserialize;
use std::path::PathBuf;
use multi_backup_core::dynamic_task::{MAX_REQUEST,encode_receipt};
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct Backup{profile:PathBuf,recipient:String,destination:PathBuf}
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct Restore{profile:PathBuf,archive:PathBuf,identity:PathBuf,bytes:u64,sha256:String,confirm:String}
#[cfg(target_os="linux")]
#[path="../../database-snapshot-common/linux.rs"]mod common;
#[cfg(target_os="linux")]
mod linux{
    use super::*;
    use crate::common as c;
    use multi_backup_core::{https_object,protected_config,plugin_diagnostics::{self as diag,Phase,Outcome}};
    use std::{fs::{self,File,OpenOptions},io::{Read,Seek,SeekFrom},os::{fd::AsRawFd,unix::fs::{FileTypeExt,MetadataExt,OpenOptionsExt}},path::Path,process::{Command,Stdio}};
    use zeroize::Zeroizing;
    const MAX:u64=4*1024*1024*1024;
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Input{device:PathBuf,major:u32,minor:u32,bytes:u64,sha256:String,offline_attested:bool}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Target{destination:PathBuf}
    fn pin(bytes:u64,sha:&str)->Result<()>{
        if bytes==0||bytes>MAX||bytes%512!=0||sha.len()!=64||
           !sha.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f')){
            return Err("Invalid raw image size or SHA256 pin".into());
        } Ok(())
    }
    fn device_check(f:&File,p:&Input)->Result<()>{
        let m=f.metadata()?;let current=fs::symlink_metadata(&p.device)?;
        if !m.file_type().is_block_device()||!current.file_type().is_block_device()||
           m.rdev()!=current.rdev()||m.ino()!=current.ino()||m.dev()!=current.dev()||
           libc::major(m.rdev())!=p.major||libc::minor(m.rdev())!=p.minor{
            return Err("Block device identity mismatch".into());
        }
        let mut ro:libc::c_int=0;let mut size:u64=0;
        // Linux BLKROGET and BLKGETSIZE64 (64-bit x86_64/aarch64 ABI).
        if unsafe{libc::ioctl(f.as_raw_fd(),0x125e as libc::c_ulong,&mut ro)}!=0||ro!=1||
           unsafe{libc::ioctl(f.as_raw_fd(),0x80081272 as libc::c_ulong,&mut size)}!=0||size!=p.bytes{
            return Err("Exact kernel read-only block device and length required".into());
        } Ok(())
    }
    pub fn backup(r:Backup)->Result<serde_json::Value>{
        let p:Input=c::profile(&r.profile)?;pin(p.bytes,&p.sha256)?;
        if !p.offline_attested||!c::safe_path(&p.device)||!p.device.starts_with("/dev")||p.device.canonicalize()?!=p.device{
            return Err("Canonical offline block device attestation required".into());
        }
        let parent=c::parent(&r.destination)?;c::absent(&r.destination)?;
        if r.destination.extension().and_then(|v|v.to_str())!=Some("age"){return Err("New .age archive required".into());}
        let stage=tempfile::Builder::new().prefix(".mb-raw-sealed-").tempdir_in(parent)?;
        let sealed=stage.path().join("sealed.age");
        // O_EXCL with a block device refuses a device already held by a mount.
        let mut f=OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_EXCL|libc::O_CLOEXEC).open(&p.device)?;
        diag::observe(Phase::Authorization,Some("raw-disk"),||device_check(&f,&p))?;
        // Verify the exact source first, then verify every byte again during
        // encryption. The exclusive descriptor remains held throughout.
        https_object::pinned_copy(&mut f,std::io::sink(),p.bytes,&p.sha256)?;
        f.seek(SeekFrom::Start(0))?;device_check(&f,&p)?;
        let (ciphertext_bytes,ciphertext_sha256)=diag::observe(Phase::Transfer,Some("raw-disk"),||https_object::encrypt_reader(&mut f,p.bytes,&p.sha256,&r.recipient,&sealed))?;
        device_check(&f,&p)?;
        // Publish only after the final identity/size/read-only proof. The
        // ciphertext remains in private staging on every prepublication failure.
        File::open(&sealed)?.sync_all()?;
        fs::hard_link(&sealed,&r.destination)?;
        File::open(parent)?.sync_all()?;
        diag::record_bytes(Phase::Integrity,Outcome::Success,"raw-disk",p.bytes,0);
        Ok(serde_json::json!({"plugin":"raw-disk","direction":"b-in","bytes":p.bytes,"sha256":p.sha256,"ciphertext_bytes":ciphertext_bytes,"ciphertext_sha256":ciphertext_sha256,"exclusive_read_only":true,"stage":"preview"}))
    }
    fn ordinary(path:&Path,cap:u64)->Result<File>{
        c::parent(path)?;
        let f=OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK).open(path)?;
        let m=f.metadata()?;
        if !m.is_file()||m.uid()!=unsafe{libc::geteuid()}||m.mode()&0o077!=0||m.nlink()!=1||m.len()==0||m.len()>cap{return Err("Private bounded ordinary file required".into());}
        Ok(f)
    }
    pub fn restore(r:Restore)->Result<serde_json::Value>{
        pin(r.bytes,&r.sha256)?;
        let p:Target=c::profile(&r.profile)?;
        if p.destination.extension().and_then(|v|v.to_str())!=Some("img")||
           r.archive.extension().and_then(|v|v.to_str())!=Some("age")||
           r.confirm!=format!("NEW-RAW-IMAGE:{}",p.destination.display()){return Err("Exact new regular image confirmation required".into());}
        let parent=c::parent(&p.destination)?;c::absent(&p.destination)?;
        let archive=ordinary(&r.archive,MAX+16*1024*1024)?;
        c::parent(&r.identity)?;
        let _key=Zeroizing::new(protected_config::read_owner_only(&r.identity,65536)?);
        let stage=tempfile::Builder::new().prefix(".mb-raw-").tempfile_in(parent)?;
        let mut child=Command::new("/usr/bin/age").args(["-d","-i"]).arg(&r.identity)
            .stdin(Stdio::from(archive)).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
        let checked=match child.stdout.take(){
            Some(pipe)=>https_object::pinned_copy(pipe,stage.as_file(),r.bytes,&r.sha256),
            None=>Err("Missing age plaintext pipe".into())
        };
        if checked.is_err(){let _=child.kill();}
        let status=child.wait()?;checked?;
        if !status.success(){return Err("Raw image age authentication failed".into());}
        stage.as_file().sync_all()?;
        diag::observe(Phase::Integrity,Some("raw-disk"),||https_object::pinned_copy(File::open(stage.path())?,std::io::sink(),r.bytes,&r.sha256))?;
        // Persist_noclobber uses create-only publication of an ordinary file.
        stage.persist_noclobber(&p.destination)?;File::open(parent)?.sync_all()?;
        https_object::pinned_copy(ordinary(&p.destination,MAX)?,std::io::sink(),r.bytes,&r.sha256)?;
        Ok(serde_json::json!({"plugin":"raw-disk","direction":"r-out","bytes":r.bytes,"sha256":r.sha256,"age_authenticated":true,"create_only":true,"independent_readback":true,"block_device_written":false,"stage":"preview"}))
    }
}
fn execute(role:u32,body:&[u8])->Result<serde_json::Value>{
    #[cfg(target_os="linux")]
    {match role{1=>linux::backup(serde_json::from_slice(body)?),4=>linux::restore(serde_json::from_slice(body)?),_=>Err("Unsupported raw disk role".into())}}
    #[cfg(not(target_os="linux"))]
    {let _=(role,body);Err("Raw disk candidate requires Linux".into())}
}
#[no_mangle]pub extern "C" fn multi_backup_plugin_abi()->u32{1}
#[no_mangle]pub extern "C" fn multi_backup_plugin_probe()->i32{0}
/// # Safety
/// Caller owns valid disjoint input and output buffers.
#[no_mangle]pub unsafe extern "C" fn multi_backup_plugin_execute_v2(role:u32,ptr:*const u8,len:usize,out:*mut u8,cap:usize,out_len:*mut usize)->i32{
    if ptr.is_null()||len==0||len>MAX_REQUEST{return 2;}
    let body=unsafe{std::slice::from_raw_parts(ptr,len)};
    match std::panic::catch_unwind(||execute(role,body)){
        Ok(Ok(value))=>unsafe{encode_receipt(&value,out,cap,out_len)},_=>3
    }
}
#[cfg(test)]mod tests{
    #[test]fn rejects_unknown_roles_and_incomplete_requests(){for role in 0..=5{assert!(super::execute(role,b"{}").is_err());}}
}
