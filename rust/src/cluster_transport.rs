//! Cluster endpoint policy, separate from public UI and provider clients.
//! The client establishes TLS but a peer service must also bind the verified
//! certificate to the enrolled node and authorize each operation.
use serde::{Deserialize,Serialize};
use std::net::IpAddr;
use std::sync::Arc;
use std::time::Duration;
use rustls::pki_types::{CertificateDer,PrivateKeyDer};
type Res<T>=Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[derive(Clone,Copy,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="snake_case")]
pub enum Network{Private,Vpn,Wan}
#[derive(Clone,Copy,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="snake_case")]
pub enum Channel{Heartbeat,Control,DatabaseTunnel,Events,VaultShard,Repair}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Endpoint{pub origin:String,pub network:Network,pub allow_wan:bool}
fn private(ip:IpAddr)->bool{match ip{
    IpAddr::V4(v)=>v.is_private()&&!v.is_unspecified(),
    IpAddr::V6(v)=>v.segments()[0]&0xfe00==0xfc00,
}}
impl Endpoint{
    pub fn url(&self,channel:Channel)->Res<url::Url>{
        let mut u=url::Url::parse(&self.origin)?;
        if u.scheme()!="https"||!u.username().is_empty()||u.password().is_some()||u.query().is_some()||
           u.fragment().is_some()||u.path()!="/"||u.host().is_none()||
           u.as_str().trim_end_matches('/')!=self.origin.trim_end_matches('/'){
            return Err("Canonical HTTPS cluster origin required".into());
        }
        let ip=match u.host(){Some(url::Host::Ipv4(v))=>Some(IpAddr::V4(v)),Some(url::Host::Ipv6(v))=>Some(IpAddr::V6(v)),_=>None};
        // Private/VPN endpoints use literal private addresses with matching
        // certificate SANs; no DNS rebinding or public-address fallback.
        match self.network{
            Network::Private|Network::Vpn if !ip.is_some_and(private)=>return Err("Private or VPN endpoint requires RFC1918/ULA address".into()),
            Network::Wan if !self.allow_wan=>return Err("WAN cluster endpoint requires explicit opt-in".into()),
            _=>{}
        }
        if ip.is_some_and(|x|x.is_unspecified()||x.is_loopback()||x.is_multicast()){return Err("Invalid remote cluster address".into());}
        let route=match channel{Channel::Heartbeat=>"heartbeat",Channel::Control=>"control",Channel::DatabaseTunnel=>"database-tunnel",
            Channel::Events=>"events",Channel::VaultShard=>"vault-shard",Channel::Repair=>"repair"};
        u.set_path(&format!("/api/cluster/v1/{route}"));Ok(u)
    }
}
/// Dedicated trust anchors and client certificate; never use ambient proxy,
/// public CA fallback, insecure verification or redirects. The caller must
/// load the enrolled keys from protected storage and rotate/revoke them.
pub fn mutual_tls_client(roots:Vec<CertificateDer<'static>>,chain:Vec<CertificateDer<'static>>,
                         key:PrivateKeyDer<'static>)->Res<ureq::Agent>{
    if roots.is_empty()||roots.len()>16||chain.is_empty()||chain.len()>8{return Err("Explicit cluster CA and client certificate required".into());}
    let mut store=rustls::RootCertStore::empty();
    for root in roots{store.add(root)?;}
    let tls=rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .with_protocol_versions(&[&rustls::version::TLS13])?
        .with_root_certificates(store).with_client_auth_cert(chain,key)?;
    Ok(ureq::AgentBuilder::new().tls_config(Arc::new(tls)).https_only(true).redirects(0)
        .try_proxy_from_env(false).timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(30)).timeout_write(Duration::from_secs(30)).build())
}
#[cfg(test)]mod tests{
    use super::*;
    fn e(origin:&str,network:Network,allow_wan:bool)->Endpoint{Endpoint{origin:origin.into(),network,allow_wan}}
    #[test]fn private_and_wan_explicit(){
        for o in ["https://10.1.2.3:8443","https://[fd00::1]:8443"]{
            assert!(e(o,Network::Vpn,false).url(Channel::DatabaseTunnel).is_ok());
        }
        for o in ["http://10.1.2.3","https://8.8.8.8","https://example.org","https://127.0.0.1",
                  "https://10.1.2.3/other","https://user@10.1.2.3","https://10.1.2.3?token=x"]{
            assert!(e(o,Network::Private,false).url(Channel::Heartbeat).is_err());
        }
        assert!(e("https://cluster.example.org",Network::Wan,false).url(Channel::Repair).is_err());
        assert_eq!(e("https://cluster.example.org",Network::Wan,true).url(Channel::Events).unwrap().path(),"/api/cluster/v1/events");
    }
}

