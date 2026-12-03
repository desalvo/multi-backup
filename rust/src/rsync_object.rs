//! Native rsync-over-SSH exact-file read. Plaintext may exist only in
//! explicitly approved owner-private nonswappable RAM staging. No remote
//! writes except dedicated atomic publication, daemon/plaintext transport or arbitrary remote shell.
use crate::{cloud_drive::{backup_digest,private_new_target,private_cipher,create_private_cipher,auth_age,decrypt_pinned_raw},https_object::{encrypt_reader,recover_reader,pinned_copy}};
use serde::Deserialize;
use serde_json::{json,Value};
use std::{fs,io::Write,path::{Path,PathBuf},process::{Command,Stdio}};
use zeroize::Zeroizing;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
const PLAIN:u64=8*1024*1024;const CIPHER:u64=16*1024*1024;
#[derive(Deserialize,Clone)]
#[serde(deny_unknown_fields)]
pub struct Profile{pub host:String,pub port:u16,pub user:String,pub identity_file:PathBuf,pub known_hosts_file:PathBuf,
    pub remote_file:String,pub ram_stage:PathBuf,
    #[serde(default)]pub remote_parent_dev:Option<u64>,#[serde(default)]pub remote_parent_ino:Option<u64>}
fn part(s:&str)->bool{
    !s.is_empty()&&s.len()<=128&&!s.contains("..")&&s.as_bytes()[0].is_ascii_alphanumeric()&&
        s.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'.'|b'-'|b'_'))
}
fn path(s:&str)->bool{s.len()<=1024&&s.strip_prefix('/').is_some_and(|v|v.split('/').all(part))}
fn private_path(p:&Path)->Result<()>{
    if !p.to_str().is_some_and(path)||p.canonicalize()?!=p||!fs::symlink_metadata(p)?.is_file(){
        return Err("Exact safe absolute SSH credential file required".into())
    }
    #[cfg(unix)]{
        use std::os::unix::fs::MetadataExt;
        let m=fs::metadata(p)?;
        if m.uid()!=unsafe{libc::geteuid()}||m.mode()&0o077!=0||m.nlink()!=1{
            return Err("SSH identity and known_hosts must be owner-only ordinary files".into())
        }
    }
    Ok(())
}
impl Profile{
    pub fn load(path:&Path)->Result<Self>{
        let raw=Zeroizing::new(crate::protected_config::read_owner_only(path,16384)?);
        let p:Self=serde_json::from_slice(&raw)?;p.check()?;Ok(p)
    }
    fn check(&self)->Result<()>{
        if !cfg!(target_os="linux")||!part(&self.host)||!part(&self.user)||self.port==0||!path(&self.remote_file)||
            !self.ram_stage.is_absolute()||self.ram_stage.parent().is_none(){
            return Err("Exact Linux SSH endpoint, remote file and private RAM staging required".into())
        }
        private_path(&self.identity_file)?;private_path(&self.known_hosts_file)?;
        Ok(())
    }
    #[cfg(target_os="linux")]
    fn stage_proof(&self)->Result<(u64,u64)>{
        use std::os::unix::fs::MetadataExt;
        if self.ram_stage.canonicalize()?!=self.ram_stage{
            return Err("RAM stage must be a canonical ordinary directory".into())
        }
        let m=fs::symlink_metadata(&self.ram_stage)?;
        if !m.is_dir()||m.uid()!=unsafe{libc::geteuid()}||m.mode()&0o077!=0{
            return Err("RAM stage must be owner-private 0700".into())
        }
        let o=Command::new("findmnt").args(["-n","-T",self.ram_stage.to_str().ok_or("Non-UTF8 RAM stage")?,"-o","FSTYPE,OPTIONS"])
            .env("LC_ALL","C").stdin(Stdio::null()).stderr(Stdio::null()).output()?;
        if !o.status.success()||o.stdout.len()>16384{return Err("Cannot prove non-swappable RAM staging".into())}
        let raw=String::from_utf8(o.stdout)?;let mut f=raw.split_whitespace();
        let kind=f.next().unwrap_or("");let options=f.next().unwrap_or("");
        if !(kind=="ramfs"||kind=="tmpfs"&&options.split(',').any(|v|v=="noswap"))||f.next().is_some(){
            return Err("Only ramfs or tmpfs with explicit noswap is allowed for plaintext rsync staging".into())
        }
        Ok((m.dev(),m.ino()))
    }
    #[cfg(not(target_os="linux"))]
    fn stage_proof(&self)->Result<(u64,u64)>{Err("RAM staging guard only available on Linux".into())}
    fn pull(&self,target:&Path,bytes:u64,rate:Option<u64>)->Result<()>{
        self.check()?;
        let ssh=format!("ssh -F /dev/null -T -p {} -i {} -o BatchMode=yes -o IdentitiesOnly=yes -o StrictHostKeyChecking=yes -o UserKnownHostsFile={} -o GlobalKnownHostsFile=/dev/null -o PasswordAuthentication=no -o KbdInteractiveAuthentication=no -o ForwardAgent=no -o ClearAllForwardings=yes -o ProxyCommand=none -o ProxyJump=none -o PermitLocalCommand=no -o ControlMaster=no -o ConnectTimeout=20",
            self.port,self.identity_file.display(),self.known_hosts_file.display());
        let source=format!("{}@{}:{}",self.user,self.host,self.remote_file);
        let mut cmd=Command::new("rsync");
        cmd.args(["--secluded-args","--no-recursive","--no-links","--no-devices","--no-specials",
            "--no-perms","--no-owner","--no-group","--no-times","--chmod=F600",
            "--timeout=120","--rsync-path=/usr/bin/rsync","--rsh",&ssh,
            &format!("--max-size={bytes}"),&format!("--min-size={bytes}")]);
        if let Some(rate)=rate{
            if rate<1024||rate>1024*1024*1024{return Err("Rsync pacing requires 1 KiB/s..1 GiB/s".into())}
            cmd.arg(format!("--bwlimit={}",rate/1024));
        }
        cmd.arg("--").arg(source).arg(target)
            .env_remove("RSYNC_RSH").env_remove("RSYNC_PROXY").env_remove("SSH_AUTH_SOCK")
            .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        #[cfg(target_os="linux")]{
            use std::os::unix::process::CommandExt;
            // A malicious sender cannot spool more than the independently
            // attested file size, even if it ignores --max-size.
            unsafe{cmd.pre_exec(move||{
                let limit=libc::rlimit{rlim_cur:bytes as libc::rlim_t,rlim_max:bytes as libc::rlim_t};
                if libc::setrlimit(libc::RLIMIT_FSIZE,&limit)!=0{return Err(std::io::Error::last_os_error())}
                Ok(())
            });}
        }
        if !cmd.status()?.success(){return Err("Pinned rsync SSH transfer failed".into())}
        let m=fs::symlink_metadata(target)?;
        if !m.is_file()||m.len()!=bytes{return Err("Rsync did not produce the exact ordinary file".into())}
        Ok(())
    }
}
pub fn read(p:Profile,bytes:u64,sha:&str,dest:&Path,recipient:Option<&str>,identity:Option<&Path>,rate:Option<u64>)->Result<Value>{
    let importing=recipient.is_some();
    if importing==identity.is_some()||bytes==0||bytes>if importing{PLAIN}else{CIPHER}{
        return Err("Bounded single-file rsync role required".into())
    }
    let sha=backup_digest(sha)?;let parent=private_new_target(dest)?;
    p.check()?;let proof=p.stage_proof()?;
    if parent.canonicalize()?.starts_with(&p.ram_stage){return Err("Encrypted output must be separate from ephemeral RAM staging".into())}
    let work=tempfile::tempdir_in(&p.ram_stage)?;let local=work.path().join("payload");
    p.pull(&local,bytes,rate)?;
    if p.stage_proof()?!=proof{return Err("RAM staging filesystem changed".into())}
    let stage=tempfile::tempdir_in(parent)?;let sealed=stage.path().join("sealed.age");
    let file=private_cipher(&local)?;
    let result=if let Some(recipient)=recipient{
        let (cipher_bytes,cipher_sha)=encrypt_reader(file,bytes,&sha,recipient,&sealed)?;
        json!({"plugin":"rsync","direction":"b-in","bytes":bytes,"sha256":sha,"ciphertext_bytes":cipher_bytes,
            "ciphertext_sha256":cipher_sha,"encrypted":true,"ram_only_staging":true,"stage":"preview"})
    }else{
        recover_reader(file,bytes,&sha,identity.ok_or("Missing age identity")?,&sealed)?;
        json!({"plugin":"rsync","direction":"r-in","ciphertext_bytes":bytes,"ciphertext_sha256":sha,
            "age_authenticated":true,"create_only":true,"ram_only_staging":true,"stage":"preview"})
    };
    if p.stage_proof()?!=proof{return Err("RAM staging identity changed before publication".into())}
    fs::hard_link(&sealed,dest)?;Ok(result)
}

