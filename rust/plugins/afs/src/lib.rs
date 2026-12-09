//! Signed OpenAFS exact-file reads, scoped local vos dump, and internal write candidates.
//! Broker admission for write roles remains denied pending real cell tests.
//! The deployment must provision a dedicated worker identity/PAG and modern
//! protected network transport. Legacy AFS fcrypt is not a modern cipher.
use multi_backup_core::dynamic_task::{MAX_REQUEST,encode_receipt};
use serde_json::Value;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[cfg(target_os="linux")]
#[path="../../database-snapshot-common/linux.rs"]mod common;
#[cfg(target_os="linux")]
#[path="../../write-attempt-common/journal.rs"]mod attempt_journal;
#[cfg(target_os="linux")]
#[path="../../virtual-storage-common/adapter.rs"]mod publication;
#[cfg(target_os="linux")]
mod linux{
    use super::*;
    use crate::common as c;
    use multi_backup_core::{cloud_drive,https_object,protected_config,plugin_diagnostics::{self as diag,Phase}};
    use serde::Deserialize;
    use serde_json::json;
    use std::{fs::{self,File,OpenOptions},os::{fd::AsRawFd,unix::fs::{MetadataExt,OpenOptionsExt}},path::{Path,PathBuf},process::Command};
    use zeroize::Zeroizing;
    const AFS_MAGIC:u64=0x5346414f;
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Profile{provider:String,access:String,cell:String,volume:String,volume_id:u32,
        mount:PathBuf,afs_id:u32,worker_uid:u32,identity_isolated_attested:bool,
        protected_transport_attested:bool,snapshot_attested:bool,
        #[serde(default)]ram_stage:Option<PathBuf>,
        #[serde(default)]journal:Option<PathBuf>,#[serde(default)]exclusive_writer_attested:bool,
        #[serde(default="default_timeout")]operation_timeout_seconds:u64}
    fn default_timeout()->u64{multi_backup_core::operation_timeout::DEFAULT_SECONDS}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Request{profile:PathBuf,filename:String,vnode:u32,unique:u32,bytes:u64,sha256:String,
        destination:PathBuf,recipient:Option<String>,identity:Option<PathBuf>}
    fn ident(s:&str)->bool{
        !s.is_empty()&&s.len()<=253&&!s.starts_with('.')&&!s.contains("..")&&
            s.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'.'|b'-'|b'_'))
    }
    fn valid_profile(p:&Profile,role:u32)->Result<()>{
        multi_backup_core::operation_timeout::validate(p.operation_timeout_seconds)?;
        let access=match role{1=>"backup-read",2=>"archive-write",3=>"recovery-read",4=>"restore-write",_=>return Err("Invalid AFS role".into())};
        let ro=Path::new("/afs").join(&p.cell);let rw=Path::new("/afs").join(format!(".{}",p.cell));
        if p.provider!="afs"||p.access!=access||!ident(&p.cell)||!ident(&p.volume)||!p.cell.contains('.')||
           p.volume_id==0||p.afs_id==0||p.worker_uid==0||p.worker_uid!=unsafe{libc::geteuid()}||
           !p.identity_isolated_attested||!p.protected_transport_attested||!p.snapshot_attested||
           !c::safe_path(&p.mount)||!((p.mount.starts_with(&ro)&&p.mount!=ro)||(p.mount.starts_with(&rw)&&p.mount!=rw)){
            return Err("Explicit AFS volume, dedicated non-root identity, protected transport and consistency attestation required".into());
        }
        if matches!(role,2|4){
            if !p.mount.starts_with(&rw)||!p.exclusive_writer_attested||p.ram_stage.is_none()||p.journal.is_none(){
                return Err("Explicit writable cell, isolated writer, private RAM and persistent journal required".into());
            }
        }
        Ok(())
    }
    fn valid_request(r:&Request,role:u32)->Result<()>{
        if !ident(&r.filename)||r.vnode==0||r.unique==0||r.bytes==0||
           r.bytes>if role==1{8*1024*1024}else{16*1024*1024}||
           r.profile==r.destination||r.identity.as_ref().is_some_and(|i|i==&r.profile||i==&r.destination){
            return Err("Invalid exact bounded AFS object or local paths".into());
        }
        cloud_drive::backup_digest(&r.sha256)?;
        match role{
            1 if r.recipient.is_some()&&r.identity.is_none()=>Ok(()),
            3 if r.recipient.is_none()&&r.identity.is_some()&&r.filename.ends_with(".age")=>Ok(()),
            _=>Err("AFS role or credential mismatch".into())
        }
    }
    fn call(tool:&str,args:&[&str],seconds:u64)->Result<Zeroizing<String>>{
        let mut cmd=Command::new(tool);cmd.env_clear().env("PATH","/usr/bin:/bin").env("LC_ALL","C").args(args);
        let raw=Zeroizing::new(multi_backup_core::operation_timeout::capture(cmd,seconds,32768)?);
        if raw.len()>32768{return Err("AFS evidence exceeds bound".into());}
        Ok(Zeroizing::new(std::str::from_utf8(&raw)?.to_owned()))
    }
    fn fs_call(p:&Profile,args:&[&str])->Result<Zeroizing<String>>{call("/usr/bin/fs",args,p.operation_timeout_seconds)}
    fn fid(raw:&str,cell:&str)->Option<(u32,u32,u32)>{
        let (_,tail)=raw.trim().rsplit_once(" (")?;
        let (tuple,rest)=tail.split_once(')')?;
        let mut n=tuple.split('.').map(|s|s.parse::<u32>().ok());
        let v=n.next()??;let node=n.next()??;let unique=n.next()??;
        if n.next().is_some(){return None;}
        let rest=rest.trim();
        if rest!=format!("contained in volume {v}")&&rest!=format!("located in cell {cell}"){return None;}
        Some((v,node,unique))
    }
    fn token(raw:&str,cell:&str,id:u32)->bool{
        let marker=format!(" tokens for afs@{cell} ");
        let prefix=format!("User's (AFS ID {id})");
        let matches:Vec<_>=raw.lines().map(str::trim).filter(|l|l.contains(&marker)).collect();
        matches.len()==1&&matches[0].strip_prefix(&prefix).is_some_and(|s|
            s.starts_with(&marker)&&s.contains("[Expires ")&&s.ends_with(']')&&!s.contains("expired"))
    }
    fn mount_name(raw:&str,cell:&str,volume:&str)->bool{
        let Some((_,tail))=raw.trim().rsplit_once(" is a mount point for volume '")else{return false;};
        ["%","#"].iter().any(|sign|tail==format!("{sign}{cell}:{volume}'")||tail==format!("{sign}{volume}'"))
    }
    fn fs_magic(f:&File)->Result<u64>{
        let mut stat=std::mem::MaybeUninit::<libc::statfs>::uninit();
        if unsafe{libc::fstatfs(f.as_raw_fd(),stat.as_mut_ptr())}!=0{return Err(std::io::Error::last_os_error().into());}
        Ok(unsafe{stat.assume_init()}.f_type as u64)
    }
    fn directory(path:&Path)->Result<File>{
        Ok(OpenOptions::new().read(true).custom_flags(libc::O_DIRECTORY|libc::O_NOFOLLOW).open(path)?)
    }
    fn local(path:&Path)->Result<&Path>{
        let parent=c::parent(path)?;
        if path.starts_with("/afs")||fs_magic(&directory(parent)?)?==AFS_MAGIC{return Err("Local protected input/output must not be on AFS".into());}
        Ok(parent)
    }
    fn rights_valid(access:&str,write:bool)->bool{
        let needed=if write{"rliw"}else{"rl"};
        access.len()==needed.len()&&needed.bytes().all(|b|access.as_bytes().contains(&b))&&
          access.bytes().all(|b|needed.as_bytes().contains(&b))
    }
    fn prove(p:&Profile)->Result<(u64,u64)>{
        if p.mount.canonicalize()?!=p.mount{return Err("Canonical AFS mount required".into());}
        let dir=directory(&p.mount)?;
        if fs_magic(&dir)?!=AFS_MAGIC{return Err("Actual OpenAFS filesystem required".into());}
        let m=p.mount.to_str().ok_or("Invalid AFS mount path")?;
        if !fs_call(&p,&["whichcell","-path",m])?.trim().ends_with(&format!(" lives in cell '{}'",p.cell))||
           !mount_name(&fs_call(&p,&["lsmount","-dir",m])?,&p.cell,&p.volume)||
           fid(&fs_call(&p,&["getfid","-path",m])?,&p.cell)!=Some((p.volume_id,1,1)){
            return Err("AFS mount cell, volume or FID mismatch".into());
        }
        if !token(&call("/usr/bin/tokens",&[],p.operation_timeout_seconds)?,&p.cell,p.afs_id){
            return Err("Explicit AFS token ID mismatch".into());
        }
        // fcrypt alone is not adequate modern transport protection. This
        // check complements, never replaces, external protected transport.
        if fs_call(&p,&["getcrypt"])?.trim()!="Security level is currently crypt (data security)."{
            return Err("AFS client encryption is not enabled".into());
        }
        let rights=fs_call(&p,&["getcalleraccess","-path",m])?;
        let access=rights.trim().rsplit_once(" is ").map(|(_,v)|v).ok_or("Missing AFS ACL evidence")?;
        let write=matches!(p.access.as_str(),"archive-write"|"restore-write");
        if !rights_valid(access,write){
            return Err("Dedicated AFS ACL must match the exact read or create/read scope; delete/admin forbidden".into());
        }
        let meta=dir.metadata()?;Ok((meta.dev(),meta.ino()))
    }
    fn read(p:&Profile,r:&Request,root:(u64,u64))->Result<File>{
        if prove(p)?!=root{return Err("AFS root changed".into());}
        let path=p.mount.join(&r.filename);let name=path.to_str().ok_or("Invalid AFS file path")?;
        let before=fs::symlink_metadata(&path)?;
        if !before.is_file()||before.len()!=r.bytes||path.canonicalize()?!=path||
           !fs_call(&p,&["whichcell","-path",name])?.trim().ends_with(&format!(" lives in cell '{}'",p.cell))||
           fid(&fs_call(&p,&["getfid","-path",name])?,&p.cell)!=Some((p.volume_id,r.vnode,r.unique)){
            return Err("Exact AFS file FID or size differs".into());
        }
        let f=OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK).open(&path)?;
        let after=f.metadata()?;
        if !after.is_file()||after.len()!=r.bytes||after.dev()!=root.0||after.dev()!=before.dev()||
           after.ino()!=before.ino()||fs_magic(&f)?!=AFS_MAGIC{
            return Err("AFS descriptor identity differs".into());
        }
        Ok(f)
    }
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct VolumeProfile{provider:String,access:String,mount_profile:PathBuf,
        job:multi_backup_core::afs_volume::VolumeJob,root:PathBuf,identity:PathBuf,max_bytes:u64}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct VolumeDump{operation:String,profile:PathBuf,job:multi_backup_core::afs_volume::VolumeJob,
        root:PathBuf,identity:PathBuf,label:String,rate:Option<u64>}
    struct Cap<R>{inner:R,remaining:u64}
    impl<R:std::io::Read> std::io::Read for Cap<R>{
        fn read(&mut self,buf:&mut [u8])->std::io::Result<usize>{
            if buf.is_empty(){return Ok(0);}
            if self.remaining==0{
                let mut extra=[0u8;1];
                return if self.inner.read(&mut extra)?==0{Ok(0)}else{Err(std::io::Error::other("AFS dump exceeds approved byte budget"))};
            }
            let limit=buf.len().min(self.remaining.min(usize::MAX as u64) as usize);
            let n=self.inner.read(&mut buf[..limit])?;self.remaining-=n as u64;Ok(n)
        }
    }
    fn volume_dump(role:u32,body:&[u8])->Result<Value>{
        use multi_backup_core::{afs_volume::{self,Authentication,Execution,DumpMode},chunk_store::{Store,BackupKind},
            execution_policy::{ExecutionLimits,ThrottledReader}};
        use std::process::Stdio;
        if role!=1{return Err("AFS volume dump requires B-In".into());}
        let r:VolumeDump=serde_json::from_slice(body)?;
        if r.operation!="afs-volume-dump-v1"||r.label.is_empty()||r.label.len()>256||
            !matches!(&r.job.execution,Execution::Local)||!matches!(&r.job.auth,Authentication::ExistingToken){
            return Err("Only explicitly provisioned local existing-token volume dumps are allowed".into());
        }
        local(&r.profile)?;local(&r.identity)?;c::private_dir(&r.root)?;
        let q:VolumeProfile=c::profile(&r.profile)?;
        if q.provider!="afs"||q.access!="volume-backup-read"||q.root!=r.root||q.identity!=r.identity||
           serde_json::to_value(&q.job)?!=serde_json::to_value(&r.job)?||q.max_bytes==0||q.max_bytes>32*1024*1024*1024{
            return Err("Exact private AFS volume backup provision required".into());
        }
        local(&q.mount_profile)?;
        let inputs=[r.profile.as_path(),q.mount_profile.as_path(),r.identity.as_path(),r.root.as_path()];
        for (i,p) in inputs.iter().enumerate(){if inputs[..i].iter().any(|v|p.starts_with(v)||v.starts_with(p)){return Err("Separate AFS input and store paths required".into());}}
        if r.root.starts_with("/afs")||fs_magic(&directory(&r.root)?)?==AFS_MAGIC{return Err("Local protected chunk store required".into());}
        let _key=Zeroizing::new(protected_config::read_owner_only(&r.identity,65536)?);
        let p:Profile=c::profile(&q.mount_profile)?;valid_profile(&p,1)?;
        if p.cell!=r.job.cell||p.volume!=r.job.volume{return Err("AFS job and mounted identity differ".into());}
        let pinned_root=prove(&p)?;
        let plan=afs_volume::plan(&r.job)?;
        let mut args=plan.arguments;
        // The authorized root FID is the numeric source volume identity.
        if args.get(1).map(String::as_str)!=Some("-id"){return Err("Unexpected typed vos plan".into());}
        args[2]=p.volume_id.to_string();
        let limits=ExecutionLimits{max_transfer_bytes_per_sec:r.rate,..Default::default()};
        limits.validate()?;limits.check_host()?;
        let (kind,parent)=match &r.job.mode{DumpMode::Full=>(BackupKind::Full,None),
            DumpMode::Incremental{parent_backup_id,..}=>(BackupKind::Incremental,Some(parent_backup_id.as_str()))};
        let store=Store::open(&r.root,&r.identity)?;
        let mut cmd=Command::new("/usr/bin/vos");
        cmd.env_clear().env("PATH","/usr/bin:/bin").env("LC_ALL","C").args(args)
            .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
        let mut child=cmd.spawn()?;
        let stdout=child.stdout.take().ok_or("Missing vos output")?;
        let mut stream=match ThrottledReader::new(Cap{inner:stdout,remaining:q.max_bytes},limits){
            Ok(v)=>v,Err(e)=>{let _=child.kill();let _=child.wait();return Err(e.into());}
        };
        let path=format!("afs/{}/{}.vos",p.cell,p.volume);
        let result=store.backup_stream(&r.identity,&r.label,"",&path,&mut stream,kind,parent,||{
            if !child.wait().map_err(|e|e.to_string())?.success()||prove(&p).map_err(|e|e.to_string())?!=pinned_root{return Err("AFS volume dump failed or source identity changed".into());}
            Ok(())
        });
        let backup=match result{Ok(b)=>b,Err(e)=>{let _=child.kill();let _=child.wait();return Err(e);}};
        if !store.verify(&r.identity,&backup.id)?.healthy{return Err("AFS dump chunk integrity check failed".into());}
        Ok(json!({"plugin":"afs","direction":"b-in","operation":r.operation,"backup_id":backup.id,
            "volume_id":p.volume_id,"encrypted":true,"verified":true,"remote_modified":false}))
    }
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct AgentProfile{provider:String,access:String,mount_profile:PathBuf,agent_id:String,
        job:multi_backup_core::afs_volume::VolumeJob,spool:PathBuf,recipient:String,max_bytes:u64,
        limits:multi_backup_core::execution_policy::ExecutionLimits}
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct AgentDump{operation:String,profile:PathBuf,agent_id:String,job:multi_backup_core::afs_volume::VolumeJob,
        destination:PathBuf,recipient:String,limits:multi_backup_core::execution_policy::ExecutionLimits}
    fn agent_dump(role:u32,body:&[u8])->Result<Value>{
        use multi_backup_core::{afs_volume::{self,Authentication,Execution},execution_policy::{ExecutionLimits,ThrottledReader}};
        use std::{io::{Read,Write},process::Stdio};
        use sha2::{Digest,Sha256};
        if role!=1{return Err("AFS agent dump requires B-In".into());}
        let r:AgentDump=serde_json::from_slice(body)?;
        if r.operation!="afs-agent-dump-v1"||!matches!(&r.job.auth,Authentication::ExistingToken)||
           !matches!(&r.job.execution,Execution::ManagedAgent{agent_id} if agent_id==&r.agent_id)||
           !r.recipient.starts_with("age1")||r.recipient.len()<24||r.recipient.len()>120||
           !r.recipient.bytes().all(|b|b.is_ascii_alphanumeric()){
            return Err("Explicit managed agent dump and recipient required".into());
        }
        local(&r.profile)?;let parent=local(&r.destination)?;c::absent(&r.destination)?;
        let name=r.destination.file_name().and_then(|v|v.to_str()).ok_or("Missing spool filename")?;
        if !name.starts_with("pending-afs-")||!name.ends_with(".age")||!ident(name){return Err("New agent spool filename required".into());}
        let q:AgentProfile=c::profile(&r.profile)?;
        if q.provider!="afs"||q.access!="agent-volume-backup-read"||q.agent_id!=r.agent_id||q.spool!=parent||
           q.recipient!=r.recipient||serde_json::to_value(&q.job)?!=serde_json::to_value(&r.job)?||
           q.max_bytes==0||q.max_bytes>32*1024*1024*1024{return Err("Exact agent job and private spool provision required".into());}
        local(&q.mount_profile)?;
        crate::publication::disjoint(&q.spool,&[&r.profile,&q.mount_profile])?;
        if q.mount_profile==r.profile{return Err("Separate AFS mount evidence required".into());}
        let p:Profile=c::profile(&q.mount_profile)?;valid_profile(&p,1)?;
        if p.cell!=r.job.cell||p.volume!=r.job.volume{return Err("Agent job differs from mounted volume identity".into());}
        let root=prove(&p)?;
        let effective=ExecutionLimits::strictest(&q.limits,&r.limits)?;effective.check_host()?;
        let mut job=r.job.clone();job.execution=Execution::Local;
        let mut args=afs_volume::plan(&job)?.arguments;
        if args.get(1).map(String::as_str)!=Some("-id"){return Err("Invalid typed vos plan".into());}
        args[2]=p.volume_id.to_string();
        let stage=tempfile::tempdir_in(parent)?;let sealed=stage.path().join("dump.age");
        let out=cloud_drive::create_private_cipher(&sealed)?;
        let mut age=Command::new("/usr/bin/age").env_clear().env("PATH","/usr/bin:/bin").env("LC_ALL","C")
            .arg("-r").arg(&r.recipient).stdin(Stdio::piped()).stdout(Stdio::from(out)).stderr(Stdio::null()).spawn()?;
        let mut vos=match Command::new("/usr/bin/vos").env_clear().env("PATH","/usr/bin:/bin").env("LC_ALL","C")
            .args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn(){
            Ok(v)=>v,Err(e)=>{let _=age.kill();let _=age.wait();return Err(e.into());}
        };
        let copied=(||->Result<u64>{
            let mut input=ThrottledReader::new(Cap{inner:vos.stdout.take().ok_or("Missing vos output")?,remaining:q.max_bytes},effective)?;
            let mut output=age.stdin.take().ok_or("Missing age input")?;
            let n=std::io::copy(&mut input,&mut output)?;output.flush()?;drop(output);
            if n==0{return Err("Empty volume dump".into());}Ok(n)
        })();
        if copied.is_err(){let _=vos.kill();let _=age.kill();}
        let vstatus=vos.wait();let astatus=age.wait();
        let plain=copied?;
        if !vstatus?.success()||!astatus?.success()||prove(&p)?!=root{return Err("AFS/age pipeline failed or source identity changed".into());}
        let mut file=cloud_drive::private_cipher(&sealed)?;file.sync_all()?;
        let bytes=file.metadata()?.len();if bytes==0{return Err("Empty encrypted spool".into());}
        let mut h=Sha256::new();let mut b=[0u8;65536];
        loop{let n=file.read(&mut b)?;if n==0{break;}h.update(&b[..n]);}
        let digest=hex::encode(h.finalize());
        fs::hard_link(&sealed,&r.destination)?;File::open(parent)?.sync_all()?;
        Ok(json!({"plugin":"afs","direction":"b-in","operation":r.operation,"agent_id":r.agent_id,
            "volume_id":p.volume_id,"destination":r.destination,"recipient":r.recipient,
            "plaintext_bytes":plain,"ciphertext_bytes":bytes,"ciphertext_sha256":digest,
            "encrypted":true,"producer_exit_verified":true,"create_only_local":true,"remote_modified":false}))
    }
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct ArchiveRecover{operation:String,profile:PathBuf,filename:String,vnode:u32,unique:u32,
        bytes:u64,sha256:String,identity:PathBuf,destination:PathBuf,confirm:String}
    fn recover_archive(role:u32,body:&[u8])->Result<Value>{
        use multi_backup_core::archive;
        if role!=3{return Err("Historical AFS recovery requires R-In".into());}
        let r:ArchiveRecover=serde_json::from_slice(body)?;
        if r.operation!="afs-archive-recover-v1"||!ident(&r.filename)||!r.filename.ends_with(".tar.gz.age")||
            r.vnode==0||r.unique==0||r.bytes==0||r.bytes>32*1024*1024*1024{return Err("Exact historical AFS archive pin required".into());}
        let sha=cloud_drive::backup_digest(&r.sha256)?;
        if sha!=r.sha256{return Err("Canonical ciphertext digest required".into());}
        local(&r.profile)?;local(&r.identity)?;let parent=local(&r.destination)?;
        c::absent(&r.destination)?;crate::publication::secret(&r.identity)?;
        crate::publication::disjoint(&r.destination,&[&r.profile,&r.identity])?;
        if r.profile==r.identity{return Err("Separate profile and key required".into());}
        let p:Profile=c::profile(&r.profile)?;valid_profile(&p,3)?;
        if r.confirm!=format!("RECOVER-AFS-ARCHIVE:{}:{}:{}:{}:{}:{}",p.cell,p.volume_id,r.vnode,r.unique,sha,r.destination.display()){
            return Err("Exact historical archive recovery confirmation required".into());
        }
        let root=prove(&p)?;
        let pin=Request{profile:r.profile.clone(),filename:r.filename.clone(),vnode:r.vnode,unique:r.unique,bytes:r.bytes,
            sha256:sha.clone(),destination:r.destination.clone(),recipient:None,identity:Some(r.identity.clone())};
        let stage=tempfile::tempdir_in(parent)?;let sealed=stage.path().join("recovery.tar.gz.age");
        let mut out=cloud_drive::create_private_cipher(&sealed)?;
        let (plan,mut parts)=multi_backup_core::task_progress::ParallelPlan::new(multi_backup_core::task_progress::Phase::SourceReadback,&[r.bytes,r.bytes])?;
        https_object::pinned_copy(parts.remove(0).reader(read(&p,&pin,root)?),&mut out,r.bytes,&sha)?;
        out.sync_all()?;drop(out);
        https_object::pinned_copy(parts.remove(0).reader(read(&p,&pin,root)?),std::io::sink(),r.bytes,&sha)?;
        if prove(&p)?!=root{return Err("AFS source identity changed".into());}
        plan.finalizing();
        let members=archive::verify(&sealed,&r.identity)?;
        crate::publication::publish_new(&r.destination,|work|{
            let dest=work.parent().ok_or("Missing stage")?.canonicalize()?.join("result");
            if archive::extract(&sealed,&r.identity,&dest)?.len()!=members{return Err("Authenticated archive inventory changed".into());}
            Ok(())
        })?;
        Ok(json!({"plugin":"afs","direction":"r-in","operation":r.operation,"volume_id":p.volume_id,
            "vnode":r.vnode,"unique":r.unique,"ciphertext_bytes":r.bytes,"ciphertext_sha256":sha,
            "members":members,"destination":r.destination,"age_authenticated":true,
            "independent_descriptor_read":true,"create_only":true,"remote_modified":false}))
    }
    pub fn run(role:u32,body:&[u8])->Result<Value>{
        let v:Value=serde_json::from_slice(body)?;
        match v["operation"].as_str(){
            Some("afs-volume-dump-v1")=>return volume_dump(role,body),
            Some("afs-agent-dump-v1")=>return agent_dump(role,body),
            Some("afs-archive-recover-v1")=>return recover_archive(role,body),
            _=>{}
        }
        let r:Request=serde_json::from_slice(body)?;valid_request(&r,role)?;
        local(&r.profile)?;let dir=local(&r.destination)?;c::absent(&r.destination)?;
        cloud_drive::private_new_target(&r.destination)?;
        let p:Profile=c::profile(&r.profile)?;valid_profile(&p,role)?;
        if let Some(i)=r.identity.as_deref(){local(i)?;let _key=Zeroizing::new(protected_config::read_owner_only(i,65536)?);}
        let root=diag::observe(Phase::Authorization,Some("afs"),||prove(&p))?;
        let sha=cloud_drive::backup_digest(&r.sha256)?;
        let stage=tempfile::tempdir_in(dir)?;let sealed=stage.path().join("sealed.age");
        let (plan,mut parts)=multi_backup_core::task_progress::ParallelPlan::new(multi_backup_core::task_progress::Phase::SourceReadback,&[r.bytes,r.bytes])?;
        let f=parts.remove(0).reader(read(&p,&r,root)?);
        let (cipher_bytes,cipher_sha)=diag::observe(Phase::Transfer,Some("afs"),||{
            if role==1{
                https_object::encrypt_reader(f,r.bytes,&sha,r.recipient.as_deref().ok_or("Missing recipient")?,&sealed)
            }else{
                https_object::recover_reader(f,r.bytes,&sha,r.identity.as_deref().ok_or("Missing identity")?,&sealed)?;
                Ok((r.bytes,sha.clone()))
            }
        })?;
        // A second independently opened descriptor verifies content, not
        // server-side cache freshness. No cache flush or remote mutation.
        diag::observe(Phase::Verify,Some("afs"),||https_object::pinned_copy(parts.remove(0).reader(read(&p,&r,root)?),std::io::sink(),r.bytes,&sha))?;
        plan.finalizing();
        if prove(&p)?!=root{return Err("AFS root changed".into());}
        File::open(&sealed)?.sync_all()?;fs::hard_link(&sealed,&r.destination)?;File::open(dir)?.sync_all()?;
        Ok(json!({"plugin":"afs","direction":if role==1{"b-in"}else{"r-in"},"ciphertext_bytes":cipher_bytes,
            "ciphertext_sha256":cipher_sha,"encrypted":true,"age_authenticated":role==3,
            "independent_descriptor_read":true,"remote_modified":false,"create_only_local":true}))
    }
    // The following writes are internal candidates only. Linux O_EXCL is
    // requested, but cross-client OpenAFS atomicity must be proven in a
    // real multi-client cell before broker admission; never auto-retry.
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct WriteRequest{profile:PathBuf,filename:String,archive:PathBuf,identity:PathBuf,
        bytes:u64,sha256:String,cipher_bytes:u64,cipher_sha256:String,confirm:String}
    fn write_request(r:&WriteRequest,p:&Profile,role:u32)->Result<()>{
        if !ident(&r.filename)||r.bytes==0||r.bytes>8*1024*1024||
            r.cipher_bytes==0||r.cipher_bytes>16*1024*1024||
            r.archive.extension().and_then(|v|v.to_str())!=Some("age")||
            r.profile==r.archive||r.profile==r.identity||r.archive==r.identity||
            !(match role{2=>r.filename.starts_with("archive-")&&r.filename.ends_with(".age"),
                         4=>r.filename.starts_with("restored-"),_=>false})||
            r.confirm!=format!("NEW-AFS:{}:{}:{}:{}:{}",p.access,p.cell,p.volume_id,p.afs_id,r.filename){
            return Err("Exact bounded AFS create request and confirmation required".into());
        }
        cloud_drive::backup_digest(&r.sha256)?;cloud_drive::backup_digest(&r.cipher_sha256)?;Ok(())
    }
    pub fn run_write(role:u32,body:&[u8])->Result<Value>{
        use std::{io::{Cursor,Write},process::Stdio};
        use sha2::{Digest,Sha256};
        let r:WriteRequest=serde_json::from_slice(body)?;
        local(&r.profile)?;local(&r.archive)?;local(&r.identity)?;
        let p:Profile=c::profile(&r.profile)?;valid_profile(&p,role)?;write_request(&r,&p,role)?;
        let ram=p.ram_stage.as_deref().ok_or("Private RAM required")?;
        let journal=p.journal.as_deref().ok_or("Persistent journal required")?;
        if journal.starts_with(ram)||ram.starts_with(journal)||
           [&r.profile,&r.archive,&r.identity].iter().any(|v|v.starts_with(ram)||v.starts_with(journal))||
           journal.starts_with("/afs")||ram.starts_with("/afs"){
            return Err("Separate protected input, local journal and RAM stage required".into());
        }
        let proof=c::ram_proof(ram)?;
        let journal=crate::attempt_journal::Journal::open(journal,proof.0)?;
        let target=format!("afs:{}:{}:{}",p.cell,p.volume_id,r.filename);
        journal.available(&target)?;
        let root=prove(&p)?;
        let cipher=Zeroizing::new(protected_config::read_owner_only(&r.archive,16*1024*1024)?);
        let csha=cloud_drive::backup_digest(&r.cipher_sha256)?;
        if cipher.len() as u64!=r.cipher_bytes||hex::encode(Sha256::digest(cipher.as_slice()))!=csha{return Err("Ciphertext digest/length mismatch".into());}
        let key=Zeroizing::new(protected_config::read_owner_only(&r.identity,65536)?);
        let stage=tempfile::Builder::new().prefix("mb-afs-write-").tempdir_in(ram)?;
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(stage.path(),fs::Permissions::from_mode(0o700))?;
        c::private_dir(stage.path())?;
        let keypath=stage.path().join("key");let source=stage.path().join("source.age");
        c::write_new(&keypath,&key)?;c::write_new(&source,&cipher)?;
        let sha=cloud_drive::backup_digest(&r.sha256)?;
        let mut age=Command::new("/usr/bin/timeout").env_clear().env("PATH","/usr/bin:/bin")
            .args(["--foreground","--kill-after=5s",&format!("{}s",p.operation_timeout_seconds),"/usr/bin/age","-d","-i"]).arg(&keypath).arg(&source)
            .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
        let mut plain=Zeroizing::new(Vec::new());
        let checked=match age.stdout.take(){Some(out)=>https_object::pinned_copy(out,&mut *plain,r.bytes,&sha),None=>Err("Missing age output".into())};
        if checked.is_err(){let _=age.kill();}
        let status=age.wait()?;checked?;if !status.success(){return Err("Age authentication failed".into());}
        let (data,digest)=if role==2{(cipher.as_slice(),csha)}else{(plain.as_slice(),sha)};
        if c::ram_proof(ram)?!=proof||prove(&p)?!=root{return Err("AFS/RAM authority changed".into());}
        let dir=directory(&p.mount)?;
        let meta=dir.metadata()?;
        if (meta.dev(),meta.ino())!=root||fs_magic(&dir)?!=AFS_MAGIC{return Err("AFS root descriptor mismatch".into());}
        let relative=PathBuf::from(format!("/proc/self/fd/{}",dir.as_raw_fd())).join(&r.filename);
        let path=p.mount.join(&r.filename);let name=path.to_str().ok_or("Invalid AFS target")?;
        // Persist exact target claim before any provider mutation. This is
        // a single-writer local refusal journal, not cross-client fencing.
        let attempt=journal.claim(&target,&digest,data.len() as u64)?;
        attempt.recheck()?;
        // Never follow a final symlink or use an overwrite fallback.
        let mut out=OpenOptions::new().write(true).create_new(true).mode(0o600)
            .custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK).open(&relative)?;
        let created=out.metadata()?;
        if !created.is_file()||created.dev()!=root.0||fs_magic(&out)?!=AFS_MAGIC{return Err("Uncertain AFS create; inspect target, never retry blindly".into());}
        https_object::pinned_copy(Cursor::new(data),&mut out,data.len() as u64,&digest)?;
        out.flush()?;out.sync_all()?;drop(out);
        let file=OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK).open(&relative)?;
        let actual=file.metadata()?;
        let id=fid(&fs_call(&p,&["getfid","-path",name])?,&p.cell).ok_or("New AFS FID missing")?;
        if id.0!=p.volume_id||id.1==0||id.2==0||!actual.is_file()||actual.ino()!=created.ino()||actual.dev()!=created.dev()||
           actual.len()!=data.len() as u64||fs_magic(&file)?!=AFS_MAGIC||
           !fs_call(&p,&["whichcell","-path",name])?.trim().ends_with(&format!(" lives in cell '{}'",p.cell)){
            return Err("AFS readback descriptor/FID mismatch; inspect target".into());
        }
        https_object::pinned_copy(file,std::io::sink(),data.len() as u64,&digest)?;
        if prove(&p)?!=root||c::ram_proof(ram)?!=proof{return Err("AFS authority changed after write".into());}
        attempt.complete()?;
        Ok(json!({"plugin":"afs","direction":if role==2{"b-out"}else{"r-out"},"bytes":data.len(),
            "sha256":digest,"volume_id":id.0,"vnode":id.1,"unique":id.2,"exclusive_open_requested":true,
            "independent_descriptor_read":true,"persistent_attempt_journal":true,"exclusive_writer_attested":true,"cross_client_atomicity_verified":false,"stage":"candidate"}))
    }
    #[cfg(test)]mod tests{
        use super::*;
        #[test]fn exact_afs_evidence(){
            assert_eq!(fid("File /afs/x (123.4.5) contained in volume 123","example.org"),Some((123,4,5)));
            assert_eq!(fid("File /afs/x (123.4.5) located in cell example.org","example.org"),Some((123,4,5)));
            assert!(fid("File /afs/x (123.4.5) located in cell other.org","example.org").is_none());
            assert!(fid("File /afs/x (123.4.5) contained in volume 124","example.org").is_none());
            assert!(token("User's (AFS ID 123) tokens for afs@example.org [Expires Aug 3 14:35]","example.org",123));
            assert!(!token("User's (AFS ID 12) tokens for afs@example.org [Expires Aug 3 14:35]","example.org",123));
            assert!(!token("User's (AFS ID 123) tokens for afs@example.org [Expired]","example.org",123));
            assert!(mount_name("'x' is a mount point for volume '#example.org:backup'","example.org","backup"));
            assert!(!mount_name("'x' is a mount point for volume '#other.org:backup'","example.org","backup"));
        }
        #[test]fn write_acl_exact_and_no_delete_or_admin(){
            assert!(rights_valid("rl",false));assert!(rights_valid("rlwi",true));
            for a in ["rlidw","rliwa","rliwk","rli","rlw","rlwii","rlwix"]{assert!(!rights_valid(a,true));}
            assert!(!rights_valid("rlw",false));
        }
        #[test]fn volume_byte_cap_never_truncates_to_success(){
            use std::io::Read;
            let mut reader=Cap{inner:std::io::Cursor::new(b"abc"),remaining:2};
            let mut out=Vec::new();assert!(reader.read_to_end(&mut out).is_err());assert_eq!(out,b"ab");
            let mut reader=Cap{inner:std::io::Cursor::new(b"abc"),remaining:3};
            let mut out=Vec::new();assert_eq!(reader.read_to_end(&mut out).unwrap(),3);
        }
        #[test]fn ordinary_directory_cannot_be_afs(){
            let t=tempfile::tempdir().unwrap();
            assert_ne!(fs_magic(&directory(t.path()).unwrap()).unwrap(),AFS_MAGIC);
        }
    }
}
fn execute(role:u32,body:&[u8])->Result<Value>{
    #[cfg(target_os="linux")]{match role{1|3=>linux::run(role,body),2|4=>linux::run_write(role,body),_=>Err("Unsupported AFS role".into())}}
    #[cfg(not(target_os="linux"))]{let _=body;Err("Signed AFS candidate requires Linux".into())}
}
#[no_mangle]pub extern "C" fn multi_backup_plugin_abi()->u32{1}
#[no_mangle]pub extern "C" fn multi_backup_plugin_probe()->i32{0}
/// # Safety
/// Caller owns valid disjoint request and receipt buffers.
#[no_mangle]pub unsafe extern "C" fn multi_backup_plugin_execute_v2(role:u32,ptr:*const u8,len:usize,out:*mut u8,cap:usize,out_len:*mut usize)->i32{
    if ptr.is_null()||len==0||len>MAX_REQUEST{return 2;}
    let body=unsafe{std::slice::from_raw_parts(ptr,len)};
    match std::panic::catch_unwind(||execute(role,body)){
        Ok(Ok(value))=>unsafe{encode_receipt(&value,out,cap,out_len)},_=>3
    }
}
#[cfg(test)]mod tests{#[test]fn reject_empty_and_unsupported_roles(){for role in 0..=5{assert!(super::execute(role,b"{}").is_err());}}}
