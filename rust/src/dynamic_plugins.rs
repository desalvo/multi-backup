//! Signed, versioned external native module packages. Discovery is data-only;
//! actual native code is loaded only in the dedicated probe process.
//! Trusted signatures are an execution authority, not a sandbox.
use serde::{Deserialize,Serialize};
use ring::signature::{UnparsedPublicKey,ED25519};
use sha2::{Digest,Sha256};
use std::{collections::{BTreeMap,BTreeSet},fs,path::{Path,PathBuf},
    io::Write,process::{Command,Stdio},thread,time::{Duration,Instant}};
pub type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
pub const ABI:u32=1;
const MAX_LIB:u64=16*1024*1024;
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub id:String,pub version:String,pub abi:u32,pub os:String,pub arch:String,
    pub library:String,pub sha256:String,pub roles:Vec<String>,
}
#[derive(Clone,Debug,Serialize,PartialEq,Eq)]
pub struct Installed {pub manifest:Manifest,pub signer:String}
#[derive(Clone,Debug,Default,Serialize,PartialEq,Eq)]
pub struct Inventory {pub modules:BTreeMap<String,Installed>,pub rejected:usize}
pub struct Verified {installed:Installed,bytes:Vec<u8>,raw_manifest:Vec<u8>,signature:Vec<u8>,private_age_candidate:bool}
/// Signed capability and local approval are distinct: neither a caller's
/// request nor an unsupplemented legacy signature can enable strict workers.
pub const PRIVATE_AGE_AFS_CANDIDATE:&str="private-age-afs-agent-1.4.0-v1";
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SignedManifest {
    id:String,version:String,abi:u32,os:String,arch:String,
    library:String,sha256:String,roles:Vec<String>,
    #[serde(default)]
    private_age:Option<String>,
}
fn parse_signed_manifest(raw:&[u8])->Result<(Manifest,bool)>{
    // Parse the original signed bytes directly (including duplicate-field
    // rejection); do not normalize JSON before verifying its signature.
    let w:SignedManifest=serde_json::from_slice(raw)?;
    let private_age_candidate=match w.private_age.as_deref(){
        None=>false,
        Some(PRIVATE_AGE_AFS_CANDIDATE) if w.id=="afs"&&w.os=="linux"&&w.roles.iter().any(|r|r=="b-in")=>true,
        Some(_)=>return Err("Unknown or out-of-scope signed private age capability".into()),
    };
    let m=Manifest{id:w.id,version:w.version,abi:w.abi,os:w.os,arch:w.arch,
        library:w.library,sha256:w.sha256,roles:w.roles};
    Ok((m,private_age_candidate))
}

