//! Preview adapters: no raw tape writes, no arbitrary remote commands.
//! Physical media ownership and mail export consistency remain operator gates.
use crate::{archive,chunk_store::LogicalBackup,execution_policy::{ExecutionLimits,ThrottledReader},mount_probe,ssh_input};
use serde::{Deserialize,Serialize};
use sha2::{Digest,Sha256};
use std::{fs::{self,File,OpenOptions},io::{Read,Write},path::Path};
type Result<T> = std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;

#[derive(Debug,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MailProfile {
    pub engine: MailEngine,
    pub mailbox: String,
    pub export_snapshot_attested: bool,
    pub ssh: ssh_input::Config,
    #[serde(default)] pub limits: ExecutionLimits,
}
#[derive(Debug,Deserialize)]
#[serde(rename_all="snake_case")]
pub enum MailEngine { Dovecot, Cyrus }
impl MailEngine { fn id(&self)->&'static str { match self { Self::Dovecot=>"dovecot",Self::Cyrus=>"cyrus" } } }
fn safe_id(s:&str)->bool {
    !s.is_empty() && s.len()<=128 && s.as_bytes()[0].is_ascii_alphanumeric()
    && s.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'.'|b'_'|b'-'|b'@'|b'+'))
}
impl MailProfile {
    pub fn load(path:&Path)->Result<Self>{
        let bytes=zeroize::Zeroizing::new(crate::protected_config::read_owner_only(path,32_768)?);
        let profile:Self=serde_json::from_slice(&bytes)?;
        profile.validate()?;
        Ok(profile)
    }
    fn validate(&self)->Result<()> {
        self.limits.validate()?;
        if !self.export_snapshot_attested||!safe_id(&self.mailbox){
            return Err("Mailbox export needs explicit snapshot attestation and safe mailbox ID".into());
        }
        Ok(())
    }
}
pub fn backup_mail(profile:&MailProfile,root:&Path,identity:&Path,label:&str)->Result<LogicalBackup>{
    profile.validate()?;
    ssh_input::backup_file_with_limits(&profile.ssh,root,identity,label,
        &format!("mailboxes/{}/{}",profile.engine.id(),hex::encode(Sha256::digest(profile.mailbox.as_bytes()))),&profile.limits)
}
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TapeReceipt { pub volume:String,pub archive:String,pub bytes:u64,pub sha256:String }
fn filename(s:&str)->bool{safe_id(s)&&s.ends_with(".tar.gz.age")}
fn ordinary(path:&Path)->Result<File>{
    if !fs::symlink_metadata(path)?.file_type().is_file(){return Err("Expected ordinary file, not link or device".into());}
    Ok(File::open(path)?)
}
fn tape_mount(mount:&Path,volume:&str,write:bool)->Result<()> {
    if !safe_id(volume){return Err("Invalid tape volume ID".into());}
    let evidence=mount_probe::probe("tape-library",mount,None)?;
    if write&&!evidence.rw_mount_option{return Err("LTFS mount is read-only".into());}
    let mut marker=String::new();
    ordinary(&mount.join(".multi-backup-volume-id"))?.take(256).read_to_string(&mut marker)?;
    if marker.trim()!=volume{return Err("LTFS volume marker mismatch".into());}
    Ok(())
}
fn copy_hash<R:Read,W:Write>(r:R,mut w:W,limits:&ExecutionLimits)->Result<(u64,String)> {
    let mut r=ThrottledReader::new(r,limits.clone())?;
    let mut buf=[0u8;65536];let mut bytes=0u64;let mut hash=Sha256::new();
    loop {let n=r.read(&mut buf)?;if n==0{break;}
        bytes=bytes.checked_add(n as u64).ok_or("size overflow")?;
        hash.update(&buf[..n]);w.write_all(&buf[..n])?;
    }
    w.flush()?;Ok((bytes,hex::encode(hash.finalize())))
}
fn receipt_path(mount:&Path,name:&str)->std::path::PathBuf{mount.join(format!("{name}.complete.json"))}
/// Caller must have exclusive ownership of the externally loaded cartridge.
/// Never overwrite, format, erase, rewind or automatically delete partial data.
pub fn write_tape(mount:&Path,volume:&str,name:&str,source:&Path,identity:&Path,
                  limits:&ExecutionLimits)->Result<TapeReceipt>{
    limits.check_host()?;
    if !filename(name){return Err("Invalid tape archive filename".into());}
    tape_mount(mount,volume,true)?;
    let source_file=ordinary(source)?;
    if fs::canonicalize(identity)?.starts_with(fs::canonicalize(mount)?){return Err("Age private identity must not be stored on tape".into());}
    archive::verify(source,identity)?;
    let dest=mount.join(name);
    let receipt_file=receipt_path(mount,name);
    if fs::symlink_metadata(&receipt_file).is_ok(){return Err("Tape receipt already exists".into());}
    let mut out=OpenOptions::new().write(true).create_new(true).open(&dest)?;
    let (bytes,sha256)=copy_hash(source_file,&mut out,limits)?;
    out.sync_all()?;drop(out);
    tape_mount(mount,volume,true)?;
    let (actual,digest)=copy_hash(ordinary(&dest)?,std::io::sink(),limits)?;
    if actual!=bytes||digest!=sha256{return Err("Tape readback mismatch; no completion receipt".into());}
    archive::verify(&dest,identity)?;
    let receipt=TapeReceipt{volume:volume.into(),archive:name.into(),bytes,sha256};
    let mut f=OpenOptions::new().write(true).create_new(true).open(receipt_file)?;
    serde_json::to_writer(&mut f,&receipt)?;f.sync_all()?;
    Ok(receipt)
}
/// Read ciphertext to a new local file; verify digest and age before publication.
pub fn read_tape(mount:&Path,volume:&str,name:&str,dest:&Path,identity:&Path,
                 limits:&ExecutionLimits)->Result<TapeReceipt>{
    limits.check_host()?;
    if !filename(name){return Err("Invalid tape archive filename".into());}
    tape_mount(mount,volume,false)?;
    let mut raw=Vec::new();ordinary(&receipt_path(mount,name))?.take(4097).read_to_end(&mut raw)?;
    if raw.len()>4096{return Err("Oversized tape receipt".into());}
    let receipt:TapeReceipt=serde_json::from_slice(&raw)?;
    if receipt.volume!=volume||receipt.archive!=name||receipt.bytes==0||receipt.sha256.len()!=64||!receipt.sha256.bytes().all(|b|b.is_ascii_hexdigit()){
        return Err("Tape receipt identity mismatch".into());
    }
    if fs::symlink_metadata(dest).is_ok(){return Err("Restore file exists".into());}
    let parent=dest.parent().filter(|p|!p.as_os_str().is_empty()).ok_or("Explicit destination parent required")?;
    let tape_root=fs::canonicalize(mount)?;
    if fs::canonicalize(parent)?.starts_with(&tape_root)||fs::canonicalize(identity)?.starts_with(&tape_root){return Err("Recovery file and private identity must remain outside tape".into());}
    if !dest.to_string_lossy().ends_with(".tar.gz.age"){return Err("Destination must end in .tar.gz.age".into());}
    let mut temp=tempfile::Builder::new().suffix(".tar.gz.age").tempfile_in(parent)?;
    let (bytes,digest)=copy_hash(ordinary(&mount.join(name))?.take(receipt.bytes.checked_add(1).ok_or("size overflow")?),temp.as_file_mut(),limits)?;
    if bytes!=receipt.bytes||digest!=receipt.sha256{return Err("Tape archive integrity mismatch".into());}
    temp.as_file().sync_all()?;
    archive::verify(temp.path(),identity)?;
    temp.persist_noclobber(dest)?;
    Ok(receipt)
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn archive_names_cannot_escape(){
        assert!(filename("backup-001.tar.gz.age"));
        for name in ["../a.tar.gz.age","/a.tar.gz.age","a.zip","a b.tar.gz.age"]{assert!(!filename(name));}
    }
    #[test]fn copy_is_bounded_and_hashes_exact_bytes(){
        let mut out=Vec::new();let limits=ExecutionLimits{max_transfer_bytes_per_sec:Some(65536),..Default::default()};
        let (bytes,hash)=copy_hash(&b"abc"[..],&mut out,&limits).unwrap();
        assert_eq!(bytes,3);assert_eq!(out,b"abc");
        assert_eq!(hash,"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
    #[test]fn ordinary_directory_cannot_be_used_as_tape(){
        let temp=tempfile::tempdir().unwrap();
        assert!(tape_mount(temp.path(),"ABC123L9",true).is_err());
    }
}
