//! Independently versioned plugin release catalog with optional Linux replay protection. Discovery never
//! authorizes installation or execution. The administrator's exact artifact
//! approval remains mandatory, independently of a trusted catalog signature.
//! Offline only. Adapted from the r252-r254 proposals to the signed broker.
use crate::{dynamic_plugins::{self,Policy,Inventory,Result,ABI},protected_config};
use std::path::Path;
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};

fn id(s:&str)->bool {
    !s.is_empty() && s.len()<=80 && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b==b'-')
}
fn version(s:&str)->bool {
    s.split('.').count()==3 && s.split('.').all(|v| !v.is_empty() && v.len()<=9
        && v.bytes().all(|b|b.is_ascii_digit()) && (v.len()==1 || !v.starts_with('0')))
}
fn hex_digest(s:&str)->bool {
    s.len()==64 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
use ring::signature::{UnparsedPublicKey,ED25519};
use serde::{Deserialize,Serialize};
use sha2::{Digest,Sha256};
use std::collections::{BTreeMap,BTreeSet};

const LIMIT:usize=512*1024;
const MAX_AGE:i64=7*24*3600;


#[derive(Clone,Debug,Deserialize,Serialize)]
#[serde(deny_unknown_fields)]
pub struct Release {
    pub id:String,pub version:String,pub abi:u32,pub core_min:String,pub core_max_exclusive:String,
    pub os:String,pub arch:String,pub sha256:String,pub signer:String,
    pub roles:Vec<String>,pub package_sha256:String,pub package_bytes:u64,
    pub channel:String,
}
#[derive(Clone,Debug,Deserialize,Serialize)]
#[serde(deny_unknown_fields)]
pub struct Catalog {
    pub schema:u32,pub sequence:u64,pub issued_at:i64,pub expires_at:i64,pub releases:Vec<Release>,
}
#[derive(Deserialize,Serialize)]
#[serde(deny_unknown_fields)]
struct Envelope {payload:String,signature:String}

fn numeric(s:&str)->Option<[u32;3]> {
    if !version(s){return None}
    let mut p=s.split('.').map(|x|x.parse::<u32>().ok());
    Some([p.next()??,p.next()??,p.next()??])
}
fn roles_ok(roles:&[String])->bool {
    !roles.is_empty()&&roles.len()<=4&&
        roles.iter().all(|r|matches!(r.as_str(),"b-in"|"b-out"|"r-in"|"r-out"))&&
        roles.iter().collect::<BTreeSet<_>>().len()==roles.len()
}
impl Release {
    fn valid(&self)->bool {
        id(&self.id)&&version(&self.version)&&self.abi>0&&
        matches!((numeric(&self.core_min),numeric(&self.core_max_exclusive)),(Some(a),Some(b)) if a<b)&&
        matches!(self.os.as_str(),"linux"|"macos"|"windows")&&matches!(self.arch.as_str(),"x86_64"|"aarch64")&&
        hex_digest(&self.sha256)&&hex_digest(&self.signer)&&hex_digest(&self.package_sha256)&&
        roles_ok(&self.roles)&&self.package_bytes>0&&self.package_bytes<=32*1024*1024&&
        matches!(self.channel.as_str(),"stable"|"early-release")
    }
    fn compatible(&self,core:[u32;3],os:&str,arch:&str,channel:&str)->bool {
        self.abi==ABI&&self.os==os&&self.arch==arch&&
        numeric(&self.core_min).is_some_and(|v|v<=core)&&
        numeric(&self.core_max_exclusive).is_some_and(|v|core<v)&&
        (self.channel=="stable"||channel=="early-release")
    }
}
/// Reject stale, future-dated, untrusted, revoked and ambiguous catalogs.
/// The digest pin and exact expected sequence remain mandatory even with local state.
fn verify(raw:&[u8],policy:&Policy,now:i64,floor:u64)->Result<Catalog>{
    if raw.len()>LIMIT{return Err("Plugin catalog exceeds limit".into())}
    let envelope:Envelope=serde_json::from_slice(raw)?;
    let signature=hex::decode(&envelope.signature)?;
    if signature.len()!=64{return Err("Invalid catalog signature size".into())}
    // The executable obtains its validated policy exclusively via Policy::load.
    let keys=policy.keys.iter().map(|k|hex::decode(k)).collect::<std::result::Result<Vec<_>,_>>()?;
    let trusted:BTreeSet<String>=keys.iter().map(|k|hex::encode(Sha256::digest(k))).collect();
    if !keys.iter().any(|key|{
        let fingerprint=hex::encode(Sha256::digest(key));
        !policy.revoked_signers.contains(&fingerprint)&&
        UnparsedPublicKey::new(&ED25519,key.as_slice()).verify(envelope.payload.as_bytes(),&signature).is_ok()
    }){return Err("Untrusted plugin catalog signature".into())}
    let feed:Catalog=serde_json::from_str(&envelope.payload)?;
    if feed.schema!=1||feed.sequence==0||feed.sequence<floor||feed.issued_at>now.saturating_add(300)||
        feed.expires_at<=now||feed.expires_at<=feed.issued_at||
        feed.expires_at.saturating_sub(feed.issued_at)>MAX_AGE||feed.releases.len()>1024{
        return Err("Invalid, expired or replayed plugin catalog".into())
    }
    let mut seen=BTreeSet::new();
    for r in &feed.releases {
        if !r.valid()||!seen.insert((&r.id,&r.version,&r.os,&r.arch)){
            return Err("Invalid or ambiguous plugin release".into())
        }
    }
    if feed.releases.iter().any(|r| policy.revoked_digests.contains(&r.package_sha256)) {
        return Err("Revoked package in catalog".into())
    }
    let mut feed=feed;
    feed.releases.retain(|r|trusted.contains(&r.signer)&&!policy.revoked_signers.contains(&r.signer)&&
        !policy.revoked_digests.contains(&r.sha256)&&!policy.revoked_digests.contains(&r.package_sha256));
    Ok(feed)
}

#[derive(Clone,Debug,Serialize)]
pub struct Offer {pub release:Release,pub installed_version:Option<String>,pub status:&'static str}
/// Select only the highest compatible version of each provider, never
/// suggest a downgrade or replace same-version artifacts silently.
fn offers(feed:&Catalog,installed:&Inventory,core:&str,os:&str,arch:&str,channel:&str)->Result<Vec<Offer>>{
    let core=numeric(core).ok_or("Invalid core version")?;
    if !matches!(channel,"stable"|"early-release"){return Err("Invalid plugin channel".into())}
    let mut best:BTreeMap<&str,&Release>=BTreeMap::new();
    for release in &feed.releases {
        if !release.compatible(core,os,arch,channel){continue}
        if best.get(release.id.as_str()).is_none_or(|old|numeric(&old.version)<numeric(&release.version)){
            best.insert(&release.id,release);
        }
    }
    Ok(best.into_values().map(|r|{
        let current=installed.modules.get(&r.id);
        let installed_version=current.map(|i|i.manifest.version.clone());
        let status=if let Some(i)=current{
            match numeric(&i.manifest.version).cmp(&numeric(&r.version)){
                std::cmp::Ordering::Less=>"update_available",
                std::cmp::Ordering::Greater=>"installed_newer",
                std::cmp::Ordering::Equal if i.manifest.sha256!=r.sha256||i.signer!=r.signer||i.manifest.roles.iter().collect::<BTreeSet<_>>()!=r.roles.iter().collect::<BTreeSet<_>>()=>"artifact_conflict",
                _=>"current"
            }
        }else{"available"};
        Offer{release:r.clone(),installed_version,status}
    }).collect())
}

#[derive(Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct Package {
    schema:u32, manifest:String, signature:String, library:String,
}

fn check_package(raw:&[u8], r:&Release, policy:&Policy)->Result<()> {
    if raw.len() as u64 != r.package_bytes || raw.len()>32*1024*1024
        || hex::encode(Sha256::digest(raw))!=r.package_sha256
        || policy.revoked_digests.contains(&r.package_sha256)
        || policy.revoked_digests.contains(&r.sha256)
        || policy.revoked_signers.contains(&r.signer) {
        return Err("Package rejected".into());
    }
    let package:Package=serde_json::from_slice(raw)?;
    if package.schema!=1 || package.manifest.len()>22000 || package.signature.len()!=88 {
        return Err("Invalid package".into());
    }
    let bytes=B64.decode(package.manifest)?;
    if bytes.len()>16384 { return Err("Oversize manifest".into()); }
    let signature=B64.decode(package.signature)?;
    let mut verified=false;
    for key in &policy.keys {
        let key=hex::decode(key)?;
        if hex::encode(Sha256::digest(&key))==r.signer {
            UnparsedPublicKey::new(&ED25519,&key).verify(&bytes,&signature)
                .map_err(|_|"Untrusted manifest")?;
            verified=true;
            break;
        }
    }
    if !verified { return Err("Unknown publisher".into()); }
    let manifest:dynamic_plugins::Manifest=serde_json::from_slice(&bytes)?;
    let filename=match r.os.as_str(){
        "linux"=>"plugin.so", "macos"=>"plugin.dylib", "windows"=>"plugin.dll",
        _=>return Err("Unknown platform".into()),
    };
    if manifest.id!=r.id || manifest.version!=r.version || manifest.abi!=r.abi
        || manifest.os!=r.os || manifest.arch!=r.arch || manifest.library!=filename
        || manifest.roles!=r.roles || manifest.sha256!=r.sha256 {
        return Err("Manifest differs from catalog".into());
    }
    let library=B64.decode(package.library)?;
    if library.is_empty() || library.len()>16*1024*1024 || hex::encode(Sha256::digest(&library))!=r.sha256 {
        return Err("Library mismatch".into());
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    policy:std::path::PathBuf, modules:std::path::PathBuf, catalog:std::path::PathBuf,
    catalog_sha256:String, sequence:u64, channel:String,
    #[serde(default)] packages:Option<std::path::PathBuf>,
}

#[derive(Serialize)]
pub struct Report {
    pub sequence:u64,
    pub offers:Vec<Offer>,
    pub packages_checked:usize,
    pub read_only:bool,
    pub installation_authorized:bool,
}

fn inspect(req:&Request)->Result<Report>{
    if req.sequence==0 || !hex_digest(&req.catalog_sha256) {
        return Err("Explicit catalog pin required".into());
    }
    let policy=Policy::load(&req.policy)?;
    let raw=protected_config::read_owner_only(&req.catalog,LIMIT as u64)?;
    if hex::encode(Sha256::digest(&raw))!=req.catalog_sha256 {
        return Err("Catalog pin mismatch".into());
    }
    let now=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_secs();
    let feed=verify(&raw,&policy,i64::try_from(now)?,req.sequence)?;
    if feed.sequence!=req.sequence { return Err("Wrong catalog sequence".into()); }
    let installed=dynamic_plugins::scan(&req.modules,&policy)?;
    if installed.rejected!=0 { return Err("Incomplete installed inventory".into()); }
    let selected=offers(&feed,&installed,env!("CARGO_PKG_VERSION"),std::env::consts::OS,
                        std::env::consts::ARCH,&req.channel)?;
    let mut checked=0;
    if let Some(dir)=&req.packages {
        for offer in &selected {
            let r=&offer.release;
            // Keep the 16 MiB private-file reader ceiling, even for base64 packages.
            let path=dir.join(format!("mbp-{}.json",r.package_sha256));
            let data=protected_config::read_owner_only(&path,16*1024*1024)?;
            check_package(&data,r,&policy)?;
            checked+=1;
        }
    }
    Ok(Report{sequence:feed.sequence,offers:selected,packages_checked:checked,
              read_only:true,installation_authorized:false})
}

fn request(path:&Path)->Result<Request>{
    let bytes=protected_config::read_owner_only(path,16384)?;
    Ok(serde_json::from_slice(&bytes)?)
}

/// A preview cannot create or advance state, or authorize a package.
pub fn preview(path:&Path)->Result<Report>{
    inspect(&request(path)?)
}

#[derive(Clone,Copy,PartialEq,Eq)]
pub enum Mode { Initialize, Advance, Check }

#[cfg(not(target_os="linux"))]
pub fn tracked(_: &Path,_: &Path,_:Mode)->Result<Report>{
    Err("Catalog history requires Linux".into())
}

#[cfg(target_os="linux")]
#[derive(Serialize,Deserialize,PartialEq,Eq)]
#[serde(deny_unknown_fields)]
struct Floor {
    schema:u32, channel:String, policy:std::path::PathBuf, modules:std::path::PathBuf,
    os:String, arch:String, sequence:u64, catalog_sha256:String,
}

#[cfg(target_os="linux")]
impl Floor {
    fn encoded(&self)->Result<Vec<u8>> {
        let data=serde_json::to_vec(self)?;
        // Detect accidental corruption. The protected directory is the trust boundary.
        Ok(serde_json::to_vec(&(self,hex::encode(Sha256::digest(data))))?)
    }
    fn permits(&self,next:&Self,mode:Mode)->bool {
        self.schema==1 && self.channel==next.channel && self.policy==next.policy &&
        self.modules==next.modules && self.os==next.os && self.arch==next.arch &&
        self.sequence>0 && hex_digest(&self.catalog_sha256) &&
        (self==next || (mode==Mode::Advance && next.sequence>self.sequence))
    }
}

/// One private directory per feed. Lock the directory itself, never the replaced inode.
/// Trusted administrators control the path, its ancestors and the policy.
#[cfg(target_os="linux")]
pub fn tracked(path:&Path,dir:&Path,mode:Mode)->Result<Report>{
    use std::{fs,io::Write,os::unix::fs::{MetadataExt,OpenOptionsExt}};
    let req=request(path)?;
    for p in [dir,req.policy.as_path(),req.modules.as_path()] {
        if !p.is_absolute() || p.canonicalize()?.as_os_str()!=p.as_os_str(){
            return Err("Canonical private paths required".into());
        }
    }
    if dir.starts_with(&req.modules) || req.modules.starts_with(dir) || req.policy.starts_with(dir) {
        return Err("Separate state required".into());
    }
    let guard=fs::OpenOptions::new().read(true)
        .custom_flags(libc::O_DIRECTORY|libc::O_NOFOLLOW|libc::O_CLOEXEC).open(dir)?;
    let owner=guard.metadata()?;
    // SAFETY: geteuid reads the current effective UID and takes no pointers.
    if owner.uid()!=unsafe{libc::geteuid()} || owner.mode()&0o7777!=0o700 {
        return Err("Unsafe catalog state directory".into());
    }
    fs2::FileExt::try_lock_exclusive(&guard)?;
    let unchanged=||->Result<()>{
        let m=fs::symlink_metadata(dir)?;
        if !m.is_dir() || m.dev()!=owner.dev() || m.ino()!=owner.ino()
            || m.uid()!=owner.uid() || m.mode()!=owner.mode() {
            return Err("State directory changed".into());
        }
        Ok(())
    };
    unchanged()?;
    let target=dir.join("floor.json");
    let next=Floor{schema:1,policy:req.policy.clone(),modules:req.modules.clone(),channel:req.channel.clone(),
        os:std::env::consts::OS.into(),arch:std::env::consts::ARCH.into(),
        sequence:req.sequence,catalog_sha256:req.catalog_sha256.clone()};
    let read_floor=||->Result<Option<Floor>>{
        let mut entries=fs::read_dir(dir)?;
        let first=entries.next().transpose()?;
        if mode==Mode::Initialize && first.is_none(){return Ok(None);}
        if mode==Mode::Initialize || first.is_none_or(|e|e.path()!=target) || entries.next().is_some(){
            return Err("Missing, initialized or interrupted state".into());
        }
        let raw=protected_config::read_owner_only(&target,32768)?;
        let (old,_):(Floor,String)=serde_json::from_slice(&raw)?;
        if old.encoded()?!=raw || !old.permits(&next,mode){
            return Err("Catalog history rejected".into());
        }
        Ok(Some(old))
    };
    let old=read_floor()?;
    let mut report=inspect(&req)?;
    // Reject partial verification and ambiguous replacements before any write.
    if report.offers.is_empty() || report.packages_checked!=report.offers.len()
        || report.offers.iter().any(|o|o.status=="artifact_conflict"){
        return Err("Complete, unambiguous packages required".into());
    }
    unchanged()?;
    if old!=read_floor()?{return Err("Catalog state changed".into());}
    if old.as_ref()!=Some(&next) {
        if mode==Mode::Check{return Err("Unrecorded catalog".into());}
        let mut tmp=tempfile::NamedTempFile::new_in(dir)?;
        tmp.write_all(&next.encoded()?)?;
        tmp.as_file().sync_all()?;
        unchanged()?;
        if old.is_none(){tmp.persist_noclobber(&target)?;}else{tmp.persist(&target)?;}
        guard.sync_all()?;
        report.read_only=false;
    }
    unchanged()?;
    if protected_config::read_owner_only(&target,32768)?!=next.encoded()?{
        return Err("Catalog state verification failed".into());
    }
    Ok(report)
}

#[cfg(test)]
mod tests{
    use super::*;
    use ring::signature::{Ed25519KeyPair,KeyPair};
    fn fixture()->(Policy,Ed25519KeyPair,Catalog){
        let key=Ed25519KeyPair::from_seed_unchecked(&[7;32]).unwrap();
        let fingerprint=hex::encode(Sha256::digest(key.public_key().as_ref()));
        let policy=Policy{schema:1,keys:vec![hex::encode(key.public_key().as_ref())],
            approved:BTreeMap::new(),revoked_signers:BTreeSet::new(),revoked_digests:BTreeSet::new()};
        let r=Release{id:"test-external".into(),version:"1.2.9".into(),abi:ABI,
            core_min:"0.1.0".into(),core_max_exclusive:"0.2.0".into(),
            os:"linux".into(),arch:"aarch64".into(),sha256:"a".repeat(64),signer:fingerprint,
            roles:vec!["b-in".into()],package_sha256:"b".repeat(64),package_bytes:100,channel:"stable".into()};
        (policy,key,Catalog{schema:1,sequence:10,issued_at:100,expires_at:200,releases:vec![r]})
    }
    fn signed(key:&Ed25519KeyPair,feed:&Catalog)->Vec<u8>{
        let payload=serde_json::to_string(feed).unwrap();
        let signature=hex::encode(key.sign(payload.as_bytes()).as_ref());
        serde_json::to_vec(&Envelope{payload,signature}).unwrap()
    }
    #[test]fn signature_expiry_rollback_revocation(){
        let (mut p,k,f)=fixture();let raw=signed(&k,&f);
        assert!(verify(&raw,&p,150,10).is_ok());
        assert!(verify(&raw,&p,200,10).is_err());
        assert!(verify(&raw,&p,150,11).is_err());
        let mut tampered:Envelope=serde_json::from_slice(&raw).unwrap();
        tampered.payload=tampered.payload.replace("1.2.9","1.2.8");
        assert!(verify(&serde_json::to_vec(&tampered).unwrap(),&p,150,0).is_err());
        p.revoked_digests.insert(f.releases[0].sha256.clone());
        assert!(verify(&raw,&p,150,0).unwrap().releases.is_empty());
        p.revoked_signers.insert(f.releases[0].signer.clone());
        assert!(verify(&raw,&p,150,0).is_err());
    }
    #[test]fn selection_is_numeric_and_target_specific(){
        let (p,k,mut f)=fixture();let mut r=f.releases[0].clone();
        r.version="1.2.10".into();f.releases.push(r.clone());
        r.version="2.0.0".into();r.channel="early-release".into();f.releases.push(r);
        let f=verify(&signed(&k,&f),&p,150,0).unwrap();
        let inv=Inventory::default();
        let select=|core,arch,channel|offers(&f,&inv,core,"linux",arch,channel).unwrap();
        assert_eq!(select("0.1.0","aarch64","stable")[0].release.version,"1.2.10");
        assert_eq!(select("0.1.0","aarch64","early-release")[0].release.version,"2.0.0");
        assert!(select("0.2.0","aarch64","stable").is_empty());
        assert!(select("0.1.0","x86_64","stable").is_empty());
    }
    #[test]fn installed_versions_and_same_version_conflicts(){
        use crate::dynamic_plugins::{Installed,Manifest};
        let (p,k,f)=fixture();let f=verify(&signed(&k,&f),&p,150,0).unwrap();
        let r=&f.releases[0];
        let mut inv=Inventory::default();
        inv.modules.insert(r.id.clone(),Installed{signer:r.signer.clone(),manifest:Manifest{
            id:r.id.clone(),version:"1.2.8".into(),abi:ABI,os:r.os.clone(),arch:r.arch.clone(),
            library:"plugin.so".into(),sha256:r.sha256.clone(),roles:r.roles.clone()
        }});
        let status=|i:&Inventory|offers(&f,i,"0.1.0","linux","aarch64","stable").unwrap()[0].status;
        assert_eq!(status(&inv),"update_available");
        inv.modules.get_mut(&r.id).unwrap().manifest.version="1.2.9".into();
        assert_eq!(status(&inv),"current");
        inv.modules.get_mut(&r.id).unwrap().manifest.sha256="c".repeat(64);
        assert_eq!(status(&inv),"artifact_conflict");
        inv.modules.get_mut(&r.id).unwrap().manifest.version="1.3.0".into();
        assert_eq!(status(&inv),"installed_newer");
    }
    #[test]fn duplicate_release_fails_closed(){
        let(p,k,mut f)=fixture();f.releases.push(f.releases[0].clone());
        assert!(verify(&signed(&k,&f),&p,150,0).is_err());
    }

    #[test]
    fn verify_package_before_reporting_a_match(){
        let (mut p,k,mut f)=fixture();
        let r=&mut f.releases[0];
        let lib=b"synthetic module, never executed";
        r.sha256=hex::encode(Sha256::digest(lib));
        let manifest=serde_json::to_vec(&dynamic_plugins::Manifest{
            id:r.id.clone(),version:r.version.clone(),abi:ABI,os:r.os.clone(),arch:r.arch.clone(),
            library:"plugin.so".into(),sha256:r.sha256.clone(),roles:r.roles.clone()
        }).unwrap();
        let mut pkg=Package{schema:1,manifest:B64.encode(&manifest),
            signature:B64.encode(k.sign(&manifest).as_ref()),library:B64.encode(lib)};
        let bind=|r:&mut Release,pkg:&Package|{
            let raw=serde_json::to_vec(pkg).unwrap();
            r.package_sha256=hex::encode(Sha256::digest(&raw));
            r.package_bytes=raw.len() as u64;
            raw
        };
        let raw=bind(r,&pkg);
        check_package(&raw,r,&p).unwrap();
        p.revoked_digests.insert(r.sha256.clone());
        assert!(check_package(&raw,r,&p).is_err());
        p.revoked_digests.clear();
        r.version="1.2.10".into();
        assert!(check_package(&raw,r,&p).is_err());
        r.version="1.2.9".into();
        pkg.library=B64.encode(b"tampered");
        assert!(check_package(&bind(r,&pkg),r,&p).is_err());
        pkg.library=B64.encode(lib);
        pkg.signature=B64.encode([0u8;64]);
        assert!(check_package(&bind(r,&pkg),r,&p).is_err());
    }
}