impl Verified { pub fn installed(&self)->&Installed{&self.installed} }
fn id(s:&str)->bool{
    !s.is_empty()&&s.len()<=80&&s.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||b==b'-')
}
fn version(s:&str)->bool{
    let p:Vec<_>=s.split('.').collect();
    p.len()==3&&p.iter().all(|v|!v.is_empty()&&v.len()<=9&&
        v.bytes().all(|b|b.is_ascii_digit())&&(v.len()==1||!v.starts_with('0')))
}
fn hex_digest(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))}
fn library_name()->&'static str {
    if cfg!(target_os="windows"){"plugin.dll"}else if cfg!(target_os="macos"){"plugin.dylib"}else{"plugin.so"}
}
fn manifest_ok(m:&Manifest,expected:&str)->bool{
    id(&m.id)&&m.id==expected&&version(&m.version)&&m.abi==ABI&&
        matches!(m.os.as_str(),"linux"|"macos"|"windows")&&
        matches!(m.arch.as_str(),"x86_64"|"aarch64")&&
        m.os==std::env::consts::OS&&m.arch==std::env::consts::ARCH&&
        m.library==library_name()&&hex_digest(&m.sha256)&&
        !m.roles.is_empty()&&m.roles.len()<=4&&
        m.roles.iter().all(|r|matches!(r.as_str(),"b-in"|"b-out"|"r-in"|"r-out"))&&
        m.roles.iter().collect::<BTreeSet<_>>().len()==m.roles.len()
}
fn directory(p:&Path)->Result<()>{
    let m=fs::symlink_metadata(p)?;
    if !m.is_dir(){return Err("Expected ordinary module directory".into());}
    #[cfg(unix)]{
        use std::os::unix::fs::MetadataExt;
        if m.uid()!=unsafe{libc::geteuid()}||m.mode()&0o022!=0{
            return Err("Module directory must be service-owned and not group/world writable".into());
        }
    }
    Ok(())
}
/// A locally controlled allowlist, separate from a release's signature.
/// Exactly one approved artifact per module; replacing it requires an explicit
/// policy change. Revocation overrides any approval.
#[derive(Clone,Debug,Deserialize,Serialize)]
#[serde(deny_unknown_fields)]
pub struct Approval{
    pub version:String,pub sha256:String,pub signer:String,pub roles:Vec<String>,
}
#[derive(Clone,Debug,Deserialize,Serialize)]
#[serde(deny_unknown_fields)]
pub struct Policy{
    pub schema:u32,pub keys:Vec<String>,
    pub approved:BTreeMap<String,Approval>,
    pub revoked_signers:BTreeSet<String>,
    pub revoked_digests:BTreeSet<String>,
}
/// Role-level safety boundary shared by broker and service admission UI.
/// A discovered signed ABI role is not necessarily schedulable.
pub fn local_isolated_write(plugin:&str,role:crate::dynamic_task::Role)->bool{
    matches!(plugin,"afs"|"icloud")&&matches!(role,crate::dynamic_task::Role::BackupOutput|crate::dynamic_task::Role::RestoreOutput)
}
impl Policy{
    pub fn load(path:&Path)->Result<Self>{
        let raw=crate::protected_config::read_owner_only(path,128*1024)?;
        let policy:Self=serde_json::from_slice(&raw)?;
        policy.keys_checked()?;
        Ok(policy)
    }
    fn keys_checked(&self)->Result<Vec<[u8;32]>>{
        if self.schema!=1||self.keys.len()>64||self.approved.len()>256||
            self.revoked_signers.len()>1024||self.revoked_digests.len()>4096||
            self.revoked_signers.iter().chain(self.revoked_digests.iter()).any(|x|!hex_digest(x)){
            return Err("Invalid module authorization policy".into());
        }
        let mut keys=Vec::new();
        for raw in &self.keys{
            if !hex_digest(raw){return Err("Invalid trusted public key encoding".into());}
            let key:[u8;32]=hex::decode(raw)?.try_into().map_err(|_|"Invalid public key")?;
            if !keys.contains(&key){keys.push(key);}
        }
        for (name,a) in &self.approved{
            if !id(name)||!version(&a.version)||!hex_digest(&a.sha256)||!hex_digest(&a.signer)||
                a.roles.is_empty()||a.roles.len()>(if name=="icloud"||name=="afs"{7}else{6})||
                a.roles.iter().any(|r|!matches!(r.as_str(),"b-in"|"b-out"|"r-in"|"r-out"|"r-out-raw"|"r-out-guest"|"b-in-vzdump"|"b-out-isolated"|"r-out-isolated"|"b-in-ram-read"|PRIVATE_AGE_AFS_CANDIDATE))||
                (a.roles.iter().any(|r|r==PRIVATE_AGE_AFS_CANDIDATE)&&
                 (name!="afs"||!a.roles.iter().any(|r|r=="b-in")))||
                (a.roles.iter().any(|r|r=="r-out-raw")&&
                 (!matches!(name.as_str(),"fc"|"nvmeof"|"lvm"|"iscsi")||!a.roles.iter().any(|r|r=="r-out")))||
                (a.roles.iter().any(|r|r=="b-in-ram-read")&&
                 (!matches!(name.as_str(),"google-drive"|"onedrive"|"dropbox"|"box"|"icloud")||!a.roles.iter().any(|r|r=="b-in")))||
                (a.roles.iter().any(|r|r=="b-in-vzdump")&&
                 (name!="proxmox"||!a.roles.iter().any(|r|r=="b-in")))||
                (a.roles.iter().any(|r|r=="r-out-guest")&&
                 (!matches!(name.as_str(),"proxmox"|"pbs")||!a.roles.iter().any(|r|r=="r-out")))||
                (a.roles.iter().any(|r|r=="b-out-isolated")&&
                 (!matches!(name.as_str(),"afs"|"icloud")||!a.roles.iter().any(|r|r=="b-out")))||
                (a.roles.iter().any(|r|r=="r-out-isolated")&&
                 (!matches!(name.as_str(),"afs"|"icloud")||!a.roles.iter().any(|r|r=="r-out")))||
                a.roles.iter().collect::<BTreeSet<_>>().len()!=a.roles.len(){
                return Err("Invalid explicit module approval".into());
            }
        }
        Ok(keys)
    }
    // Raw recovery is a local administrative capability, NOT an additional
    // advertised plugin ABI role. Existing R-Out approval never grants it.
    fn authorize_operation(&self,plugin:&str,role:crate::dynamic_task::Role,request:&[u8],service_pinned:bool)->Result<()>{
        // Scoped candidate writes are an explicit local operator capability.
        // Pinned service/alias routes remain denied; no claim of provider
        // atomicity or production readiness follows from package admission.
        if local_isolated_write(plugin,role){
            let required=if role==crate::dynamic_task::Role::BackupOutput{"b-out-isolated"}else{"r-out-isolated"};
            if service_pinned||!self.approved.get(plugin).is_some_and(|a|a.roles.iter().any(|r|r==required)){
                return Err("Explicit local isolated candidate write authority required; scheduled/pinned writes denied".into());
            }
        }
        let operation=serde_json::from_slice::<serde_json::Value>(request).ok()
            .and_then(|v|v.get("operation").and_then(|s|s.as_str()).map(str::to_owned));
        if matches!(operation.as_deref(),Some("cloud-file-ram-read-v1"|"cloud-file-ram-range-v1")){
            if operation.as_deref()==Some("cloud-file-ram-range-v1")&&!matches!(plugin,"google-drive"|"onedrive"|"dropbox"|"box"){
                return Err("Native range provider not admitted".into());
            }
            if service_pinned||role!=crate::dynamic_task::Role::BackupInput||
                !matches!(plugin,"google-drive"|"onedrive"|"dropbox"|"box"|"icloud")||
                !self.approved.get(plugin).is_some_and(|a|a.roles.iter().any(|r|r=="b-in-ram-read")){
                return Err("Explicit local cloud RAM-read authority required; scheduled/pinned plaintext reads denied".into());
            }
            return Ok(());
        }
        if operation.as_deref()==Some("vzdump-start-v1"){
            if service_pinned||plugin!="proxmox"||role!=crate::dynamic_task::Role::BackupInput||
               !self.approved.get(plugin).is_some_and(|a|a.roles.iter().any(|r|r=="b-in-vzdump")){
                return Err("Explicit local vzdump launch authority required; scheduled remote launch denied".into());
            }
            return Ok(());
        }
        if operation.as_deref()==Some("guest-restore-v1"){
            if service_pinned||role!=crate::dynamic_task::Role::RestoreOutput||
               !matches!(plugin,"proxmox"|"pbs")||
               !self.approved.get(plugin).is_some_and(|a|a.roles.iter().any(|r|r=="r-out-guest")){
                return Err("Explicit local guest creation authority required; scheduled guest recovery denied".into());
            }
            return Ok(());
        }
        if operation.as_deref()!=Some("raw-restore-v1"){return Ok(());}
        if service_pinned||role!=crate::dynamic_task::Role::RestoreOutput||
            !matches!(plugin,"fc"|"nvmeof"|"lvm"|"iscsi")||
            !self.approved.get(plugin).is_some_and(|a|a.roles.iter().any(|r|r=="r-out-raw")){
            return Err("Explicit local raw restore authority required; scheduled raw recovery denied".into());
        }
        Ok(())
    }
    fn authorize_private_age(&self,module:&Verified)->Result<()>{
        if !module.private_age_candidate||!self.approved.get(&module.installed.manifest.id)
            .is_some_and(|a|a.roles.iter().any(|r|r==PRIVATE_AGE_AFS_CANDIDATE)){
            return Err("Exact signed private age capability and local approval required".into());
        }
        Ok(())
    }
    fn authorize(&self,m:&Manifest,signer:&str)->Result<()>{
        if self.revoked_signers.contains(signer)||self.revoked_digests.contains(&m.sha256){
            return Err("Module or signer revoked".into());
        }
        let a=self.approved.get(&m.id).ok_or("Module not authorized by local administrator")?;
        if a.version!=m.version||a.sha256!=m.sha256||a.signer!=signer||
            m.roles.iter().any(|r|!a.roles.contains(r)){
            return Err("Module differs from approved version, digest, signer or roles".into());
        }
        if matches!(m.id.as_str(),"afs"|"icloud")&&
            [("b-out","b-out-isolated"),("r-out","r-out-isolated")].iter().any(|(role,cap)|
                m.roles.iter().any(|r|r==role)&&!a.roles.iter().any(|r|r==cap)){
            return Err("Isolated candidate write role requires separate explicit local approval".into());
        }
        Ok(())
    }
}
/// Catalog IDs whose entire provider-specific execution path has been removed
/// from the core. This is intentionally a code allowlist, not a mutable
/// policy switch. A descriptor retained for documentation is not dispatch.
pub const MIGRATED_CATALOG_IDS:&[&str]=&["mail-server","tape-library","postgresql","mysql","oracle","alfresco","fc","proxmox","pbs","gpfs","nfs","smb","glusterfs","sshfs","cephfs","lustre","webdav","owncloud","nextcloud","posix","s3","anti-ransomware-vault","hdfs","google-drive","onedrive","dropbox","icloud","github","afs"];
/// Mounted providers whose provider-specific execution is signed-only.
pub const SIGNED_ONLY_MOUNTED_IDS:&[&str]=&["gpfs","nfs","smb","glusterfs","sshfs","cephfs","lustre","webdav","posix"];
pub fn signed_only_mounted(id:&str)->bool{SIGNED_ONLY_MOUNTED_IDS.contains(&id)}
/// Explicit development-only signed task candidates. They never replace or
/// fall back to a static dispatch automatically; production gate blocks bridges.
pub const BRIDGE_CATALOG_IDS:&[&str]=&["ssh","iscsi","lvm","nvmeof","rbd","vmware","ovirt","kubernetes"];
/// Reserved approved expansion IDs. Empty roles are intentionally denied
/// until a real independent module is implemented. Third-party IDs outside
/// the product catalog remain subject to normal signed local approval.
pub const EXPANSION_CATALOG_ROLES:&[(&str,&[&str])]=&[
    ("azure-blob",&["b-in","b-out","r-in","r-out"]),
    ("gcs",&["b-in","b-out","r-in","r-out"]),
    ("swift",&["b-in","b-out","r-in","r-out"]),
    ("b2-native",&["b-in","b-out","r-in","r-out"]),
    ("azure-files",&["b-in","b-out","r-in","r-out"]),
    ("ftp-ftps",&["b-in","b-out","r-in","r-out"]),
    ("rsync",&["b-in","b-out","r-in","r-out"]),
    ("http",&["b-in","r-in"]),
    ("box",&["b-in","b-out","r-in","r-out"]),
    ("oci-object",&["b-in","b-out","r-in","r-out"]),
    ("seafile",&["b-in","b-out","r-in","r-out"]),
    ("pcloud",&["b-in","b-out","r-in","r-out"]),
    ("mega",&["b-in","b-out","r-in","r-out"]),
    ("proton-drive",&["b-in","b-out","r-in","r-out"]),
    ("kdrive",&["b-in","b-out","r-in","r-out"]),
    ("storj-native",&["b-in","b-out","r-in","r-out"]),
    ("sia",&["b-in","b-out","r-in","r-out"]),
    ("removable",&["b-in","b-out","r-in","r-out"]),
    ("zfs",&["b-in","b-out","r-in","r-out"]),
    ("btrfs",&["b-in","b-out","r-in","r-out"]),
    ("rados",&["b-in","b-out","r-in","r-out"]),
    ("beegfs",&["b-in","b-out","r-in","r-out"]),
    ("orangefs",&["b-in","b-out","r-in","r-out"]),
    ("daos",&["b-in","b-out","r-in","r-out"]),
    ("xrootd",&["b-in","b-out","r-in","r-out"]),
    ("dcache",&["b-in","b-out","r-in","r-out"]),
    ("optical-rdx",&["b-out","r-in"]),
    ("raw-disk",&["b-in","r-out"]),
    ("mongodb",&["b-in","r-out"]),
    ("redis",&["b-in","r-out"]),
    ("mssql",&["b-in","r-out"]),
    ("sqlite",&["b-in","r-out"]),
    ("etcd",&["b-in","r-out"]),
    ("opensearch",&["b-in","r-out"]),
    ("cassandra",&["b-in","r-out"]),
    ("clickhouse",&["b-in","r-out"]),
    ("influxdb",&["b-in","r-out"]),
    ("ldap",&["b-in","r-out"]),
    ("ad",&["b-in","r-out"]),
    ("openstack",&["b-in","r-out"]),
    ("hyperv",&["b-in","r-out"]),
    ("libvirt",&["b-in","r-out"]),
    ("xen",&["b-in","r-out"]),
    ("container",&["b-in","r-out"]),
    ("registry",&["b-in","r-out"]),
    ("gitlab",&["b-in","r-out"]),
    ("gitea",&["b-in","r-out"]),
    ("bitbucket",&["b-in","r-out"]),
    ("m365",&["b-in","r-out"]),
    ("gworkspace",&["b-in","r-out"]),
    ("imap",&["b-in","r-out"]),
    ("cmis",&["b-in","r-out"]),
    ("restic-borg-import",&["b-in","r-in"]),
];
fn catalog_role_allowed(m:&Manifest)->bool{
    if let Some((_,roles))=EXPANSION_CATALOG_ROLES.iter().find(|(id,_)|*id==m.id.as_str()){
        return !roles.is_empty()&&m.roles.iter().all(|r|roles.contains(&r.as_str()));
    }
    if !crate::plugins::CATALOG.iter().any(|p|p.id==m.id){return true;}
    match m.id.as_str(){
        "mail-server"|"postgresql"|"mysql"|"oracle"=>m.roles.iter().all(|r|matches!(r.as_str(),"b-in"|"r-out")),
        "alfresco"|"fc"|"proxmox"|"pbs"|"gpfs"|"nfs"|"smb"|"glusterfs"|"sshfs"|"cephfs"|"lustre"|"webdav"|"owncloud"|"nextcloud"|"posix"|"s3"|"google-drive"|"onedrive"|"dropbox"=>m.roles.iter().all(|r|matches!(r.as_str(),"b-in"|"b-out"|"r-in"|"r-out")),
        "tape-library"=>m.roles.iter().all(|r|matches!(r.as_str(),"b-out"|"r-in")),
        "vmware"|"ovirt"|"github"|"kubernetes"=>m.roles.iter().all(|r|matches!(r.as_str(),"b-in"|"r-out")),
        "icloud"|"afs"=>m.roles.iter().all(|r|matches!(r.as_str(),"b-in"|"b-out"|"r-in"|"r-out")),
        // HDFS writes admitted as bounded signed candidates after exact r421 native lab.
        "hdfs"=>m.roles.iter().all(|r|matches!(r.as_str(),"b-in"|"b-out"|"r-in"|"r-out")),
        "anti-ransomware-vault"=>m.roles.iter().all(|r|matches!(r.as_str(),"b-out"|"r-in")),
        id if BRIDGE_CATALOG_IDS.contains(&id)=>m.roles.iter().all(|r|matches!(r.as_str(),"b-in"|"b-out"|"r-in"|"r-out")),
        _=>false,
    }
}
pub fn verify(root:&Path,plugin:&str,policy:&Policy)->Result<Verified>{
    let keys=policy.keys_checked()?;
    if !id(plugin){return Err("Invalid module ID".into());}
    // Prevent shadowing the statically dispatched legacy providers until
    // those providers have explicitly migrated to the external contract.
    if crate::plugins::CATALOG.iter().any(|p|p.id==plugin)&&!MIGRATED_CATALOG_IDS.contains(&plugin)&&!BRIDGE_CATALOG_IDS.contains(&plugin){
        return Err("Module ID collides with compiled provider".into());
    }
    directory(root)?;
    let folder=root.join(plugin);
    directory(&folder)?;
    let raw=crate::protected_config::read_owner_only(&folder.join("manifest.json"),16384)?;
    let signature=crate::protected_config::read_owner_only(&folder.join("manifest.sig"),128)?;
    if signature.len()!=64{return Err("Invalid detached signature size".into());}
    let key=keys.iter().find(|k|UnparsedPublicKey::new(&ED25519,k.as_slice()).verify(&raw,&signature).is_ok())
        .ok_or("Module signature not trusted")?;
    let (manifest,private_age_candidate)=parse_signed_manifest(&raw)?;
    if !manifest_ok(&manifest,plugin)||!catalog_role_allowed(&manifest){return Err("Incompatible module manifest".into());}
    let signer=hex::encode(Sha256::digest(key));
    policy.authorize(&manifest,&signer)?;
    let bytes=crate::protected_config::read_owner_only(&folder.join(&manifest.library),MAX_LIB)?;
    if hex::encode(Sha256::digest(&bytes))!=manifest.sha256{
        return Err("Module binary digest mismatch".into());
    }
    Ok(Verified{installed:Installed{manifest,signer},bytes,raw_manifest:raw,signature,private_age_candidate})
}
pub fn scan(root:&Path,policy:&Policy)->Result<Inventory>{
    policy.keys_checked()?;
    directory(root)?;
    let mut result=Inventory::default();
    let mut entries=fs::read_dir(root)?;
    for item in entries.by_ref().take(256){
        let item=item?;
        let name=item.file_name();
        let Some(name)=name.to_str() else {result.rejected+=1;continue};
        if name==".mb-package-state"{
            if lifecycle::state_is_clean(&item.path()){continue;}
            result.rejected+=1;continue;
        }
        match verify(root,name,policy){
            Ok(v)=>{result.modules.insert(name.to_owned(),v.installed);},
            Err(_)=>result.rejected+=1,
        }
    }
    if entries.next().is_some(){return Err("Module directory exceeds inventory limit".into());}
    Ok(result)
}
/// Use the verified bytes, not the mutable original path. Probe runs in a
/// separate process with no inherited credential environment and a deadline.
pub fn probe(module:&Verified,policy:&Policy,host:&Path)->Result<()>{
    use crate::plugin_diagnostics::{observe,record,Phase,Outcome};
    observe(Phase::ModuleProbe,None,||{
    let keys=policy.keys_checked()?;
    if !keys.iter().any(|k|hex::encode(Sha256::digest(k))==module.installed.signer){return Err("Module signer no longer trusted".into());}
    observe(Phase::Authorization,None,||policy.authorize(&module.installed.manifest,&module.installed.signer))?;
    if !host.is_absolute()||!fs::symlink_metadata(host)?.is_file(){
        return Err("Expected explicitly provisioned module host executable".into());
    }
    let dir=tempfile::tempdir()?;
    let library=dir.path().join(&module.installed.manifest.library);
    let mut file=fs::OpenOptions::new().write(true).create_new(true).open(&library)?;
    #[cfg(unix)]{
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(fs::Permissions::from_mode(0o500))?;
    }
    file.write_all(&module.bytes)?;file.sync_all()?;drop(file);
    let mut child=observe(Phase::Launch,None,||Command::new(host).arg(&library)
        .env_clear().current_dir(dir.path()).stdin(Stdio::null())
        .stdout(Stdio::null()).stderr(Stdio::null()).spawn())?;
    let deadline=Instant::now()+Duration::from_secs(5);
    loop{
        if let Some(status)=child.try_wait()?{
            return if status.success(){Ok(())}else{Err("Module host rejected ABI or probe".into())};
        }
        if Instant::now()>=deadline{
            let _=child.kill();let _=child.wait();
            record(Phase::Timeout,Outcome::Failed,None,5000);
            return Err("Module health probe timed out".into());
        }
        thread::sleep(Duration::from_millis(20));
    }
    })
}