/// Signed peer request envelope, distinct from browser credentials. A verified
/// TLS adapter must supply the actual peer certificate digest; never a header
/// directly controlled by the remote client. The signing key is separately
/// enrolled. Do not treat this verification alone as writer fencing.
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(deny_unknown_fields)]
pub struct PeerEnvelope{
    pub cluster:String,pub sender:String,pub recipient:String,pub boot_id:String,
    pub epoch:u64,pub channel:Channel,pub sequence:u64,pub issued_at:u64,
    pub body_sha256:String,pub signature:String,
}
pub struct PeerTrust<'a>{
    pub cluster:&'a str,pub sender:&'a str,pub recipient:&'a str,pub boot_id:&'a str,
    pub epoch:u64,pub public_key:&'a [u8;32],pub certificate_sha256:&'a str,
}
fn peer_id(s:&str)->bool{
    !s.is_empty()&&s.len()<=128&&s!="."&&s!=".."&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b"._-".contains(&b))
}
fn hex_digest(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))}
impl Channel{
    pub fn body_limit(self)->usize{
        match self{Self::Heartbeat=>4096,Self::Control=>64*1024,Self::Events=>64*1024,
            Self::DatabaseTunnel=>64*1024,Self::VaultShard|Self::Repair=>32*1024*1024}
    }
}
impl PeerEnvelope{
    /// Stable domain-separated tuple, excluding the signature itself.
    pub fn signing_bytes(&self)->Res<Vec<u8>>{
        if ![&self.cluster,&self.sender,&self.recipient,&self.boot_id].iter().all(|s|peer_id(s))||
            self.sender==self.recipient||self.epoch==0||self.sequence==0||self.sequence>i64::MAX as u64||
            self.issued_at==0||!hex_digest(&self.body_sha256){return Err("Invalid peer envelope".into());}
        Ok(serde_json::to_vec(&("multi-backup/peer-request/v1",&self.cluster,&self.sender,&self.recipient,
            &self.boot_id,self.epoch,self.channel,self.sequence,self.issued_at,&self.body_sha256))?)
    }
    pub fn verify(&self,trust:&PeerTrust<'_>,actual_cert_sha256:&str,route:Channel,body:&[u8],now:u64)->Res<()>{
        use sha2::{Digest,Sha256};
        let signed=self.signing_bytes()?;
        if self.cluster!=trust.cluster||self.sender!=trust.sender||self.recipient!=trust.recipient||
            self.boot_id!=trust.boot_id||self.epoch!=trust.epoch||self.channel!=route||
            !hex_digest(actual_cert_sha256)||actual_cert_sha256!=trust.certificate_sha256||
            body.len()>route.body_limit()||self.issued_at>now.saturating_add(5)||
            now.saturating_sub(self.issued_at)>60||self.body_sha256!=hex::encode(Sha256::digest(body))||
            self.signature.len()!=128||!self.signature.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f')){
            return Err("Peer context, freshness, certificate or body mismatch".into());
        }
        let signature=hex::decode(&self.signature)?;
        ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519,trust.public_key)
            .verify(&signed,&signature).map_err(|_|"Peer signature verification failed")?;
        Ok(())
    }
}
#[cfg(test)]
mod peer_tests{
    use super::*;
    use ring::signature::{Ed25519KeyPair,KeyPair};
    use sha2::{Digest,Sha256};
    #[test]fn signature_binds_every_peer_context(){
        let key=Ed25519KeyPair::from_seed_unchecked(&[7;32]).unwrap();
        let public:[u8;32]=key.public_key().as_ref().try_into().unwrap();
        let cert="a".repeat(64);let body=b"heartbeat";
        let trust=PeerTrust{cluster:"c",sender:"n1",recipient:"n2",boot_id:"boot",epoch:2,public_key:&public,certificate_sha256:&cert};
        let mut e=PeerEnvelope{cluster:"c".into(),sender:"n1".into(),recipient:"n2".into(),boot_id:"boot".into(),
            epoch:2,channel:Channel::Heartbeat,sequence:1,issued_at:100,body_sha256:hex::encode(Sha256::digest(body)),signature:String::new()};
        e.signature=hex::encode(key.sign(&e.signing_bytes().unwrap()).as_ref());
        assert!(e.verify(&trust,&cert,Channel::Heartbeat,body,100).is_ok());
        assert!(e.verify(&trust,&cert,Channel::Events,body,100).is_err());
        assert!(e.verify(&trust,&"b".repeat(64),Channel::Heartbeat,body,100).is_err());
        assert!(e.verify(&trust,&cert,Channel::Heartbeat,b"changed",100).is_err());
        assert!(e.verify(&trust,&cert,Channel::Heartbeat,body,161).is_err());
        assert!(e.verify(&trust,&cert,Channel::Heartbeat,body,94).is_err());
        assert!(e.verify(&PeerTrust{recipient:"n3",..trust},&cert,Channel::Heartbeat,body,100).is_err());
        let trust=PeerTrust{cluster:"c",sender:"n1",recipient:"n2",boot_id:"boot",epoch:2,public_key:&public,certificate_sha256:&cert};
        e.sequence=2;assert!(e.verify(&trust,&cert,Channel::Heartbeat,body,100).is_err());
    }
}

