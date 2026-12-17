//! Shared wire contract for native agents. Two independent factors:
//! a high-entropy per-agent bearer token and an approved Ed25519 device key.
//! Every request is bound to method/path/body checksum/metadata, sequence and
//! timestamp. Server persists the last accepted sequence across restarts.
//! TLS 1.2+/trusted certificate validation is mandatory at transport layer.
use base64::{engine::general_purpose::STANDARD as B64,Engine as _};
use ring::signature::{Ed25519KeyPair,KeyPair,UnparsedPublicKey,ED25519};
use rand::{rngs::OsRng,RngCore};
use serde::{Serialize,Deserialize};
use sha2::{Digest,Sha256};
use std::time::{SystemTime,UNIX_EPOCH};

pub mod copy;

pub const CLOCK_SKEW_SECONDS:i64=300;
pub const MAX_AGENT_ID:usize=96;
pub const MAX_METADATA_BYTES:usize=16*1024;
/// Signed poll capability. Older clients cannot echo a specific lease.
pub const LEASE_POLL: &[u8] = b"multi-backup-agent-lease-us-v1";

/// Delivered over authenticated HTTPS only after database commit. The metadata
/// hash binds the original signed bytes including the profile and pull lease.
#[derive(Debug, Clone, Serialize, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct UploadReceipt {
    schema: u32,
    accepted: bool,
    agent_id: String,
    sequence: u64,
    pub backup_id: String,
    pub encrypted_bytes: u64,
    ciphertext_sha256: String,
    metadata_sha256: String,
}

impl UploadReceipt {
    pub fn committed(proof: &AgentProof, backup_id: &str, encrypted_bytes: u64) -> Self {
        Self {
            schema: 1,
            accepted: true,
            agent_id: proof.agent_id.clone(),
            sequence: proof.sequence,
            backup_id: backup_id.into(),
            encrypted_bytes,
            ciphertext_sha256: proof.body_sha256.clone(),
            metadata_sha256: proof.metadata_sha256.clone(),
        }
    }
}

#[derive(Debug,Clone,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AgentProof{
    pub agent_id:String,
    pub user:String,
    pub sequence:u64,
    pub unix_seconds:i64,
    pub body_sha256:String,
    pub metadata_sha256:String,
    pub signature:String,
}
pub fn now()->i64{SystemTime::now().duration_since(UNIX_EPOCH)
    .map(|d|d.as_secs() as i64).unwrap_or(0)}
