//! Read-only independently versioned plugin release catalog. Discovery never
//! authorizes installation or execution. The administrator's exact artifact
//! approval remains mandatory, independently of a trusted catalog signature.
use super::{id,version,hex_digest,Policy,Inventory,Result,ABI};
use ring::signature::{UnparsedPublicKey,ED25519};
use serde::{Deserialize,Serialize};
use sha2::{Digest,Sha256};
use std::{collections::{BTreeMap,BTreeSet},io::Read,time::Duration};
use url::Url;

const LIMIT:usize=512*1024;
const MAX_AGE:i64=7*24*3600;
const FEED:&str="https://github.com/desalvo/multi-backup/releases/download/plugin-catalog-v1/catalog.json";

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

pub(super) fn numeric(s:&str)->Option<[u32;3]> {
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
    pub(super) fn valid(&self)->bool {
        id(&self.id)&&version(&self.version)&&self.abi>0&&
        matches!((numeric(&self.core_min),numeric(&self.core_max_exclusive)),(Some(a),Some(b)) if a<b)&&
        matches!(self.os.as_str(),"linux"|"macos"|"windows")&&matches!(self.arch.as_str(),"x86_64"|"aarch64")&&
        hex_digest(&self.sha256)&&hex_digest(&self.signer)&&hex_digest(&self.package_sha256)&&
        roles_ok(&self.roles)&&self.package_bytes>0&&self.package_bytes<=32*1024*1024&&
        matches!(self.channel.as_str(),"stable"|"early-release")
    }
    pub(super) fn compatible(&self,core:[u32;3],os:&str,arch:&str,channel:&str)->bool {
        self.abi==ABI&&self.os==os&&self.arch==arch&&
        numeric(&self.core_min).is_some_and(|v|v<=core)&&
        numeric(&self.core_max_exclusive).is_some_and(|v|core<v)&&
        (self.channel=="stable"||channel=="early-release")
    }
}
/// Reject stale, future-dated, untrusted, revoked and ambiguous catalogs.
/// floor is a caller-provided high-water sequence; callers must retain it
/// across restarts before this becomes an installation trust boundary.
pub fn verify(raw:&[u8],policy:&Policy,now:i64,floor:u64)->Result<Catalog>{
    if raw.len()>LIMIT{return Err("Plugin catalog exceeds limit".into())}
    let envelope:Envelope=serde_json::from_slice(raw)?;
    let signature=hex::decode(&envelope.signature)?;
    if signature.len()!=64{return Err("Invalid catalog signature size".into())}
    let keys=policy.keys_checked()?;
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
    let mut feed=feed;
    feed.releases.retain(|r|trusted.contains(&r.signer)&&!policy.revoked_signers.contains(&r.signer)&&
        !policy.revoked_digests.contains(&r.sha256)&&!policy.revoked_digests.contains(&r.package_sha256));
    Ok(feed)
}

#[derive(Clone,Debug,Serialize)]
pub struct Offer {pub release:Release,pub installed_version:Option<String>,pub status:&'static str}
/// Select only the highest compatible version of each provider, never
/// suggest a downgrade or replace same-version artifacts silently.
pub fn offers(feed:&Catalog,installed:&Inventory,core:&str,os:&str,arch:&str,channel:&str)->Result<Vec<Offer>>{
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
        let status=if crate::plugins::CATALOG.iter().any(|p|p.id==r.id){
            "compiled_provider"
        }else if let Some(i)=current{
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

/// Only the official fixed GitHub release asset is requested. No credentials,
/// installation data, arbitrary catalog URLs, or automatic redirects.
pub fn fetch(policy:&Policy,now:i64,floor:u64)->Result<Catalog>{
    verify(&fetch_raw()?,policy,now,floor)
}
pub(super) fn fetch_raw()->Result<Vec<u8>>{download(FEED,LIMIT as u64)}
pub(super) fn download(source:&str,limit:u64)->Result<Vec<u8>>{
    let agent=crate::http_tls::agent_builder().redirects(0)
        .timeout_connect(Duration::from_secs(10)).timeout_read(Duration::from_secs(20)).build();
    let mut url=Url::parse(source)?;
    for _ in 0..5{
        if url.scheme()!="https"||!url.username().is_empty()||url.password().is_some()||
            url.port_or_known_default()!=Some(443)||
            !matches!(url.host_str(),Some("github.com"|"release-assets.githubusercontent.com"|"objects.githubusercontent.com")){
            return Err("Rejected plugin catalog redirect".into())
        }
        let response=agent.get(url.as_str()).set("User-Agent","MultiBackup-plugin-catalog/1").call()?;
        match response.status(){
            200=>{
                let mut raw=Vec::new();
                response.into_reader().take(limit+1).read_to_end(&mut raw)?;
                if raw.len() as u64>limit{return Err("Plugin asset exceeds limit".into())}
                return Ok(raw)
            },
            301|302|303|307|308=>{
                url=url.join(response.header("Location").ok_or("Missing catalog redirect")?)?;
            },
            _=>return Err("Unexpected plugin catalog status".into())
        }
    }
    Err("Plugin catalog redirect limit exceeded".into())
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
}