/// A request is never written to a regular temporary file. The Linux
/// broker uses a sealed anonymous memory-backed descriptor, inherited only
/// as stdin. Host swap policy remains an operational security requirement.
#[cfg(target_os="linux")]
fn task_input(request:&[u8])->Result<fs::File>{
    use std::{io::{Seek,SeekFrom},os::fd::{FromRawFd,AsRawFd}};
    let fd=unsafe{libc::memfd_create(b"mb-task\0".as_ptr().cast(),
        libc::MFD_CLOEXEC|libc::MFD_ALLOW_SEALING)};
    if fd<0{return Err(std::io::Error::last_os_error().into());}
    let mut input=unsafe{fs::File::from_raw_fd(fd)};
    input.write_all(request)?;
    let seals=libc::F_SEAL_WRITE|libc::F_SEAL_GROW|libc::F_SEAL_SHRINK|libc::F_SEAL_SEAL;
    if unsafe{libc::fcntl(input.as_raw_fd(),libc::F_ADD_SEALS,seals)}<0{
        return Err(std::io::Error::last_os_error().into());
    }
    input.seek(SeekFrom::Start(0))?;
    Ok(input)
}
#[cfg(not(target_os="linux"))]
fn task_input(_: &[u8])->Result<fs::File>{
    Err("Anonymous task input currently requires Linux".into())
}
#[cfg(all(test,target_os="linux"))]
mod task_input_tests{
    use super::*;
    #[test]fn request_descriptor_is_memory_backed_and_sealed(){
        use std::{io::Read,os::fd::AsRawFd};
        let mut f=task_input(b"test request").unwrap();
        let seals=unsafe{libc::fcntl(f.as_raw_fd(),libc::F_GET_SEALS)};
        assert!(seals>=0&&seals&libc::F_SEAL_WRITE!=0&&seals&libc::F_SEAL_SEAL!=0);
        let mut bytes=Vec::new();f.read_to_end(&mut bytes).unwrap();
        assert_eq!(bytes,b"test request");assert!(f.write_all(b"tamper").is_err());
    }
}

