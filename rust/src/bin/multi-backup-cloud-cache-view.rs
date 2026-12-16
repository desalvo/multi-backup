//! Local, bounded read-only FUSE view of independently materialized RAM files.
//! No cloud credentials, provider transport, arbitrary remote paths or live fetch.
#[cfg(target_os="linux")]
mod linux{
    use multi_backup_core::{operation_timeout,protected_config};
    use serde::Deserialize;
    use sha2::{Digest,Sha256};
    use std::{collections::BTreeSet,fs::{self,File,OpenOptions},io::{Read,Write},
        os::{fd::AsRawFd,unix::fs::{MetadataExt,OpenOptionsExt}},path::{Path,PathBuf},
        process::{Child,Command,Stdio},sync::atomic::{AtomicBool,Ordering},thread,time::{Duration,Instant}};
    use zeroize::Zeroizing;
    type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
    const MAX_FILE:u64=64*1024*1024;
    const MAX_BYTES:u64=512*1024*1024;
    const MAX_FILES:usize=4096;
    static STOP:AtomicBool=AtomicBool::new(false);
    extern "C" fn stop(_:libc::c_int){STOP.store(true,Ordering::Relaxed);}
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Manifest{schema:u32,source:PathBuf,mountpoint:PathBuf,files:Vec<Entry>}
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Entry{name:String,bytes:u64,sha256:String}
    fn digest(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))}
    fn component(s:&str)->bool{
        !s.is_empty()&&s.len()<=160&&s!="."&&s!=".."&&!s.starts_with(".mb-cloud-read-")&&
            s.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'_'|b'-'|b'.'))
    }
    fn safe_path(path:&Path)->bool{
        path.to_str().is_some_and(|s|s.len()<=1024&&s.strip_prefix('/').is_some_and(|v|v.split('/').all(component)))
    }
    fn disjoint(a:&Path,b:&Path)->bool{!a.starts_with(b)&&!b.starts_with(a)}
    fn valid(m:&Manifest)->bool{
        if m.schema!=1||!safe_path(&m.source)||!safe_path(&m.mountpoint)||!disjoint(&m.source,&m.mountpoint)||
            m.files.is_empty()||m.files.len()>MAX_FILES{return false;}
        let mut names=BTreeSet::new();let mut total=0u64;
        for f in &m.files{
            if !component(&f.name)||!names.insert(&f.name)||f.bytes==0||f.bytes>MAX_FILE||!digest(&f.sha256){return false;}
            total=match total.checked_add(f.bytes){Some(n) if n<=MAX_BYTES=>n,_=>return false};
        }true
    }
    fn private_dir(path:&Path)->Result<File>{
        if !safe_path(path)||path.canonicalize()?!=path{return Err("Canonical private directory required".into());}
        let f=OpenOptions::new().read(true).custom_flags(libc::O_DIRECTORY|libc::O_NOFOLLOW|libc::O_CLOEXEC).open(path)?;
        let m=f.metadata()?;
        if !m.is_dir()||m.uid()!=unsafe{libc::geteuid()}||m.mode()&0o077!=0{return Err("Owner-private directory required".into());}
        Ok(f)
    }
    fn identity(f:&File)->Result<(u64,u64,u64)>{
        let m=f.metadata()?;
        let info=fs::read_to_string(format!("/proc/self/fdinfo/{}",f.as_raw_fd()))?;
        let mount=info.lines().find_map(|s|s.strip_prefix("mnt_id:")).ok_or("Missing mount identity")?.trim().parse()?;
        Ok((m.dev(),m.ino(),mount))
    }
    fn no_swap()->Result<()>{
        let raw=fs::read_to_string("/proc/swaps")?;let mut lines=raw.lines();
        if !lines.next().is_some_and(|s|s.starts_with("Filename"))||lines.any(|s|!s.trim().is_empty()){
            return Err("Active swap forbidden for cloud RAM view".into());
        }Ok(())
    }
    fn guard_plaintext()->Result<()>{
        no_swap()?;
        let limit=libc::rlimit{rlim_cur:0,rlim_max:0};
        if unsafe{libc::setrlimit(libc::RLIMIT_CORE,&limit)}!=0||
           unsafe{libc::prctl(libc::PR_SET_DUMPABLE,0 as libc::c_ulong,0 as libc::c_ulong,0 as libc::c_ulong,0 as libc::c_ulong)}!=0{
            return Err("Unable to disable cache operation core dumps".into());
        }Ok(())
    }
    fn helper(path:&str)->Command{
        let mut c=Command::new(path);c.env_clear().env("PATH","/usr/bin:/bin").env("LC_ALL","C");c
    }
    // Do not invoke a path-resolving mount-table utility while servicing a
    // single-threaded FUSE callback. Use the actual opened RAM directory's
    // kernel mount ID, mountinfo superblock options and filesystem magic.
    fn ram_mount_kind(raw:&str,id:u64,magic:u32)->Result<()>{
        let mut found=false;
        for line in raw.lines(){
            let (left,right)=line.split_once(" - ").ok_or("Malformed RAM mountinfo")?;
            let mut fields=left.split_whitespace();
            let mount_id=fields.next().ok_or("Missing RAM mount ID")?.parse::<u64>()?;
            if mount_id!=id{continue;}
            if found||fields.count()<5{return Err("Ambiguous RAM mount identity".into());}
            let b:Vec<_>=right.split_whitespace().collect();
            if b.len()!=3{return Err("Malformed RAM mount superblock".into());}
            let admitted=match b[0]{
                "ramfs"=>magic==0x858458f6,
                "tmpfs"=>magic==0x01021994&&b[2].split(',').any(|o|o=="noswap"),
                _=>false,
            };
            if !admitted{return Err("Explicit ramfs or tmpfs noswap required".into());}
            found=true;
        }
        if !found{return Err("RAM descriptor mount ID absent from mountinfo".into());}Ok(())
    }
    fn prove_ram(path:&Path)->Result<()>{
        no_swap()?;
        let dir=private_dir(path)?;
        let before=identity(&dir)?;
        let mut stat=std::mem::MaybeUninit::<libc::statfs>::uninit();
        if unsafe{libc::fstatfs(dir.as_raw_fd(),stat.as_mut_ptr())}!=0{return Err(std::io::Error::last_os_error().into());}
        let magic=unsafe{stat.assume_init()}.f_type as u32;
        let mut raw=String::new();
        File::open("/proc/self/mountinfo")?.take(4*1024*1024+1).read_to_string(&mut raw)?;
        if raw.len()>4*1024*1024{return Err("RAM mountinfo exceeds bound".into());}
        ram_mount_kind(&raw,before.2,magic)?;
        if identity(&private_dir(path)?)?!=before{return Err("RAM path identity changed during proof".into());}
        no_swap()
    }
    fn stable(a:&fs::Metadata,b:&fs::Metadata)->bool{
        a.dev()==b.dev()&&a.ino()==b.ino()&&a.uid()==b.uid()&&a.mode()==b.mode()&&a.nlink()==b.nlink()&&
            a.len()==b.len()&&a.mtime()==b.mtime()&&a.mtime_nsec()==b.mtime_nsec()&&a.ctime()==b.ctime()&&a.ctime_nsec()==b.ctime_nsec()
    }
    fn verify(m:&Manifest,dir:&File)->Result<()>{
        if identity(&private_dir(&m.source)?)?!=identity(dir)?{return Err("RAM source directory changed".into());}
        prove_ram(&m.source)?;
        let pinned=PathBuf::from(format!("/proc/self/fd/{}",dir.as_raw_fd()));
        let mut actual=BTreeSet::new();
        for entry in fs::read_dir(&pinned)?{
            let name=entry?.file_name().into_string().map_err(|_|"Invalid RAM member")?;
            if !component(&name)||!actual.insert(name)||actual.len()>MAX_FILES{return Err("Unexpected RAM member".into());}
        }
        let expected:BTreeSet<_>=m.files.iter().map(|f|f.name.clone()).collect();
        if actual!=expected{return Err("RAM cache membership differs from independent manifest".into());}
        for e in &m.files{
            let path=pinned.join(&e.name);
            let f=OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK|libc::O_CLOEXEC).open(&path)?;
            let before=f.metadata()?;
            if !before.is_file()||before.uid()!=unsafe{libc::geteuid()}||before.mode()&0o777!=0o400||
                before.nlink()!=1||before.len()!=e.bytes||identity(&f)?.2!=identity(dir)?.2{
                return Err("Unsafe or unexpected RAM file".into());
            }
            let mut reader=(&f).take(e.bytes+1);let mut h=Sha256::new();let mut n=0u64;
            let mut buf=Zeroizing::new([0u8;65536]);
            loop{let count=reader.read(&mut buf[..])?;if count==0{break;}n+=count as u64;h.update(&buf[..count]);}
            if n!=e.bytes||hex::encode(h.finalize())!=e.sha256||!stable(&before,&f.metadata()?)||
                !stable(&before,&fs::symlink_metadata(&path)?){return Err("RAM file pin or identity changed".into());}
        }
        Ok(())
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Assembly{schema:u32,source:PathBuf,destination:PathBuf,bytes:u64,sha256:String,segments:Vec<Segment>}
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Segment{name:String,offset:u64,bytes:u64,sha256:String}
    const MAX_SEGMENT:u64=8*1024*1024;
    fn assembly_valid(a:&Assembly)->bool{
        if a.schema!=1||!safe_path(&a.source)||!safe_path(&a.destination)||
            !a.destination.file_name().and_then(|v|v.to_str()).is_some_and(component)||
            a.bytes==0||a.bytes>MAX_FILE||!digest(&a.sha256)||
            a.segments.is_empty()||a.segments.len()>MAX_FILES{return false;}
        let Some(parent)=a.destination.parent() else{return false;};
        if !disjoint(&a.source,parent){return false;}
        let mut next=0u64;let mut names=BTreeSet::new();
        for seg in &a.segments{
            if !component(&seg.name)||!names.insert(&seg.name)||seg.offset!=next||
                seg.bytes==0||seg.bytes>MAX_SEGMENT||!digest(&seg.sha256){return false;}
            next=match next.checked_add(seg.bytes){Some(n) if n<=a.bytes=>n,_=>return false};
        }
        next==a.bytes
    }
    fn assemble(a:&Assembly,manifest:&Path)->Result<()>{
        use multi_backup_core::https_object::pinned_copy;
        use std::{io::{Seek,SeekFrom},os::unix::fs::PermissionsExt};
        if unsafe{libc::geteuid()}==0||unsafe{libc::getuid()}!=unsafe{libc::geteuid()}||!assembly_valid(a){
            return Err("Explicit non-root bounded assembly required".into());
        }
        let parent=a.destination.parent().ok_or("Missing destination parent")?;
        if !disjoint(manifest,&a.source)||!disjoint(manifest,parent){return Err("Manifest must be outside both RAM directories".into());}
        let _src_parent=private_dir(a.source.parent().ok_or("Missing private source parent")?)?;
        let _dst_parent=private_dir(parent.parent().ok_or("Missing private destination parent")?)?;
        let src=private_dir(&a.source)?;let dst=private_dir(parent)?;
        if identity(&src)?==identity(&dst)?{return Err("Distinct RAM directories required".into());}
        if unsafe{libc::flock(src.as_raw_fd(),libc::LOCK_SH|libc::LOCK_NB)}!=0||
           unsafe{libc::flock(dst.as_raw_fd(),libc::LOCK_EX|libc::LOCK_NB)}!=0{
            return Err("RAM assembly directory busy".into());
        }
        prove_ram(&a.source)?;prove_ram(parent)?;
        guard_plaintext()?;
        let input=Manifest{schema:1,source:a.source.clone(),mountpoint:parent.to_owned(),
            files:a.segments.iter().map(|s|Entry{name:s.name.clone(),bytes:s.bytes,sha256:s.sha256.clone()}).collect()};
        verify(&input,&src)?;
        let src_fd=PathBuf::from(format!("/proc/self/fd/{}",src.as_raw_fd()));
        let dst_fd=PathBuf::from(format!("/proc/self/fd/{}",dst.as_raw_fd()));
        if fs::read_dir(&dst_fd)?.next().is_some(){return Err("Assembly output directory must be empty".into());}
        let target=dst_fd.join(a.destination.file_name().ok_or("Missing destination name")?);
        let mut file=tempfile::Builder::new().prefix(".mb-cloud-read-").tempfile_in(&dst_fd)?;
        for seg in &a.segments{
            let path=src_fd.join(&seg.name);
            let f=OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK|libc::O_CLOEXEC).open(&path)?;
            let before=f.metadata()?;
            if !before.is_file()||before.uid()!=unsafe{libc::geteuid()}||before.mode()&0o777!=0o400||
                before.nlink()!=1||before.len()!=seg.bytes||identity(&f)?.2!=identity(&src)?.2{
                return Err("Unsafe segment descriptor".into());
            }
            pinned_copy(&f,file.as_file_mut(),seg.bytes,&seg.sha256)?;
            if !stable(&before,&f.metadata()?)||!stable(&before,&fs::symlink_metadata(&path)?){
                return Err("Segment changed during assembly".into());
            }
        }
        let f=file.as_file_mut();f.sync_all()?;f.seek(SeekFrom::Start(0))?;
        pinned_copy(&mut *f,std::io::sink(),a.bytes,&a.sha256)?;
        f.set_permissions(fs::Permissions::from_mode(0o400))?;f.sync_all()?;
        verify(&input,&src)?;prove_ram(parent)?;
        if identity(&private_dir(parent)?)?!=identity(&dst)?{
            return Err("Assembly destination directory changed".into());
        }
        fs::hard_link(file.path(),&target)?;drop(file);dst.sync_all()?;
        let published=OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK|libc::O_CLOEXEC).open(&target)?;
        let m=published.metadata()?;
        if !m.is_file()||m.uid()!=unsafe{libc::geteuid()}||m.mode()&0o777!=0o400||m.nlink()!=1||
            m.len()!=a.bytes||identity(&published)?.2!=identity(&dst)?.2{
            return Err("Uncertain assembly publication; inspect local target".into());
        }
        pinned_copy(published,std::io::sink(),a.bytes,&a.sha256)?;
        if identity(&private_dir(parent)?)?!=identity(&dst)?{return Err("Assembly destination changed after publication".into());}
        prove_ram(parent)?;
        println!("{}",serde_json::json!({"operation":"cloud-segment-assemble-v1","bytes":a.bytes,
            "sha256":a.sha256,"segments":a.segments.len(),"whole_object_verified":true,
            "create_only_local":true,"ram_only":true,"source_modified":false}));
        Ok(())
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct FetchPlan{
        schema:u32,provider:String,module_root:PathBuf,policy:PathBuf,host:PathBuf,module_sha256:String,
        profile:PathBuf,profile_sha256:String,principal_id:String,drive_id:Option<String>,parent_id:String,
        id:String,version:String,timeout_seconds:u64,segment_timeout_seconds:u64,assembly:Assembly
    }
    fn scope_token(v:&str)->bool{
        !v.is_empty()&&v.len()<=256&&!v.chars().any(|c|c.is_control()||c.is_whitespace())
    }
    fn fetch_valid(p:&FetchPlan)->bool{
        p.schema==1&&matches!(p.provider.as_str(),"google-drive"|"onedrive"|"dropbox"|"box")&&
            [&p.module_root,&p.policy,&p.host,&p.profile].iter().all(|v|safe_path(v))&&
            digest(&p.module_sha256)&&digest(&p.profile_sha256)&&
            [&p.principal_id,&p.parent_id,&p.id,&p.version].iter().all(|v|scope_token(v))&&
            p.drive_id.as_ref().is_none_or(|v|scope_token(v))&&
            (p.provider=="onedrive")==p.drive_id.is_some()&&
            (1..=1800).contains(&p.timeout_seconds)&&(1..=p.timeout_seconds).contains(&p.segment_timeout_seconds)&&
            p.assembly.segments.len()<=128&&assembly_valid(&p.assembly)
    }
    fn range_request(p:&FetchPlan,seg:&Segment,profile:&Path)->serde_json::Value{
        let dst=p.assembly.source.join(&seg.name);
        let confirm=format!("RAM-RANGE-CLOUD:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}",p.provider,p.principal_id,
            p.drive_id.as_deref().unwrap_or("-"),p.parent_id,p.id,p.version,p.assembly.bytes,
            seg.offset,seg.bytes,seg.sha256,dst.display());
        serde_json::json!({"operation":"cloud-file-ram-range-v1","profile":profile,
            "id":p.id,"version":p.version,"object_bytes":p.assembly.bytes,"offset":seg.offset,
            "bytes":seg.bytes,"sha256":seg.sha256,"destination":dst,"confirm":confirm})
    }
    fn range_receipt(p:&FetchPlan,seg:&Segment,r:&serde_json::Value)->bool{
        r["plugin"]==p.provider&&r["direction"]=="b-in"&&r["operation"]=="cloud-file-ram-range-v1"&&
            r["source_id"]==p.id&&r["source_version"]==p.version&&r["object_bytes"].as_u64()==Some(p.assembly.bytes)&&
            r["offset"].as_u64()==Some(seg.offset)&&r["bytes"].as_u64()==Some(seg.bytes)&&r["sha256"]==seg.sha256&&
            r["whole_object_verified"]==false&&r["version_verified"]==true&&r["independent_readback"]==true&&
            r["remote_modified"]==false&&r["create_only_local"]==true&&r["ram_only"]==true&&r["owner_read_only"]==true
    }
    fn fetch(p:&FetchPlan,manifest:&Path)->Result<()>{
        fetch_with(p,manifest,|request,timeout|multi_backup_core::dynamic_plugins::execute_local_cloud_range(
            &p.module_root,&p.policy,&p.provider,&p.host,request,timeout,&p.module_sha256))
    }
    fn fetch_with(p:&FetchPlan,manifest:&Path,mut dispatch:impl FnMut(&[u8],Duration)->Result<serde_json::Value>)->Result<()>{
        use std::os::unix::fs::PermissionsExt;
        if unsafe{libc::geteuid()}==0||unsafe{libc::getuid()}!=unsafe{libc::geteuid()}||!fetch_valid(p){
            return Err("Explicit local bounded range acquisition plan required".into());
        }
        let a=&p.assembly;let parent=a.destination.parent().ok_or("Missing destination parent")?;
        for path in [p.module_root.as_path(),p.policy.as_path(),p.host.as_path(),p.profile.as_path(),manifest]{
            if !disjoint(path,&a.source)||!disjoint(path,parent)||path.canonicalize()?!=path{
                return Err("Canonical authority paths outside both RAM directories required".into());
            }
        }
        let _src_parent=private_dir(a.source.parent().ok_or("Missing private segment parent")?)?;
        let _dst_parent=private_dir(parent.parent().ok_or("Missing private output parent")?)?;
        let src=private_dir(&a.source)?;let dst=private_dir(parent)?;
        let src_id=identity(&src)?;let dst_id=identity(&dst)?;
        if src_id==dst_id{return Err("Distinct acquisition directories required".into());}
        prove_ram(&a.source)?;prove_ram(parent)?;guard_plaintext()?;
        // Never resume an ambiguous prior run or replace any existing file.
        for (dir,path) in [(&src,a.source.as_path()),(&dst,parent)]{
            if unsafe{libc::flock(dir.as_raw_fd(),libc::LOCK_EX|libc::LOCK_NB)}!=0{
                return Err("Acquisition directory busy".into());
            }
            if fs::read_dir(path)?.next().is_some(){return Err("Acquisition requires empty dedicated directories".into());}
            if unsafe{libc::flock(dir.as_raw_fd(),libc::LOCK_UN)}!=0{return Err("Directory lease release failed".into());}
        }
        let raw=Zeroizing::new(protected_config::read_owner_only(&p.profile,65536)?);
        if hex::encode(Sha256::digest(raw.as_slice()))!=p.profile_sha256{return Err("Range profile digest differs".into());}
        let profile:serde_json::Value=serde_json::from_slice(&raw)?;
        let budget=|key:&str,default:u64,max:u64|->Result<u64>{
            match profile.get(key){
                None=>Ok(default),
                Some(v)=>v.as_u64().filter(|n|(1..=max).contains(n)).ok_or_else(||"Invalid exact cache budget".into())
            }
        };
        let cache_bytes=budget("max_cache_bytes",64*1024*1024,MAX_BYTES)?;
        let cache_files=budget("max_cache_files",128,MAX_FILES as u64)?;
        if profile["provider"]!=p.provider||profile["access"]!="ram-read"||
            profile["ram_stage"].as_str()!=a.source.to_str()||a.bytes>cache_bytes||
            a.segments.len() as u64>cache_files{
            return Err("Exact dedicated range profile and sufficient segment cache budget required".into());
        }
        // Snapshot non-secret profile metadata in a private directory; the
        // worker independently verifies its separately pinned config bytes.
        let temp=tempfile::tempdir()?;
        fs::set_permissions(temp.path(),fs::Permissions::from_mode(0o700))?;
        let snapshot=temp.path().join("profile.json");
        let mut file=OpenOptions::new().write(true).create_new(true).mode(0o600).open(&snapshot)?;
        file.write_all(raw.as_slice())?;file.sync_all()?;drop(file);
        let deadline=Instant::now()+Duration::from_secs(p.timeout_seconds);
        let mut verified=Vec::new();let mut completed=0u64;
        for seg in &a.segments{
            let remaining=deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero(){return Err("Acquisition deadline reached; inspect segment directory".into());}
            no_swap()?;
            if identity(&private_dir(&a.source)?)?!=src_id||identity(&private_dir(parent)?)?!=dst_id{
                return Err("Acquisition directory identity changed".into());
            }
            let request=serde_json::to_vec(&range_request(p,seg,&snapshot))?;
            let receipt=dispatch(&request,remaining.min(Duration::from_secs(p.segment_timeout_seconds)))?;
            if !range_receipt(p,seg,&receipt){return Err("Signed segment receipt differs from acquisition plan".into());}
            if Instant::now()>=deadline{return Err("Acquisition deadline reached after worker; inspect segments".into());}
            if unsafe{libc::flock(src.as_raw_fd(),libc::LOCK_SH|libc::LOCK_NB)}!=0{return Err("Segment cache busy after acquisition".into());}
            verified.push(Entry{name:seg.name.clone(),bytes:seg.bytes,sha256:seg.sha256.clone()});
            let check=Manifest{schema:1,source:a.source.clone(),mountpoint:parent.to_owned(),files:std::mem::take(&mut verified)};
            verify(&check,&src)?;verified=check.files;
            if unsafe{libc::flock(src.as_raw_fd(),libc::LOCK_UN)}!=0{return Err("Segment verification lease release failed".into());}
            completed+=seg.bytes;
            eprintln!("Verified cloud segments: {}/{}; bytes {}/{}",verified.len(),a.segments.len(),completed,a.bytes);
        }
        if Instant::now()>=deadline{return Err("Acquisition deadline reached before assembly; inspect segments".into());}
        assemble(a,manifest)
    }
    // Sparse independently pinned object manifest for demand-driven windows.
    // Keep the eager fetch schema unchanged; these are distinct operations.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct WindowPlan{
        schema:u32,provider:String,module_root:PathBuf,policy:PathBuf,host:PathBuf,module_sha256:String,
        profile:PathBuf,profile_sha256:String,principal_id:String,drive_id:Option<String>,parent_id:String,
        id:String,version:String,timeout_seconds:u64,segment_timeout_seconds:u64,
        source:PathBuf,output:PathBuf,object_bytes:u64,segments:Vec<Segment>,windows:Vec<Window>
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Window{name:String,offset:u64,bytes:u64,sha256:String}
    const MAX_OBJECT:u64=16*1024*1024*1024*1024;
    fn window_segments(p:&WindowPlan,w:&Window)->Option<Vec<usize>>{
        let end=w.offset.checked_add(w.bytes)?;
        if w.bytes==0||w.bytes>MAX_FILE||end>p.object_bytes{return None;}
        let mut next=w.offset;let mut selected=Vec::new();
        for (i,s) in p.segments.iter().enumerate(){
            let stop=s.offset.checked_add(s.bytes)?;
            if stop<=next{continue;}
            if s.offset>next{return None;}
            selected.push(i);next=stop.min(end);
            if next==end{return Some(selected);}
        }None
    }
    fn sparse_valid(p:&WindowPlan)->bool{
        if p.schema!=1||!matches!(p.provider.as_str(),"google-drive"|"onedrive"|"dropbox"|"box")||
            ![&p.module_root,&p.policy,&p.host,&p.profile,&p.source,&p.output].iter().all(|v|safe_path(v))||
            !disjoint(&p.source,&p.output)||!digest(&p.module_sha256)||!digest(&p.profile_sha256)||
            ![&p.principal_id,&p.parent_id,&p.id,&p.version].iter().all(|v|scope_token(v))||
            p.drive_id.as_ref().is_some_and(|v|!scope_token(v))||
            (p.provider=="onedrive")!=p.drive_id.is_some()||
            !(1..=1800).contains(&p.timeout_seconds)||!(1..=p.timeout_seconds).contains(&p.segment_timeout_seconds)||
            p.object_bytes==0||p.object_bytes>MAX_OBJECT||p.segments.is_empty()||p.segments.len()>4096||
            p.windows.len()>128{return false;}
        let mut names=BTreeSet::new();let mut end=0;
        for s in &p.segments{
            if !component(&s.name)||!names.insert(&s.name)||!digest(&s.sha256)||
                s.bytes==0||s.bytes>MAX_SEGMENT||s.offset<end{return false;}
            end=match s.offset.checked_add(s.bytes){Some(n) if n<=p.object_bytes=>n,_=>return false};
        }
        true
    }
    fn windows_valid(p:&WindowPlan)->bool{
        if !sparse_valid(p)||p.windows.is_empty(){return false;}
        let mut names=BTreeSet::new();let mut bytes=0u64;
        for w in &p.windows{
            if !component(&w.name)||!names.insert(&w.name)||!digest(&w.sha256)||window_segments(p,w).is_none(){return false;}
            bytes=match bytes.checked_add(w.bytes){Some(n) if n<=MAX_BYTES=>n,_=>return false};
        }true
    }
    fn window_request(p:&WindowPlan,s:&Segment,profile:&Path)->serde_json::Value{
        let dst=p.source.join(&s.name);
        let confirm=format!("RAM-RANGE-CLOUD:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}",p.provider,p.principal_id,
            p.drive_id.as_deref().unwrap_or("-"),p.parent_id,p.id,p.version,p.object_bytes,
            s.offset,s.bytes,s.sha256,dst.display());
        serde_json::json!({"operation":"cloud-file-ram-range-v1","profile":profile,
            "id":p.id,"version":p.version,"object_bytes":p.object_bytes,"offset":s.offset,
            "bytes":s.bytes,"sha256":s.sha256,"destination":dst,"confirm":confirm})
    }
    fn window_receipt(p:&WindowPlan,s:&Segment,r:&serde_json::Value)->bool{
        r["plugin"]==p.provider&&r["direction"]=="b-in"&&r["operation"]=="cloud-file-ram-range-v1"&&
            r["source_id"]==p.id&&r["source_version"]==p.version&&r["object_bytes"].as_u64()==Some(p.object_bytes)&&
            r["offset"].as_u64()==Some(s.offset)&&r["bytes"].as_u64()==Some(s.bytes)&&r["sha256"]==s.sha256&&
            r["whole_object_verified"]==false&&r["version_verified"]==true&&r["independent_readback"]==true&&
            r["remote_modified"]==false&&r["create_only_local"]==true&&r["ram_only"]==true&&r["owner_read_only"]==true
    }
    fn cache_manifest(p:&WindowPlan,indices:&std::collections::VecDeque<usize>)->Manifest{
        Manifest{schema:1,source:p.source.clone(),mountpoint:p.output.clone(),files:indices.iter().map(|&i|{
            let s=&p.segments[i];Entry{name:s.name.clone(),bytes:s.bytes,sha256:s.sha256.clone()}
        }).collect()}
    }
    fn cache_lock(dir:&File,mode:libc::c_int)->Result<()>{
        if unsafe{libc::flock(dir.as_raw_fd(),if mode==libc::LOCK_UN{mode}else{mode|libc::LOCK_NB})}!=0{return Err("Window cache lease unavailable".into());}
        Ok(())
    }
    fn window_run(p:&WindowPlan,manifest:&Path)->Result<()>{
        windows_with(p,manifest,|request,timeout|multi_backup_core::dynamic_plugins::execute_local_cloud_range(
            &p.module_root,&p.policy,&p.provider,&p.host,request,timeout,&p.module_sha256))
    }
    fn windows_with(p:&WindowPlan,manifest:&Path,mut dispatch:impl FnMut(&[u8],Duration)->Result<serde_json::Value>)->Result<()>{
        use multi_backup_core::https_object::pinned_copy;
        use std::{collections::VecDeque,io::{Seek,SeekFrom},os::unix::fs::PermissionsExt};
        if unsafe{libc::geteuid()}==0||unsafe{libc::getuid()}!=unsafe{libc::geteuid()}||!windows_valid(p){
            return Err("Explicit non-root bounded sparse window plan required".into());
        }
        for path in [p.module_root.as_path(),p.policy.as_path(),p.host.as_path(),p.profile.as_path(),manifest]{
            if !disjoint(path,&p.source)||!disjoint(path,&p.output)||path.canonicalize()?!=path{
                return Err("Canonical authority paths outside both RAM directories required".into());
            }
        }
        let _src_parent=private_dir(p.source.parent().ok_or("Missing private cache parent")?)?;
        let _dst_parent=private_dir(p.output.parent().ok_or("Missing private output parent")?)?;
        let src=private_dir(&p.source)?;let dst=private_dir(&p.output)?;
        let src_id=identity(&src)?;let dst_id=identity(&dst)?;
        if src_id==dst_id{return Err("Distinct window cache and output required".into());}
        prove_ram(&p.source)?;prove_ram(&p.output)?;guard_plaintext()?;
        cache_lock(&dst,libc::LOCK_EX)?;cache_lock(&src,libc::LOCK_EX)?;
        let src_fd=PathBuf::from(format!("/proc/self/fd/{}",src.as_raw_fd()));
        let dst_fd=PathBuf::from(format!("/proc/self/fd/{}",dst.as_raw_fd()));
        if fs::read_dir(&src_fd)?.next().is_some()||fs::read_dir(&dst_fd)?.next().is_some(){
            return Err("Window session requires empty dedicated directories; inspect prior state".into());
        }
        cache_lock(&src,libc::LOCK_UN)?;
        let raw=Zeroizing::new(protected_config::read_owner_only(&p.profile,65536)?);
        if hex::encode(Sha256::digest(raw.as_slice()))!=p.profile_sha256{return Err("Window profile digest differs".into());}
        let profile:serde_json::Value=serde_json::from_slice(&raw)?;
        let budget=|key:&str,default:u64,max:u64|->Result<u64>{
            match profile.get(key){None=>Ok(default),Some(v)=>v.as_u64().filter(|n|(1..=max).contains(n)).ok_or_else(||"Invalid cache budget".into())}
        };
        let cap=budget("max_cache_bytes",64*1024*1024,MAX_BYTES)?;
        let count=budget("max_cache_files",128,MAX_FILES as u64)? as usize;
        if profile["provider"]!=p.provider||profile["access"]!="ram-read"||
            profile["ram_stage"].as_str()!=p.source.to_str()||p.segments.iter().any(|s|s.bytes>cap){
            return Err("Exact window profile and sufficient per-segment cache budget required".into());
        }
        let temp=tempfile::tempdir()?;
        fs::set_permissions(temp.path(),fs::Permissions::from_mode(0o700))?;
        let snapshot=temp.path().join("profile.json");
        let mut file=OpenOptions::new().write(true).create_new(true).mode(0o600).open(&snapshot)?;
        file.write_all(raw.as_slice())?;file.sync_all()?;drop(file);
        let deadline=Instant::now()+Duration::from_secs(p.timeout_seconds);
        let mut lru=VecDeque::<usize>::new();let mut used=0u64;
        let mut hits=0u64;let mut misses=0u64;let mut evictions=0u64;
        for w in &p.windows{
            no_swap()?;
            if identity(&private_dir(&p.source)?)?!=src_id||identity(&private_dir(&p.output)?)?!=dst_id{
                return Err("Window directory identity changed".into());
            }
            let mut out=tempfile::Builder::new().prefix(".mb-cloud-read-").tempfile_in(&dst_fd)?;
            let end=w.offset+w.bytes;
            for i in window_segments(p,w).ok_or("Uncovered requested window")?{
                if Instant::now()>=deadline{return Err("Window session deadline reached; inspect cache".into());}
                let seg=&p.segments[i];
                cache_lock(&src,libc::LOCK_EX)?;
                verify(&cache_manifest(p,&lru),&src)?;
                if let Some(pos)=lru.iter().position(|v|*v==i){
                    lru.remove(pos);lru.push_back(i);hits+=1;
                }else{
                    // Evict only known, verified members of this session; no
                    // persistent access-time heuristics or arbitrary deletion.
                    while used.checked_add(seg.bytes).is_none_or(|n|n>cap)||lru.len()>=count{
                        let old=lru.pop_front().ok_or("Cache budget cannot admit segment")?;
                        let entry=&p.segments[old];
                        let path=src_fd.join(&entry.name);
                        let f=OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK|libc::O_CLOEXEC).open(&path)?;
                        let before=f.metadata()?;
                        if !before.is_file()||before.uid()!=unsafe{libc::geteuid()}||before.mode()&0o777!=0o400||
                            before.nlink()!=1||before.len()!=entry.bytes||identity(&f)?.2!=src_id.2{
                            return Err("Unsafe LRU eviction member".into());
                        }
                        pinned_copy(&f,std::io::sink(),entry.bytes,&entry.sha256)?;
                        if !stable(&before,&f.metadata()?)||!stable(&before,&fs::symlink_metadata(&path)?){
                            return Err("LRU eviction member changed".into());
                        }
                        fs::remove_file(path)?;used-=entry.bytes;evictions+=1;
                    }
                    src.sync_all()?;cache_lock(&src,libc::LOCK_UN)?;
                    let remaining=deadline.saturating_duration_since(Instant::now());
                    if remaining.is_zero(){return Err("Window session deadline reached before dispatch".into());}
                    let request=serde_json::to_vec(&window_request(p,seg,&snapshot))?;
                    let receipt=dispatch(&request,remaining.min(Duration::from_secs(p.segment_timeout_seconds)))?;
                    if !window_receipt(p,seg,&receipt){return Err("Signed window segment receipt differs".into());}
                    if Instant::now()>=deadline{return Err("Window deadline reached after dispatch".into());}
                    cache_lock(&src,libc::LOCK_EX)?;
                    lru.push_back(i);used+=seg.bytes;misses+=1;
                    verify(&cache_manifest(p,&lru),&src)?;
                }
                // Validate full segment, then extract only the requested
                // subrange from the same descriptor under the lease.
                let path=src_fd.join(&seg.name);
                let mut f=OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK|libc::O_CLOEXEC).open(&path)?;
                let before=f.metadata()?;
                if !before.is_file()||before.uid()!=unsafe{libc::geteuid()}||before.mode()&0o777!=0o400||
                    before.nlink()!=1||before.len()!=seg.bytes||identity(&f)?.2!=src_id.2{return Err("Unsafe window source".into());}
                pinned_copy(&f,std::io::sink(),seg.bytes,&seg.sha256)?;
                let start=w.offset.max(seg.offset);let stop=end.min(seg.offset+seg.bytes);
                f.seek(SeekFrom::Start(start-seg.offset))?;
                let mut left=stop-start;let mut buf=Zeroizing::new([0u8;65536]);
                while left>0{
                    let n=left.min(buf.len() as u64) as usize;f.read_exact(&mut buf[..n])?;
                    out.as_file_mut().write_all(&buf[..n])?;left-=n as u64;
                }
                if !stable(&before,&f.metadata()?)||!stable(&before,&fs::symlink_metadata(&path)?){
                    return Err("Window source changed during extraction".into());
                }
                cache_lock(&src,libc::LOCK_UN)?;
            }
            let f=out.as_file_mut();f.sync_all()?;f.seek(SeekFrom::Start(0))?;
            pinned_copy(&mut *f,std::io::sink(),w.bytes,&w.sha256)?;
            f.set_permissions(fs::Permissions::from_mode(0o400))?;f.sync_all()?;
            prove_ram(&p.output)?;
            if identity(&private_dir(&p.output)?)?!=dst_id{return Err("Window output directory changed".into());}
            let target=dst_fd.join(&w.name);fs::hard_link(out.path(),&target)?;drop(out);dst.sync_all()?;
            let published=OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK|libc::O_CLOEXEC).open(&target)?;
            let m=published.metadata()?;
            if !m.is_file()||m.uid()!=unsafe{libc::geteuid()}||m.mode()&0o777!=0o400||
                m.nlink()!=1||m.len()!=w.bytes||identity(&published)?.2!=dst_id.2{
                return Err("Uncertain window publication; inspect local output".into());
            }
            pinned_copy(published,std::io::sink(),w.bytes,&w.sha256)?;
            println!("{}",serde_json::json!({"operation":"cloud-window-read-v1","name":w.name,
                "offset":w.offset,"bytes":w.bytes,"sha256":w.sha256,"whole_object_verified":false,
                "remote_modified":false,"cache_hits":hits,"cache_misses":misses,"cache_evictions":evictions}));
        }
        Ok(())
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Eviction{schema:u32,source:PathBuf,files:Vec<Entry>}
    // This is an exact operator-authorized local cache purge, not a remote
    // delete or an LRU policy. Verify all members before deleting any.
    fn evict(e:Eviction,manifest:&Path)->Result<()>{
        if unsafe{libc::geteuid()}==0||unsafe{libc::getuid()}!=unsafe{libc::geteuid()}||
            e.schema!=1||!safe_path(&e.source)||!disjoint(manifest,&e.source)||
            e.files.is_empty()||e.files.len()>MAX_FILES{return Err("Explicit non-root cache eviction manifest required".into());}
        let mut names=BTreeSet::new();let mut total=0u64;
        for f in &e.files{
            if !component(&f.name)||!names.insert(&f.name)||f.bytes==0||f.bytes>MAX_FILE||!digest(&f.sha256){
                return Err("Invalid cache eviction member pin".into());
            }
            total=total.checked_add(f.bytes).ok_or("Cache eviction byte overflow")?;
            if total>MAX_BYTES{return Err("Cache eviction exceeds bound".into());}
        }
        let _parent=private_dir(e.source.parent().ok_or("Missing private cache parent")?)?;
        let dir=private_dir(&e.source)?;
        if unsafe{libc::flock(dir.as_raw_fd(),libc::LOCK_EX|libc::LOCK_NB)}!=0{
            return Err("Cache eviction denied while writer or view active".into());
        }
        prove_ram(&e.source)?;guard_plaintext()?;
        let m=Manifest{schema:1,source:e.source.clone(),mountpoint:e.source.clone(),files:e.files};
        verify(&m,&dir)?;
        let pinned=PathBuf::from(format!("/proc/self/fd/{}",dir.as_raw_fd()));
        // Cooperative writers and mounts are excluded by the directory lease.
        // Recheck identity and exact content immediately before each unlink;
        // never recurse, follow links, evict unlisted files or retry silently.
        let mut removed=0usize;
        for entry in &m.files{
            no_swap()?;
            if identity(&private_dir(&m.source)?)?!=identity(&dir)?{return Err("Cache directory changed during eviction".into());}
            let path=pinned.join(&entry.name);
            let f=OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK|libc::O_CLOEXEC).open(&path)?;
            let before=f.metadata()?;
            if !before.is_file()||before.uid()!=unsafe{libc::geteuid()}||before.mode()&0o777!=0o400||
                before.nlink()!=1||before.len()!=entry.bytes||identity(&f)?.2!=identity(&dir)?.2{
                return Err("Unsafe cache eviction descriptor; inspect partially completed eviction".into());
            }
            multi_backup_core::https_object::pinned_copy(&f,std::io::sink(),entry.bytes,&entry.sha256)?;
            if !stable(&before,&f.metadata()?)||!stable(&before,&fs::symlink_metadata(&path)?){
                return Err("Cache eviction member changed; inspect remaining files".into());
            }
            fs::remove_file(&path)?;removed+=1;
        }
        dir.sync_all()?;
        if fs::read_dir(&pinned)?.next().is_some()||identity(&private_dir(&m.source)?)?!=identity(&dir)?{
            return Err("Cache eviction uncertain; inspect remaining local files".into());
        }
        println!("{}",serde_json::json!({"operation":"cloud-cache-evict-v1","files":removed,"bytes":total,
            "remote_modified":false,"cache_empty":true}));
        Ok(())
    }
    #[derive(Debug,PartialEq,Eq)]
    struct Mount{id:u64,kind:String,source:String,options:String,super_options:String}
    fn parse_mount(raw:&str,path:&str)->Result<Option<Mount>>{
        let mut found=None;
        for line in raw.lines(){
            let (left,right)=line.split_once(" - ").ok_or("Malformed mountinfo")?;
            let a:Vec<_>=left.split_whitespace().collect();let b:Vec<_>=right.split_whitespace().collect();
            if a.len()<6||b.len()!=3{return Err("Malformed mountinfo fields".into());}
            if a[4]!=path{continue;}
            if found.is_some(){return Err("Stacked mounts at target are forbidden".into());}
            found=Some(Mount{id:a[0].parse()?,kind:b[0].into(),source:b[1].into(),options:a[5].into(),super_options:b[2].into()});
        }Ok(found)
    }
    fn mounted(path:&Path)->Result<Option<Mount>>{
        parse_mount(&fs::read_to_string("/proc/self/mountinfo")?,path.to_str().ok_or("Invalid mountpoint")?)
    }
    fn ours(m:&Mount,source:&str)->bool{m.kind=="fuse.bindfs"&&m.source==source}
    fn owned(m:&Mount)->bool{
        let uid=format!("user_id={}",unsafe{libc::geteuid()});
        m.super_options.split(',').any(|v|v==uid.as_str())
    }
    fn protected(m:&Mount)->bool{
        let opts:Vec<_>=m.options.split(',').chain(m.super_options.split(',')).collect();
        ["ro","nodev","nosuid","noexec"].iter().all(|s|m.options.split(',').any(|v|v==*s))&&
            !opts.iter().any(|v|matches!(*v,"allow_other"|"allow_root"))&&
            owned(m)
    }
    struct View{child:Child,target:PathBuf,source:String,mount_id:Option<u64>}
    impl Drop for View{
        fn drop(&mut self){
            // Never unmount an unrelated filesystem and never use lazy/force.
            if let Ok(Some(m))=mounted(&self.target){
                if self.mount_id==Some(m.id)&&ours(&m,&self.source)&&owned(&m){
                    let mut cmd=helper("/usr/bin/fusermount3");cmd.arg("-u").arg(&self.target);
                    let _=operation_timeout::capture(cmd,10,1024);
                }
            }
            if !matches!(self.child.try_wait(),Ok(Some(_))){
                let _=self.child.kill();let deadline=Instant::now()+Duration::from_secs(2);
                while Instant::now()<deadline{
                    if matches!(self.child.try_wait(),Ok(Some(_))){break;}
                    thread::sleep(Duration::from_millis(20));
                }
            }
        }
    }
    fn execute(m:&Manifest,manifest:&Path,seconds:u64)->Result<()>{
        if unsafe{libc::geteuid()}==0||unsafe{libc::getuid()}!=unsafe{libc::geteuid()}{
            return Err("Dedicated non-root local operator required".into());
        }
        if !(1..=1800).contains(&seconds)||!valid(m)||!disjoint(manifest,&m.source)||!disjoint(manifest,&m.mountpoint){
            return Err("Invalid independently pinned view manifest or duration".into());
        }
        let _source_parent=private_dir(m.source.parent().ok_or("Missing private RAM source parent")?)?;
        let source=private_dir(&m.source)?;
        // Native signed RAM writers acquire an exclusive lease on this same
        // directory. The read-only view retains a shared lease until teardown.
        if unsafe{libc::flock(source.as_raw_fd(),libc::LOCK_SH|libc::LOCK_NB)}!=0{return Err("RAM cache busy".into());}
        guard_plaintext()?;verify(m,&source)?;
        let _parent=private_dir(m.mountpoint.parent().ok_or("Missing private mount parent")?)?;
        let target=private_dir(&m.mountpoint)?;
        if fs::read_dir(&m.mountpoint)?.next().is_some()||mounted(&m.mountpoint)?.is_some(){
            return Err("Exact empty unmounted private target required".into());
        }
        let target_id=identity(&target)?;
        // bindfs 1.14.7 reports the canonical source path even with fsname set.
        let source_name=m.source.to_str().ok_or("Invalid source path")?.to_owned();
        let mut c=helper("/usr/bin/bindfs");
        c.args(["-f","-r","--no-allow-other","-o","ro,nodev,nosuid,noexec,subtype=bindfs"])
            .arg(&m.source).arg(&m.mountpoint).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        unsafe{libc::signal(libc::SIGINT,stop as *const () as libc::sighandler_t);libc::signal(libc::SIGTERM,stop as *const () as libc::sighandler_t);}
        if identity(&private_dir(&m.mountpoint)?)?!=target_id||identity(&private_dir(&m.source)?)?!=identity(&source)?{
            return Err("Source or mountpoint changed before FUSE launch".into());
        }
        let mut view=View{child:c.spawn()?,target:m.mountpoint.clone(),source:source_name,mount_id:None};
        let startup=Instant::now()+Duration::from_secs(10);
        let id=loop{
            if STOP.load(Ordering::Relaxed)||Instant::now()>=startup||view.child.try_wait()?.is_some(){
                return Err("FUSE startup failed or timed out".into());
            }
            if let Some(mount)=mounted(&m.mountpoint)?{
                if ours(&mount,&view.source)&&owned(&mount){view.mount_id=Some(mount.id);}
                if !ours(&mount,&view.source)||!protected(&mount){return Err(format!("Unexpected FUSE identity or missing protection: kind={}, source_matches={}, options={}, super_options={}",mount.kind,mount.source==view.source,mount.options,mount.super_options).into());}
                break mount.id;
            }
            thread::sleep(Duration::from_millis(100));
        };
        println!("Cloud RAM view mounted read-only; expires after {seconds} seconds");
        std::io::stdout().flush()?;
        let end=Instant::now()+Duration::from_secs(seconds);
        while Instant::now()<end&&!STOP.load(Ordering::Relaxed){
            no_swap()?;
            if !mounted(&m.mountpoint)?.is_some_and(|p|p.id==id&&ours(&p,&view.source)&&protected(&p))||
                identity(&private_dir(&m.source)?)?!=identity(&source)?||view.child.try_wait()?.is_some(){
                return Err("RAM view identity lost; inspect local mount".into());
            }
            thread::sleep(Duration::from_millis(250));
        }
        drop(view);
        if mounted(&m.mountpoint)?.is_some(){return Err("FUSE teardown incomplete; inspect mount manually".into());}
        if identity(&private_dir(&m.mountpoint)?)?!=target_id{return Err("Mountpoint changed after teardown".into());}
        verify(m,&source)?;
        println!("Cloud RAM view unmounted; source unchanged");
        Ok(())
    }
    include!("cloud_cache_lazy/implementation.rs");
    include!("cloud_cache_lazy/discovery.rs");
    include!("cloud_cache_lazy/reference.rs");
    pub(super) fn run()->Result<()>{
        let args:Vec<_>=std::env::args_os().skip(1).collect();
        if args.len()==1&&args[0]=="--protocol-version"{println!("MBR2");return Ok(());}
        let mount=args.len()==4&&args[0]=="mount";
        let assembly=args.len()==3&&args[0]=="assemble";
        let eviction=args.len()==3&&args[0]=="evict";
        let acquisition=args.len()==3&&args[0]=="fetch";
        let windows=args.len()==3&&args[0]=="windows";
        let lazy=args.len()==3&&args[0]=="lazy-mount";
        let tree=args.len()==3&&args[0]=="lazy-tree";
        let discovery=args.len()==3&&args[0]=="discover";
        let preparation=args.len()==3&&args[0]=="prepare-tree";
        let reference=args.len()==3&&args[0]=="pin-tree";
        if !mount&&!assembly&&!eviction&&!acquisition&&!windows&&!lazy&&!tree&&!discovery&&!preparation&&!reference{return Err("Usage: multi-backup-cloud-cache-view mount MANIFEST SHA256 SECONDS | assemble MANIFEST SHA256 | evict MANIFEST SHA256 | fetch MANIFEST SHA256 | windows MANIFEST SHA256 | lazy-mount MANIFEST SHA256 | lazy-tree MANIFEST SHA256 | discover MANIFEST SHA256 | prepare-tree MANIFEST SHA256 | pin-tree MANIFEST SHA256".into());}
        let manifest=PathBuf::from(&args[1]);let pin=args[2].to_str().ok_or("Invalid manifest digest")?;
        if !safe_path(&manifest)||manifest.canonicalize()?!=manifest||!digest(pin){return Err("Canonical exact private manifest required".into());}
        let raw=Zeroizing::new(protected_config::read_owner_only(&manifest,1024*1024)?);
        if hex::encode(Sha256::digest(raw.as_slice()))!=pin{return Err("View manifest digest differs".into());}
        if discovery{println!("{}",serde_json::to_string(&discover(&serde_json::from_slice(&raw)?,&manifest)?)?);return Ok(());}
        if reference{println!("{}",serde_json::to_string(&pin_tree(&serde_json::from_slice(&raw)?,&manifest)?)?);return Ok(());}
        if preparation{println!("{}",serde_json::to_string(&prepare_tree(&serde_json::from_slice(&raw)?)?)?);return Ok(());}
        if tree{return lazy_tree(&serde_json::from_slice(&raw)?,&manifest);}
        if lazy{return lazy_mount(&serde_json::from_slice(&raw)?,&manifest);}
        if windows{return window_run(&serde_json::from_slice(&raw)?,&manifest);}
        if acquisition{return fetch(&serde_json::from_slice(&raw)?,&manifest);}
        if assembly{return assemble(&serde_json::from_slice(&raw)?,&manifest);}
        if eviction{return evict(serde_json::from_slice(&raw)?,&manifest);}
        let seconds=args[3].to_str().ok_or("Invalid duration")?.parse::<u64>()?;
        let m:Manifest=serde_json::from_slice(&raw)?;
        execute(&m,&manifest,seconds)
    }
    #[cfg(test)]mod tests{
        use super::*;
        #[test]
        #[ignore="requires explicit no-swap RAM filesystem fixture"]
        fn real_ram_acquisition_coordinator_with_synthetic_dispatch(){
            use std::os::unix::fs::PermissionsExt;
            let root=PathBuf::from(std::env::var_os("MB_CLOUD_RAM_TEST_ROOT").expect("RAM fixture root"));
            prove_ram(&root).unwrap();
            let ram=tempfile::tempdir_in(&root).unwrap();let authority=tempfile::tempdir().unwrap();
            let source=ram.path().join("segments");let output=ram.path().join("output");
            for d in [&source,&output]{fs::create_dir(d).unwrap();fs::set_permissions(d,fs::Permissions::from_mode(0o700)).unwrap();}
            let profile=authority.path().join("profile.json");let manifest=authority.path().join("plan.json");
            let raw=serde_json::to_vec(&serde_json::json!({"provider":"box","access":"ram-read","ram_stage":source})).unwrap();
            fs::write(&profile,&raw).unwrap();fs::set_permissions(&profile,fs::Permissions::from_mode(0o600)).unwrap();
            fs::write(&manifest,b"synthetic test only").unwrap();
            let hash=|data:&[u8]|hex::encode(Sha256::digest(data));
            let p:FetchPlan=serde_json::from_value(serde_json::json!({"schema":1,"provider":"box",
                "module_root":authority.path(),"policy":profile,"host":manifest,
                "module_sha256":"a".repeat(64),"profile":profile,"profile_sha256":hash(&raw),
                "principal_id":"123","drive_id":null,"parent_id":"456","id":"789","version":"1",
                "timeout_seconds":60,"segment_timeout_seconds":10,
                "assembly":{"schema":1,"source":source,"destination":output.join("object"),"bytes":6,"sha256":hash(b"abcdef"),
                    "segments":[{"name":"first","offset":0,"bytes":3,"sha256":hash(b"abc")},
                                {"name":"second","offset":3,"bytes":3,"sha256":hash(b"def")}]}})).unwrap();
            let mut calls=0;
            let mut dispatch=|request:&[u8],timeout:Duration|->Result<serde_json::Value>{
                assert!(timeout<=Duration::from_secs(10)&&!timeout.is_zero());
                let r:serde_json::Value=serde_json::from_slice(request)?;
                let seg=&p.assembly.segments[calls];let bytes=if calls==0{b"abc"}else{b"def"};
                let dest=PathBuf::from(r["destination"].as_str().unwrap());
                assert_eq!(dest,source.join(&seg.name));
                let mut file=OpenOptions::new().write(true).create_new(true).mode(0o600).open(dest)?;
                file.write_all(bytes)?;file.set_permissions(fs::Permissions::from_mode(0o400))?;drop(file);calls+=1;
                Ok(serde_json::json!({"plugin":"box","direction":"b-in","operation":"cloud-file-ram-range-v1",
                    "source_id":"789","source_version":"1","object_bytes":6,"offset":seg.offset,"bytes":seg.bytes,"sha256":seg.sha256,
                    "whole_object_verified":false,"version_verified":true,"independent_readback":true,
                    "remote_modified":false,"create_only_local":true,"ram_only":true,"owner_read_only":true}))
            };
            fetch_with(&p,&manifest,&mut dispatch).unwrap();
            drop(dispatch);assert_eq!(calls,2);assert_eq!(fs::read(output.join("object")).unwrap(),b"abcdef");
            assert!(fetch_with(&p,&manifest,|_,_|panic!("nonempty cache must deny before dispatch")).is_err());
            // A successful worker with a mismatched receipt must not trigger
            // assembly, a second request or a blind retry.
            fs::remove_file(output.join("object")).unwrap();
            fs::remove_file(source.join("first")).unwrap();
            fs::remove_file(source.join("second")).unwrap();
            let mut denied_calls=0;
            assert!(fetch_with(&p,&manifest,|_,_|{
                denied_calls+=1;Ok(serde_json::json!({"whole_object_verified":true}))
            }).is_err());
            assert_eq!(denied_calls,1);assert!(!output.join("object").exists());

        }
        #[test]
        #[ignore="requires explicit no-swap RAM filesystem fixture"]
        fn real_ram_sparse_windows_lru_with_synthetic_dispatch(){
            use std::os::unix::fs::PermissionsExt;
            let root=PathBuf::from(std::env::var_os("MB_CLOUD_RAM_TEST_ROOT").expect("RAM fixture root"));
            prove_ram(&root).unwrap();
            let ram=tempfile::tempdir_in(&root).unwrap();let authority=tempfile::tempdir().unwrap();
            let source=ram.path().join("segments");let output=ram.path().join("output");
            for d in [&source,&output]{fs::create_dir(d).unwrap();fs::set_permissions(d,fs::Permissions::from_mode(0o700)).unwrap();}
            let profile=authority.path().join("profile.json");let manifest=authority.path().join("plan.json");
            let raw=serde_json::to_vec(&serde_json::json!({"provider":"box","access":"ram-read",
                "ram_stage":source,"max_cache_bytes":3,"max_cache_files":1})).unwrap();
            fs::write(&profile,&raw).unwrap();fs::set_permissions(&profile,fs::Permissions::from_mode(0o600)).unwrap();
            fs::write(&manifest,b"synthetic test only").unwrap();
            let hash=|data:&[u8]|hex::encode(Sha256::digest(data));
            let base=100*1024*1024u64;
            let mut p:WindowPlan=serde_json::from_value(serde_json::json!({"schema":1,"provider":"box",
                "module_root":authority.path(),"policy":profile,"host":manifest,
                "module_sha256":"a".repeat(64),"profile":profile,"profile_sha256":hash(&raw),
                "principal_id":"123","drive_id":null,"parent_id":"456","id":"789","version":"1",
                "timeout_seconds":60,"segment_timeout_seconds":10,"source":source,"output":output,
                "object_bytes":base+100,"segments":[
                    {"name":"first","offset":base,"bytes":3,"sha256":hash(b"abc")},
                    {"name":"second","offset":base+3,"bytes":3,"sha256":hash(b"def")},
                    {"name":"unused","offset":base+90,"bytes":3,"sha256":hash(b"xyz")}],
                "windows":[{"name":"cross","offset":base+1,"bytes":4,"sha256":hash(b"bcde")},
                           {"name":"hit","offset":base+4,"bytes":2,"sha256":hash(b"ef")},
                           {"name":"refetch","offset":base,"bytes":1,"sha256":hash(b"a")}] })).unwrap();
            assert!(windows_valid(&p));
            assert_eq!(window_segments(&p,&p.windows[0]).unwrap(),vec![0,1]);
            p.segments[1].offset+=1;assert!(!windows_valid(&p));p.segments[1].offset-=1;
            p.windows[0].bytes=MAX_FILE+1;assert!(!windows_valid(&p));p.windows[0].bytes=4;
            let mut requests=Vec::new();
            windows_with(&p,&manifest,|request,timeout|{
                assert!(!timeout.is_zero()&&timeout<=Duration::from_secs(10));
                let r:serde_json::Value=serde_json::from_slice(request)?;
                let offset=r["offset"].as_u64().unwrap();
                requests.push(offset);
                let bytes=if offset==base{b"abc"}else if offset==base+3{b"def"}else{panic!("unrequested segment fetched")};
                let dest=PathBuf::from(r["destination"].as_str().unwrap());
                let mut file=OpenOptions::new().write(true).create_new(true).mode(0o600).open(dest)?;
                file.write_all(bytes)?;file.set_permissions(fs::Permissions::from_mode(0o400))?;drop(file);
                Ok(serde_json::json!({"plugin":"box","direction":"b-in","operation":"cloud-file-ram-range-v1",
                    "source_id":"789","source_version":"1","object_bytes":base+100,"offset":offset,"bytes":3,"sha256":hash(bytes),
                    "whole_object_verified":false,"version_verified":true,"independent_readback":true,
                    "remote_modified":false,"create_only_local":true,"ram_only":true,"owner_read_only":true}))
            }).unwrap();
            assert_eq!(requests,vec![base,base+3,base]);
            assert_eq!(fs::read(output.join("cross")).unwrap(),b"bcde");
            assert_eq!(fs::read(output.join("hit")).unwrap(),b"ef");
            assert_eq!(fs::read(output.join("refetch")).unwrap(),b"a");
            assert_eq!(fs::read_dir(&source).unwrap().count(),1);
            assert!(source.join("first").is_file());assert!(!source.join("unused").exists());
            assert!(windows_with(&p,&manifest,|_,_|panic!("nonempty cache must deny before dispatch")).is_err());
        }
        #[test]fn sparse_windows_reject_overlap_gap_and_overflow(){
            let mut p:WindowPlan=serde_json::from_value(serde_json::json!({"schema":1,"provider":"box",
                "module_root":"/private/modules","policy":"/private/policy.json","host":"/private/host",
                "module_sha256":"a".repeat(64),"profile":"/private/profile.json","profile_sha256":"b".repeat(64),
                "principal_id":"123","drive_id":null,"parent_id":"456","id":"789","version":"1",
                "timeout_seconds":60,"segment_timeout_seconds":10,"source":"/ram/segments","output":"/ram/output",
                "object_bytes":1000000000,"segments":[{"name":"first","offset":100,"bytes":3,"sha256":"c".repeat(64)},
                {"name":"second","offset":103,"bytes":3,"sha256":"d".repeat(64)}],
                "windows":[{"name":"cross","offset":101,"bytes":4,"sha256":"e".repeat(64)}]})).unwrap();
            assert!(windows_valid(&p));
            p.segments[1].offset=102;assert!(!windows_valid(&p));
            p.segments[1].offset=104;assert!(!windows_valid(&p));
            p.segments[1].offset=103;p.windows[0].offset=u64::MAX;assert!(!windows_valid(&p));
            p.windows[0].offset=101;p.provider="icloud".into();assert!(!windows_valid(&p));
        }
        #[test]fn acquisition_requires_exact_scope_and_constructs_only_range_requests(){
            let mut p:FetchPlan=serde_json::from_value(serde_json::json!({"schema":1,"provider":"box",
                "module_root":"/private/modules","policy":"/private/policy.json","host":"/private/host",
                "module_sha256":"a".repeat(64),"profile":"/private/profile.json","profile_sha256":"b".repeat(64),
                "principal_id":"account","drive_id":null,"parent_id":"123","id":"456","version":"789",
                "timeout_seconds":60,"segment_timeout_seconds":10,"assembly":{"schema":1,"source":"/ram/segments",
                "destination":"/ram/output/object","bytes":3,"sha256":"c".repeat(64),"segments":[
                    {"name":"first","offset":0,"bytes":3,"sha256":"d".repeat(64)}]}})).unwrap();
            assert!(fetch_valid(&p));
            let seg=&p.assembly.segments[0];let r=range_request(&p,seg,Path::new("/private/snapshot.json"));
            assert_eq!(r["operation"],"cloud-file-ram-range-v1");assert_eq!(r["destination"],"/ram/segments/first");
            assert_eq!(r["confirm"],format!("RAM-RANGE-CLOUD:box:account:-:123:456:789:3:0:3:{}:/ram/segments/first","d".repeat(64)));
            assert!(!range_receipt(&p,seg,&serde_json::json!({"whole_object_verified":true})));
            p.provider="icloud".into();assert!(!fetch_valid(&p));
            p.provider="onedrive".into();assert!(!fetch_valid(&p));p.drive_id=Some("drive".into());assert!(fetch_valid(&p));
            p.segment_timeout_seconds=61;assert!(!fetch_valid(&p));
        }
        #[test]fn assembly_requires_exact_contiguous_unique_segment_pins(){
            let mut a:Assembly=serde_json::from_value(serde_json::json!({"schema":1,"source":"/private/segments",
                "destination":"/private/output/object","bytes":4,"sha256":"a".repeat(64),"segments":[
                    {"name":"first","offset":0,"bytes":2,"sha256":"b".repeat(64)},
                    {"name":"second","offset":2,"bytes":2,"sha256":"c".repeat(64)}]})).unwrap();
            assert!(assembly_valid(&a));
            for offset in [0,1,3,u64::MAX]{a.segments[1].offset=offset;assert!(!assembly_valid(&a));}
            a.segments[1].offset=2;a.segments[1].name="first".into();assert!(!assembly_valid(&a));
            a.segments[1].name="second".into();a.bytes=5;assert!(!assembly_valid(&a));
            a.bytes=4;a.destination="/private/segments/object".into();assert!(!assembly_valid(&a));
        }
        #[test]fn manifest_denies_traversal_overlap_duplicate_and_oversize(){
            let mut m:Manifest=serde_json::from_value(serde_json::json!({"schema":1,"source":"/private/ram",
                "mountpoint":"/private/view","files":[{"name":"object","bytes":3,"sha256":"a".repeat(64)}]})).unwrap();
            assert!(valid(&m));m.files[0].name="../object".into();assert!(!valid(&m));
            m.files[0].name="object".into();m.files[0].bytes=MAX_FILE+1;assert!(!valid(&m));
            m.files[0].bytes=3;m.mountpoint="/private/ram/view".into();assert!(!valid(&m));
            m.mountpoint="/private/view".into();m.files.push(Entry{name:"object".into(),bytes:1,sha256:"b".repeat(64)});assert!(!valid(&m));
        }
        #[test]fn ram_proof_matches_descriptor_mount_and_superblock(){
            let raw="12 1 0:42 / /private/cache rw,nosuid,nodev - tmpfs tmpfs rw,size=65536k,noswap\n13 1 0:43 / /other rw - ramfs ramfs rw\n14 1 0:44 / /view ro - fuse.mb-cloud-lazy view ro\n";
            assert!(ram_mount_kind(raw,12,0x01021994).is_ok());
            assert!(ram_mount_kind(raw,13,0x858458f6).is_ok());
            assert!(ram_mount_kind(raw,12,0x858458f6).is_err());
            assert!(ram_mount_kind(raw,14,0x01021994).is_err());
            assert!(ram_mount_kind(raw,99,0x01021994).is_err());
            assert!(ram_mount_kind(&raw.replace(",noswap",""),12,0x01021994).is_err());
            assert!(ram_mount_kind(&format!("{raw}{raw}"),12,0x01021994).is_err());
        }
        #[test]fn mountinfo_requires_exact_identity_and_private_read_only_options(){
            let raw=format!("32 20 0:42 / /private/view ro,nosuid,nodev,noexec - fuse.bindfs /private/ram ro,user_id={},group_id=1000\n",unsafe{libc::geteuid()});
            let mount=parse_mount(&raw,"/private/view").unwrap().unwrap();
            assert!(ours(&mount,"/private/ram"));assert!(protected(&mount));
            assert!(!ours(&mount,"other"));assert!(parse_mount(&raw,"/private/other").unwrap().is_none());
            assert!(parse_mount(&format!("{raw}{raw}"),"/private/view").is_err());
            let mount=parse_mount(&raw.replace("group_id=1000","group_id=1000,allow_other"),"/private/view").unwrap().unwrap();
            assert!(!protected(&mount));
            let mount=parse_mount(&raw.replace("ro,nosuid","rw,nosuid"),"/private/view").unwrap().unwrap();
            assert!(!protected(&mount));
        }
    }
}
fn main(){
    #[cfg(target_os="linux")]
    if let Err(e)=linux::run(){eprintln!("Cloud RAM view refused or failed: {e}");std::process::exit(1);}
    #[cfg(not(target_os="linux"))]
    {eprintln!("Cloud RAM view currently requires Linux");std::process::exit(1);}
}