pub fn hex_sha(payload:&[u8])->String{hex::encode(Sha256::digest(payload))}
pub fn token_sha(token:&str)->String{hex_sha(token.as_bytes())}
pub fn device_keypair()->([u8;32],String){
    let mut seed=[0u8;32];
    OsRng.fill_bytes(&mut seed);
    // Persist the same RFC 8032 32-byte seed as earlier releases.
    let sk=Ed25519KeyPair::from_seed_unchecked(&seed).expect("fixed length Ed25519 seed");
    (seed,B64.encode(sk.public_key().as_ref()))
}
pub fn valid_id(value:&str)->bool{
    !value.is_empty()&&value.len()<=MAX_AGENT_ID&&
    value.bytes().all(|v|v.is_ascii_alphanumeric()||b"._-".contains(&v))
}
pub fn valid_user(value:&str)->bool{
    !value.is_empty()&&value.len()<=254&&
    value.bytes().all(|v|v.is_ascii_alphanumeric()||b"@._-+".contains(&v))
}
fn canonical(method:&str,path:&str,proof:&AgentProof)->Result<String,String>{
    if !valid_id(&proof.agent_id)||!valid_user(&proof.user)||
        proof.sequence==0||proof.unix_seconds<=0||
        !(method=="GET"||method=="POST")||
        !path.starts_with("/api/agents/")||path.len()>512||
        path.bytes().any(|b|b<=32||b>=127)||
        proof.body_sha256.len()!=64||proof.metadata_sha256.len()!=64||
        !proof.body_sha256.bytes().all(|b|b.is_ascii_hexdigit())||
        !proof.metadata_sha256.bytes().all(|b|b.is_ascii_hexdigit()){
        return Err("Invalid signed agent envelope".into());
    }
    Ok(format!("multi-backup-agent-v1\n{method}\n{path}\n{}\n{}\n{}\n{}\n{}\n{}",
        proof.agent_id,proof.user,proof.sequence,proof.unix_seconds,
        proof.body_sha256,proof.metadata_sha256))
}
pub fn sign(private:&[u8;32],method:&str,path:&str,id:&str,user:&str,
            sequence:u64,unix_seconds:i64,body_sha:&str,metadata:&[u8])
    ->Result<AgentProof,String>{
    if metadata.len()>MAX_METADATA_BYTES{return Err("Too much agent metadata".into());}
    let mut proof=AgentProof{
        agent_id:id.into(),user:user.into(),sequence,unix_seconds,
        body_sha256:body_sha.into(),metadata_sha256:hex_sha(metadata),
        signature:String::new(),
    };
    let text=canonical(method,path,&proof)?;
    let key=Ed25519KeyPair::from_seed_unchecked(private).map_err(|_|"Invalid device private key")?;
    proof.signature=B64.encode(key.sign(text.as_bytes()).as_ref());
    Ok(proof)
}
pub fn verify(public:&str,proof:&AgentProof,method:&str,path:&str,
              metadata:&[u8],last_sequence:u64,time:i64)
    ->Result<(),String>{
    if proof.sequence<=last_sequence || proof.unix_seconds.saturating_sub(time).unsigned_abs()>CLOCK_SKEW_SECONDS as u64{
        return Err("Expired or replayed agent request".into());
    }
    if metadata.len()>MAX_METADATA_BYTES||proof.metadata_sha256!=hex_sha(metadata){
        return Err("Agent metadata authentication failed".into());
    }
    let keybytes=B64.decode(public).map_err(|_|"Malformed agent public key")?;
    let array:[u8;32]=keybytes.as_slice().try_into().map_err(|_|"Invalid device key length")?;
    let sig=B64.decode(&proof.signature).map_err(|_|"Malformed device signature")?;
    let signature:[u8;64]=sig.as_slice().try_into().map_err(|_|"Invalid device signature")?;
    let payload=canonical(method,path,proof)?;
    UnparsedPublicKey::new(&ED25519,array).verify(payload.as_bytes(),&signature)
        .map_err(|_|"Device signature rejected".into())
}
pub fn valid_tls_endpoint(value:&str)->bool{
    let Ok(url)=url::Url::parse(value) else {return false};
    url.scheme()=="https"&&url.username().is_empty()&&url.password().is_none()&&
    url.host_str().is_some()&&url.fragment().is_none()&&url.query().is_none()&&
    url.path()=="/"
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn approve_id_and_reject_replay_or_tamper(){
        let (private,public)=device_keypair();
        let now=now();
        let metadata=b"volume=user.a;backup=abc";
        let signed=sign(&private,"POST","/api/agents/upload","worker1","alice",1,
            now,&hex_sha(b"ciphertext"),metadata).unwrap();
        verify(&public,&signed,"POST","/api/agents/upload",metadata,0,now).unwrap();
        assert!(verify(&public,&signed,"POST","/api/agents/upload",metadata,1,now).is_err());
        assert!(verify(&public,&signed,"POST","/api/agents/upload",b"other",0,now).is_err());
        assert!(verify(&public,&signed,"GET","/api/agents/upload",metadata,0,now).is_err());
        assert!(verify(&public,&signed,"POST","/api/agents/upload",metadata,0,now+301).is_err());
        let (_other,wrong)=device_keypair();
        assert!(verify(&wrong,&signed,"POST","/api/agents/upload",metadata,0,now).is_err());
    }
    #[test]fn persisted_seed_and_rfc8032_wire_compatibility(){
        // Public RFC 8032 section 7.1 test vector (not an operational credential).
        let seed=hex::decode(concat!("9d61b19deffd5a60ba844af492ec2cc4","4449c5697b326919703bac031cae7f60")).unwrap();
        let key=Ed25519KeyPair::from_seed_unchecked(&seed).unwrap();
        assert_eq!(hex::encode(key.public_key().as_ref()),
            concat!("d75a980182b10ab7d54bfed3c964073a","0ee172f3daa62325af021a68f707511a"));
        let signature=key.sign(b"");
        assert_eq!(hex::encode(signature.as_ref()),concat!(
            "e5564300c360ac729086e2cc806e828a","84877f1eb8e5d974d873e06522490155",
            "5fb8821590a33bacc61e39701cf9b46b","d25bf5f0595bbe24655141438e7a100b"));
        UnparsedPublicKey::new(&ED25519,key.public_key().as_ref()).verify(b"",signature.as_ref()).unwrap();
        assert!(UnparsedPublicKey::new(&ED25519,key.public_key().as_ref()).verify(b"x",signature.as_ref()).is_err());
    }
    #[test]fn deny_weak_endpoint_or_identity(){
        assert!(!valid_tls_endpoint("http://backup.example/"));
        assert!(!valid_tls_endpoint("https://user:password@backup.example/"));
        assert!(valid_tls_endpoint("https://backup.example/"));
        assert!(!valid_id("../foo"));
    }
}