/// Execute an explicitly approved local task. This is a migration candidate,
/// not a sandbox or distributed job admission service. Only Linux is enabled
/// until process-tree cancellation and filesystem isolation are qualified.
pub fn execute_local(root:&Path,policy_path:&Path,plugin:&str,role:crate::dynamic_task::Role,
    host:&Path,request:&[u8],timeout:Duration)->Result<serde_json::Value>{
    execute_local_inner(root,policy_path,plugin,role,host,request,timeout,None,None,false)
}
/// Admission pin for preconfigured service tasks. Verify inside the package
/// lease, not against a stale discovery snapshot or before acquiring a lease.
pub fn execute_local_pinned(root:&Path,policy_path:&Path,plugin:&str,role:crate::dynamic_task::Role,
    host:&Path,request:&[u8],timeout:Duration,expected_digest:&str)->Result<serde_json::Value>{
    if !hex_digest(expected_digest){return Err("Invalid exact task module digest".into());}
    execute_local_inner(root,policy_path,plugin,role,host,request,timeout,Some(expected_digest),None,true)
}
/// Explicit local cloud range coordinator admission. Pin the module digest
/// inside the existing package lease, without granting service-pinned access.
/// This narrow entry point cannot execute any write or arbitrary operation.
pub fn execute_local_cloud_range(root:&Path,policy_path:&Path,plugin:&str,host:&Path,
    request:&[u8],timeout:Duration,expected_digest:&str)->Result<serde_json::Value>{
    if !hex_digest(expected_digest)||!matches!(plugin,"google-drive"|"onedrive"|"dropbox"|"box")||
        request.is_empty()||request.len()>crate::dynamic_task::MAX_REQUEST{
        return Err("Invalid exact local cloud range admission".into());
    }
    let body:serde_json::Value=serde_json::from_slice(request)?;
    if body["operation"]!="cloud-file-ram-range-v1"{
        return Err("Only exact local cloud range operation admitted".into());
    }
    execute_local_inner(root,policy_path,plugin,crate::dynamic_task::Role::BackupInput,host,request,timeout,
        Some(expected_digest),None,false)
}
/// Local interactive tree backup with an independently pinned mount profile.
/// The desktop and other local administrative callers must not execute a
/// static provider or synthesize an unverified profile from a directory.
#[cfg(target_os="linux")]
pub fn execute_pinned_tree_backup(
    module_root:&Path,policy:&Path,host:&Path,module:&str,module_digest:&str,
    profile:&Path,profile_digest:&str,source:&Path,root:&Path,identity:&Path,
    label:&str,namespace:&str,top_namespace:&str,parent:Option<&str>,timeout:Duration,
    gpfs_access:Option<crate::plugins::GpfsAccess>,
)->Result<serde_json::Value>{
    use std::os::unix::fs::{MetadataExt,PermissionsExt};
    use zeroize::Zeroizing;
    if !matches!(module,"posix"|"nfs"|"smb"|"cephfs"|"glusterfs"|"lustre"|"gpfs"|"sshfs"|"webdav")||
       !hex_digest(module_digest)||!hex_digest(profile_digest)||timeout.as_secs()==0||timeout.as_secs()>1800||
       ![module_root,policy,host,profile,source,root,identity].iter().all(|p|p.is_absolute())||
       parent.is_some_and(|p|!hex_digest(p))||
       !crate::backup_policy::safe_namespace(namespace)||
       (!top_namespace.is_empty()&&!crate::backup_policy::safe_namespace(top_namespace))||
       label.trim().is_empty()||label.len()>256{
        return Err("Explicit exact signed mounted backup provision required".into());
    }
    let dir=profile.parent().ok_or("Missing private profile parent")?;
    let md=fs::symlink_metadata(dir)?;
    if !md.is_dir()||md.uid()!=unsafe{libc::geteuid()}||md.mode()&0o077!=0||
       dir.canonicalize()?!=dir||profile.canonicalize()?!=profile||
       dir.starts_with(source)||source.starts_with(dir)||dir.starts_with(root)||root.starts_with(dir){
        return Err("Canonical private profile outside source and store required".into());
    }
    let bytes=Zeroizing::new(crate::protected_config::read_owner_only(profile,16384)?);
    if hex::encode(Sha256::digest(&*bytes))!=profile_digest{return Err("Exact mounted profile digest differs".into());}
    let p:serde_json::Value=serde_json::from_slice(&bytes)?;
    if p["provider"]!=module||p["access"]!="backup-read"||p["snapshot_attested"]!=true||
       p["mount"].as_str()!=source.to_str(){return Err("Pinned profile does not match chosen source and read role".into());}
    if module=="gpfs"{
        let mode=gpfs_access.ok_or("Explicit GPFS CES protocol required")?;
        let evidence=crate::mount_probe::probe(module,source,Some(mode))?;
        if p["fs_type"].as_str()!=Some(evidence.fs_type.as_str()){
            return Err("Pinned GPFS profile does not match selected protocol".into());
        }
    }else if gpfs_access.is_some(){return Err("GPFS CES access only for GPFS".into());}
    let store=crate::chunk_store::Store::open(root,identity)?;
    let storage=store.storage_id();
    // Do not keep a Store open across the separate plugin process.
    drop(store);
    let stage=tempfile::Builder::new().prefix(".mb-profile-").tempdir_in(dir)?;
    fs::set_permissions(stage.path(),fs::Permissions::from_mode(0o700))?;
    let mut file=tempfile::NamedTempFile::new_in(stage.path())?;
    file.write_all(&bytes)?;file.as_file().sync_all()?;
    let pinned=stage.path().join("mount.json");
    file.persist_noclobber(&pinned).map_err(|e|e.error)?;
    let request=Zeroizing::new(serde_json::to_vec(&serde_json::json!({
        "operation":"tree-backup-v1","profile":pinned,"root":root,"identity":identity,
        "storage_id":storage,"label":label,"namespace":namespace,"top_namespace":top_namespace,
        "parent_id":parent
    }))?);
    let result=execute_local_pinned(module_root,policy,module,crate::dynamic_task::Role::BackupInput,
        host,&request,timeout,module_digest)?;
    if result["plugin"]!=module||result["direction"]!="b-in"||result["operation"]!="tree-backup-v1"||
       result["storage_id"].as_str()!=Some(storage.as_str())||result["verified"]!=true||
       result["id"].as_str().is_none_or(|id|!hex_digest(id))||result["entries"].as_u64().is_none(){
        return Err("Unexpected signed tree backup receipt; reconcile before retry".into());
    }
    Ok(result)
}
/// Only pinned mounted B-In can receive the cooperative coordinator channel.
pub fn execute_local_guarded(root:&Path,policy_path:&Path,plugin:&str,host:&Path,request:&[u8],
    timeout:Duration,expected_digest:&str,checkpoint_seconds:u64,authority:crate::lease_checkpoint::Authority)->Result<serde_json::Value>{
    if !hex_digest(expected_digest)||!(1..=60).contains(&checkpoint_seconds)||
       !matches!(plugin,"posix"|"nfs"|"smb"|"cephfs"|"glusterfs"|"lustre"|"gpfs"|"sshfs"|"webdav"){
        return Err("Invalid guarded mounted task admission".into());
    }
    execute_local_inner(root,policy_path,plugin,crate::dynamic_task::Role::BackupInput,host,request,timeout,
        Some(expected_digest),Some((checkpoint_seconds,authority)),true)
}
fn execute_local_inner(root:&Path,policy_path:&Path,plugin:&str,role:crate::dynamic_task::Role,
    host:&Path,request:&[u8],timeout:Duration,expected_digest:Option<&str>,
    guard:Option<(u64,crate::lease_checkpoint::Authority)>,service_pinned:bool)->Result<serde_json::Value>{
    use crate::plugin_diagnostics::{observe,record,Phase,Outcome};
    if !cfg!(target_os="linux"){return Err("Dynamic task execution currently requires Linux".into());}
    // Strict mode defaults to refusal. Only the exact pinned AFS Agent
    // dump candidate can proceed to signed capability and local approval.
    let private_age=crate::age_runtime::private_required()?;
    if private_age && (plugin!="afs"||role!=crate::dynamic_task::Role::BackupInput||
        !service_pinned||expected_digest.is_none()||guard.is_some()){
        return Err("Private age mode is not yet qualified for signed module tasks".into());
    }
    if request.is_empty()||request.len()>crate::dynamic_task::MAX_REQUEST||
        timeout.is_zero()||timeout>Duration::from_secs(1800){
        return Err("Invalid dynamic task request or deadline".into());
    }
    let envelope:serde_json::Value=serde_json::from_slice(request)?;
    if private_age && envelope["operation"]!="afs-agent-dump-v1" {
        return Err("Private age mode is not yet qualified for signed module tasks".into());
    }
    let required=envelope.get("lease_guard_required");
    if required.is_some_and(|v|!v.is_boolean())||
       required.and_then(|v|v.as_bool()).unwrap_or(false)!=guard.is_some()||
       (guard.is_some()&&(envelope["operation"]!="tree-backup-v1"||role!=crate::dynamic_task::Role::BackupInput)){
        return Err("Guarded tree request and coordinator channel must match".into());
    }
    if !root.is_absolute()||!policy_path.is_absolute()||!host.is_absolute()||!fs::symlink_metadata(host)?.is_file(){
        return Err("Absolute approved module root, policy and provisioned host required".into());
    }
    // Hold a shared package-root lease from admission through worker cleanup.
    // Lifecycle mutation takes the same lock exclusively and fails while busy.
    #[cfg(target_os="linux")]
    let _task_lease=lifecycle::task_lease(root)?;
    // Read policy from disk for every task; never treat discovery as admission.
    let policy=Policy::load(policy_path)?;
    let module=observe(Phase::Authorization,Some(plugin),||verify(root,plugin,&policy))?;
    policy.authorize_operation(plugin,role,request,service_pinned)?;
    if expected_digest.is_some_and(|expected|expected!=module.installed.manifest.sha256.as_str()){
        return Err("Approved module differs from pinned task digest".into());
    }
    if !module.installed.manifest.roles.iter().any(|r|r==role.as_str()){
        return Err("Dynamic module role is not approved".into());
    }
    if private_age {
        policy.authorize_private_age(&module)?;
        // Verify installed helper before copying or launching a worker.
        crate::age_runtime::command(crate::age_runtime::AgeTool::Encrypt)?;
    }
    let dir=tempfile::tempdir()?;
    let library=dir.path().join(&module.installed.manifest.library);
    let mut f=fs::OpenOptions::new().write(true).create_new(true).open(&library)?;
    #[cfg(unix)]{
        use std::os::unix::fs::PermissionsExt;
        f.set_permissions(fs::Permissions::from_mode(0o500))?;
    }
    f.write_all(&module.bytes)?;f.sync_all()?;drop(f);
    let input=task_input(request)?;
    let current=Policy::load(policy_path)?;
    let keys=current.keys_checked()?;
    if !keys.iter().any(|k|hex::encode(Sha256::digest(k))==module.installed.signer){
        return Err("Module signer no longer trusted".into());
    }
    current.authorize(&module.installed.manifest,&module.installed.signer)?;
    current.authorize_operation(plugin,role,request,service_pinned)?;
    if private_age { current.authorize_private_age(&module)?; }
    let phase=match role{
        crate::dynamic_task::Role::BackupInput=>Phase::BackupInput,
        crate::dynamic_task::Role::BackupOutput=>Phase::BackupOutput,
        crate::dynamic_task::Role::RestoreInput=>Phase::RestoreInput,
        crate::dynamic_task::Role::RestoreOutput=>Phase::RestoreOutput,
    };
    observe(phase,Some(plugin),||{
        let mut command=Command::new(host);
        command.arg(&library).arg("--task-v2").arg(role.as_str())
            .env_clear().env("PATH","/usr/sbin:/usr/bin:/sbin:/bin")
            .env("MULTI_BACKUP_LOCK_TIMEOUT_SECONDS",crate::lock_deadline::configured_seconds()?.min(timeout.as_secs().max(1)).to_string()).current_dir(dir.path())
            .stdin(Stdio::from(input)).stdout(Stdio::piped()).stderr(Stdio::null());
        // Forward only the trusted, constant, non-secret policy selection;
        // never inherit PATH, credentials, or an arbitrary helper path.
        if private_age { command.env("MULTI_BACKUP_AGE_MODE","private-linux"); }
        #[cfg(unix)]{
            use std::os::unix::process::CommandExt;
            command.process_group(0);
        }
        #[cfg(target_os="linux")]
        {
            use crate::plugin_diagnostics::{capture_active,worker_wire::Capture};
            let mut capture=if capture_active(){
                match Capture::new(){Ok(c)=>Some(c),Err(_)=>{record(Phase::WorkerTelemetry,Outcome::Interrupted,Some(plugin),0);None}}
            }else{None};
            if let Some(c)=&capture{c.configure(&mut command);}
            let mut progress=crate::task_progress::wire::Capture::active()?;
            if let Some(p)=&progress{p.configure(&mut command);}
            let service=guard.map(|(seconds,authority)|crate::lease_checkpoint::Service::new(authority,seconds)).transpose()?;
            if let Some(s)=&service{s.configure(&mut command);}
            let child=observe(Phase::Launch,Some(plugin),||command.spawn())?;
            let result=collect_receipt(child,plugin,timeout,&mut capture,&mut progress);
            if let Some(c)=capture{c.finish(plugin);}
            if result.is_ok()&&service.as_ref().is_some_and(|s|!s.verified()){
                return Err("Missing or refused coordinator publication checkpoints; reconcile target".into());
            }
            result
        }
        #[cfg(not(target_os="linux"))]
        {
            let child=observe(Phase::Launch,Some(plugin),||command.spawn())?;
            collect_receipt(child,plugin,timeout)
        }
    })
}

