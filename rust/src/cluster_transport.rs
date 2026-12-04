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
#[derive(Clone,Copy,Debug,Serialize,Deserialize)]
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
