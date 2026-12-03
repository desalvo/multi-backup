//! Transactional, data-only package management. This module never executes
//! downloaded code. The exact local approval remains a separate authority.
//! Immutable package blobs are published before the single atomic state file.
//! A crash can leave an unreferenced blob, never a partially selected version.
use super::{directory,id,hex_digest,library_name,Policy,Inventory,Installed,Result,MAX_LIB,
    release_catalog::{self,Release,Catalog,numeric}};
use base64::{Engine,engine::general_purpose::STANDARD};
use fs2::FileExt;
use serde::{Deserialize,Serialize};
use sha2::{Digest,Sha256};
use std::{collections::BTreeMap,fs::{self,File,OpenOptions},io::Write,path::{Path,PathBuf}};

const STATE_LIMIT:u64=1024*1024;
const MAX_RECORDS:usize=256;
const MAX_BLOB_BYTES:u64=32*1024*1024;
const MAX_BLOBS:usize=512;
const MAX_STORE_BYTES:u64=2*1024*1024*1024;
const PACKAGE_ROOT:&str="https://github.com/desalvo/multi-backup/releases/download/plugin-packages-v1";

#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry{
    pub current:Release,
    pub previous:Option<Release>,
    pub enabled:bool,
    pub removed:bool,
    #[serde(default)] pub draining:bool,
}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct State{
    schema:u32,generation:u64,feed_sequence:u64,feed_digest:String,
    #[serde(default)] bundle_initialized:bool,
    entries:BTreeMap<String,Entry>,
}
impl Default for State{
    fn default()->Self{Self{schema:1,generation:0,feed_sequence:0,feed_digest:String::new(),bundle_initialized:false,entries:BTreeMap::new()}}
}
#[derive(Clone,Debug,Serialize)]
pub struct Snapshot{
    pub generation:u64,pub bundle_initialized:bool,pub entries:BTreeMap<String,Entry>,pub inventory:Inventory,
    pub verified:BTreeMap<String,bool>,
}
impl Snapshot{
    /// Data-only advertisement for a future authenticated replica scheduler.
    /// A lease-time local recheck is mandatory; inventory is not execution permission.
    pub fn admission_inventory(&self)->Inventory{
        let mut inventory=Inventory::default();
        for (name,entry) in &self.entries{
            if !entry.enabled||entry.removed||entry.draining{continue}
            if self.verified.get(name)==Some(&true){
                if let Some(module)=self.inventory.modules.get(name){
                    inventory.modules.insert(name.clone(),module.clone());continue
                }
            }
            inventory.rejected+=1;
        }
        inventory
    }
}
#[derive(Clone,Copy,Debug,Deserialize,Serialize,PartialEq,Eq)]
#[serde(rename_all="snake_case")]
pub enum Action{Install,Update,Enable,Disable,Remove,Rollback,Drain}
#[derive(Clone,Debug,Deserialize,Serialize)]
#[serde(deny_unknown_fields)]
pub struct Request{
    pub action:Action,pub id:String,pub generation:u64,
    pub version:Option<String>,pub package_sha256:Option<String>,
}
#[derive(Deserialize,Serialize)]
#[serde(deny_unknown_fields)]
struct Package{schema:u32,manifest:String,signature:String,library:String}