/// Only bounded task output is collected; stderr and result text never enter diagnostics.
#[cfg(target_os="linux")]
fn collect_receipt(mut child:std::process::Child,plugin:&str,timeout:Duration,capture:&mut Option<crate::plugin_diagnostics::worker_wire::Capture>,progress:&mut Option<crate::task_progress::wire::Capture>)->Result<serde_json::Value>{
    use std::{io::{self,Read,ErrorKind},os::fd::AsRawFd,os::unix::process::ExitStatusExt};
    use crate::plugin_diagnostics::{record,Phase,Outcome};
    fn cancel(child:&mut std::process::Child){
        let _=unsafe{libc::kill(-(child.id() as i32),libc::SIGKILL)};
        let _=child.kill();let _=child.wait();
    }
    // Inspect leader exit without reaping it: the process-group ID is
    // reserved until wait(), preventing a recycled PID/group from being
    // signalled during cleanup. This covers ordinary descendants, not
    // malicious code that leaves the process group.
    fn exited(child:&std::process::Child)->io::Result<bool>{
        let mut info:libc::siginfo_t=unsafe{std::mem::zeroed()};
        let rc=unsafe{libc::waitid(libc::P_PID,child.id() as libc::id_t,&mut info,
            libc::WEXITED|libc::WNOHANG|libc::WNOWAIT)};
        if rc!=0{
            let error=io::Error::last_os_error();
            if error.kind()==ErrorKind::Interrupted{return Ok(false);}
            return Err(error);
        }
        Ok(unsafe{info.si_pid()}!=0)
    }
    fn drain(pipe:&mut std::process::ChildStdout,data:&mut Vec<u8>)->Result<bool>{
        let mut buf=zeroize::Zeroizing::new([0u8;4096]);
        loop{
            match pipe.read(&mut buf[..]){
                Ok(0)=>return Ok(true),
                Ok(n)=>{
                    if data.len().saturating_add(n)>crate::dynamic_task::MAX_RECEIPT{return Err("Task receipt limit exceeded".into());}
                    data.extend_from_slice(&buf[..n]);
                },
                Err(e) if e.kind()==ErrorKind::WouldBlock=>return Ok(false),
                Err(e) if e.kind()==ErrorKind::Interrupted=>return Ok(false),
                Err(_)=>return Err("Task receipt transport failed".into())
            }
        }
    }
    let Some(mut pipe)=child.stdout.take() else{cancel(&mut child);return Err("Missing task receipt channel".into());};
    let flags=unsafe{libc::fcntl(pipe.as_raw_fd(),libc::F_GETFL)};
    if flags<0||unsafe{libc::fcntl(pipe.as_raw_fd(),libc::F_SETFL,flags|libc::O_NONBLOCK)}<0{
        cancel(&mut child);return Err("Cannot configure bounded receipt channel".into());
    }
    let mut bytes=zeroize::Zeroizing::new(Vec::new());
    let deadline=Instant::now()+timeout;
    loop{
        if let Some(c)=capture.as_mut(){c.drain(plugin);}
        if let Some(p)=progress.as_mut(){p.drain();}
        if drain(&mut pipe,&mut bytes).is_err(){cancel(&mut child);return Err("Task receipt invalid or exceeds limit".into());}
        match exited(&child){
            Ok(true)=>{
                // Read before signalling: a surviving helper that retains
                // the receipt channel is a contract failure, even if the
                // worker leader reports success. Always terminate the group
                // while the unreaped leader still reserves its ID.
                let eof=drain(&mut pipe,&mut bytes);
                let signalled=unsafe{libc::kill(-(child.id() as i32),libc::SIGKILL)};
                let group_clean=signalled==0||io::Error::last_os_error().raw_os_error()==Some(libc::ESRCH);
                let status=child.wait()?;
                if !status.success(){
                    if status.signal().is_some(){record(Phase::WorkerCrash,Outcome::Interrupted,Some(plugin),0);}
                    return Err("Dynamic plugin task failed or interrupted".into());
                }
                if !group_clean||!eof.unwrap_or(false){
                    record(Phase::Cleanup,Outcome::Failed,Some(plugin),0);
                    return Err("Dynamic worker left an open receipt channel or cleanup failed; inspect target before retry".into());
                }
                return Ok(crate::dynamic_task::decode_receipt(&bytes)?);
            }
            Ok(false) if Instant::now()<deadline=>thread::sleep(Duration::from_millis(20)),
            _=>{
                cancel(&mut child);
                record(Phase::Timeout,Outcome::Failed,Some(plugin),timeout.as_millis() as u64);
                return Err("Dynamic task deadline or worker status failure; inspect target before retry".into());
            }
        }
    }
}
#[cfg(not(target_os="linux"))]
fn collect_receipt(mut child:std::process::Child,_:&str,_:Duration)->Result<serde_json::Value>{
    let _=child.kill();let _=child.wait();Err("Task receipt transport requires Linux".into())
}