// The fixed remote script receives only validated tokens (no user shell code).
// Dedicated POSIX parent, owner-only, exact dev/inode. Atomic hardlink is the
// publication primitive, not rsync's --ignore-existing. No force or delete
// of any existing final object. Failed staging is retained for reconciliation.
const REMOTE:&str=r#"set -euo pipefail
umask 077
mode=$1; parent=$2; stage=$3; target=$4; dev=$5; ino=$6; bytes=$7; sha=$8
test "$(realpath -e -- "$parent")" = "$parent"
test -d "$parent" && test ! -L "$parent"
test "$(stat -c '%d:%i:%u:%a' -- "$parent")" = "$dev:$ino:$(id -u):700"
case "$mode" in
 prepare)
  test ! -e "$target" && test ! -L "$target"
  mkdir -m 700 -- "$stage"
  ;;
 publish)
  test -d "$stage" && test ! -L "$stage"
  test "$(stat -c '%u:%a' -- "$stage")" = "$(id -u):700"
  test -f "$stage/payload" && test ! -L "$stage/payload"
  test "$(stat -c '%s:%u:%a:%h' -- "$stage/payload")" = "$bytes:$(id -u):600:1"
  test "$(sha256sum -- "$stage/payload" | cut -d' ' -f1)" = "$sha"
  sync -f "$stage/payload"
  ln -T -- "$stage/payload" "$target"
  sync -f "$parent"
  ;;
 cleanup)
  test -d "$stage" && test ! -L "$stage"
  test -f "$stage/payload" && test ! -L "$stage/payload"
  test -f "$target" && test ! -L "$target"
  test "$(stat -c '%d:%i' -- "$stage/payload")" = "$(stat -c '%d:%i' -- "$target")"
  test "$(sha256sum -- "$target" | cut -d' ' -f1)" = "$sha"
  rm -- "$stage/payload"
  rmdir -- "$stage"
  sync -f "$parent"
  ;;
 *) exit 2;;