pub struct Store{root:PathBuf,policy:PathBuf}
/// Immutable reference to an admitted job's exact plugin artifact. Holding
/// the lease prevents an update/removal/disable/rollback of that provider
/// across local processes. This is not resource IAM or permission to execute
/// native code. The eventual worker must independently enforce both.
pub struct JobLease{
    _lock:File,verified:super::Verified,release:Release,role:String,policy_path:PathBuf,
}
impl JobLease{
    pub fn installed(&self)->&Installed{self.verified.installed()}
    pub fn release(&self)->&Release{&self.release}
    pub fn role(&self)->&str{&self.role}
    pub(crate) fn verified(&self)->&super::Verified{&self.verified}
    pub(crate) fn reload_policy(&self)->Result<Policy>{Policy::load(&self.policy_path)}
    /// An execution path must re-check revocation immediately before launch.
    pub fn revalidate(&self,policy:&Policy)->Result<()>{
        let keys=policy.keys_checked()?;
        if !keys.iter().any(|k|digest(k)==self.verified.installed().signer)||
            policy.revoked_digests.contains(&self.release.package_sha256){
            return Err("Pinned plugin publisher or package revoked".into())
        }
        policy.authorize(&self.verified.installed().manifest,&self.verified.installed().signer)
    }
}
/// Reconcile catalogue offers with installed metadata even if the currently
/// installed artifact has lost its exact approval. Do not mark it verified.
pub fn reconcile_offers(offers:&mut [release_catalog::Offer],snapshot:&Snapshot){
    for offer in offers{
        if offer.status=="compiled_provider"{continue}
        let Some(e)=snapshot.entries.get(&offer.release.id) else{continue};
        if e.removed{offer.installed_version=None;offer.status="available";continue}
        offer.installed_version=Some(e.current.version.clone());
        offer.status=match numeric(&e.current.version).cmp(&numeric(&offer.release.version)){
            std::cmp::Ordering::Less=>"update_available",
            std::cmp::Ordering::Greater=>"installed_newer",
            std::cmp::Ordering::Equal if e.current.package_sha256!=offer.release.package_sha256=>"artifact_conflict",
            std::cmp::Ordering::Equal if !snapshot.verified.get(&offer.release.id).copied().unwrap_or(false)=>"approval_required",
            _=>"current",
        };
    }
}
fn digest(bytes:&[u8])->String{hex::encode(Sha256::digest(bytes))}
fn sync_dir(path:&Path)->Result<()>{
    #[cfg(unix)] File::open(path)?.sync_all()?;
    #[cfg(not(unix))] let _=path;
    Ok(())
}
fn private_file(path:&Path,bytes:&[u8])->Result<()>{
    let mut options=OpenOptions::new();options.write(true).create_new(true);
    #[cfg(unix)]{
        use std::os::unix::fs::OpenOptionsExt;options.mode(0o600);
    }
    let mut f=options.open(path)?;f.write_all(bytes)?;f.sync_all()?;Ok(())
}
fn private_dir(path:&Path)->Result<()>{
    directory(path)?;
    #[cfg(unix)]{
        use std::os::unix::fs::MetadataExt;
        if fs::symlink_metadata(path)?.mode()&0o077!=0{return Err("Plugin store must be owner-only".into())}
    }
    Ok(())
}
fn protected_lock_mode(path:&Path,exclusive:bool)->Result<File>{
    let mut opts=OpenOptions::new();opts.read(true).write(true).create(true);
    #[cfg(unix)]{
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK);
    }
    if let Ok(m)=fs::symlink_metadata(path){
        if !m.is_file(){return Err("Unsafe plugin store lock".into())}
    }
    let f=opts.open(path)?;
    let m=f.metadata()?;
    if !m.is_file(){return Err("Unsafe plugin store lock".into())}
    #[cfg(unix)]{
        use std::os::unix::fs::MetadataExt;
        if m.uid()!=unsafe{libc::geteuid()}||m.mode()&0o077!=0||m.nlink()!=1{
            return Err("Unsafe plugin store lock permissions".into())
        }
        let current=fs::symlink_metadata(path)?;
        if current.ino()!=m.ino()||current.dev()!=m.dev(){return Err("Plugin store lock replaced".into())}
    }
    if exclusive{FileExt::try_lock_exclusive(&f)?;}else{FileExt::try_lock_shared(&f)?;}
    Ok(f)
}
fn protected_lock(path:&Path)->Result<File>{protected_lock_mode(path,true)}
fn read_bundle_blob(path:&Path,r:&Release)->Result<Vec<u8>>{
    let before=fs::symlink_metadata(path)?;
    if !before.is_file()||before.len()!=r.package_bytes||before.len()>MAX_BLOB_BYTES{
        return Err("Invalid bundle package".into())
    }
    let mut opts=OpenOptions::new();opts.read(true);
    #[cfg(unix)]{
        use std::os::unix::fs::OpenOptionsExt;
        opts.custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK);
    }
    let f=opts.open(path)?;let m=f.metadata()?;
    if !m.is_file()||m.len()!=r.package_bytes{return Err("Bundle package replaced".into())}
    #[cfg(unix)]{
        use std::os::unix::fs::MetadataExt;
        if m.uid()!=unsafe{libc::geteuid()}||m.mode()&0o077!=0||m.nlink()!=1||
            m.ino()!=before.ino()||m.dev()!=before.dev(){return Err("Unsafe bundle package".into())}
    }
    use std::io::Read;
    let mut bytes=Vec::new();f.take(r.package_bytes+1).read_to_end(&mut bytes)?;
    if bytes.len() as u64!=r.package_bytes||digest(&bytes)!=r.package_sha256{
        return Err("Bundle package integrity failed".into())
    }
    Ok(bytes)
}
fn verify_package_bytes(raw:&[u8],r:&Release,policy:&Policy,channel:&str)->Result<super::Verified>{
    if !matches!(channel,"stable"|"early-release")||!r.valid()||
        !r.compatible(numeric(env!("CARGO_PKG_VERSION")).ok_or("Core version invalid")?,
        std::env::consts::OS,std::env::consts::ARCH,channel){
        return Err("Plugin package incompatible with this installation".into())
    }
    if raw.len() as u64!=r.package_bytes||digest(raw)!=r.package_sha256||
        policy.revoked_digests.contains(&r.package_sha256){
        return Err("Plugin package size, digest or revocation check failed".into())
    }
    let p:Package=serde_json::from_slice(raw)?;
    if p.schema!=1||p.manifest.len()>22000||p.signature.len()>128||
        p.library.len()>((MAX_LIB+2)/3*4) as usize{return Err("Invalid plugin package".into())}
    let manifest=STANDARD.decode(&p.manifest)?;
    let signature=STANDARD.decode(&p.signature)?;
    let library=STANDARD.decode(&p.library)?;
    if manifest.len()>16384||signature.len()!=64||library.len() as u64>MAX_LIB||library.is_empty(){
        return Err("Invalid plugin package member size".into())
    }
    // Fixed filenames, not an archive extractor: no caller-supplied paths.
    let staging=tempfile::tempdir()?;
    #[cfg(unix)]{
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(staging.path(),fs::Permissions::from_mode(0o700))?;
    }
    let folder=staging.path().join(&r.id);
    fs::create_dir(&folder)?;
    #[cfg(unix)]{
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&folder,fs::Permissions::from_mode(0o700))?;
    }
    private_file(&folder.join("manifest.json"),&manifest)?;
    private_file(&folder.join("manifest.sig"),&signature)?;
    private_file(&folder.join(library_name()),&library)?;
    let verified=super::verify(staging.path(),&r.id,policy)?;
    let installed=verified.installed();
    let m=&installed.manifest;
    if m.version!=r.version||m.sha256!=r.sha256||m.abi!=r.abi||
        m.os!=r.os||m.arch!=r.arch||installed.signer!=r.signer||
        m.roles.iter().collect::<std::collections::BTreeSet<_>>()!=r.roles.iter().collect::<std::collections::BTreeSet<_>>(){
        return Err("Signed manifest differs from catalog offer".into())
    }
    Ok(verified)
}
fn verify_package(raw:&[u8],r:&Release,policy:&Policy,channel:&str)->Result<Installed>{
    Ok(verify_package_bytes(raw,r,policy,channel)?.installed().clone())
}
impl Store{
    /// The private store is provisioned explicitly, not inside the legacy
    /// plugin scan directory. It must not be shared between nodes.
    pub fn new(root:PathBuf,policy:PathBuf)->Result<Self>{
        if !root.is_absolute()||!policy.is_absolute(){return Err("Absolute plugin store and policy paths required".into())}
        private_dir(&root)?;
        Ok(Self{root,policy})
    }
    fn lock(&self)->Result<File>{private_dir(&self.root)?;protected_lock(&self.root.join("state.lock"))}
    fn plugin_lock(&self,name:&str,exclusive:bool)->Result<File>{
        if !id(name){return Err("Invalid lease plugin ID".into())}
        private_dir(&self.root)?;
        protected_lock_mode(&self.root.join(format!("lease-{name}.lock")),exclusive)
    }
    /// Admit only a current, enabled, exact locally approved package for a
    /// declared role. No network, job credentials or untrusted execution.
    /// The caller must enforce resource IAM independently before admission.
    pub fn admit(&self,name:&str,role:&str,channel:&str)->Result<JobLease>{
        if !id(name)||!matches!(role,"b-in"|"b-out"|"r-in"|"r-out"){
            return Err("Invalid plugin job role".into())
        }
        let lease=self.plugin_lock(name,false)?;
        let _state_lock=self.lock()?;
        let state=self.load()?;
        let e=state.entries.get(name).ok_or("Plugin not installed")?;
        if e.removed||!e.enabled||e.draining||!e.current.roles.iter().any(|r|r==role){
            return Err("Plugin disabled, removed or role unavailable".into())
        }
        let policy=Policy::load(&self.policy)?;
        let verified=verify_package_bytes(&self.read_blob(&e.current)?,&e.current,&policy,channel)?;
        Ok(JobLease{_lock:lease,verified,release:e.current.clone(),role:role.to_owned(),policy_path:self.policy.clone()})
    }
    fn load(&self)->Result<State>{
        let path=self.root.join("state.json");
        match fs::symlink_metadata(&path){
            Err(e) if e.kind()==std::io::ErrorKind::NotFound=>return Ok(State::default()),
            Err(e)=>return Err(e.into()),Ok(_)=>{}
        }
        let s:State=serde_json::from_slice(&crate::protected_config::read_owner_only(&path,STATE_LIMIT)?)?;
        if s.schema!=1||s.entries.len()>MAX_RECORDS||
            (s.feed_sequence==0&&!s.feed_digest.is_empty())||
            (s.feed_sequence!=0&&!hex_digest(&s.feed_digest))||
            s.entries.iter().any(|(name,e)|!id(name)||name!=&e.current.id||!e.current.valid()||
            (e.removed&&(e.enabled||e.draining))||e.previous.as_ref().is_some_and(|p|p.id!=*name||!p.valid())){
            return Err("Invalid plugin store state".into())
        }
        Ok(s)
    }
    fn save(&self,s:&State)->Result<()>{
        let raw=serde_json::to_vec(s)?;
        if raw.len() as u64>STATE_LIMIT{return Err("Plugin state limit exceeded".into())}
        let mut f=tempfile::NamedTempFile::new_in(&self.root)?;
        #[cfg(unix)]{
            use std::os::unix::fs::PermissionsExt;
            f.as_file().set_permissions(fs::Permissions::from_mode(0o600))?;
        }
        f.write_all(&raw)?;f.as_file().sync_all()?;
        f.persist(self.root.join("state.json")).map_err(|e|e.error)?;
        sync_dir(&self.root)?;
        Ok(())
    }
    fn blob(&self,r:&Release)->Result<PathBuf>{
        if !hex_digest(&r.package_sha256){return Err("Invalid package digest".into())}
        Ok(self.root.join(format!("pkg-{}.json",r.package_sha256)))
    }
    fn read_blob(&self,r:&Release)->Result<Vec<u8>>{
        // protected_config's limit is 16 MiB, whereas base64 expands the
        // native binary. Read from the private store using descriptor checks.
        let path=self.blob(r)?;
        let before=fs::symlink_metadata(&path)?;
        if !before.is_file()||before.len()!=r.package_bytes||before.len()>MAX_BLOB_BYTES{
            return Err("Invalid stored package".into())
        }
        let mut opts=OpenOptions::new();opts.read(true);
        #[cfg(unix)]{
            use std::os::unix::fs::OpenOptionsExt;
            opts.custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK);
        }
        let f=opts.open(&path)?;let m=f.metadata()?;
        if !m.is_file()||m.len()!=r.package_bytes{return Err("Stored package replaced".into())}
        #[cfg(unix)]{
            use std::os::unix::fs::MetadataExt;
            if m.uid()!=unsafe{libc::geteuid()}||m.mode()&0o077!=0||m.nlink()!=1||
                m.ino()!=before.ino()||m.dev()!=before.dev(){return Err("Unsafe stored package".into())}
        }
        use std::io::Read;
        let mut bytes=Vec::new();f.take(r.package_bytes+1).read_to_end(&mut bytes)?;
        if bytes.len() as u64!=r.package_bytes||digest(&bytes)!=r.package_sha256{
            return Err("Stored package integrity failed".into())
        }
        Ok(bytes)
    }
    fn put_blob(&self,r:&Release,raw:&[u8])->Result<()>{
        let path=self.blob(r)?;
        if fs::symlink_metadata(&path).is_ok(){self.read_blob(r)?;return Ok(())}
        let mut count=0;let mut total=0u64;
        for entry in fs::read_dir(&self.root)?{
            let entry=entry?;
            if entry.file_name().to_string_lossy().starts_with("pkg-"){
                count+=1;let m=fs::symlink_metadata(entry.path())?;
                if !m.is_file(){return Err("Unsafe package store entry".into())}
                total=total.checked_add(m.len()).ok_or("Package quota overflow")?;
            }
        }
        if count>=MAX_BLOBS||total.saturating_add(raw.len() as u64)>MAX_STORE_BYTES{
            return Err("Plugin store quota exceeded; administrator maintenance needed".into())
        }
        let mut f=tempfile::NamedTempFile::new_in(&self.root)?;
        #[cfg(unix)]{
            use std::os::unix::fs::PermissionsExt;
            f.as_file().set_permissions(fs::Permissions::from_mode(0o600))?;
        }
        f.write_all(raw)?;f.as_file().sync_all()?;
        f.persist_noclobber(path).map_err(|e|e.error)?;
        sync_dir(&self.root)?;
        Ok(())
    }
    fn accept_feed(&self,s:&mut State,raw:&[u8],policy:&Policy,now:i64)->Result<Catalog>{
        let feed=release_catalog::verify(raw,policy,now,s.feed_sequence)?;
        let envelope:serde_json::Value=serde_json::from_slice(raw)?;
        let hash=digest(envelope["payload"].as_str().ok_or("Catalog payload missing")?.as_bytes());
        if feed.sequence==s.feed_sequence&&hash!=s.feed_digest{
            return Err("Conflicting signed catalog at same sequence".into())
        }
        if feed.sequence>s.feed_sequence{
            s.feed_sequence=feed.sequence;s.feed_digest=hash;
            self.save(s)?;
        }
        Ok(feed)
    }
    /// One-time bootstrap from an offline, signed, platform-specific bundle.
    /// The caller provisions the exact policy and private bundle directory.
    /// Existing entries, including tombstones, are never overwritten.
    /// The signed catalog is verified before any blob becomes selected.
    pub fn bootstrap(&self,bundle:&Path,channel:&str,now:i64)->Result<usize>{
        self.bootstrap_checked(bundle,channel,now,&|_|Ok(false))
    }
    pub fn bootstrap_checked(&self,bundle:&Path,channel:&str,now:i64,legacy_exists:&dyn Fn(&str)->Result<bool>)->Result<usize>{
        if !bundle.is_absolute()||!matches!(channel,"stable"|"early-release"){
            return Err("Invalid plugin bundle configuration".into())
        }
        directory(bundle)?;
        let _lock=self.lock()?;let mut s=self.load()?;
        if s.bundle_initialized{return Ok(0)}
        let policy=Policy::load(&self.policy)?;
        let raw=crate::protected_config::read_owner_only(&bundle.join("catalog.json"),512*1024)?;
        let feed=self.accept_feed(&mut s,&raw,&policy,now)?;
        let offers=release_catalog::offers(&feed,&Inventory::default(),
            env!("CARGO_PKG_VERSION"),std::env::consts::OS,std::env::consts::ARCH,channel)?;
        let mut selected=Vec::new();
        for offer in offers{
            let r=offer.release;
            if offer.status=="compiled_provider"||s.entries.contains_key(&r.id){continue}
            if legacy_exists(&r.id)?{return Err("Legacy package migration required before bootstrap".into())}
            // A bundle is explicit, but the normal exact approval is still
            // required. An incomplete/invalid bundle fails atomically.
            let path=bundle.join(format!("mbp-{}.json",r.package_sha256));
            let bytes=read_bundle_blob(&path,&r)?;
            verify_package(&bytes,&r,&policy,channel)?;
            self.put_blob(&r,&bytes)?;
            selected.push(r);
        }
        let count=selected.len();
        if s.entries.len().saturating_add(count)>MAX_RECORDS{return Err("Plugin bundle inventory limit exceeded".into())}
        let current_policy=Policy::load(&self.policy)?;
        for r in selected{
            verify_package(&self.read_blob(&r)?,&r,&current_policy,channel)?;
            s.entries.insert(r.id.clone(),Entry{current:r,previous:None,enabled:true,removed:false,draining:false});
        }
        s.bundle_initialized=true;
        s.generation=s.generation.checked_add(1).ok_or("Plugin generation exhausted")?;
        self.save(&s)?;
        Ok(count)
    }
    pub fn refresh(&self,now:i64)->Result<Catalog>{
        let raw=release_catalog::fetch_raw()?;
        let _lock=self.lock()?;let policy=Policy::load(&self.policy)?;let mut s=self.load()?;
        self.accept_feed(&mut s,&raw,&policy,now)
    }
    pub fn snapshot(&self,channel:&str)->Result<Snapshot>{
        let _lock=self.lock()?;let s=self.load()?;let policy=Policy::load(&self.policy)?;
        let mut inventory=Inventory::default();let mut verified=BTreeMap::new();
        for (name,e) in &s.entries{
            if e.removed{verified.insert(name.clone(),false);continue}
            match self.read_blob(&e.current).and_then(|b|verify_package(&b,&e.current,&policy,channel)){
                Ok(i)=>{inventory.modules.insert(name.clone(),i);verified.insert(name.clone(),true);},
                Err(_)=>{inventory.rejected+=1;verified.insert(name.clone(),false);}
            }
        }
        Ok(Snapshot{generation:s.generation,bundle_initialized:s.bundle_initialized,entries:s.entries,inventory,verified})
    }
    pub fn apply(&self,req:&Request,channel:&str,now:i64)->Result<()>{
        let raw=if matches!(req.action,Action::Install|Action::Update){Some(release_catalog::fetch_raw()?)}else{None};
        self.apply_with(req,channel,now,raw.as_deref(),&|r|{
            release_catalog::download(&format!("{PACKAGE_ROOT}/mbp-{}.json",r.package_sha256),r.package_bytes)
        })
    }
    fn apply_with(&self,req:&Request,channel:&str,now:i64,feed:Option<&[u8]>,
        download:&dyn Fn(&Release)->Result<Vec<u8>>)->Result<()>{
        if !id(&req.id)||!matches!(channel,"stable"|"early-release")||
            crate::plugins::CATALOG.iter().any(|p|p.id==req.id){
            return Err("Invalid or compiled plugin ID".into())
        }
        // Lock order: provider lease before store state; never wait while a job runs.
        let _lease=if req.action==Action::Drain{None}else{Some(self.plugin_lock(&req.id,true)?)};
        let _lock=self.lock()?;let mut s=self.load()?;let policy=Policy::load(&self.policy)?;
        if req.generation!=s.generation{return Err("Plugin inventory changed; refresh and confirm again".into())}
        let old=s.entries.get(&req.id).cloned();
        let new=match req.action{
            Action::Install|Action::Update=>{
                if (req.action==Action::Install&&old.as_ref().is_some_and(|e|!e.removed))||
                    (req.action==Action::Update&&!old.as_ref().is_some_and(|e|!e.removed)){
                    return Err("Plugin installation state changed".into())
                }
                let feed=self.accept_feed(&mut s,feed.ok_or("Signed catalog required")?,&policy,now)?;
                let target=feed.releases.iter().find(|r|r.id==req.id&&Some(r.version.as_str())==req.version.as_deref()&&
                    Some(r.package_sha256.as_str())==req.package_sha256.as_deref()&&r.compatible(
                        numeric(env!("CARGO_PKG_VERSION")).unwrap(),std::env::consts::OS,std::env::consts::ARCH,channel))
                    .ok_or("Exact compatible signed release not found")?.clone();
                if let Some(e)=&old{
                    let a=numeric(&target.version);let b=numeric(&e.current.version);
                    if a<b||(a==b&&(target.package_sha256!=e.current.package_sha256||req.action==Action::Update)){
                        return Err("Downgrade or same-version replacement denied".into())
                    }
                }
                // Validate the downloaded artifact against separate exact local
                // authorization. Never approve a publisher or role implicitly.
                let bytes=download(&target)?;
                verify_package(&bytes,&target,&policy,channel)?;
                // Check the policy again immediately before commit.
                let current_policy=Policy::load(&self.policy)?;
                verify_package(&bytes,&target,&current_policy,channel)?;
                self.put_blob(&target,&bytes)?;
                let previous=old.as_ref().and_then(|e|if e.current.package_sha256==target.package_sha256{
                    e.previous.clone()
                }else{Some(e.current.clone())});
                Entry{current:target,previous,enabled:old.as_ref().is_none_or(|e|e.removed||e.enabled),removed:false,draining:false}
            },
            action=>{
                if req.version.is_some()||req.package_sha256.is_some(){return Err("Unexpected version selector".into())}
                let mut e=old.ok_or("Plugin not installed")?;
                if e.removed{return Err("Plugin removed; explicit install required".into())}
                match action{
                    Action::Disable=>{e.enabled=false;e.draining=false;},
                    Action::Remove=>{e.enabled=false;e.removed=true;e.draining=false;},
                    Action::Drain=>{if !e.enabled{return Err("Disabled plugin cannot drain".into())}e.draining=true;},
                    Action::Enable=>{
                        verify_package(&self.read_blob(&e.current)?,&e.current,&policy,channel)?;
                        e.enabled=true;e.draining=false;
                    },
                    Action::Rollback=>{
                        let previous=e.previous.clone().ok_or("No retained previous release")?;
                        verify_package(&self.read_blob(&previous)?,&previous,&policy,channel)?;
                        e.previous=Some(e.current);e.current=previous;e.draining=false;
                    },
                    _=>unreachable!()
                }
                e
            }
        };
        s.entries.insert(req.id.clone(),new);
        if s.entries.len()>MAX_RECORDS{return Err("Plugin inventory limit exceeded".into())}
        s.generation=s.generation.checked_add(1).ok_or("Plugin generation exhausted")?;
        self.save(&s)
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use ring::signature::{Ed25519KeyPair,KeyPair};
    use crate::dynamic_plugins::{Approval,Manifest,ABI};
    use std::collections::BTreeSet;
    fn package(key:&Ed25519KeyPair,version:&str,bytes:&[u8])->(Release,Vec<u8>){
        let roles=vec!["b-in".into()];
        let signer=digest(key.public_key().as_ref());
        let manifest=Manifest{id:"lifecycle-test".into(),version:version.into(),abi:ABI,
            os:std::env::consts::OS.into(),arch:std::env::consts::ARCH.into(),
            library:library_name().into(),sha256:digest(bytes),roles:roles.clone()};
        let raw=serde_json::to_vec(&manifest).unwrap();
        let package=serde_json::to_vec(&Package{schema:1,manifest:STANDARD.encode(&raw),
            signature:STANDARD.encode(key.sign(&raw).as_ref()),library:STANDARD.encode(bytes)}).unwrap();
        (Release{id:manifest.id,version:manifest.version,abi:ABI,core_min:"0.1.0".into(),
            core_max_exclusive:"0.2.0".into(),os:manifest.os,arch:manifest.arch,
            sha256:manifest.sha256,signer,roles,package_sha256:digest(&package),
            package_bytes:package.len() as u64,channel:"stable".into()},package)
    }
    fn feed(key:&Ed25519KeyPair,seq:u64,releases:Vec<Release>)->Vec<u8>{
        let payload=serde_json::to_string(&Catalog{schema:1,sequence:seq,issued_at:100,expires_at:200,releases}).unwrap();
        serde_json::to_vec(&serde_json::json!({"payload":payload,"signature":hex::encode(key.sign(payload.as_bytes()).as_ref())})).unwrap()
    }
    fn approve(path:&Path,key:&Ed25519KeyPair,r:&Release){
        let policy=Policy{schema:1,keys:vec![hex::encode(key.public_key().as_ref())],
            approved:BTreeMap::from([(r.id.clone(),Approval{version:r.version.clone(),sha256:r.sha256.clone(),
                signer:r.signer.clone(),roles:r.roles.clone()})]),revoked_signers:BTreeSet::new(),revoked_digests:BTreeSet::new()};
        if path.exists(){fs::remove_file(path).unwrap();}
        private_file(path,&serde_json::to_vec(&policy).unwrap()).unwrap();
    }
    fn request(action:Action,generation:u64,r:Option<&Release>)->Request{
        Request{action,id:"lifecycle-test".into(),generation,
            version:r.map(|r|r.version.clone()),package_sha256:r.map(|r|r.package_sha256.clone())}
    }
    #[test]fn complete_lifecycle_and_fail_closed_reapproval(){
        let base=tempfile::tempdir().unwrap();
        #[cfg(unix)]{
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(base.path(),fs::Permissions::from_mode(0o700)).unwrap();
        }
        let policy=base.path().join("policy.json");
        let store=Store::new(base.path().to_owned(),policy.clone()).unwrap();
        let key=Ed25519KeyPair::from_seed_unchecked(&[12;32]).unwrap();
        let (one,b1)=package(&key,"0.1.1",b"fixture one; never executable");
        let (two,b2)=package(&key,"0.1.2",b"fixture two; never executable");
        let f1=feed(&key,1,vec![one.clone()]);
        let f2=feed(&key,2,vec![two.clone()]);
        approve(&policy,&key,&one);
        let download1=|_:&Release|Ok(b1.clone());
        let download2=|_:&Release|Ok(b2.clone());
        let offline=|_:&Release|->Result<Vec<u8>>{Err("network not expected".into())};
        store.apply_with(&request(Action::Install,0,Some(&one)),"stable",150,Some(&f1),&download1).unwrap();
        assert_eq!(store.snapshot("stable").unwrap().generation,1);
        assert!(store.apply_with(&request(Action::Disable,0,None),"stable",150,None,&offline).is_err());
        store.apply_with(&request(Action::Disable,1,None),"stable",150,None,&offline).unwrap();
        assert!(!store.snapshot("stable").unwrap().entries[&one.id].enabled);
        assert!(store.apply_with(&request(Action::Update,2,Some(&two)),"stable",150,Some(&f2),&download2).is_err());
        assert_eq!(store.snapshot("stable").unwrap().generation,2);
        approve(&policy,&key,&two);
        assert!(store.apply_with(&request(Action::Update,2,Some(&two)),"stable",150,Some(&f2),&download1).is_err());
        store.apply_with(&request(Action::Update,2,Some(&two)),"stable",150,Some(&f2),&download2).unwrap();
        let s=store.snapshot("stable").unwrap();
        assert_eq!(s.entries[&one.id].current.version,two.version);
        assert!(!s.entries[&one.id].enabled);
        assert!(store.apply_with(&request(Action::Rollback,3,None),"stable",150,None,&offline).is_err());
        approve(&policy,&key,&one);
        store.apply_with(&request(Action::Rollback,3,None),"stable",150,None,&offline).unwrap();
        store.apply_with(&request(Action::Enable,4,None),"stable",150,None,&offline).unwrap();
        store.apply_with(&request(Action::Remove,5,None),"stable",150,None,&offline).unwrap();
        let reopened=Store::new(base.path().to_owned(),policy.clone()).unwrap();
        let state=reopened.snapshot("stable").unwrap();
        assert!(state.entries[&one.id].removed);
        assert!(state.inventory.modules.is_empty());
        assert!(reopened.apply_with(&request(Action::Enable,6,None),"stable",150,None,&offline).is_err());
        assert!(reopened.apply_with(&request(Action::Install,6,Some(&one)),"stable",150,Some(&f1),&download1).is_err());
        let conflict=feed(&key,2,vec![one.clone()]);
        assert!(reopened.apply_with(&request(Action::Install,6,Some(&one)),"stable",150,Some(&conflict),&download1).is_err());
        let f3=feed(&key,3,vec![one.clone()]);
        reopened.apply_with(&request(Action::Install,6,Some(&one)),"stable",150,Some(&f3),&download1).unwrap();
        assert!(reopened.snapshot("stable").unwrap().entries[&one.id].enabled);
        assert!(reopened.snapshot("stable").unwrap().verified[&one.id]);
    }
    #[test]fn offline_bootstrap_is_one_time_and_keeps_tombstones(){
        let base=tempfile::tempdir().unwrap();
        let bundle=tempfile::tempdir().unwrap();
        #[cfg(unix)]{
            use std::os::unix::fs::PermissionsExt;
            for dir in [base.path(),bundle.path()]{
                fs::set_permissions(dir,fs::Permissions::from_mode(0o700)).unwrap();
            }
        }
        let policy=base.path().join("policy.json");
        let store=Store::new(base.path().to_owned(),policy.clone()).unwrap();
        let key=Ed25519KeyPair::from_seed_unchecked(&[15;32]).unwrap();
        let (one,b1)=package(&key,"0.1.1",b"fixture never executable");
        approve(&policy,&key,&one);
        private_file(&bundle.path().join("catalog.json"),&feed(&key,1,vec![one.clone()])).unwrap();
        assert!(store.bootstrap(bundle.path(),"stable",150).is_err());
        assert!(!store.snapshot("stable").unwrap().bundle_initialized);
        private_file(&bundle.path().join(format!("mbp-{}.json",one.package_sha256)),&b1).unwrap();
        assert_eq!(store.bootstrap(bundle.path(),"stable",150).unwrap(),1);
        assert!(store.snapshot("stable").unwrap().bundle_initialized);
        let offline=|_:&Release|->Result<Vec<u8>>{Err("network not expected".into())};
        store.apply_with(&request(Action::Remove,1,None),"stable",150,None,&offline).unwrap();
        let reopened=Store::new(base.path().to_owned(),policy).unwrap();
        assert_eq!(reopened.bootstrap(bundle.path(),"stable",150).unwrap(),0);
        assert!(reopened.snapshot("stable").unwrap().entries[&one.id].removed);
    }
    #[test]fn active_leases_pin_version_and_block_mutations(){
        let base=tempfile::tempdir().unwrap();
        #[cfg(unix)]{
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(base.path(),fs::Permissions::from_mode(0o700)).unwrap();
        }
        let policy=base.path().join("policy.json");
        let store=Store::new(base.path().to_owned(),policy.clone()).unwrap();
        let key=Ed25519KeyPair::from_seed_unchecked(&[14;32]).unwrap();
        let (one,b1)=package(&key,"0.1.1",b"fixture never executable");
        approve(&policy,&key,&one);
        let f1=feed(&key,1,vec![one.clone()]);
        let download=|_:&Release|Ok(b1.clone());
        store.apply_with(&request(Action::Install,0,Some(&one)),"stable",150,Some(&f1),&download).unwrap();
        assert!(store.admit(&one.id,"r-out","stable").is_err());
        let job=store.admit(&one.id,"b-in","stable").unwrap();
        let concurrent=store.admit(&one.id,"b-in","stable").unwrap();
        assert_eq!(job.release().version,"0.1.1");
        assert_eq!(job.role(),"b-in");
        assert!(job.revalidate(&Policy::load(&policy).unwrap()).is_ok());
        let offline=|_:&Release|->Result<Vec<u8>>{Err("network not expected".into())};
        assert!(store.apply_with(&request(Action::Disable,1,None),"stable",150,None,&offline).is_err());
        store.apply_with(&request(Action::Drain,1,None),"stable",150,None,&offline).unwrap();
        let drained=store.snapshot("stable").unwrap();
        assert!(drained.entries[&one.id].draining);
        assert!(drained.admission_inventory().modules.is_empty());
        assert!(store.admit(&one.id,"b-in","stable").is_err());
        assert!(store.apply_with(&request(Action::Disable,2,None),"stable",150,None,&offline).is_err());
        drop(concurrent);drop(job);
        store.apply_with(&request(Action::Disable,2,None),"stable",150,None,&offline).unwrap();
        assert!(store.admit(&one.id,"b-in","stable").is_err());
        store.apply_with(&request(Action::Enable,3,None),"stable",150,None,&offline).unwrap();
        let job=store.admit(&one.id,"b-in","stable").unwrap();
        let mut revoked=Policy::load(&policy).unwrap();
        revoked.revoked_digests.insert(one.package_sha256.clone());
        assert!(job.revalidate(&revoked).is_err());
    }
    #[test]fn concurrent_writer_and_corrupt_state_are_rejected(){
        let base=tempfile::tempdir().unwrap();
        #[cfg(unix)]{
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(base.path(),fs::Permissions::from_mode(0o700)).unwrap();
        }
        let policy=base.path().join("policy.json");
        let key=Ed25519KeyPair::from_seed_unchecked(&[13;32]).unwrap();
        let(r,_)=package(&key,"0.1.1",b"fixture");
        approve(&policy,&key,&r);
        let store=Store::new(base.path().to_owned(),policy).unwrap();
        let held=store.lock().unwrap();
        assert!(store.snapshot("stable").is_err());
        drop(held);
        private_file(&base.path().join("state.json"),b"invalid").unwrap();
        assert!(store.snapshot("stable").is_err());
    }
}