/// A heterogeneous cluster may legitimately use distinct binaries for the
/// same release on x86_64 and ARM64. Compare logical capabilities everywhere,
/// and exact binary digests only among peers on the same OS/architecture.
pub fn imbalanced(nodes:&BTreeMap<String,Inventory>)->bool{
    let Some(first)=nodes.values().next() else{return false;};
    let mut digests=BTreeMap::new();
    for inventory in nodes.values(){
        if inventory.rejected!=0||inventory.modules.len()!=first.modules.len(){return true;}
        for (name,item) in &inventory.modules{
            let Some(reference)=first.modules.get(name) else{return true;};
            let m=&item.manifest;
            let r=&reference.manifest;
            if m.id!=r.id||m.version!=r.version||m.abi!=r.abi||
                item.signer!=reference.signer||
                m.roles.iter().collect::<BTreeSet<_>>()!=r.roles.iter().collect::<BTreeSet<_>>(){
                return true;
            }
            let target=(name.as_str(),m.os.as_str(),m.arch.as_str());
            if let Some(previous)=digests.insert(target,m.sha256.as_str()){
                if previous!=m.sha256.as_str(){return true;}
            }
        }
    }
    false
}
pub fn package_dir(root:&Path,plugin:&str)->Result<PathBuf>{
    if !id(plugin){return Err("Invalid module ID".into());}
    directory(root)?;
    Ok(root.join(plugin))
}

/// A local immutable inventory snapshot for discovery, not execution admission.
/// Each scan re-reads the current policy; a failed policy or directory read
/// publishes an empty inventory rather than retaining stale approvals.
pub struct Registry{
    root:PathBuf,policy:PathBuf,
    snapshot:std::sync::RwLock<Inventory>,
    refresh:std::sync::Mutex<()>,
}
impl Registry{
    pub fn new(root:PathBuf,policy:PathBuf)->Result<Self>{
        if !root.is_absolute()||!policy.is_absolute(){
            return Err("Module root and authorization policy must be absolute paths".into());
        }
        Ok(Self{root,policy,snapshot:std::sync::RwLock::new(Inventory::default()),
            refresh:std::sync::Mutex::new(())})
    }
    /// Execute a locally provisioned pinned task with fresh authorization.
    pub fn execute_pinned(&self,plugin:&str,role:crate::dynamic_task::Role,host:&Path,
        request:&[u8],timeout:Duration,digest:&str)->Result<serde_json::Value>{
        execute_local_pinned(&self.root,&self.policy,plugin,role,host,request,timeout,digest)
    }
    pub fn snapshot(&self)->Result<Inventory>{
        Ok(self.snapshot.read().map_err(|_|"Module registry unavailable")?.clone())
    }
    pub fn rescan(&self)->Result<Inventory>{
        let _lock=self.refresh.lock().map_err(|_|"Module rescan unavailable")?;
        let next=Policy::load(&self.policy).and_then(|policy|scan(&self.root,&policy));
        let mut current=self.snapshot.write().map_err(|_|"Module registry unavailable")?;
        match next{
            Ok(inventory)=>{*current=inventory.clone();Ok(inventory)},
            Err(e)=>{*current=Inventory::default();Err(e)}
        }
    }
}


