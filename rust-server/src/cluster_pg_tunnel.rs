//! Candidate HTTP/1.1 upgrade transport for native PostgreSQL replication.
//! NOT a generic CONNECT proxy; only a configured local TCP target. A
//! connection-bound TLS exporter prevents replay across TLS sessions even
//! during bootstrap, when synchronous PostgreSQL cannot be a dependency.
//! The caller MUST supply an independently authorized, fenced replication
//! grant and revoke it on epoch/role change. Not a production authority.
use super::{VerifiedPeer,TunnelBinding,Res};
use axum::{body::Body,extract::{State,Request},http::{header,StatusCode,Version},response::{IntoResponse,Response},routing::post,Router};
use multi_backup_core::cluster_transport::{Channel,PeerEnvelope,PeerTrust};
use std::{net::SocketAddr,sync::{Arc,atomic::{AtomicBool,Ordering}},time::{Duration,Instant,SystemTime,UNIX_EPOCH}};
use tokio::{io::{AsyncReadExt,AsyncWriteExt},net::TcpStream,sync::Semaphore};
pub const EXPORTER:&[u8]=b"EXPORTER-Multi-Backup-PG-Tunnel-v1";
const PROTOCOL:&str="mb-pg-v1";
const PATH:&str="/api/cluster/v1/database-tunnel";
const MAX_LIFETIME:u64=300;
fn now()->Res<u64>{Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs())}
#[derive(Clone)]
pub struct Grant{
 pub cluster:String,pub sender:String,pub recipient:String,pub boot_id:String,pub epoch:u64,
 pub public_key:[u8;32],pub cert_sha256:String,pub expires_at:u64,
 deadline:Instant,revoked:Arc<AtomicBool>,
}
impl Grant{
 pub fn new(cluster:String,sender:String,recipient:String,boot_id:String,epoch:u64,
    public_key:[u8;32],cert_sha256:String,expires_at:u64)->Res<Self>{
    let t=now()?;
    if expires_at<=t||expires_at>t.saturating_add(MAX_LIFETIME)||sender==recipient||epoch==0{
        return Err("Invalid short-lived replication grant".into());
    }
    Ok(Self{cluster,sender,recipient,boot_id,epoch,public_key,cert_sha256,expires_at,deadline:Instant::now()+Duration::from_secs(expires_at-t),revoked:Arc::new(AtomicBool::new(false))})
 }
 pub fn revoke(&self){self.revoked.store(true,Ordering::Release);}
 fn valid(&self)->bool{!self.revoked.load(Ordering::Acquire)&&Instant::now()<self.deadline&&now().is_ok_and(|t|t<self.expires_at)}
 fn verify(&self,e:&PeerEnvelope,cert:&str,binding:&[u8;32])->Res<()>{
    if !self.valid(){return Err("Replication grant expired or revoked".into());}
    let trust=PeerTrust{cluster:&self.cluster,sender:&self.sender,recipient:&self.recipient,
        boot_id:&self.boot_id,epoch:self.epoch,public_key:&self.public_key,certificate_sha256:&self.cert_sha256};
    e.verify(&trust,cert,Channel::DatabaseTunnel,binding,now()?)
 }
}
#[derive(Clone)]
struct TunnelState{grant:Grant,target:SocketAddr,limit:Arc<Semaphore>}
pub fn routes(grant:Grant,target:SocketAddr)->Res<Router>{
 if !target.ip().is_loopback()||target.port()==0{return Err("Tunnel requires fixed local PostgreSQL endpoint".into());}
 Ok(Router::new().route(PATH,post(upgrade)).with_state(TunnelState{grant,target,limit:Arc::new(Semaphore::new(2))}))
}
fn single<'a>(h:&'a axum::http::HeaderMap,name:&str)->Option<&'a str>{
 let mut i=h.get_all(name).iter();let v=i.next()?.to_str().ok()?;
 if i.next().is_some(){None}else{Some(v)}
}
async fn upgrade(State(state):State<TunnelState>,mut req:Request)->Response{
 let forbidden=||StatusCode::FORBIDDEN.into_response();
 if req.version()!=Version::HTTP_11||req.uri().query().is_some()||
    single(req.headers(),"connection").is_none_or(|v|!v.eq_ignore_ascii_case("upgrade"))||
    single(req.headers(),"upgrade").is_none_or(|v|!v.eq_ignore_ascii_case(PROTOCOL))||
    single(req.headers(),"content-length")!=Some("0")||req.headers().contains_key(header::TRANSFER_ENCODING){
    return forbidden();
 }
 let Some(VerifiedPeer(Some(cert)))=req.extensions().get::<VerifiedPeer>() else{return forbidden();};
 let Some(TunnelBinding(binding))=req.extensions().get::<TunnelBinding>() else{return forbidden();};
 let Some(raw)=single(req.headers(),"x-mb-peer-envelope") else{return forbidden();};
 if raw.len()>4096||raw.len()%2!=0{return forbidden();}
 let Ok(bytes)=hex::decode(raw) else{return forbidden();};
 let Ok(e)=serde_json::from_slice::<PeerEnvelope>(&bytes) else{return forbidden();};
 if state.grant.verify(&e,cert,binding).is_err(){return forbidden();}
 let Ok(permit)=state.limit.clone().try_acquire_owned() else{return StatusCode::SERVICE_UNAVAILABLE.into_response();};
 // No remote target, credentials or command accepted. PostgreSQL still
 // authenticates the native replication user and its own TLS session.
 let Ok(Ok(mut pg))=tokio::time::timeout(Duration::from_secs(5),TcpStream::connect(state.target)).await else{
    return StatusCode::SERVICE_UNAVAILABLE.into_response();
 };
 if !state.grant.valid(){return forbidden();}
 let on=hyper::upgrade::on(&mut req);
 tokio::spawn(async move{
    let _permit=permit;
    let Ok(Ok(upgraded))=tokio::time::timeout(Duration::from_secs(5),on).await else{return;};
    let mut peer=hyper_util::rt::TokioIo::new(upgraded);
    {
    let transfer=tokio::io::copy_bidirectional(&mut peer,&mut pg);
    tokio::pin!(transfer);
    let mut poll=tokio::time::interval(Duration::from_millis(250));
    loop{
        tokio::select!{
            _=&mut transfer=>break,
            _=poll.tick()=>if !state.grant.valid(){break;},
        }
    }
    }
    // Explicit bounded TLS close, including error/revocation paths.
    let _=tokio::time::timeout(Duration::from_secs(2),async{tokio::join!(peer.shutdown(),pg.shutdown())}).await;
 });
 Response::builder().status(StatusCode::SWITCHING_PROTOCOLS)
    .header(header::CONNECTION,"upgrade").header(header::UPGRADE,PROTOCOL)
    .body(Body::empty()).unwrap()
}
#[cfg(unix)]
pub mod client{
 use super::*;
 use multi_backup_core::cluster_transport::{Endpoint,SequenceStore};
 use rustls::{ClientConfig,RootCertStore,pki_types::{CertificateDer,PrivateKeyDer,ServerName}};
 use tokio_rustls::{TlsConnector,client::TlsStream};
 pub struct Client{url:url::Url,recipient:String,tls:Arc<ClientConfig>,server_pin:String}
 impl Client{
    pub fn new(endpoint:&Endpoint,recipient:String,roots:Vec<CertificateDer<'static>>,chain:Vec<CertificateDer<'static>>,
        key:PrivateKeyDer<'static>,server_pin:String)->Res<Self>{
        if roots.is_empty()||roots.len()>16||chain.is_empty()||chain.len()>8||
           server_pin.len()!=64||!server_pin.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f')){
            return Err("Explicit peer CA, identity and server pin required".into());
        }
        let url=endpoint.url(Channel::DatabaseTunnel)?;
        let mut store=RootCertStore::empty();for r in roots{store.add(r)?;}
        let mut tls=ClientConfig::builder_with_provider(Arc::new(rustls::crypto::aws_lc_rs::default_provider()))
            .with_protocol_versions(&[&rustls::version::TLS13])?.with_root_certificates(store)
            .with_client_auth_cert(chain,key)?;
        tls.alpn_protocols=vec![b"http/1.1".to_vec()];
        tls.resumption=rustls::client::Resumption::disabled();
        Ok(Self{url,recipient,tls:Arc::new(tls),server_pin})
    }
    pub async fn connect(&self,counter:&mut SequenceStore,boot:&str,seed:&[u8;32])->Res<TlsStream<TcpStream>>{
        let host=self.url.host_str().ok_or("Missing tunnel host")?.trim_start_matches('[').trim_end_matches(']');
        let port=self.url.port_or_known_default().ok_or("Missing tunnel port")?;
        let name=ServerName::try_from(host.to_owned())?;
        let tcp=tokio::time::timeout(Duration::from_secs(10),TcpStream::connect((host,port))).await??;
        let mut tls=tokio::time::timeout(Duration::from_secs(10),TlsConnector::from(self.tls.clone()).connect(name,tcp)).await??;
        use sha2::{Digest,Sha256};
        let conn=tls.get_ref().1;
        let leaf=conn.peer_certificates().and_then(|c|c.first()).ok_or("Missing server leaf")?;
        if hex::encode(Sha256::digest(leaf.as_ref()))!=self.server_pin{return Err("Tunnel server certificate pin mismatch".into());}
        let binding=conn.export_keying_material([0u8;32],EXPORTER,None)?;
        let envelope=counter.tunnel(&self.recipient,boot,now()?,seed,&binding)?;
        let encoded=hex::encode(serde_json::to_vec(&envelope)?);
        if encoded.len()>4096{return Err("Tunnel envelope too large".into());}
        let authority=match self.url.port(){Some(p)=>format!("{}:{p}",self.url.host_str().unwrap()),None=>self.url.host_str().unwrap().into()};
        let request=format!("POST {PATH} HTTP/1.1\r\nHost: {authority}\r\nConnection: Upgrade\r\nUpgrade: {PROTOCOL}\r\nContent-Length: 0\r\nX-MB-Peer-Envelope: {encoded}\r\n\r\n");
        tokio::time::timeout(Duration::from_secs(10),async{
            tls.write_all(request.as_bytes()).await?;tls.flush().await?;
            // Read no bytes beyond header boundary (native PG bytes follow).
            let mut raw=Vec::new();
            while !raw.ends_with(b"\r\n\r\n"){
                if raw.len()>=4096{return Err::<(),Box<dyn std::error::Error+Send+Sync>>("Oversized tunnel response".into());}
                raw.push(tls.read_u8().await?);
            }
            let text=std::str::from_utf8(&raw)?;
            let mut lines=text.split("\r\n");let status=lines.next().unwrap_or("");
            if !status.starts_with("HTTP/1.1 101 "){return Err("Tunnel upgrade rejected".into());}
            let mut conn=false;let mut upgrade=false;
            for l in lines.filter(|x|!x.is_empty()){
                let (k,v)=l.split_once(':').ok_or("Malformed upgrade response")?;
                if k.eq_ignore_ascii_case("connection"){if conn||!v.trim().eq_ignore_ascii_case("upgrade"){return Err("Invalid upgrade connection".into());}conn=true;}
                if k.eq_ignore_ascii_case("upgrade"){if upgrade||!v.trim().eq_ignore_ascii_case(PROTOCOL){return Err("Invalid upgrade protocol".into());}upgrade=true;}
                if k.eq_ignore_ascii_case("transfer-encoding")||k.eq_ignore_ascii_case("content-length"){return Err("Unexpected upgrade body".into());}
            }
            if !conn||!upgrade{return Err("Missing upgrade confirmation".into());}Ok(())
        }).await??;
        Ok(tls)
    }
 }
}
#[cfg(test)]
mod tests{
 use super::*;
 use multi_backup_core::cluster_transport::{sign_peer,peer_public_key};
 use sha2::{Digest,Sha256};
 #[test]fn grant_binds_connection_epoch_and_revocation(){
    let seed=[9;32];let cert="a".repeat(64);let time=now().unwrap();
    let grant=Grant::new("c1".into(),"n1".into(),"n2".into(),"boot1".into(),1,peer_public_key(&seed).unwrap(),cert.clone(),time+60).unwrap();
    let binding=[3;32];
    let mut e=PeerEnvelope{cluster:"c1".into(),sender:"n1".into(),recipient:"n2".into(),boot_id:"boot1".into(),epoch:1,
        channel:Channel::DatabaseTunnel,sequence:1,issued_at:time,body_sha256:hex::encode(Sha256::digest(binding)),signature:String::new()};
    sign_peer(&mut e,&seed).unwrap();
    assert!(grant.verify(&e,&cert,&binding).is_ok());
    assert!(grant.verify(&e,&cert,&[4;32]).is_err());
    assert!(grant.verify(&e,&"b".repeat(64),&binding).is_err());
    assert!(routes(grant.clone(),"10.0.0.1:5432".parse().unwrap()).is_err());
    grant.revoke();assert!(grant.verify(&e,&cert,&binding).is_err());
 }
}
