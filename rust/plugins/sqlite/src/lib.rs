//! Native SQLite online backup API via the system SQLite CLI. Linux candidate.
//! Private nonswappable RAM staging, authenticated age and create-only restore.
use serde::Deserialize;
use std::path::PathBuf;
use multi_backup_core::dynamic_task::{MAX_REQUEST,encode_receipt};
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct Profile{ram_stage:PathBuf,source:Option<PathBuf>,destination:Option<PathBuf>}
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct Backup{profile:PathBuf,recipient:String,destination:PathBuf}
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct Restore{profile:PathBuf,archive:PathBuf,identity:PathBuf,bytes:u64,sha256:String,confirm:String}
#[cfg(target_os="linux")]
mod linux{
    use super::*;
    use std::{fs::{self,File,OpenOptions},io::{Read,Write},path::Path,
        os::unix::{fs::{MetadataExt,OpenOptionsExt,PermissionsExt},process::CommandExt},
        process::{Command,Stdio}};
    use multi_backup_core::{cloud_drive,https_object,protected_config,plugin_diagnostics::{self as diag,Phase,Outcome}};
    use sha2::{Digest,Sha256};
    use zeroize::Zeroizing;
    const MAX:u64=8*1024*1024;
    fn safe_path(path:&Path)->bool{
        path.is_absolute()&&path.to_str().is_some_and(|s|s.len()<=1024&&
            s.strip_prefix('/').is_some_and(|v|!v.is_empty()&&v.split('/').all(|c|
                !c.is_empty()&&c!="."&&c!=".."&&c.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'-'|b'_'|b'.')))))
    }
    fn private_dir(path:&Path)->Result<()>{
        if !safe_path(path)||path.canonicalize()?!=path{return Err("Canonical private directory required".into());}
        let m=fs::symlink_metadata(path)?;
        if !m.is_dir()||m.uid()!=unsafe{libc::geteuid()}||m.mode()&0o077!=0{return Err("Owner-private directory required".into());}
        Ok(())
    }
    fn ram_proof(path:&Path)->Result<(u64,u64)>{
        private_dir(path)?;
        let m=fs::metadata(path)?;
        let o=Command::new("/usr/bin/findmnt").args(["-n","-T"]).arg(path).args(["-o","FSTYPE,OPTIONS"])
            .env("LC_ALL","C").stdin(Stdio::null()).stderr(Stdio::null()).output()?;
        if !o.status.success()||o.stdout.len()>16384{return Err("Cannot prove non-swappable RAM stage".into());}
        let text=std::str::from_utf8(&o.stdout)?;let mut fields=text.split_whitespace();
        let kind=fields.next().unwrap_or("");let options=fields.next().unwrap_or("");
        if !(kind=="ramfs"||kind=="tmpfs"&&options.split(',').any(|v|v=="noswap"))||fields.next().is_some(){
            return Err("Only ramfs or explicit tmpfs noswap allowed".into());
        }
        Ok((m.dev(),m.ino()))
    }
    fn profile(path:&Path)->Result<Profile>{
        if !safe_path(path){return Err("Absolute safe private profile required".into());}
        let raw=Zeroizing::new(protected_config::read_owner_only(path,16384)?);
        let p:Profile=serde_json::from_slice(&raw)?;
        ram_proof(&p.ram_stage)?;Ok(p)
    }
    fn private_db(path:&Path)->Result<(u64,u64)>{
        if !safe_path(path)||path.canonicalize()?!=path{return Err("Canonical database path required".into());}
        private_dir(path.parent().ok_or("Missing database parent")?)?;
        let m=fs::symlink_metadata(path)?;
        if !m.is_file()||m.uid()!=unsafe{libc::geteuid()}||m.mode()&0o077!=0||m.nlink()!=1||m.len()>MAX{
            return Err("Expected bounded owner-private SQLite file".into());
        }
        Ok((m.dev(),m.ino()))
    }
    fn sqlite(path:&Path,commands:&[&str],readonly:bool)->Result<Vec<u8>>{
        let mut c=Command::new("/usr/bin/sqlite3");
        c.args(["-batch","-bail","-init","/dev/null","-noheader"]);
        if readonly{c.arg("-readonly");}
        c.arg(path)
            .args(commands).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null())
            .env("LC_ALL","C");
        unsafe{c.pre_exec(||{
            let limit=libc::rlimit{rlim_cur:MAX,rlim_max:MAX};
            if libc::setrlimit(libc::RLIMIT_FSIZE,&limit)!=0{return Err(std::io::Error::last_os_error());}
            libc::umask(0o077);Ok(())
        });}
        let mut child=c.spawn()?;
        let mut result=Vec::new();
        let read=child.stdout.take().ok_or("Missing SQLite result channel")?.take(32769).read_to_end(&mut result);
        if read.is_err()||result.len()>32768{let _=child.kill();}
        let status=child.wait()?;read?;
        if !status.success()||result.len()>32768{return Err("SQLite operation failed".into());}
        Ok(result)
    }
    fn integrity(path:&Path)->Result<()>{
        if sqlite(path,&["PRAGMA integrity_check;"],true)?!=b"ok\n"{return Err("SQLite integrity check failed".into());}
        Ok(())
    }
    fn no_sidecars(path:&Path)->Result<()>{
        let text=path.to_str().ok_or("Invalid database name")?;
        for suffix in ["-wal","-shm","-journal"]{
            match fs::symlink_metadata(format!("{text}{suffix}")){
                Err(e) if e.kind()==std::io::ErrorKind::NotFound=>{},
                _=>return Err("Unexpected SQLite sidecar; no publication".into())
            }
        }
        Ok(())
    }
    fn hash(file:&mut File)->Result<(u64,String)>{
        let mut bytes=0u64;let mut sha=Sha256::new();let mut buf=Zeroizing::new([0u8;65536]);
        loop{let n=file.read(&mut buf[..])?;if n==0{break;}
            bytes+=n as u64;if bytes>MAX{return Err("SQLite snapshot exceeds 8 MiB limit".into());}
            sha.update(&buf[..n]);}
        if bytes==0{return Err("Empty SQLite snapshot".into());}
        Ok((bytes,hex::encode(sha.finalize())))
    }
    pub fn backup(r:Backup)->Result<serde_json::Value>{
        let p=profile(&r.profile)?;
        if p.destination.is_some()||!safe_path(&r.destination){return Err("Backup profile/destination mismatch".into());}
        let source=p.source.ok_or("Source required")?;
        let source_identity=private_db(&source)?;
        let proof=ram_proof(&p.ram_stage)?;
        cloud_drive::private_new_target(&r.destination)?;
        private_dir(r.destination.parent().ok_or("Missing archive parent")?)?;
        let stage=tempfile::Builder::new().prefix("mb-sqlite-").tempdir_in(&p.ram_stage)?;
        let db=stage.path().join("snapshot.db");
        if !safe_path(&db){return Err("Unsafe SQLite dot-command path".into());}
        let cmd=format!(".backup {}",db.display());
        diag::observe(Phase::BackupInput,Some("sqlite"),||sqlite(&source,&[".timeout 5000",&cmd],true))?;
        if ram_proof(&p.ram_stage)?!=proof||private_db(&source)?!=source_identity{return Err("Source or RAM stage changed".into());}
        fs::set_permissions(&db,fs::Permissions::from_mode(0o600))?;
        private_db(&db)?;
        // SQLite backup may preserve WAL header flags. Convert only the
        // isolated RAM copy to standalone DELETE journal mode, never source.
        if sqlite(&db,&["PRAGMA journal_mode=DELETE;"],false)?!=b"delete\n"{
            return Err("Snapshot is not a standalone SQLite database".into());
        }
        integrity(&db)?;no_sidecars(&db)?;
        let (bytes,sha)=hash(&mut File::open(&db)?)?;
        let (ciphertext_bytes,ciphertext_sha256)=https_object::encrypt_reader(File::open(&db)?,bytes,&sha,&r.recipient,&r.destination)?;
        diag::record_bytes(Phase::Integrity,Outcome::Success,"sqlite",bytes,0);
        Ok(serde_json::json!({"plugin":"sqlite","direction":"b-in","bytes":bytes,"sha256":sha,
            "ciphertext_bytes":ciphertext_bytes,"ciphertext_sha256":ciphertext_sha256,
            "online_backup":true,"integrity_check":true,"plaintext_stage":"private_nonswappable_ram","stage":"preview"}))
    }
    pub fn restore(r:Restore)->Result<serde_json::Value>{
        let p=profile(&r.profile)?;
        if p.source.is_some()||!safe_path(&r.archive)||!safe_path(&r.identity){return Err("Restore profile mismatch".into());}
        let dest=p.destination.ok_or("New database destination required")?;
        if !safe_path(&dest)||r.confirm!=format!("NEW-SQLITE:{}",dest.display()){return Err("Explicit exact new database confirmation required".into());}
        let parent=dest.parent().ok_or("Missing destination parent")?;
        private_dir(parent)?;
        if fs::symlink_metadata(&dest).is_ok(){return Err("Destination exists".into());}
        no_sidecars(&dest)?;
        let data=cloud_drive::decrypt_pinned_raw(&r.archive,&r.identity,r.bytes,&r.sha256)?;
        let proof=ram_proof(&p.ram_stage)?;
        let stage=tempfile::Builder::new().prefix("mb-sqlite-").tempdir_in(&p.ram_stage)?;
        let db=stage.path().join("verified.db");
        let mut f=OpenOptions::new().write(true).create_new(true).mode(0o600).open(&db)?;
        f.write_all(&data)?;f.sync_all()?;drop(f);
        integrity(&db)?;no_sidecars(&db)?;
        if ram_proof(&p.ram_stage)?!=proof{return Err("RAM stage changed".into());}
        // A private temporary inode in the intended destination filesystem is
        // necessary for atomic create-only publication of the plaintext DB.
        let publish=tempfile::Builder::new().prefix(".mb-sqlite-").tempfile_in(parent)?;
        let mut out=publish.as_file();out.write_all(&data)?;out.sync_all()?;
        no_sidecars(&dest)?;
        fs::hard_link(publish.path(),&dest)?;
        File::open(parent)?.sync_all()?;
        let (n,digest)=hash(&mut File::open(&dest)?)?;
        if n!=r.bytes||digest!=r.sha256.to_ascii_lowercase(){return Err("Independent restored digest mismatch; inspect destination".into());}
        Ok(serde_json::json!({"plugin":"sqlite","direction":"r-out","bytes":n,"sha256":digest,
            "integrity_check":true,"age_authenticated":true,"create_only":true,"independent_readback":true,"stage":"preview"}))
    }
}
fn execute(role:u32,body:&[u8])->Result<serde_json::Value>{
    #[cfg(target_os="linux")]
    {match role{1=>linux::backup(serde_json::from_slice(body)?),4=>linux::restore(serde_json::from_slice(body)?),_=>Err("Unsupported SQLite role".into())}}
    #[cfg(not(target_os="linux"))]
    {let _=(role,body);Err("SQLite worker candidate requires Linux".into())}
}
#[no_mangle]pub extern "C" fn multi_backup_plugin_abi()->u32{1}
#[no_mangle]pub extern "C" fn multi_backup_plugin_probe()->i32{0}
/// # Safety
/// Caller owns valid disjoint input/output buffers.
#[no_mangle]pub unsafe extern "C" fn multi_backup_plugin_execute_v2(role:u32,ptr:*const u8,len:usize,
    out:*mut u8,cap:usize,out_len:*mut usize)->i32{
    if ptr.is_null()||len==0||len>MAX_REQUEST{return 2;}
    let body=unsafe{std::slice::from_raw_parts(ptr,len)};
    match std::panic::catch_unwind(||execute(role,body)){
        Ok(Ok(value))=>unsafe{encode_receipt(&value,out,cap,out_len)},_=>3
    }
}
#[cfg(test)]mod tests{
    #[test]fn rejects_unknown_roles_and_incomplete_requests(){
        for role in 0..=5{assert!(super::execute(role,b"{}").is_err());}
    }
}
