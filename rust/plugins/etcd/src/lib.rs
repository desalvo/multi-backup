//! Signed etcd v3 snapshot candidate: pinned cluster, mTLS, isolated new data dir.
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
    use multi_backup_core::plugin_diagnostics::{self as diag,Phase,Outcome};
    use std::{fs,path::Path,ffi::CString,os::unix::{ffi::OsStrExt,fs::MetadataExt},process::Command};
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Source{ram_stage:PathBuf,endpoint:String,cluster_id:u64,ca:PathBuf,cert:PathBuf,key:PathBuf}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Target{ram_stage:PathBuf,destination:PathBuf,name:String,peer_url:String,cluster_token:String}
    fn loopback_https(value:&str)->bool{
        value.strip_prefix("https://127.0.0.1:").is_some_and(|v|v.parse::<u16>().is_ok_and(|p|p>1024)&&v.bytes().all(|b|b.is_ascii_digit()))
    }
    fn token(v:&str)->bool{!v.is_empty()&&v.len()<=128&&v.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'-'|b'_'))}
    fn credential(path:&Path)->Result<()>{
        c::parent(path)?;let m=fs::symlink_metadata(path)?;
        if !m.is_file()||m.uid()!=unsafe{libc::geteuid()}||m.mode()&0o077!=0||m.nlink()!=1||m.len()==0||m.len()>65536{
            return Err("Invalid owner-private TLS credential".into());
        }
        Ok(())
    }
    fn ctl()->Command{let mut cmd=Command::new("/usr/bin/etcdctl");cmd.env("ETCDCTL_API","3");cmd}
    fn remote(p:&Source)->Result<Command>{
        if !loopback_https(&p.endpoint)||p.cluster_id==0{return Err("Pinned loopback mTLS cluster required".into());}
        for path in [&p.ca,&p.cert,&p.key]{credential(path)?;}
        let mut cmd=ctl();
        cmd.arg(format!("--endpoints={}",p.endpoint)).arg("--dial-timeout=5s").arg("--command-timeout=60s")
            .arg("--cacert").arg(&p.ca).arg("--cert").arg(&p.cert).arg("--key").arg(&p.key);
        Ok(cmd)
    }
    fn cluster(p:&Source)->Result<()>{
        let mut cmd=remote(p)?;cmd.args(["--write-out=json","endpoint","status"]);
        let raw=c::run(cmd)?;let v:serde_json::Value=serde_json::from_slice(&raw)?;
        let a=v.as_array().ok_or("Invalid endpoint status")?;
        if a.len()!=1||a[0]["Status"]["header"]["cluster_id"].as_u64()!=Some(p.cluster_id){return Err("Cluster identity mismatch".into());}
        Ok(())
    }
    fn offline()->Command{
        if Path::new("/usr/bin/etcdutl").is_file(){Command::new("/usr/bin/etcdutl")}else{ctl()}
    }
    fn check(path:&Path)->Result<()>{
        c::open_snapshot(path)?;
        let mut cmd=offline();cmd.arg("--write-out=json").args(["snapshot","status"]).arg(path);
        let v:serde_json::Value=serde_json::from_slice(&c::run(cmd)?)?;
        if v["revision"].as_u64().unwrap_or(0)==0||v["totalSize"].as_u64().unwrap_or(0)==0{
            return Err("Invalid native snapshot status".into());
        }
        Ok(())
    }
    pub fn backup(r:Backup)->Result<serde_json::Value>{
        let p:Source=c::profile(&r.profile)?;diag::observe(Phase::Authorization,Some("etcd"),||cluster(&p))?;
        let proof=c::ram_proof(&p.ram_stage)?;
        c::parent(&r.destination)?;c::absent(&r.destination)?;
        let stage=tempfile::Builder::new().prefix("mb-etcd-").tempdir_in(&p.ram_stage)?;
        let file=stage.path().join("snapshot.db");
        let mut cmd=remote(&p)?;cmd.args(["snapshot","save"]).arg(&file);diag::observe(Phase::Transfer,Some("etcd"),||c::run(cmd))?;
        if c::ram_proof(&p.ram_stage)?!=proof{return Err("RAM stage changed".into());}
        cluster(&p)?;diag::observe(Phase::Integrity,Some("etcd"),||check(&file))?;
        let (bytes,sha256,ciphertext_bytes,ciphertext_sha256)=diag::observe(Phase::Verify,Some("etcd"),||c::seal(&file,&r.destination,&r.recipient))?;
        diag::record_bytes(Phase::Transfer,Outcome::Success,"etcd",bytes,0);
        Ok(serde_json::json!({"plugin":"etcd","direction":"b-in","bytes":bytes,"sha256":sha256,
            "ciphertext_bytes":ciphertext_bytes,"ciphertext_sha256":ciphertext_sha256,
            "native_snapshot":true,"cluster_pinned":true,"stage":"preview"}))
    }
    pub fn restore(r:Restore)->Result<serde_json::Value>{
        let p:Target=c::profile(&r.profile)?;
        if !loopback_https(&p.peer_url)||!token(&p.name)||!token(&p.cluster_token)||
           r.confirm!=format!("NEW-ETCD-DIR:{}",p.destination.display()){
            return Err("Exact isolated single-member restore confirmation required".into());
        }
        let parent=c::parent(&p.destination)?;c::absent(&p.destination)?;
        let proof=c::ram_proof(&p.ram_stage)?;
        let data=diag::observe(Phase::Integrity,Some("etcd"),||c::decrypt(&r.archive,&r.identity,r.bytes,&r.sha256))?;
        let ram=tempfile::Builder::new().prefix("mb-etcd-").tempdir_in(&p.ram_stage)?;
        let file=ram.path().join("verified.db");c::write_new(&file,&data)?;check(&file)?;
        if c::ram_proof(&p.ram_stage)?!=proof{return Err("RAM stage changed".into());}
        // Native restore creates a fresh member, never contacts the old cluster.
        // Plaintext member data is intentionally written in the chosen private target filesystem.
        let stage=tempfile::Builder::new().prefix(".mb-etcd-").tempdir_in(parent)?;
        let member=stage.path().join("member-data");
        let mut cmd=offline();
        cmd.args(["snapshot","restore"]).arg(&file).arg("--data-dir").arg(&member)
            .arg("--name").arg(&p.name).arg("--initial-advertise-peer-urls").arg(&p.peer_url)
            .arg("--initial-cluster").arg(format!("{}={}",p.name,p.peer_url))
            .arg("--initial-cluster-token").arg(&p.cluster_token);
        // etcd preallocates native WAL segments (normally 64 MiB).
        // Keep the 8 MiB snapshot cap but allow bounded native output segments.
        diag::observe(Phase::RestoreOutput,Some("etcd"),||c::run_with_limit(cmd,128*1024*1024))?;
        let db=member.join("member/snap/db");
        let m=fs::symlink_metadata(&db)?;
        if !m.is_file()||m.uid()!=unsafe{libc::geteuid()}||m.len()==0||m.mode()&0o077!=0{
            return Err("Restored backend missing or unsafe".into());
        }
        let from=CString::new(member.as_os_str().as_bytes())?;
        let to=CString::new(p.destination.as_os_str().as_bytes())?;
        if unsafe{libc::renameat2(libc::AT_FDCWD,from.as_ptr(),libc::AT_FDCWD,to.as_ptr(),libc::RENAME_NOREPLACE)}!=0{
            return Err(std::io::Error::last_os_error().into());
        }
        fs::File::open(parent)?.sync_all()?;
        Ok(serde_json::json!({"plugin":"etcd","direction":"r-out","bytes":r.bytes,"sha256":r.sha256,
            "age_authenticated":true,"native_restore":true,"create_only":true,
            "isolated_single_member":true,"stage":"preview"}))
    }
}
fn execute(role:u32,body:&[u8])->Result<serde_json::Value>{
    #[cfg(target_os="linux")]
    {match role{1=>linux::backup(serde_json::from_slice(body)?),4=>linux::restore(serde_json::from_slice(body)?),_=>Err("Unsupported etcd role".into())}}
    #[cfg(not(target_os="linux"))]
    {let _=(role,body);Err("etcd snapshot worker candidate requires Linux".into())}
}
#[no_mangle]pub extern "C" fn multi_backup_plugin_abi()->u32{1}
#[no_mangle]pub extern "C" fn multi_backup_plugin_probe()->i32{0}
/// # Safety
/// Caller owns valid disjoint input and output buffers.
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