esac
"#;
impl Profile{
    fn confirmation(&self)->Result<String>{
        let d=self.remote_parent_dev.filter(|v|*v>0).ok_or("Pinned remote parent device required")?;
        let i=self.remote_parent_ino.filter(|v|*v>0).ok_or("Pinned remote parent inode required")?;
        Ok(format!("NEW-RSYNC:{}:{}:{}:{d}:{i}:{}",self.host,self.port,self.user,self.remote_file))
    }
    fn ssh_command(&self)->Command{
        let mut c=Command::new("ssh");
        c.args(["-F","/dev/null","-T","-p",&self.port.to_string(),"-i"])
            .arg(&self.identity_file)
            .args(["-o","BatchMode=yes","-o","IdentitiesOnly=yes","-o","StrictHostKeyChecking=yes","-o"])
            .arg(format!("UserKnownHostsFile={}",self.known_hosts_file.display()))
            .args(["-o","GlobalKnownHostsFile=/dev/null","-o","PasswordAuthentication=no","-o","KbdInteractiveAuthentication=no",
                "-o","ForwardAgent=no","-o","ClearAllForwardings=yes","-o","ProxyCommand=none","-o","ProxyJump=none","-o","PermitLocalCommand=no",
                "-o","ControlMaster=no","-o","ConnectTimeout=20","--"])
            .arg(format!("{}@{}",self.user,self.host)).env_remove("SSH_AUTH_SOCK");
        c
    }
    fn remote(&self,mode:&str,stage:&str,bytes:u64,sha:&str)->Result<()>{
        let parent=self.remote_file.rsplit_once('/').ok_or("Expected remote parent")?.0;
        if !path(parent)||!path(stage)||!stage.starts_with(&format!("{parent}/mb-stage-"))||
           !matches!(mode,"prepare"|"publish"|"cleanup")||backup_digest(sha)?!=sha{
            return Err("Invalid fixed remote publication tokens".into())
        }
        let d=self.remote_parent_dev.ok_or("Missing pinned remote device")?.to_string();
        let i=self.remote_parent_ino.ok_or("Missing pinned remote inode")?.to_string();
        let mut child=self.ssh_command().args(["bash","-s","--",mode,parent,stage,&self.remote_file,&d,&i,&bytes.to_string(),sha])
            .stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
        let written=(||->Result<()>{child.stdin.take().ok_or("Missing remote control input")?.write_all(REMOTE.as_bytes())?;Ok(())})();
        if written.is_err(){let _=child.kill();}
        let exit=child.wait()?;written?;
        if !exit.success(){return Err("Remote create-only publication not confirmed; inspect dedicated namespace before retry".into())}
        Ok(())
    }
    fn push(&self,local:&Path,stage:&str,rate:Option<u64>)->Result<()>{
        let ssh=format!("ssh -F /dev/null -T -p {} -i {} -o BatchMode=yes -o IdentitiesOnly=yes -o StrictHostKeyChecking=yes -o UserKnownHostsFile={} -o GlobalKnownHostsFile=/dev/null -o PasswordAuthentication=no -o KbdInteractiveAuthentication=no -o ForwardAgent=no -o ClearAllForwardings=yes -o ProxyCommand=none -o ProxyJump=none -o PermitLocalCommand=no -o ControlMaster=no -o ConnectTimeout=20",
            self.port,self.identity_file.display(),self.known_hosts_file.display());
        let target=format!("{}@{}:{stage}/payload",self.user,self.host);
        let mut c=Command::new("rsync");
        c.args(["--secluded-args","--no-recursive","--no-links","--no-devices","--no-specials","--no-owner","--no-group","--no-times",
            "--perms","--chmod=F600","--timeout=120","--rsync-path=/usr/bin/rsync","--rsh",&ssh]);
        if let Some(rate)=rate{
            if rate<1024||rate>1024*1024*1024{return Err("Rsync pacing requires 1 KiB/s..1 GiB/s".into())}
            c.arg(format!("--bwlimit={}",rate/1024));
        }
        if !c.arg("--").arg(local).arg(target).env_remove("RSYNC_RSH").env_remove("RSYNC_PROXY").env_remove("SSH_AUTH_SOCK")
            .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status()?.success(){
            return Err("Rsync staged upload failed; no final publication".into())
        }
        Ok(())
    }
}
pub fn write(p:Profile,archive:&Path,identity:&Path,bytes:u64,sha:&str,confirm:&str,restore:bool,rate:Option<u64>)->Result<Value>{
    p.check()?;let proof=p.stage_proof()?;
    let name=p.remote_file.rsplit_once('/').ok_or("Missing remote filename")?.1;
    if confirm!=p.confirmation()?||bytes==0||bytes>if restore{PLAIN}else{CIPHER}||
       (restore&&!name.starts_with("restored-"))||(!restore&&(!name.starts_with("archive-")||!name.ends_with(".age"))){
        return Err("Exact new remote rsync filename, parent and role confirmation required".into())
    }
    let sha=backup_digest(sha)?;
    let work=tempfile::Builder::new().prefix("mb-stage-").tempdir_in(&p.ram_stage)?;
    let local=work.path().join("payload");let mut out=create_private_cipher(&local)?;
    if restore{
        let plain=decrypt_pinned_raw(archive,identity,bytes,&sha)?;out.write_all(plain.as_slice())?;
    }else{
        pinned_copy(private_cipher(archive)?,&mut out,bytes,&sha)?;
    }
    out.sync_all()?;drop(out);
    if !restore{auth_age(&local,identity)?;}
    if p.stage_proof()?!=proof{return Err("Local RAM staging identity changed".into())}
    let stage_name=work.path().file_name().and_then(|v|v.to_str()).filter(|v|part(v)).ok_or("Invalid generated staging name")?;
    let parent=p.remote_file.rsplit_once('/').ok_or("Missing remote parent")?.0;
    let stage=format!("{parent}/{stage_name}");
    p.remote("prepare",&stage,bytes,&sha)?;
    p.push(&local,&stage,rate)?;
    p.remote("publish",&stage,bytes,&sha)?;
    let readback=work.path().join("readback");
    p.pull(&readback,bytes,rate)?;
    pinned_copy(private_cipher(&readback)?,std::io::sink(),bytes,&sha)?;
    if p.stage_proof()?!=proof{return Err("RAM staging changed during readback".into())}
    p.remote("cleanup",&stage,bytes,&sha)?;
    Ok(json!({"plugin":"rsync","direction":if restore{"r-out"}else{"b-out"},"bytes":bytes,"sha256":sha,
        "encrypted":!restore,"create_only":true,"atomic_hardlink_publication":true,"independent_readback":true,
        "ram_only_local_staging":true,"stage":"preview"}))
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn rsync_rejects_shell_and_path_injection(){
        assert!(path("/home/user/backup.bin"));assert!(!path("/home/user/../x"));
        assert!(!path("/home/user/x;id"));assert!(!path("/home/user/x y"));
        assert!(!part("-oProxyCommand"));assert!(!part("user@host"));
    }
}