/// Local package mutation is separate from task admission and authorization.
/// It does not change policy, fetch a remote package, or interrupt live tasks.
/// A root-wide shared execution lease prevents concurrent local mutation.
pub mod lifecycle {
    use super::*;
    const STATE:&str=".mb-package-state";
    #[derive(Debug,Serialize)]
    pub struct Change{
        pub id:String,pub operation:&'static str,pub old_digest:Option<String>,
        pub new_digest:Option<String>,pub requires_rescan:bool,
    }
    pub(super) fn state_is_private(path:&Path)->bool{
        #[cfg(unix)]{
            use std::os::unix::fs::MetadataExt;
            fs::symlink_metadata(path).is_ok_and(|m|m.is_dir()&&m.uid()==unsafe{libc::geteuid()}&&m.mode()&0o077==0)
        }
        #[cfg(not(unix))]{let _=path;false}
    }
    pub(super) fn state_is_clean(path:&Path)->bool{
        if !state_is_private(path){return false;}
        fs::read_dir(path).is_ok_and(|mut entries|{
            entries.all(|entry|entry.is_ok_and(|e|e.file_name()=="lock"&&e.file_type().is_ok_and(|t|t.is_file())))
        })
    }
    #[cfg(target_os="linux")]
    pub(super) struct Lease(fs::File);
    #[cfg(target_os="linux")]
    impl Drop for Lease{
        fn drop(&mut self){
            // Explicitly unlock the open-file description. A concurrent fork
            // may temporarily inherit the descriptor before CLOEXEC takes
            // effect; relying only on close could retain a completed lease.
            let _=fs2::FileExt::unlock(&self.0);
        }
    }
    #[cfg(target_os="linux")]
    mod linux{
        use super::*;
        use std::{ffi::CString,os::unix::{ffi::OsStrExt,fs::{DirBuilderExt,OpenOptionsExt,MetadataExt}}};
        fn ensure_root(root:&Path)->Result<()>{
            if !root.is_absolute()||root.canonicalize()?!=root||!state_is_private(root){
                return Err("Canonical owner-private package root required".into());
            }
            Ok(())
        }
        pub(super) fn lock(root:&Path,exclusive:bool)->Result<(PathBuf,Lease)>{
            if exclusive{ensure_root(root)?;}else{
                if !root.is_absolute()||root.canonicalize()?!=root{return Err("Canonical module root required".into());}
                directory(root)?;
            }
            let state=root.join(STATE);
            match fs::DirBuilder::new().mode(0o700).create(&state){
                Ok(())=>{},
                Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists=>{},
                Err(e)=>return Err(e.into())
            }
            if !state_is_private(&state){return Err("Invalid private lifecycle state".into());}
            let file=fs::OpenOptions::new().read(true).write(true).create(true).mode(0o600)
                .custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK).open(state.join("lock"))?;
            let m=file.metadata()?;
            if !m.is_file()||m.nlink()!=1||m.uid()!=unsafe{libc::geteuid()}||m.mode()&0o077!=0{
                return Err("Unsafe lifecycle lock".into());
            }
            if exclusive{fs2::FileExt::try_lock_exclusive(&file)?;}
            else{fs2::FileExt::try_lock_shared(&file)?;}
            let lease=Lease(file);
            // Interrupted mutations are quarantined. Never silently delete
            // them or reuse stale transactions; the administrator inspects.
            for e in fs::read_dir(&state)?{
                if e?.file_name()!="lock"{return Err("Unresolved package transaction; inspect private lifecycle state".into());}
            }
            Ok((state,lease))
        }
        fn write(path:&Path,bytes:&[u8])->Result<()>{
            let mut f=fs::OpenOptions::new().write(true).create_new(true).mode(0o600)
                .custom_flags(libc::O_NOFOLLOW).open(path)?;
            f.write_all(bytes)?;f.sync_all()?;Ok(())
        }
        fn exact_package(root:&Path,name:&str,digest:&str)->Result<Manifest>{
            if !id(name)||!hex_digest(digest){return Err("Exact ID and digest required".into());}
            let dir=root.join(name);
            if !state_is_private(&dir){return Err("Installed package must be owner-private".into());}
            let expected=BTreeSet::from(["manifest.json".to_owned(),"manifest.sig".to_owned(),library_name().to_owned()]);
            let mut actual=BTreeSet::new();
            for entry in fs::read_dir(&dir)?.take(4){
                let e=entry?;
                actual.insert(e.file_name().into_string().map_err(|_|"Invalid package entry")?);
            }
            if actual!=expected{return Err("Unexpected installed package layout".into());}
            let raw=crate::protected_config::read_owner_only(&dir.join("manifest.json"),16384)?;
            let (m,_)=parse_signed_manifest(&raw)?;
            if !manifest_ok(&m,name)||m.sha256!=digest{return Err("Installed manifest does not match expected digest".into());}
            let sig=crate::protected_config::read_owner_only(&dir.join("manifest.sig"),128)?;
            if sig.len()!=64{return Err("Invalid installed signature length".into());}
            let bytes=crate::protected_config::read_owner_only(&dir.join(library_name()),MAX_LIB)?;
            if hex::encode(Sha256::digest(bytes))!=digest{return Err("Installed binary digest mismatch".into());}
            Ok(m)
        }
        fn rename(from:&Path,to:&Path,flags:libc::c_uint)->Result<()>{
            let a=CString::new(from.as_os_str().as_bytes())?;
            let b=CString::new(to.as_os_str().as_bytes())?;
            if unsafe{libc::renameat2(libc::AT_FDCWD,a.as_ptr(),libc::AT_FDCWD,b.as_ptr(),flags)}!=0{
                return Err(std::io::Error::last_os_error().into());
            }
            Ok(())
        }
        fn version_tuple(text:&str)->Result<(u32,u32,u32)>{
            if !version(text){return Err("Invalid release version".into());}
            let mut fields=text.split('.');
            let mut part=||->Result<u32>{Ok(fields.next().ok_or("Missing version field")?.parse()?)};
            Ok((part()?,part()?,part()?))
        }
        // The policy approves the destination only. Authenticate the installed version
        // independently so an edited version string cannot reverse the intended change.
        fn previous(root:&Path,name:&str,digest:&str,policy:&Policy)->Result<Manifest>{
            let current=exact_package(root,name,digest)?;
            let dir=root.join(name);
            let raw=crate::protected_config::read_owner_only(&dir.join("manifest.json"),16384)?;
            let signature=crate::protected_config::read_owner_only(&dir.join("manifest.sig"),128)?;
            if parse_signed_manifest(&raw)?.0!=current || !policy.keys_checked()?.iter().any(|key|{
                let signer=hex::encode(Sha256::digest(key));
                !policy.revoked_signers.contains(&signer) &&
                UnparsedPublicKey::new(&ED25519,key.as_slice()).verify(&raw,&signature).is_ok()
            }){
                return Err("Cannot authenticate installed version".into());
            }
            Ok(current)
        }
        pub fn install(root:&Path,policy_path:&Path,source:&Path,host:&Path,name:&str,
                       new_digest:&str,old_digest:Option<&str>,confirm:&str,rollback:bool)->Result<Change>{
            if !policy_path.is_absolute()||!source.is_absolute()||source.canonicalize()?!=source||
               source==root||source.starts_with(root)||!id(name)||!hex_digest(new_digest){
                return Err("Separate canonical package source and exact approved digest required".into());
            }
            let expected=match old_digest{
                None if !rollback=>format!("INSTALL:{name}:{new_digest}"),
                Some(old) if rollback&&hex_digest(old)&&old!=new_digest=>format!("ROLLBACK:{name}:{old}:{new_digest}"),
                Some(old) if hex_digest(old)&&old!=new_digest=>format!("UPDATE:{name}:{old}:{new_digest}"),
                _=>return Err("Invalid expected previous package digest".into())
            };
            if confirm!=expected{return Err("Explicit exact package change confirmation required".into());}
            let (state,_lock)=lock(root,true)?;
            let policy=Policy::load(policy_path)?;
            let v=verify(source,name,&policy)?;
            if v.installed.manifest.sha256!=new_digest{return Err("Source digest differs from requested package".into());}
            let target=root.join(name);
            let prior=if let Some(old)=old_digest{
                let before=previous(root,name,old,&policy)?;
                let a=version_tuple(&before.version)?;
                let b=version_tuple(&v.installed.manifest.version)?;
                if (rollback && b>=a) || (!rollback && b<=a){
                    return Err("Incorrect package version direction".into());
                }
                Some(before)
            }else{None};
            if old_digest.is_none() && !matches!(fs::symlink_metadata(&target),Err(e) if e.kind()==std::io::ErrorKind::NotFound){
                return Err("Package already installed".into());
            }
            let stage=tempfile::Builder::new().prefix("txn-").tempdir_in(&state)?;
            let candidate=stage.path().join(name);
            fs::DirBuilder::new().mode(0o700).create(&candidate)?;
            write(&candidate.join("manifest.json"),&v.raw_manifest)?;
            write(&candidate.join("manifest.sig"),&v.signature)?;
            write(&candidate.join(library_name()),&v.bytes)?;
            fs::File::open(&candidate)?.sync_all()?;
            let latest=Policy::load(policy_path)?;
            let checked=verify(stage.path(),name,&latest)?;
            if checked.installed!=v.installed || checked.raw_manifest!=v.raw_manifest || checked.signature!=v.signature{
                return Err("Staged package changed".into());
            }
            probe(&checked,&latest,host)?;
            let admission=Policy::load(policy_path)?;
            let final_check=verify(stage.path(),name,&admission)?;
            if final_check.installed!=checked.installed || final_check.raw_manifest!=checked.raw_manifest
                || final_check.signature!=checked.signature{return Err("Staged package or policy changed".into());}
            if let Some(old)=old_digest{
                if Some(previous(root,name,old,&admission)?)!=prior{
                    return Err("Installed module changed during probe".into());
                }
                rename(&candidate,&target,libc::RENAME_EXCHANGE)?;
            }else{
                rename(&candidate,&target,libc::RENAME_NOREPLACE)?;
            }
            // After publication keep interrupted transactions available for
            // manual recovery instead of allowing TempDir to silently purge.
            let stage_path=stage.keep();
            fs::File::open(root)?.sync_all()?;
            fs::File::open(&stage_path)?.sync_all()?;
            if let Some(old)=old_digest{
                exact_package(&stage_path,name,old)?;
                delete_exact(&stage_path.join(name))?;
            }
            fs::remove_dir(&stage_path)?;
            fs::File::open(&state)?.sync_all()?;
            Ok(Change{id:name.into(),operation:if rollback{"rollback"}else if old_digest.is_some(){"update"}else{"install"},
                old_digest:old_digest.map(str::to_owned),new_digest:Some(new_digest.into()),requires_rescan:true})
        }
        fn delete_exact(dir:&Path)->Result<()>{
            for name in ["manifest.json","manifest.sig",library_name()]{fs::remove_file(dir.join(name))?;}
            fs::remove_dir(dir)?;Ok(())
        }
        pub fn remove(root:&Path,policy_path:&Path,name:&str,digest:&str,confirm:&str)->Result<Change>{
            if !policy_path.is_absolute()||!id(name)||!hex_digest(digest)||confirm!=format!("REMOVE:{name}:{digest}"){
                return Err("Explicit exact package removal confirmation required".into());
            }
            let (state,_lock)=lock(root,true)?;
            exact_package(root,name,digest)?;
            // Deliberately refuse to remove a currently approved binary.
            // Administrator must revoke or withdraw approval separately.
            let policy=Policy::load(policy_path)?;
            if let Some(a)=policy.approved.get(name){
                if a.sha256==digest&&!policy.revoked_digests.contains(digest)&&!policy.revoked_signers.contains(&a.signer){
                    return Err("Withdraw or revoke exact package approval before removal".into());
                }
            }
            let stage=tempfile::Builder::new().prefix("txn-").tempdir_in(&state)?;
            rename(&root.join(name),&stage.path().join(name),libc::RENAME_NOREPLACE)?;
            let stage_path=stage.keep();
            fs::File::open(root)?.sync_all()?;
            fs::File::open(&stage_path)?.sync_all()?;
            exact_package(&stage_path,name,digest)?;
            delete_exact(&stage_path.join(name))?;
            fs::remove_dir(&stage_path)?;
            fs::File::open(&state)?.sync_all()?;
            Ok(Change{id:name.into(),operation:"remove",old_digest:Some(digest.into()),new_digest:None,requires_rescan:true})
        }
    }
    #[cfg(all(test,target_os="linux"))]
    #[test]
    fn completed_lease_unlocks_even_with_inherited_descriptor(){
        let temp=tempfile::tempdir().unwrap();
        let lease=task_lease(temp.path()).unwrap();
        let inherited=lease.0.try_clone().unwrap();
        let independent=fs::OpenOptions::new().read(true).write(true).open(temp.path().join(STATE).join("lock")).unwrap();
        assert!(fs2::FileExt::try_lock_exclusive(&independent).is_err());
        drop(lease);
        fs2::FileExt::try_lock_exclusive(&independent).unwrap();
        fs2::FileExt::unlock(&independent).unwrap();
        drop(inherited);
    }
    #[cfg(target_os="linux")]
    pub(super) fn task_lease(root:&Path)->Result<Lease>{
        let (_,file)=linux::lock(root,false)?;Ok(file)
    }
    pub fn install(root:&Path,policy:&Path,source:&Path,host:&Path,name:&str,digest:&str,old:Option<&str>,confirm:&str)->Result<Change>{
        #[cfg(target_os="linux")]{linux::install(root,policy,source,host,name,digest,old,confirm,false)}
        #[cfg(not(target_os="linux"))]{let _=(root,policy,source,host,name,digest,old,confirm);Err("Package lifecycle requires qualified Linux private atomic directories".into())}
    }
    pub fn rollback(root:&Path,policy:&Path,source:&Path,host:&Path,name:&str,digest:&str,old:&str,confirm:&str)->Result<Change>{
        #[cfg(target_os="linux")]{linux::install(root,policy,source,host,name,digest,Some(old),confirm,true)}
        #[cfg(not(target_os="linux"))]{let _=(root,policy,source,host,name,digest,old,confirm);Err("Package rollback requires Linux".into())}
    }
    pub fn remove(root:&Path,policy:&Path,name:&str,digest:&str,confirm:&str)->Result<Change>{
        #[cfg(target_os="linux")]{linux::remove(root,policy,name,digest,confirm)}
        #[cfg(not(target_os="linux"))]{let _=(root,policy,name,digest,confirm);Err("Package lifecycle requires qualified Linux private atomic directories".into())}
    }
}