/// Sign with an enrolled Ed25519 seed supplied by protected local key storage.
/// No key material is returned or serialized.
pub fn sign_peer(envelope:&mut PeerEnvelope,seed:&[u8;32])->Res<()>{
    let key=ring::signature::Ed25519KeyPair::from_seed_unchecked(seed).map_err(|_|"Invalid peer signing key")?;
    envelope.signature=hex::encode(key.sign(&envelope.signing_bytes()?).as_ref());Ok(())
}
pub fn peer_public_key(seed:&[u8;32])->Res<[u8;32]>{
    use ring::signature::KeyPair;
    let key=ring::signature::Ed25519KeyPair::from_seed_unchecked(seed).map_err(|_|"Invalid peer signing key")?;
    key.public_key().as_ref().try_into().map_err(|_|"Invalid peer public key length".into())
}

#[cfg(unix)]
#[path="cluster_sender.rs"]
mod sender;
#[cfg(unix)]
pub use sender::{HeartbeatClient,SequenceStore};

/// One typed immutable outbox event. The signature binds its canonical
/// serialization, not the incidental outer HTTP JSON formatting.
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventRequest{
    pub envelope:PeerEnvelope,
    pub event:crate::cluster_offline::Event,
}

#[cfg(unix)]
#[path="cluster_shard_wire.rs"]
pub mod shard_wire;

/// Advisory managed-DB placement endorsement. No execution command or
/// caller-supplied certificate. The exact canonical vote bytes are signed.
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlacementVote{pub intent_id:String,pub plan_sha256:String}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(deny_unknown_fields)]
pub struct PlacementReview{
 pub intent_id:String,pub plan_sha256:String,pub majority:usize,pub endorsers:Vec<String>,
 pub majority_observed:bool,pub execution_authorized:bool,
}
impl PlacementReview{
 pub fn verify(&self,vote:&PlacementVote,sender:&str)->Res<()>{
    let distinct=self.endorsers.iter().collect::<std::collections::BTreeSet<_>>();
    if self.intent_id!=vote.intent_id||self.plan_sha256!=vote.plan_sha256||
       self.execution_authorized||self.majority<2||self.majority>4096||self.endorsers.len()>4096||
       distinct.len()!=self.endorsers.len()||!self.endorsers.iter().all(|n|peer_id(n))||
       !self.endorsers.iter().any(|n|n==sender)||self.majority_observed!=(self.endorsers.len()>=self.majority){
       return Err("Invalid advisory placement receipt".into());
    }Ok(())
 }
}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlacementEndorsementRequest{pub envelope:PeerEnvelope,pub vote:PlacementVote}
#[cfg(test)]
mod placement_wire_tests{
 use super::*;
 #[test]fn advisory_receipt_never_authorizes_execution(){
    let v=PlacementVote{intent_id:"00000000-0000-4000-8000-000000000001".into(),plan_sha256:"a".repeat(64)};
    let mut r=PlacementReview{intent_id:v.intent_id.clone(),plan_sha256:v.plan_sha256.clone(),majority:2,endorsers:vec!["n1".into()],majority_observed:false,execution_authorized:false};
    assert!(r.verify(&v,"n1").is_ok());r.execution_authorized=true;assert!(r.verify(&v,"n1").is_err());
    r.execution_authorized=false;r.endorsers.push("n1".into());r.majority_observed=true;assert!(r.verify(&v,"n1").is_err());
    r.endorsers[1]="n2".into();assert!(r.verify(&v,"n1").is_ok());assert!(r.verify(&v,"n3").is_err());
 }
}
