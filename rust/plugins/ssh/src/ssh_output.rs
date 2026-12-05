//! Native SSH/SCP B-Out: encrypted archives, strict pinned host key,
//! create-only remote reservation and independent remote SHA256 readback.
//! Never runs remote arbitrary user-provided command text or SCP overwrite.
//! A dedicated SFTP-only path uses a fresh remote directory and bounded downloads.
//! Assumes the remote account/directory is not writable by untrusted principals.
use multi_backup_core::{archive,protected_config,execution_policy::{ExecutionLimits,ThrottledReader}};
use serde::{Deserialize,Serialize};
use sha2::{Digest,Sha256};
use std::{fs::{self,File,OpenOptions},io::{Read,Write},
          path::{Path,PathBuf},process::{Command,Stdio}};
use tempfile::TempDir;
use zeroize::{Zeroize,Zeroizing};
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[derive(Debug,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config{
    pub host:String,pub port:u16,pub user:String,
    pub identity_file:PathBuf,pub known_hosts_file:PathBuf,
    pub remote_directory:String,
    #[serde(default)]pub transport:Option<String>,
    #[serde(default)]pub max_transfer_bps:Option<u64>
}
#[derive(Serialize)]
pub struct Receipt{
    pub provider:&'static str,pub remote_directory:String,
    pub archive:String,pub bytes:u64,pub sha256:String,
    pub encrypted:bool,pub create_only:bool,
    pub independent_remote_readback:bool,pub restored_members:usize
}
fn ident(s:&str,max:usize)->bool{
    !s.is_empty()&&s.len()<=max&&s.as_bytes()[0].is_ascii_alphanumeric()&&
    s.bytes().all(|c|c.is_ascii_alphanumeric()||matches!(c,b'.'|b'_'|b'-'))
}
fn path(s:&str)->bool{
    s.starts_with('/')&&s.len()>1&&s.len()<1024&&
    s.split('/').skip(1).all(|x|ident(x,128)) &&
    !s.contains("//")&&!s.contains("..")
}
fn archive_name(s:&str)->bool{
    s.ends_with(".tar.gz.age")&&s.len()>11&&s.len()<=180&&
    !s.contains("..")&&ident(&s[..s.len()-".tar.gz.age".len()],160)
}
const MAX_ARCHIVE:u64=110*1024*1024*1024;
fn batch_path(path:&Path)->Result<String>{
    let p=path.to_str().ok_or("Non-UTF8 SFTP local path")?;
    if p.is_empty()||p.chars().any(|c|c.is_control()||matches!(c,'"'|'\\')){return Err("Unsafe SFTP local path".into());}
    Ok(format!("\"{p}\""))
}
fn secret(path:&Path)->Result<()>{
    let meta=fs::symlink_metadata(path)?;
    let p=path.to_str().ok_or("Non-UTF8 SSH identity path")?;
    if p.chars().any(|c|c.is_control()||c=='%'||c=='"'){return Err("Unsafe OpenSSH option path".into());}
    if !path.is_absolute()||!meta.file_type().is_file()||meta.file_type().is_symlink()||
       meta.len()==0 {
        return Err("SSH source secrets must be existing regular absolute files".into());
    }
    #[cfg(unix)]{
        use std::os::unix::fs::{PermissionsExt,MetadataExt};
        if meta.permissions().mode()&0o077!=0||meta.uid()!=unsafe{libc::geteuid()}||meta.nlink()!=1{
            return Err("SSH private key and known_hosts must be 0600".into());
        }
    }
    Ok(())
}
impl Config{
    pub fn load(path:&Path)->Result<Self>{
        let b=Zeroizing::new(protected_config::read_owner_only(path,16_384)?);
        let c:Self=serde_json::from_slice(&b)?;
        c.validate()?;Ok(c)
    }
    fn validate(&self)->Result<()>{
        if !ident(&self.host,253)||!ident(&self.user,64)||self.port==0||
           !path(&self.remote_directory){
            return Err("SSH B-Out requires pinned host, user, port and safe absolute base directory".into());
        }
        if let Some(t)=self.transport.as_deref(){
            if !matches!(t,"ssh"|"sftp"){
                return Err("SSH B-Out transport must be ssh or sftp".into());
            }
        }
        #[cfg(not(unix))] if self.is_sftp(){return Err("Bounded SFTP operation requires Unix execution node".into());}
        self.limits().validate()?;
        secret(&self.identity_file)?;
        secret(&self.known_hosts_file)?;
        Ok(())
    }
    fn limits(&self)->ExecutionLimits{ExecutionLimits{max_transfer_bytes_per_sec:self.max_transfer_bps,..Default::default()}}
    fn ssh_command(&self)->Result<Command>{
        self.validate()?;
        let mut cmd=Command::new("/usr/bin/ssh");
        cmd.args(["-F","none","-T","-p"]).arg(self.port.to_string())
            .arg("-i").arg(&self.identity_file);
        for flag in ["BatchMode=yes","StrictHostKeyChecking=yes",
          "IdentitiesOnly=yes","PreferredAuthentications=publickey",
          "PasswordAuthentication=no","NumberOfPasswordPrompts=0",
          "ConnectTimeout=15","ServerAliveInterval=15","ServerAliveCountMax=3",
          "ForwardAgent=no","ForwardX11=no","ClearAllForwardings=yes",
          "PermitLocalCommand=no","ControlMaster=no","LogLevel=ERROR",
          "GlobalKnownHostsFile=none"]{
            cmd.arg("-o").arg(flag);
        }
        cmd.arg("-o").arg(format!("UserKnownHostsFile=\"{}\"",self.known_hosts_file.display()));
        cmd.stderr(Stdio::null()).stdout(Stdio::piped());
        Ok(cmd)
    }
    fn ssh(&self,remote:&str)->Result<Command>{
        let mut cmd=self.ssh_command()?;
        cmd.arg(format!("{}@{}",self.user,self.host)).arg(remote);
        Ok(cmd)
    }
    fn sftp_subsystem(&self)->Result<Command>{
        let mut cmd=self.ssh_command()?;
        cmd.arg("-s").arg(format!("{}@{}",self.user,self.host)).arg("sftp");
        Ok(cmd)
    }
    fn sftp(&self,batch:&str,max_download:Option<u64>)->Result<()>{
        self.validate()?;
        let mut process=Command::new("/usr/bin/sftp");
        process.args(["-F","none","-b","-","-P"]).arg(self.port.to_string())
            .arg("-i").arg(&self.identity_file);
        if let Some(rate)=self.max_transfer_bps{process.arg("-l").arg((rate/128).min(u32::MAX as u64).to_string());}
        for flag in ["BatchMode=yes","StrictHostKeyChecking=yes",
            "IdentitiesOnly=yes","PreferredAuthentications=publickey",
            "PasswordAuthentication=no","ConnectTimeout=15","ForwardAgent=no",
            "ServerAliveInterval=15","ServerAliveCountMax=3","ControlMaster=no",
            "ClearAllForwardings=yes","PermitLocalCommand=no",
            "LogLevel=ERROR","GlobalKnownHostsFile=none"]{
            process.arg("-o").arg(flag);
        }
        process.arg("-o").arg(format!("UserKnownHostsFile={}",self.known_hosts_file.display()));
        process.arg(format!("{}@{}",self.user,self.host))
            .stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null());
        // Bound downloaded ciphertext even if the remote server lies about
        // the size. Unix child-only limit; do not mutate the host limit.
        #[cfg(unix)] if let Some(n)=max_download{
            use std::os::unix::process::CommandExt;
            unsafe{process.pre_exec(move||{
                let lim=libc::rlimit{rlim_cur:n as libc::rlim_t,rlim_max:n as libc::rlim_t};
                if libc::setrlimit(libc::RLIMIT_FSIZE,&lim)!=0{return Err(std::io::Error::last_os_error());}
                Ok(())
            });}
        }
        #[cfg(not(unix))] if max_download.is_some(){
            return Err("Bounded SFTP downloads currently require a Unix execution node".into());
        }
        let mut child=process.spawn()?;
        let written=(||->Result<()>{
            child.stdin.as_mut().ok_or("SFTP batch stdin absent")?
                .write_all(batch.as_bytes())?;
            Ok(())
        })();
        drop(child.stdin.take());
        if written.is_err(){let _=child.kill();let _=child.wait();return written;}
        if !child.wait()?.success(){return Err("Pinned SFTP batch refused; no overwrite or shell fallback".into());}
        Ok(())
    }
    fn is_sftp(&self)->bool{self.transport.as_deref()==Some("sftp")}
    fn new_path(&self,name:&str)->Result<(String,String,String)>{
        if !archive_name(name){return Err("Unsafe SSH ciphertext archive filename".into());}
        let dirname=&name[..name.len()-".tar.gz.age".len()];
        let folder=format!("{}/{}",self.remote_directory,dirname);
        let ciphertext=format!("{folder}/{name}");
        let marker=format!("{ciphertext}.sha256");
        Ok((folder,ciphertext,marker))
    }
}
fn run(c:&Config,cmd:&str)->Result<()>{
    let state=c.ssh(cmd)?.stdin(Stdio::null()).output()?;
    if !state.status.success(){return Err("Remote SSH operation failed; no overwrite fallback".into());}
    Ok(())
}
fn upload(c:&Config,destination:&str,source:&Path)->Result<()>{
    let mut ssh=c.ssh(&format!("set -Ceu; umask 077; cat > {destination}"))?;
    let mut proc=ssh.stdin(Stdio::piped()).spawn()?;
    let input=File::open(source)?;
    let put=(||->Result<()>{
        let stream=proc.stdin.as_mut().ok_or("SSH upload pipe absent")?;
        let mut reader=ThrottledReader::new(input,c.limits())?;
        std::io::copy(&mut reader,stream)?;
        Ok(())
    })();
    drop(proc.stdin.take());
    if put.is_err(){let _=proc.kill();let _=proc.wait();return put;}
    if !proc.wait()?.success(){return Err("SSH remote create-only upload failed".into());}
    Ok(())
}
fn readback(c:&Config,source:&str,max:u64)->Result<(u64,String)>{
    let mut child=c.ssh(&format!("set -eu; cat {source}"))?.stdin(Stdio::null()).spawn()?;
    let result=(||->Result<(u64,String)>{
        let mut stdout=ThrottledReader::new(child.stdout.take().ok_or("SSH GET pipe missing")?,c.limits())?;
        let mut sha=Sha256::new();let mut total=0u64;let mut buf=[0u8;65536];
        loop{
            let n=stdout.read(&mut buf)?;
            if n==0{break;}
            total=total.checked_add(n as u64).ok_or("Remote readback size overflow")?;
            if total>max{return Err("Remote SSH archive exceeded pinned size".into());}
            sha.update(&buf[..n]);
        }
        Ok((total,hex::encode(sha.finalize())))
    })();
    if result.is_err(){let _=child.kill();}
    let status=child.wait()?;
    if !status.success(){return Err("SSH independent remote GET failed".into());}
    result
}
fn hash_file(file:&Path)->Result<(u64,String)>{
    let mut sha=Sha256::new();let mut input=File::open(file)?;
    let mut total=0u64;let mut buf=[0u8;65536];
    loop{let n=input.read(&mut buf)?;if n==0{break;}
        total=total.checked_add(n as u64).ok_or("Encrypted archive byte count overflow")?;
        sha.update(&buf[..n]);}
    Ok((total,hex::encode(sha.finalize())))
}
pub fn backup(c:&Config,source:&Path,name:&str,recipient:&str,identity:&Path)->Result<Receipt>{
    c.validate()?;let (folder,ciphertext,marker)=c.new_path(name)?;
    let temp=TempDir::new()?;
    let local=temp.path().join(name);
    let members=archive::create(source,&local,recipient,"multi-backup/ssh-native")?;
    if archive::verify(&local,identity)?!=members{
        return Err("SSH B-Out local ciphertext identity verification failed".into());
    }
    let (size,sha)=hash_file(&local)?;
    if size==0||size>MAX_ARCHIVE{return Err("Encrypted SSH archive size exceeds bound".into());}
    // Atomically reserve ONE NEW remote directory. No --force, no rm.
    // This fails if another backup already owns the basename.
    let (remote_size,remote_sha)=if c.is_sftp(){
        c.sftp(&format!("mkdir {folder}\nchmod 0700 {folder}\nput {} {ciphertext}\n",batch_path(&local)?),None)?;
        let remote_copy=temp.path().join("downloaded.tar.gz.age");
        c.sftp(&format!("get {ciphertext} {}\n",batch_path(&remote_copy)?),Some(size))?;
        hash_file(&remote_copy)?
    }else{
        run(c,&format!("set -eu; umask 077; test -d {} && test ! -L {}; mkdir -m 0700 {}",
           c.remote_directory,c.remote_directory,folder))?;
        upload(c,&ciphertext,&local)?;
        readback(c,&ciphertext,size)?
    };
    if size!=remote_size||sha!=remote_sha{
        return Err("Remote SSH independently downloaded ciphertext differs".into());
    }
    let side=PathBuf::from(format!("{}.sha256",local.display()));
    // archive::create already produces the authoritative SHA sidecar.
    // Never truncate or recreate it after local ciphertext verification.
    let side_text=fs::read_to_string(&side)?;
    if side_text.split_whitespace().next()!=Some(&sha){
        return Err("SSH upload sidecar did not match independently hashed ciphertext".into());
    }
    let (m_size,m_sha)=hash_file(&side)?;
    let remote_marker=if c.is_sftp(){
        c.sftp(&format!("put {} {marker}\n",batch_path(&side)?),None)?;
        let marker_copy=temp.path().join("readback.sha256");
        c.sftp(&format!("get {marker} {}\n",batch_path(&marker_copy)?),Some(m_size))?;
        hash_file(&marker_copy)?
    }else{
        upload(c,&marker,&side)?;
        readback(c,&marker,m_size)?
    };
    if remote_marker!=(m_size,m_sha){
        return Err("Remote SSH checksum marker failed independent readback".into());
    }
    Ok(Receipt{provider:if c.is_sftp(){"sftp"}else{"ssh"},remote_directory:folder,archive:name.into(),
        bytes:size,sha256:sha,encrypted:true,create_only:true,
        independent_remote_readback:true,restored_members:members})
}
pub fn restore(c:&Config,name:&str,identity:&Path,destination:&Path)->Result<usize>{
    c.validate()?;let (_,ciphertext,marker)=c.new_path(name)?;
    if !destination.is_absolute()||fs::symlink_metadata(destination).is_ok(){
        return Err("SSH encrypted recovery requires NEW absolute destination".into());
    }
    let temp=TempDir::new()?;let local=temp.path().join(name);
    let bytes_from_marker=if c.is_sftp(){
        let local_marker=temp.path().join("remote.sha256");
        c.sftp(&format!("get {marker} {}\n",batch_path(&local_marker)?),Some(4096))?;
        let b=fs::read(local_marker)?;
        if b.len()>4096{return Err("SFTP checksum marker too large".into());}
        b
    }else{
        let mut proc=c.ssh(&format!("set -eu; cat {marker}"))?.stdin(Stdio::null()).spawn()?;
        let mut result=Vec::new();
        let collected=proc.stdout.take().ok_or("SSH marker pipe missing")?
            .take(4097).read_to_end(&mut result);
        let status=proc.wait()?;
        collected?;
        if !status.success()||result.len()>4096{return Err("No verified remote marker".into());}
        result
    };
    let str_marker=String::from_utf8(bytes_from_marker)?;
    let expected=str_marker.split_whitespace().next().ok_or("Missing SSH marker SHA256")?;
    if expected.len()!=64||!expected.bytes().all(|b|b.is_ascii_hexdigit()){
        return Err("Invalid SSH marker format".into());
    }
    if c.is_sftp(){
        c.sftp(&format!("get {ciphertext} {}\n",batch_path(&local)?),Some(MAX_ARCHIVE))?;
    }else{
        let mut proc=c.ssh(&format!("set -eu; cat {ciphertext}"))?.stdin(Stdio::null()).spawn()?;
        let mut dest=OpenOptions::new().write(true).create_new(true).open(&local)?;
        let mut reader=ThrottledReader::new(proc.stdout.take().ok_or("SSH GET pipe missing")?,c.limits())?.take(MAX_ARCHIVE+1);
        let copied=std::io::copy(&mut reader,&mut dest);
        drop(reader);
        if copied.as_ref().map_or(true,|n|*n>MAX_ARCHIVE){let _=proc.kill();let _=proc.wait();return Err("SSH remote download exceeded bound or failed".into());}
        let count=copied?;
        dest.sync_all()?;drop(dest);
        if count>MAX_ARCHIVE||!proc.wait()?.success(){
            return Err("SSH remote archive read failed or exceeded size limit".into());
        }
    }
    let (size,sha)=hash_file(&local)?;
    if size==0||size>MAX_ARCHIVE||sha!=expected.to_ascii_lowercase(){return Err("SSH remote marker failed SHA256 integrity".into());}
    let side=PathBuf::from(format!("{}.sha256",local.display()));
    let mut local_side=OpenOptions::new().write(true).create_new(true).open(&side)?;
    local_side.write_all(str_marker.as_bytes())?;
    local_side.sync_all()?;
    drop(local_side);
    let members=archive::verify(&local,identity)?;
    let entries=archive::extract(&local,identity,destination)?;
    if members!=entries.len(){return Err("SSH restore verified member count mismatch".into());}
    Ok(members)
}
// Small strict SFTP v3 client for a bounded plaintext R-Out. Use OpenSSH
// solely as pinned authenticated transport; never use a shell, SCP fallback,
// local plaintext tempfile, or ordinary SFTP put (which can truncate).
struct SftpSession { child:std::process::Child, id:u32 }
fn wire_string(buf:&mut Vec<u8>,s:&[u8]){
    buf.extend_from_slice(&(s.len() as u32).to_be_bytes());buf.extend_from_slice(s);
}
fn wire_u32(b:&[u8])->Result<u32>{
    Ok(u32::from_be_bytes(b.get(..4).ok_or("Truncated SFTP integer")?.try_into()?))
}
fn wire_read_string(b:&[u8],cap:usize)->Result<&[u8]>{
    let n=wire_u32(b)? as usize;
    if n>cap||b.len()!=n+4{return Err("Malformed or oversized SFTP string".into());}
    Ok(&b[4..])
}
impl Drop for SftpSession{
    fn drop(&mut self){let _=self.child.kill();let _=self.child.wait();}
}
impl SftpSession{
    fn connect(c:&Config)->Result<Self>{
        let child=c.sftp_subsystem()?.stdin(Stdio::piped()).spawn()?;
        let mut s=Self{child,id:0};
        s.send(1,&3u32.to_be_bytes())?;
        let (kind,p)=s.recv()?;
        if kind!=2||wire_u32(&p)?!=3{return Err("SFTP server must negotiate protocol version 3".into());}
        Ok(s)
    }
    fn send(&mut self,kind:u8,payload:&[u8])->Result<()>{
        if payload.len()>128*1024{return Err("SFTP request exceeds bound".into());}
        let input=self.child.stdin.as_mut().ok_or("Missing SFTP stdin")?;
        input.write_all(&((payload.len()+1) as u32).to_be_bytes())?;
        input.write_all(&[kind])?;input.write_all(payload)?;input.flush()?;Ok(())
    }
    fn recv(&mut self)->Result<(u8,Zeroizing<Vec<u8>>)>{
        let out=self.child.stdout.as_mut().ok_or("Missing SFTP stdout")?;
        let mut size=[0u8;4];out.read_exact(&mut size)?;
        let n=u32::from_be_bytes(size) as usize;
        if !(1..=128*1024).contains(&n){return Err("SFTP response outside packet bound".into());}
        let mut kind=[0u8;1];out.read_exact(&mut kind)?;
        let mut payload=Zeroizing::new(vec![0u8;n-1]);out.read_exact(payload.as_mut_slice())?;
        Ok((kind[0],payload))
    }
    fn request(&mut self,kind:u8,body:&[u8])->Result<(u8,Zeroizing<Vec<u8>>)>{
        self.id=self.id.checked_add(1).ok_or("SFTP request ID overflow")?;
        let mut packet=Zeroizing::new(Vec::with_capacity(body.len()+4));
        packet.extend_from_slice(&self.id.to_be_bytes());packet.extend_from_slice(body);
        self.send(kind,packet.as_slice())?;
        let (k,mut response)=self.recv()?;
        if wire_u32(&response)?!=self.id{return Err("SFTP response ID mismatch".into());}
        // Retain zeroization on all plaintext-containing packets.
        let payload=Zeroizing::new(response[4..].to_vec());response.zeroize();
        Ok((k,payload))
    }
    fn ok(&mut self,kind:u8,body:&[u8])->Result<()>{
        let (k,r)=self.request(kind,body)?;
        if k!=101||wire_u32(&r)?!=0{return Err("SFTP operation rejected; inspect target, do not overwrite".into());}
        Ok(())
    }
    fn open(&mut self,name:&str,create:bool)->Result<Vec<u8>>{
        let mut p=Vec::new();wire_string(&mut p,name.as_bytes());
        // SSH_FXF_WRITE | CREAT | EXCL, deliberately NO TRUNC.
        let flags:u32=if create{2|8|32}else{1};
        p.extend_from_slice(&flags.to_be_bytes());
        if create{p.extend_from_slice(&4u32.to_be_bytes());p.extend_from_slice(&0o600u32.to_be_bytes());}
        else{p.extend_from_slice(&0u32.to_be_bytes());}
        let (k,r)=self.request(3,&p)?;
        if k!=102{return Err("SFTP exclusive open/read rejected; no overwrite fallback".into());}
        let handle=wire_read_string(&r,256)?;
        if handle.is_empty(){return Err("Empty SFTP handle".into());}
        Ok(handle.to_vec())
    }
    fn write_at(&mut self,h:&[u8],offset:u64,data:&[u8])->Result<()>{
        let mut p=Zeroizing::new(Vec::new());wire_string(&mut p,h);
        p.extend_from_slice(&offset.to_be_bytes());wire_string(&mut p,data);
        self.ok(6,p.as_slice())
    }
    fn read_at(&mut self,h:&[u8],offset:u64,size:u32)->Result<Option<Zeroizing<Vec<u8>>>>{
        let mut p=Vec::new();wire_string(&mut p,h);p.extend_from_slice(&offset.to_be_bytes());
        p.extend_from_slice(&size.to_be_bytes());
        let (k,r)=self.request(5,&p)?;
        if k==101&&wire_u32(&r)?==1{return Ok(None);}
        if k!=103{return Err("SFTP independent readback failed".into());}
        let data=wire_read_string(&r,size as usize)?;
        if data.is_empty(){return Err("Empty SFTP data without EOF".into());}
        Ok(Some(Zeroizing::new(data.to_vec())))
    }
    fn close(&mut self,h:&[u8])->Result<()>{let mut p=Vec::new();wire_string(&mut p,h);self.ok(4,&p)}
    fn finish(mut self)->Result<()>{
        drop(self.child.stdin.take());
        if !self.child.wait()?.success(){return Err("SFTP transport exited unsuccessfully".into());}
        Ok(())
    }
}
/// R-Out uses the SFTP subsystem for both SSH and SFTP-only accounts.
/// Source profile pins the exact original path, size and digest; destination
/// profile pins its own endpoint, account and trusted remote base directory.
pub fn restore_pinned_source(source:&crate::ssh_input::Config,c:&Config,new_name:&str,
    root:&Path,identity:&Path,id:&str,namespace:&str,confirm:&str)->Result<serde_json::Value>{
    c.validate()?;
    if !ident(new_name,160)||new_name.contains("..")||!new_name.starts_with("restored-")||
       source.expected_bytes==0||source.expected_bytes>256*1024*1024||
       source.expected_sha256.len()!=64||!source.expected_sha256.bytes().all(|b|b.is_ascii_hexdigit())||
       (!namespace.is_empty()&&!multi_backup_core::backup_policy::safe_namespace(namespace)){
        return Err("Invalid bounded SFTP restore source or restored- target name".into());
    }
    let target=format!("{}/{}",c.remote_directory,new_name);
    if target==source.remote_file||!path(&target)||
       confirm!=format!("NEW-SFTP:{}:{}:{}:{}",c.host,c.port,c.user,target){
        return Err("Exact destination host, port, user and path confirmation required".into());
    }
    let logical=format!("ssh/{}/{}/{}",source.host,source.user,source.remote_file.trim_start_matches('/'));
    let logical=if namespace.is_empty(){logical}else{format!("{namespace}/{logical}")};
    let store=multi_backup_core::chunk_store::Store::open(root,identity)?;
    let expected=source.expected_sha256.to_ascii_lowercase();
    let limits=c.limits();limits.check_host()?;
    multi_backup_core::plugin_storage::with_verified_single_reader(&store,identity,id,&logical,source.expected_bytes,&expected,256*1024*1024,|data|{
        let mut send=SftpSession::connect(c)?;
        let handle=send.open(&target,true)?;
        let mut reader=ThrottledReader::new(data,limits.clone())?;
        let mut offset=0u64;let mut buf=Zeroizing::new(vec![0u8;32768]);
        loop{
            let n=reader.read(buf.as_mut_slice())?;if n==0{break;}
            send.write_at(&handle,offset,&buf[..n])?;
            offset=offset.checked_add(n as u64).ok_or("SFTP length overflow")?;
        }
        if offset!=source.expected_bytes{return Err("SFTP write stream differs from pinned length".into());}
        send.close(&handle)?;send.finish()?;
        Ok(())
    })?;
    // Separate authenticated subsystem session and exact EOF, not stat/hash
    // metadata reported by the write session. Never delete on uncertain result.
    let mut read=SftpSession::connect(c)?;
    let handle=read.open(&target,false)?;
    let mut offset=0u64;let mut hash=Sha256::new();
    loop{
        limits.check_host()?;
        let cap=source.expected_bytes.saturating_sub(offset).min(32768).max(1) as u32;
        let Some(block)=read.read_at(&handle,offset,cap)? else{break;};
        offset=offset.checked_add(block.len() as u64).ok_or("SFTP length overflow")?;
        if offset>source.expected_bytes{return Err("SFTP target exceeds pinned size".into());}
        hash.update(block.as_slice());
        if let Some(rate)=c.max_transfer_bps{
            std::thread::sleep(std::time::Duration::from_secs_f64(block.len() as f64/rate as f64));
        }
    }
    read.close(&handle)?;read.finish()?;
    if offset!=source.expected_bytes||hex::encode(hash.finalize())!=expected{
        return Err("Independent SFTP readback differs; inspect target".into());
    }
    Ok(serde_json::json!({"provider":"ssh","transport":"sftp-v3","remote_file":target,
        "bytes":offset,"sha256":expected,"create_only":true,"independent_remote_readback":true,
        "plaintext_remote_restore":true,"plaintext_spool":false,"verified_chunk_stream":true}))
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn unsafe_paths_and_names_fail_closed(){
        for v in ["/","/tmp/../evil","/tmp/path space","tmp/dir","/tmp/a//b"]{assert!(!path(v));}
        assert!(path("/home/mbci/backup"));
        for v in ["../foo.tar.gz.age","/etc.tar.gz.age","foo.sh",
                  "foo..tar.gz.age","a/b.tar.gz.age"]{assert!(!archive_name(v));}
        assert!(archive_name("nightly-001.tar.gz.age"));
    }
}