#[cfg(test)]
mod raw_operation_tests{
    use super::*;
    use crate::dynamic_task::Role;
    #[test]fn vzdump_launch_requires_explicit_local_control_authority(){
        let mut policy:Policy=serde_json::from_value(serde_json::json!({"schema":1,"keys":[],"approved":{
            "proxmox":{"version":"0.1.0","sha256":"a".repeat(64),"signer":"b".repeat(64),"roles":["b-in","b-out","r-in","r-out"]}
        },"revoked_signers":[],"revoked_digests":[]})).unwrap();
        let body=br#"{"operation":"vzdump-start-v1"}"#;
        assert!(policy.authorize_operation("proxmox",Role::BackupInput,body,false).is_err());
        policy.approved.get_mut("proxmox").unwrap().roles.extend(["b-in-vzdump".into(),"r-out-guest".into()]);
        assert!(policy.keys_checked().is_ok());
        assert!(policy.authorize_operation("proxmox",Role::BackupInput,body,false).is_ok());
        assert!(policy.authorize_operation("proxmox",Role::BackupInput,body,true).is_err());
        assert!(policy.authorize_operation("proxmox",Role::RestoreOutput,body,false).is_err());
        assert!(policy.authorize_operation("pbs",Role::BackupInput,body,false).is_err());
        policy.approved.get_mut("proxmox").unwrap().roles.retain(|r|r!="b-in");
        assert!(policy.keys_checked().is_err());
    }
    #[test]fn guest_creation_requires_separate_local_authority(){
        let mut policy:Policy=serde_json::from_value(serde_json::json!({"schema":1,"keys":[],"approved":{
            "pbs":{"version":"0.1.0","sha256":"a".repeat(64),"signer":"b".repeat(64),"roles":["r-out"]}
        },"revoked_signers":[],"revoked_digests":[]})).unwrap();
        let body=br#"{"operation":"guest-restore-v1"}"#;
        assert!(policy.authorize_operation("pbs",Role::RestoreOutput,body,false).is_err());
        policy.approved.get_mut("pbs").unwrap().roles.push("r-out-guest".into());
        assert!(policy.keys_checked().is_ok());
        assert!(policy.authorize_operation("pbs",Role::RestoreOutput,body,false).is_ok());
        assert!(policy.authorize_operation("pbs",Role::RestoreOutput,body,true).is_err());
        assert!(policy.authorize_operation("pbs",Role::BackupInput,body,false).is_err());
        assert!(policy.authorize_operation("proxmox",Role::RestoreOutput,body,false).is_err());
        assert!(policy.authorize_operation("pbs",Role::RestoreOutput,br#"{"operation":"raw-restore-v1"}"#,false).is_err());
        policy.approved.get_mut("pbs").unwrap().roles.retain(|r|r!="r-out");
        assert!(policy.keys_checked().is_err());
    }
    #[test]fn narrow_local_range_entrypoint_denies_wrong_operation_before_filesystem(){
        let missing=Path::new("/nonexistent");
        for (provider,body,pin) in [
            ("box",br#"{"operation":"cloud-file-ram-read-v1"}"#.as_slice(),"a".repeat(64)),
            ("box",br#"{"operation":"guest-restore-v1"}"#.as_slice(),"a".repeat(64)),
            ("icloud",br#"{"operation":"cloud-file-ram-range-v1"}"#.as_slice(),"a".repeat(64)),
            ("box",br#"{"operation":"cloud-file-ram-range-v1"}"#.as_slice(),"invalid".into())
        ]{
            let error=execute_local_cloud_range(missing,missing,provider,missing,body,Duration::from_secs(10),&pin).unwrap_err();
            assert!(error.to_string().contains("local cloud range"));
        }
    }
    #[test]fn ram_read_requires_separate_local_b_in_authority(){
        let body=br#"{"operation":"cloud-file-ram-read-v1"}"#;
        for provider in ["google-drive","onedrive","dropbox","box","icloud","s3"]{
            let mut policy:Policy=serde_json::from_value(serde_json::json!({"schema":1,"keys":[],"approved":{
                (provider):{"version":"0.1.0","sha256":"a".repeat(64),"signer":"b".repeat(64),"roles":["b-in","b-out","r-in","r-out"]}
            },"revoked_signers":[],"revoked_digests":[]})).unwrap();
            assert!(policy.authorize_operation(provider,Role::BackupInput,body,false).is_err());
            let a=policy.approved.get_mut(provider).unwrap();
            if provider=="icloud"{a.roles.extend(["b-out-isolated".into(),"r-out-isolated".into()]);}
            a.roles.push("b-in-ram-read".into());
            assert_eq!(policy.keys_checked().is_ok(),provider!="s3");
            assert_eq!(policy.authorize_operation(provider,Role::BackupInput,body,false).is_ok(),provider!="s3");
            assert!(policy.authorize_operation(provider,Role::BackupInput,body,true).is_err());
            let range=br#"{"operation":"cloud-file-ram-range-v1"}"#;
            assert_eq!(policy.authorize_operation(provider,Role::BackupInput,range,false).is_ok(),matches!(provider,"google-drive"|"onedrive"|"dropbox"|"box"));
            assert!(policy.authorize_operation(provider,Role::BackupInput,range,true).is_err());
            assert!(policy.authorize_operation(provider,Role::RestoreInput,range,false).is_err());
            for role in [Role::BackupOutput,Role::RestoreInput,Role::RestoreOutput]{
                assert!(policy.authorize_operation(provider,role,body,false).is_err());
            }
            policy.approved.get_mut(provider).unwrap().roles.retain(|r|r!="b-in");
            assert!(policy.keys_checked().is_err());
        }
    }
    #[test]fn local_only_role_boundary_is_not_provider_wide(){
        for provider in ["afs","icloud","box","hdfs","s3"]{
            for role in [Role::BackupInput,Role::BackupOutput,Role::RestoreInput,Role::RestoreOutput]{
                assert_eq!(local_isolated_write(provider,role),
                    matches!(provider,"afs"|"icloud")&&matches!(role,Role::BackupOutput|Role::RestoreOutput));
            }
        }
    }
    #[test]fn isolated_candidate_writes_require_role_specific_local_authority(){
        for provider in ["afs","icloud"]{
            let mut policy:Policy=serde_json::from_value(serde_json::json!({"schema":1,"keys":[],"approved":{
                (provider):{"version":"0.1.0","sha256":"a".repeat(64),"signer":"b".repeat(64),"roles":["b-in","b-out","r-in","r-out"]}
            },"revoked_signers":[],"revoked_digests":[]})).unwrap();
            for role in [Role::BackupOutput,Role::RestoreOutput]{
                assert!(policy.authorize_operation(provider,role,b"{}",false).is_err());
            }
            policy.approved.get_mut(provider).unwrap().roles.push("b-out-isolated".into());
            assert!(policy.keys_checked().is_ok());
            assert!(policy.authorize_operation(provider,Role::BackupOutput,b"{}",false).is_ok());
            assert!(policy.authorize_operation(provider,Role::RestoreOutput,b"{}",false).is_err());
            policy.approved.get_mut(provider).unwrap().roles.push("r-out-isolated".into());
            assert!(policy.keys_checked().is_ok());
            for role in [Role::BackupOutput,Role::RestoreOutput]{
                assert!(policy.authorize_operation(provider,role,b"{}",false).is_ok());
                assert!(policy.authorize_operation(provider,role,b"{}",true).is_err());
            }
            policy.approved.get_mut(provider).unwrap().roles.retain(|r|r!="r-out");
            assert!(policy.keys_checked().is_err());
        }
        let policy:Policy=serde_json::from_value(serde_json::json!({"schema":1,"keys":[],"approved":{
            "s3":{"version":"0.1.0","sha256":"a".repeat(64),"signer":"b".repeat(64),"roles":["b-out","b-out-isolated"]}
        },"revoked_signers":[],"revoked_digests":[]})).unwrap();
        assert!(policy.keys_checked().is_err());
    }
    #[test]fn raw_restore_requires_explicit_local_authority(){
        let mut policy:Policy=serde_json::from_value(serde_json::json!({"schema":1,"keys":[],"approved":{
            "nvmeof":{"version":"0.1.0","sha256":"a".repeat(64),"signer":"b".repeat(64),"roles":["r-out"]}
        },"revoked_signers":[],"revoked_digests":[]})).unwrap();
        let request=br#"{"operation":"raw-restore-v1"}"#;
        assert!(policy.authorize_operation("nvmeof",Role::RestoreOutput,request,false).is_err());
        assert!(policy.authorize_operation("nvmeof",Role::RestoreOutput,b"{}",false).is_ok());
        policy.approved.get_mut("nvmeof").unwrap().roles.push("r-out-raw".into());
        assert!(policy.keys_checked().is_ok());
        assert!(policy.authorize_operation("nvmeof",Role::RestoreOutput,request,false).is_ok());
        assert!(policy.authorize_operation("nvmeof",Role::RestoreOutput,request,true).is_err());
        assert!(policy.authorize_operation("nvmeof",Role::BackupInput,request,false).is_err());
        assert!(policy.authorize_operation("fc",Role::RestoreOutput,request,false).is_err());
        policy.approved.get_mut("nvmeof").unwrap().roles.retain(|r|r!="r-out");
        assert!(policy.keys_checked().is_err());
    }
}
