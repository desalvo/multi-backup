// Included in the Linux cache coordinator; no provider transport here.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LazyPlan{
    schema:u32,scope:WindowPlan,filename:String,frontend:PathBuf,frontend_sha256:String,
}
const MAX_LAZY_READ:u64=1024*1024;
fn lazy_valid(p:&LazyPlan)->bool{
    if p.schema!=1||!sparse_valid(&p.scope)||!p.scope.windows.is_empty()||
        !component(&p.filename)||!safe_path(&p.frontend)||!digest(&p.frontend_sha256){return false;}
    let mut next=0u64;
    for s in &p.scope.segments{
        if s.offset!=next{return false;}
        next=match next.checked_add(s.bytes){Some(n)=>n,None=>return false};
    }
    next==p.scope.object_bytes
}
struct LazyCache<'a>{
    p:&'a WindowPlan,src:File,src_id:(u64,u64,u64),
    snapshot:PathBuf,_profile_dir:tempfile::TempDir,cap:u64,count:usize,
    lru:std::collections::VecDeque<usize>,used:u64,hits:u64,misses:u64,evictions:u64,
}
impl<'a> LazyCache<'a>{
    fn open(p:&'a WindowPlan)->Result<Self>{
        use std::os::unix::fs::PermissionsExt;
        let _parent=private_dir(p.source.parent().ok_or("Missing cache parent")?)?;
        let src=private_dir(&p.source)?;let src_id=identity(&src)?;
        prove_ram(&p.source)?;cache_lock(&src,libc::LOCK_EX)?;
        let pinned=PathBuf::from(format!("/proc/self/fd/{}",src.as_raw_fd()));
        if fs::read_dir(pinned)?.next().is_some(){return Err("Lazy session requires empty cache".into());}
        cache_lock(&src,libc::LOCK_UN)?;
        let raw=Zeroizing::new(protected_config::read_owner_only(&p.profile,65536)?);
        if hex::encode(Sha256::digest(raw.as_slice()))!=p.profile_sha256{return Err("Lazy profile digest differs".into());}
        let profile:serde_json::Value=serde_json::from_slice(&raw)?;
        let budget=|key:&str,default:u64,max:u64|->Result<u64>{
            match profile.get(key){None=>Ok(default),Some(v)=>v.as_u64().filter(|n|(1..=max).contains(n)).ok_or_else(||"Invalid cache budget".into())}
        };
        let cap=budget("max_cache_bytes",64*1024*1024,MAX_BYTES)?;
        let count=budget("max_cache_files",128,MAX_FILES as u64)? as usize;
        if profile["provider"]!=p.provider||profile["access"]!="ram-read"||
            profile["ram_stage"].as_str()!=p.source.to_str()||p.segments.iter().any(|s|s.bytes>cap){
            return Err("Exact lazy RAM profile and sufficient per-segment budget required".into());
        }
        let temp=tempfile::tempdir()?;
        fs::set_permissions(temp.path(),fs::Permissions::from_mode(0o700))?;
        let snapshot=temp.path().join("profile.json");
        let mut f=OpenOptions::new().write(true).create_new(true).mode(0o600).open(&snapshot)?;
        f.write_all(raw.as_slice())?;f.sync_all()?;drop(f);
        Ok(Self{p,src,src_id,snapshot,_profile_dir:temp,cap,count,lru:Default::default(),used:0,hits:0,misses:0,evictions:0})
    }
    fn check(&self)->Result<()>{
        if identity(&private_dir(&self.p.source)?)?!=self.src_id{return Err("Lazy cache identity changed".into());}
        prove_ram(&self.p.source)
    }
    fn member(&self,s:&Segment)->Result<(File,fs::Metadata,PathBuf)>{
        let path=PathBuf::from(format!("/proc/self/fd/{}",self.src.as_raw_fd())).join(&s.name);
        let f=OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK|libc::O_CLOEXEC).open(&path)?;
        let m=f.metadata()?;
        if !m.is_file()||m.uid()!=unsafe{libc::geteuid()}||m.mode()&0o777!=0o400||
            m.nlink()!=1||m.len()!=s.bytes||identity(&f)?.2!=self.src_id.2{return Err("Unsafe lazy cache member".into());}
        Ok((f,m,path))
    }
    fn read(&mut self,offset:u64,bytes:u64,deadline:Instant,
        dispatch:&mut impl FnMut(&[u8],Duration)->Result<serde_json::Value>)->Result<Zeroizing<Vec<u8>>>{
        use multi_backup_core::https_object::pinned_copy;
        use std::io::{Seek,SeekFrom};
        if bytes==0||bytes>MAX_LAZY_READ||offset.checked_add(bytes).is_none_or(|n|n>self.p.object_bytes){
            return Err("Invalid kernel byte request".into());
        }
        let w=Window{name:String::new(),offset,bytes,sha256:String::new()};
        let mut result=Zeroizing::new(Vec::with_capacity(bytes as usize));
        for i in window_segments(self.p,&w).ok_or("Uncovered kernel request")?{
            if STOP.load(Ordering::Relaxed)||Instant::now()>=deadline{return Err("Lazy session deadline or stop reached".into());}
            let seg=&self.p.segments[i];
            #[cfg(test)]
            eprintln!("lazy coordinator: verifying RAM identity before segment");
            self.check()?;
            cache_lock(&self.src,libc::LOCK_EX)?;
            verify(&cache_manifest(self.p,&self.lru),&self.src)?;
            #[cfg(test)]
            eprintln!("lazy coordinator: cache membership verified");
            if let Some(pos)=self.lru.iter().position(|v|*v==i){
                self.lru.remove(pos);self.lru.push_back(i);self.hits+=1;
            }else{
                while self.used.checked_add(seg.bytes).is_none_or(|n|n>self.cap)||self.lru.len()>=self.count{
                    let old=self.lru.pop_front().ok_or("Lazy cache budget exhausted")?;
                    let entry=&self.p.segments[old];let (f,before,path)=self.member(entry)?;
                    pinned_copy(&f,std::io::sink(),entry.bytes,&entry.sha256)?;
                    if !stable(&before,&f.metadata()?)||!stable(&before,&fs::symlink_metadata(&path)?){return Err("Lazy eviction member changed".into());}
                    fs::remove_file(path)?;self.used-=entry.bytes;self.evictions+=1;
                }
                self.src.sync_all()?;cache_lock(&self.src,libc::LOCK_UN)?;
                let remaining=deadline.saturating_duration_since(Instant::now());
                if remaining.is_zero(){return Err("Lazy deadline before dispatch".into());}
                let request=serde_json::to_vec(&window_request(self.p,seg,&self.snapshot))?;
                let receipt=dispatch(&request,remaining.min(Duration::from_secs(self.p.segment_timeout_seconds)))?;
                if !window_receipt(self.p,seg,&receipt){return Err("Lazy segment receipt mismatch".into());}
                self.check()?;cache_lock(&self.src,libc::LOCK_EX)?;
                self.lru.push_back(i);self.used+=seg.bytes;self.misses+=1;
                verify(&cache_manifest(self.p,&self.lru),&self.src)?;
            }
            let (mut f,before,path)=self.member(seg)?;
            pinned_copy(&f,std::io::sink(),seg.bytes,&seg.sha256)?;
            let start=offset.max(seg.offset);let stop=(offset+bytes).min(seg.offset+seg.bytes);
            f.seek(SeekFrom::Start(start-seg.offset))?;
            let old=result.len();result.resize(old+(stop-start) as usize,0);
            f.read_exact(&mut result[old..])?;
            if !stable(&before,&f.metadata()?)||!stable(&before,&fs::symlink_metadata(&path)?){
                return Err("Lazy cache member changed during read".into());
            }
            cache_lock(&self.src,libc::LOCK_UN)?;
        }
        if result.len() as u64!=bytes{return Err("Incomplete authenticated kernel read".into());}
        Ok(result)
    }
}
fn lazy_ours(m:&Mount,source:&str)->bool{m.kind=="fuse.mb-cloud-lazy"&&m.source==source&&owned(m)}
struct LazyMount{child:Child,target:PathBuf,source:String,mount_id:Option<u64>}
impl Drop for LazyMount{
    fn drop(&mut self){
        if let Ok(Some(m))=mounted(&self.target){
            if self.mount_id==Some(m.id)&&lazy_ours(&m,&self.source){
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
fn nonblocking(fd:libc::c_int)->Result<()>{
    let flags=unsafe{libc::fcntl(fd,libc::F_GETFL)};
    if flags<0||unsafe{libc::fcntl(fd,libc::F_SETFL,flags|libc::O_NONBLOCK)}<0{return Err("Unable to make FUSE channel nonblocking".into());}
    Ok(())
}
fn channel_read(input:&mut impl Read,buf:&mut [u8],deadline:Instant,mut check:impl FnMut()->Result<()>)->Result<bool>{
    let mut at=0;
    while at<buf.len(){
        if STOP.load(Ordering::Relaxed)||Instant::now()>=deadline{
            if at==0{return Ok(false);}return Err("Incomplete FUSE request at session end".into());
        }
        check()?;
        match input.read(&mut buf[at..]){
            Ok(0)=>return Err("FUSE request channel closed".into()),
            Ok(n)=>at+=n,
            Err(e) if matches!(e.kind(),std::io::ErrorKind::WouldBlock|std::io::ErrorKind::Interrupted)=>thread::sleep(Duration::from_millis(20)),
            Err(e)=>return Err(e.into())
        }
    }Ok(true)
}
fn channel_write(out:&mut impl Write,mut data:&[u8],deadline:Instant)->Result<()>{
    while !data.is_empty(){
        if STOP.load(Ordering::Relaxed)||Instant::now()>=deadline{return Err("FUSE response deadline reached".into());}
        match out.write(data){
            Ok(0)=>return Err("FUSE response channel closed".into()),
            Ok(n)=>data=&data[n..],
            Err(e) if matches!(e.kind(),std::io::ErrorKind::WouldBlock|std::io::ErrorKind::Interrupted)=>thread::sleep(Duration::from_millis(20)),
            Err(e)=>return Err(e.into())
        }
    }Ok(())
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LazyTreePlan{schema:u32,frontend:PathBuf,frontend_sha256:String,files:Vec<LazyTreeObject>}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LazyTreeObject{path:String,scope:WindowPlan}
fn tree_name(s:&str)->bool{
    !s.is_empty()&&s.len()<=512&&s.split('/').count()<=8&&s.split('/').all(component)
}
fn complete_scope(s:&WindowPlan)->bool{
    if !sparse_valid(s)||!s.windows.is_empty(){return false;}
    let mut next=0u64;
    for seg in &s.segments{
        if seg.offset!=next{return false;}
        next=match next.checked_add(seg.bytes){Some(n)=>n,None=>return false};
    }
    next==s.object_bytes
}
fn tree_valid(files:&[(&str,&WindowPlan)])->bool{
    if files.is_empty()||files.len()>32{return false;}
    let first=files[0].1;
    let mut total_segments=0usize;
    for (i,(name,s)) in files.iter().enumerate(){
        if !tree_name(name)||!complete_scope(s)||s.output!=first.output||s.timeout_seconds!=first.timeout_seconds{return false;}
        total_segments+=s.segments.len();
        if total_segments>4096{return false;}
        for (other,t) in &files[..i]{
            if name==other||name.strip_prefix(*other).is_some_and(|tail|tail.starts_with('/'))||
                other.strip_prefix(*name).is_some_and(|tail|tail.starts_with('/'))||!disjoint(&s.source,&t.source){return false;}
        }
    }
    true
}
fn lazy_mount(p:&LazyPlan,manifest:&Path)->Result<()>{
    lazy_mount_with(p,manifest,|request,timeout|multi_backup_core::dynamic_plugins::execute_local_cloud_range(
        &p.scope.module_root,&p.scope.policy,&p.scope.provider,&p.scope.host,request,timeout,&p.scope.module_sha256))
}
fn lazy_mount_with(p:&LazyPlan,manifest:&Path,mut dispatch:impl FnMut(&[u8],Duration)->Result<serde_json::Value>)->Result<()>{
    if !lazy_valid(p){return Err("Invalid single lazy mount plan".into());}
    lazy_files_with(&[(p.filename.as_str(),&p.scope)],&p.frontend,&p.frontend_sha256,manifest,|_,r,t|dispatch(r,t))
}
fn lazy_tree(p:&LazyTreePlan,manifest:&Path)->Result<()>{
    if p.schema!=1{return Err("Invalid tree schema".into());}
    let files:Vec<_>=p.files.iter().map(|f|(f.path.as_str(),&f.scope)).collect();
    lazy_files_with(&files,&p.frontend,&p.frontend_sha256,manifest,|i,r,t|{
        let s=&p.files[i].scope;
        multi_backup_core::dynamic_plugins::execute_local_cloud_range(&s.module_root,&s.policy,&s.provider,&s.host,r,t,&s.module_sha256)
    })
}
fn lazy_progress(caches:&[LazyCache<'_>],requests:u64)->serde_json::Value{
    serde_json::json!({"operation":"cloud-lazy-view-progress-v1","requests":requests,"objects":caches.len(),
        "cache_hits":caches.iter().map(|c|c.hits).sum::<u64>(),"cache_misses":caches.iter().map(|c|c.misses).sum::<u64>(),
        "cache_evictions":caches.iter().map(|c|c.evictions).sum::<u64>(),"cache_bytes":caches.iter().map(|c|c.used).sum::<u64>(),
        "cache_budget_bytes":caches.iter().map(|c|c.cap).sum::<u64>(),
        "cache_files":caches.iter().map(|c|c.lru.len()).sum::<usize>(),"cache_budget_files":caches.iter().map(|c|c.count).sum::<usize>(),
        "remote_modified":false,"whole_object_verified":false})
}
fn emit_lazy_progress(caches:&[LazyCache<'_>],requests:u64)->Result<()>{
    // Opt-in local numeric telemetry; no path, object identity or content.
    println!("{}",lazy_progress(caches,requests));std::io::stdout().flush()?;Ok(())
}
fn lazy_files_with(files:&[(&str,&WindowPlan)],frontend:&Path,frontend_sha256:&str,manifest:&Path,
    mut dispatch:impl FnMut(usize,&[u8],Duration)->Result<serde_json::Value>)->Result<()>{
    if unsafe{libc::geteuid()}==0||unsafe{libc::getuid()}!=unsafe{libc::geteuid()}||
        !tree_valid(files)||!safe_path(frontend)||!digest(frontend_sha256){
        return Err("Explicit complete locally pinned lazy file tree required".into());
    }
    let mountpoint=files[0].1.output.as_path();
    for (_,s) in files{
        for path in [s.module_root.as_path(),s.policy.as_path(),s.host.as_path(),s.profile.as_path(),frontend,manifest]{
            if !disjoint(path,mountpoint)||files.iter().any(|(_,t)|!disjoint(path,&t.source))||path.canonicalize()?!=path{
                return Err("Canonical authority paths outside mount and every cache required".into());
            }
        }
    }
    let helper_file=OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_CLOEXEC|libc::O_NONBLOCK).open(frontend)?;
    let meta=helper_file.metadata()?;
    if !meta.is_file()||meta.mode()&0o022!=0||meta.mode()&0o6000!=0||
        !matches!(meta.uid(),0) && meta.uid()!=unsafe{libc::geteuid()}||meta.len()==0||meta.len()>16*1024*1024{
        return Err("Untrusted FUSE frontend".into());
    }
    multi_backup_core::https_object::pinned_copy(&helper_file,std::io::sink(),meta.len(),frontend_sha256)?;
    guard_plaintext()?;
    let mut caches=Vec::new();let mut cap=0u64;let mut count=0usize;
    let mut ids=BTreeSet::new();
    for (_,scope) in files{
        let cache=LazyCache::open(scope)?;
        if !ids.insert(cache.src_id){return Err("Aliased tree cache directory".into());}
        cap=cap.checked_add(cache.cap).ok_or("Tree cache budget overflow")?;
        count=count.checked_add(cache.count).ok_or("Tree cache count overflow")?;
        if cap>MAX_BYTES||count>MAX_FILES{return Err("Aggregate tree cache budget exceeds limit".into());}
        caches.push(cache);
    }
    let _parent=private_dir(mountpoint.parent().ok_or("Missing mount parent")?)?;
    let target=private_dir(mountpoint)?;
    if fs::read_dir(mountpoint)?.next().is_some()||mounted(mountpoint)?.is_some(){return Err("Exact empty unmounted target required".into());}
    let target_id=identity(&target)?;
    let source=format!("mb-cloud-lazy-{:016x}",rand::random::<u64>());
    // Execute the verified descriptor, not a second resolution of the name.
    let fd_path=format!("/proc/self/fd/{}",helper_file.as_raw_fd());
    let mut cmd=helper(&fd_path);
    cmd.arg(mountpoint).arg(&source);
    for (name,scope) in files{cmd.arg(name).arg(scope.object_bytes.to_string());}
    cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    // Test-only diagnostics, never emit native frontend stderr in the desktop.
    #[cfg(test)]
    if std::env::var_os("MB_CLOUD_LAB_WORK_ROOT").is_some(){
        cmd.env("MB_CLOUD_LAB_TRACE","1").stderr(Stdio::inherit());
    }
    STOP.store(false,Ordering::Relaxed);
    unsafe{libc::signal(libc::SIGINT,stop as *const () as libc::sighandler_t);libc::signal(libc::SIGTERM,stop as *const () as libc::sighandler_t);}
    if identity(&private_dir(mountpoint)?)?!=target_id||!stable(&meta,&helper_file.metadata()?){return Err("Mountpoint or frontend changed".into());}
    let mut view=LazyMount{child:cmd.spawn()?,target:mountpoint.to_owned(),source,mount_id:None};
    let mut input=view.child.stdout.take().ok_or("Missing FUSE input")?;
    let mut output=view.child.stdin.take().ok_or("Missing FUSE output")?;
    nonblocking(input.as_raw_fd())?;nonblocking(output.as_raw_fd())?;
    let startup=Instant::now()+Duration::from_secs(10);
    let id=loop{
        if STOP.load(Ordering::Relaxed)||Instant::now()>=startup||view.child.try_wait()?.is_some(){return Err("Lazy FUSE startup failed".into());}
        if let Some(m)=mounted(mountpoint)?{
            if lazy_ours(&m,&view.source){view.mount_id=Some(m.id);}
            if !lazy_ours(&m,&view.source)||!protected(&m){
                return Err(format!("Lazy FUSE identity or protection mismatch: kind={}, source_matches={}, options={}, super_options={}",m.kind,m.source==view.source,m.options,m.super_options).into());
            }
            break m.id;
        }
        thread::sleep(Duration::from_millis(100));
    };
    println!("Cloud lazy view mounted read-only");std::io::stdout().flush()?;
    let deadline=Instant::now()+Duration::from_secs(files[0].1.timeout_seconds);
    let check=||->Result<()>{
        no_swap()?;
        if !mounted(mountpoint)?.is_some_and(|m|m.id==id&&lazy_ours(&m,&view.source)&&protected(&m)){
            return Err("Lazy kernel mount identity lost".into());
        }Ok(())
    };
    let mut requests=0u64;
    #[cfg(test)]
    eprintln!("lazy coordinator: entering request loop");
    let telemetry=std::env::var_os("MB_CLOUD_DESKTOP_TELEMETRY").is_some_and(|v|v=="1");
    let mut last_sample=Instant::now();
    if telemetry{emit_lazy_progress(&caches,requests)?;}
    loop{
        let mut req=[0u8;28];
        if !channel_read(&mut input,&mut req,deadline,&check)?{break;}
        #[cfg(test)]
        eprintln!("lazy coordinator: request frame received");
        if &req[..4]!=b"MBR2"{return Err("Invalid FUSE request frame".into());}
        let index=usize::try_from(u64::from_le_bytes(req[4..12].try_into()?))?;
        let offset=u64::from_le_bytes(req[12..20].try_into()?);
        let bytes=u64::from_le_bytes(req[20..28].try_into()?);
        let cache=caches.get_mut(index).ok_or("Unknown FUSE object index")?;
        let data=match cache.read(offset,bytes,deadline,&mut |r,t|dispatch(index,r,t)){
            Ok(v)=>v,
            Err(e)=>{let _=channel_write(&mut output,&[1,0,0,0,0,0,0,0],deadline);return Err(e);}
        };
        check()?;cache.check()?;
        let mut header=[0u8;8];header[4..].copy_from_slice(&(data.len() as u32).to_le_bytes());
        channel_write(&mut output,&header,deadline)?;channel_write(&mut output,&data,deadline)?;
        requests+=1;
        if telemetry&&last_sample.elapsed()>=Duration::from_secs(5){
            emit_lazy_progress(&caches,requests)?;last_sample=Instant::now();
        }
    }
    // Close the response channel first. If a reader raced the deadline/stop,
    // a frontend callback must receive EOF instead of waiting for a response
    // while fusermount waits for that callback. Drop the request channel too.
    // The verified mount identity remains required by LazyMount::drop.
    #[cfg(test)]
    eprintln!("lazy coordinator: closing channels and unmounting");
    drop(output);drop(input);drop(view);
    if mounted(mountpoint)?.is_some()||identity(&private_dir(mountpoint)?)?!=target_id{
        return Err("Lazy FUSE teardown incomplete".into());
    }
    println!("{}",serde_json::json!({"operation":"cloud-lazy-view-v1","requests":requests,"objects":files.len(),"cache_hits":caches.iter().map(|c|c.hits).sum::<u64>(),
        "cache_misses":caches.iter().map(|c|c.misses).sum::<u64>(),"cache_evictions":caches.iter().map(|c|c.evictions).sum::<u64>(),"remote_modified":false,"whole_object_verified":false}));
    Ok(())
}

#[cfg(test)]
mod lazy_tests{
    use super::*;
    #[test]
    fn tree_admission_rejects_aliases_conflicts_and_incomplete_maps(){
        let scope=|source:&str|->WindowPlan{serde_json::from_value(serde_json::json!({
            "schema":1,"provider":"box","module_root":"/private/modules","policy":"/private/policy.json",
            "host":"/private/host","module_sha256":"a".repeat(64),"profile":"/private/profile.json",
            "profile_sha256":"b".repeat(64),"principal_id":"123","drive_id":null,"parent_id":"456",
            "id":"789","version":"1","timeout_seconds":60,"segment_timeout_seconds":10,
            "source":source,"output":"/private/mount","object_bytes":3,
            "segments":[{"name":"first","offset":0,"bytes":3,"sha256":"c".repeat(64)}],"windows":[]
        })).unwrap()};
        let first=scope("/private/cache/one");let mut second=scope("/private/cache/two");
        assert!(tree_valid(&[("docs/one",&first),("docs/two",&second)]));
        for name in ["","/other","docs//two","docs/../two","docs/.","docs/.mb-cloud-read-bad","a/b/c/d/e/f/g/h/i"]{
            assert!(!tree_valid(&[(name,&first)]));
        }
        assert!(!tree_valid(&[("docs",&first),("docs/two",&second)]));
        assert!(!tree_valid(&[("docs/two",&first),("docs",&second)]));
        assert!(!tree_valid(&[("one",&first),("one",&second)]));
        assert!(!tree_valid(&[("one",&first),("two",&first)]));
        second.source="/private/cache/one/child".into();assert!(!tree_valid(&[("one",&first),("two",&second)]));
        second.source="/private/cache/two".into();second.timeout_seconds=61;assert!(!tree_valid(&[("one",&first),("two",&second)]));
        second.timeout_seconds=60;second.object_bytes=4;assert!(!tree_valid(&[("one",&first),("two",&second)]));
    }
    #[test]
    #[ignore="requires explicit no-swap RAM filesystem and genuine FUSE fixture"]
    fn real_lazy_fuse_with_synthetic_dispatch(){exercise_lazy_mount(false);}
    #[test]
    #[ignore="requires explicit no-swap RAM filesystem and genuine FUSE fixture"]
    fn real_lazy_tree_with_synthetic_dispatch(){exercise_lazy_mount(true);}
    fn exercise_lazy_mount(multi:bool){
        use std::{io::{Seek,SeekFrom},os::unix::fs::PermissionsExt};
        let root=PathBuf::from(std::env::var_os("MB_CLOUD_RAM_TEST_ROOT").expect("RAM fixture root"));
        let frontend=PathBuf::from(std::env::var_os("MB_CLOUD_LAZY_FRONTEND").expect("FUSE frontend")).canonicalize().unwrap();
        let hash=|data:&[u8]|hex::encode(Sha256::digest(data));
        let ram=tempfile::tempdir_in(&root).unwrap();
        let authority=match std::env::var_os("MB_CLOUD_LAB_WORK_ROOT"){
            Some(path)=>tempfile::tempdir_in(path).unwrap(),
            None=>tempfile::tempdir().unwrap(),
        };
        eprintln!("lazy fixture: authority/cache directories created; multi={multi}");
        let source=ram.path().join("segments");let mountpoint=authority.path().join("mount");
        for d in [&source,&mountpoint]{fs::create_dir(d).unwrap();fs::set_permissions(d,fs::Permissions::from_mode(0o700)).unwrap();}
        let profile=authority.path().join("profile.json");let manifest=authority.path().join("plan.json");
        let raw=serde_json::to_vec(&serde_json::json!({"provider":"box","access":"ram-read",
            "ram_stage":source,"max_cache_bytes":3,"max_cache_files":1})).unwrap();
        fs::write(&profile,&raw).unwrap();fs::set_permissions(&profile,fs::Permissions::from_mode(0o600)).unwrap();
        fs::write(&manifest,b"synthetic test only").unwrap();
        let plan=serde_json::json!({"schema":1,"filename":"object",
            "frontend":frontend,"frontend_sha256":hash(&fs::read(&frontend).unwrap()),"scope":{
            "schema":1,"provider":"box","module_root":authority.path().join("modules"),
            "policy":profile,"host":manifest,"module_sha256":"a".repeat(64),"profile":profile,
            "profile_sha256":hash(&raw),"principal_id":"123","drive_id":null,"parent_id":"456",
            "id":"789","version":"1","timeout_seconds":30,"segment_timeout_seconds":5,
            "source":source,"output":mountpoint,"object_bytes":9,
            "segments":[{"name":"first","offset":0,"bytes":3,"sha256":hash(b"abc")},
              {"name":"second","offset":3,"bytes":3,"sha256":hash(b"def")},
              {"name":"third","offset":6,"bytes":3,"sha256":hash(b"ghi")}],"windows":[]}});
        let p:LazyPlan=serde_json::from_value(plan.clone()).unwrap();
        let other_source=ram.path().join("other-segments");
        let other_profile=authority.path().join("other-profile.json");
        fs::create_dir(&other_source).unwrap();fs::set_permissions(&other_source,fs::Permissions::from_mode(0o700)).unwrap();
        let other_raw=serde_json::to_vec(&serde_json::json!({"provider":"box","access":"ram-read",
            "ram_stage":other_source,"max_cache_bytes":3,"max_cache_files":1})).unwrap();
        fs::write(&other_profile,&other_raw).unwrap();fs::set_permissions(&other_profile,fs::Permissions::from_mode(0o600)).unwrap();
        let mut other=plan["scope"].clone();
        other["source"]=serde_json::json!(other_source);
        other["profile"]=serde_json::json!(other_profile);
        other["profile_sha256"]=serde_json::json!(hash(&other_raw));
        other["id"]=serde_json::json!("790");
        other["segments"]=serde_json::json!([{"name":"first","offset":0,"bytes":3,"sha256":hash(b"xyz")},
             {"name":"second","offset":3,"bytes":3,"sha256":hash(b"uvw")},
             {"name":"third","offset":6,"bytes":3,"sha256":hash(b"rst")}]);
        let other:WindowPlan=serde_json::from_value(other).unwrap();
        let mut files=vec![(p.filename.as_str(),&p.scope)];
        if multi{files.push(("docs/nested/other",&other));}
        assert!(tree_valid(&files));
        assert!(!tree_valid(&[("object",&p.scope),("object",&other)]));
        assert!(!tree_valid(&[("object",&p.scope),("object/child",&other)]));
        assert!(!tree_valid(&[("object",&p.scope),("../other",&other)]));
        assert!(!tree_valid(&[("object",&p.scope),("other",&p.scope)]));
        fs::create_dir(&p.scope.module_root).unwrap();
        assert!(lazy_valid(&p));
        let target=mountpoint.clone();
        eprintln!("lazy fixture: starting kernel reader and coordinator");
        let reader=thread::spawn(move||->Result<()>{
            struct StopOnDrop;
            impl Drop for StopOnDrop{fn drop(&mut self){STOP.store(true,Ordering::Relaxed);}}
            let _stop=StopOnDrop;
            let wait=Instant::now()+Duration::from_secs(8);
            while Instant::now()<wait&&mounted(&target)?.is_none(){thread::sleep(Duration::from_millis(50));}
            if mounted(&target)?.is_none(){return Err("Synthetic mount never appeared".into());}
            eprintln!("lazy fixture reader: kernel mount visible; checking attributes");
            let object=target.join("object");
            assert_eq!(fs::metadata(&object)?.len(),9);
            assert!(OpenOptions::new().write(true).open(&object).is_err());
            assert!(fs::File::create(target.join("new")).is_err());
            eprintln!("lazy fixture reader: checking cross-segment read");
            let mut f=File::open(&object)?;
            let mut buf=[0u8;4];f.seek(SeekFrom::Start(1))?;f.read_exact(&mut buf)?;assert_eq!(&buf,b"bcde");
            let mut tail=[0u8;2];f.seek(SeekFrom::Start(4))?;f.read_exact(&mut tail)?;assert_eq!(&tail,b"ef");
            let mut first=[0u8;1];f.seek(SeekFrom::Start(0))?;f.read_exact(&mut first)?;assert_eq!(&first,b"a");
            drop(f);
            eprintln!("lazy fixture reader: basic reads completed");
            if multi{
                let root_names: BTreeSet<_>=fs::read_dir(&target)?.map(|e|e.unwrap().file_name().into_string().unwrap()).collect();
                assert_eq!(root_names,BTreeSet::from(["docs".to_owned(),"object".to_owned()]));
                assert_eq!(fs::read_dir(target.join("docs"))?.count(),1);
                assert_eq!(fs::read_dir(target.join("docs/nested"))?.count(),1);
                let path=target.join("docs/nested/other");assert_eq!(fs::metadata(&path)?.len(),9);
                let mut g=File::open(&path)?;let mut data=[0u8;2];g.seek(SeekFrom::Start(1))?;g.read_exact(&mut data)?;assert_eq!(&data,b"yz");drop(g);
                assert!(File::open(target.join("docs/missing")).is_err());
                let mut f=File::open(&object)?;let mut data=[0u8;1];f.read_exact(&mut data)?;assert_eq!(&data,b"a");
            }
            eprintln!("lazy fixture reader: all checks completed");
            Ok(())
        });
        let mut requests=Vec::new();
        let result=lazy_files_with(&files,&p.frontend,&p.frontend_sha256,&manifest,|index,request,timeout|{
            assert!(!timeout.is_zero()&&timeout<=Duration::from_secs(5));
            let r:serde_json::Value=serde_json::from_slice(request)?;
            let offset=r["offset"].as_u64().unwrap();requests.push((index,offset));
            eprintln!("lazy fixture: synthetic range dispatched index={index} offset={offset}");
            let bytes=match (index,offset){(0,0)=>b"abc",(0,3)=>b"def",(1,0)=>b"xyz",_=>panic!("unrequested segment fetched")};
            let dest=PathBuf::from(r["destination"].as_str().unwrap());
            let mut file=OpenOptions::new().write(true).create_new(true).mode(0o600).open(dest)?;
            file.write_all(bytes)?;file.set_permissions(fs::Permissions::from_mode(0o400))?;drop(file);
            Ok(serde_json::json!({"plugin":"box","direction":"b-in","operation":"cloud-file-ram-range-v1",
                "source_id":if index==0{"789"}else{"790"},"source_version":"1","object_bytes":9,"offset":offset,"bytes":3,"sha256":hash(bytes),
                "whole_object_verified":false,"version_verified":true,"independent_readback":true,
                "remote_modified":false,"create_only_local":true,"ram_only":true,"owner_read_only":true}))
        });
        // A broken kernel callback must not block the complete CI job.
        // On this ignored, isolated disposable lab test only, exit nonzero
        // without walking possibly still-mounted TempDir trees. The outer
        // supervisor records mountinfo and preserves an uncertain fixture.
        eprintln!("lazy fixture: coordinator returned: {}",match &result{Ok(())=>"success".into(),Err(e)=>format!("{e}")});
        let wait=Instant::now()+Duration::from_secs(8);
        while !reader.is_finished()&&Instant::now()<wait{thread::sleep(Duration::from_millis(50));}
        if !reader.is_finished(){
            eprintln!("lazy fixture: kernel reader did not terminate after coordinator teardown");
            std::process::exit(1);
        }
        let read_result=reader.join().unwrap();
        STOP.store(false,Ordering::Relaxed);
        result.unwrap();read_result.unwrap();
        if multi{assert_eq!(requests,vec![(0,0),(0,3),(0,0),(1,0)]);}else{assert_eq!(requests,vec![(0,0),(0,3),(0,0)]);}
        assert!(mounted(&mountpoint).unwrap().is_none());
        assert_eq!(fs::read_dir(&source).unwrap().count(),1);
        assert!(source.join("first").is_file());assert!(!source.join("third").exists());
        if multi{assert_eq!(fs::read(other_source.join("first")).unwrap(),b"xyz");}
    }
}
