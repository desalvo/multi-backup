//! Authenticated immutable topology snapshots for the clustered Vault.
//! This is local persistence, not consensus: the caller supplies the trusted
//! committed epoch and key from its independent authenticated control plane.
//! Staging a snapshot never activates it, and readers never discover the epoch
//! by enumerating potentially replayed files.
use crate::cluster_vault::{Enrollment, Node};
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use std::{fs::{self, File}, io::{Read, Write}, path::{Path, PathBuf}};
use tempfile::NamedTempFile;

type Res<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;
type Auth = Hmac<Sha256>;
const MAX_BYTES: usize = 8 * 1024 * 1024;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Topology {
    pub version: u8,
    pub cluster_id: String,
    pub epoch: u64,
    pub nodes: Vec<Node>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SignedTopology {
    topology: Topology,
    mac: String,
}
fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 128 &&
        id.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)) &&
        id != "." && id != ".."
}
fn validate(t: &Topology) -> Res<Enrollment> {
    if t.version != 1 || !valid_id(&t.cluster_id) || t.epoch == 0 {
        return Err("Invalid topology identity or epoch".into());
    }
    Enrollment::new(&t.nodes)
}
fn mac(t: &Topology, key: &[u8;32]) -> Res<Auth> {
    let payload = serde_json::to_vec(t)?;
    if payload.len() > MAX_BYTES { return Err("Topology exceeds size limit".into()); }
    let mut m = <Auth as Mac>::new_from_slice(key).map_err(|_| "Invalid topology key")?;
    m.update(b"multi-backup/vault/topology/v1\0");
    m.update(&payload);
    Ok(m)
}
fn path(root:&Path, epoch:u64)->PathBuf {
    root.join(format!("topology-{epoch:020}.json"))
}
fn trusted_root(root:&Path)->Res<()> {
    // Requires caller-owned private directory; this local check does not
    // establish ownership, protect against an attacker with directory write
    // access, or substitute for platform ACL enforcement.
    let m=fs::symlink_metadata(root)?;
    if !m.is_dir() || m.file_type().is_symlink() {
        return Err("Topology root must be a pre-existing non-symlink directory".into());
    }
    Ok(())
}
/// Stage a new immutable snapshot. The independently trusted controller must
/// commit the epoch only after durable replication and any needed reshard.
/// No automatic promotion, overwrite, deletion or fallback to stale state.
pub fn stage(root:&Path, expected_cluster:&str, previous_epoch:u64,
             t:&Topology, key:&[u8;32])->Res<()>{
    trusted_root(root)?;
    validate(t)?;
    if t.cluster_id!=expected_cluster || t.epoch!=previous_epoch.checked_add(1).ok_or("Epoch overflow")? {
        return Err("Topology must be the next epoch for the expected cluster".into());
    }
    if previous_epoch!=0 {
        load(root,expected_cluster,previous_epoch,key)?;
    }
    let s=SignedTopology{topology:t.clone(),mac:hex::encode(mac(t,key)?.finalize().into_bytes())};
    let encoded=serde_json::to_vec(&s)?;
    if encoded.len()>MAX_BYTES { return Err("Signed topology exceeds size limit".into()); }
    let mut tmp=NamedTempFile::new_in(root)?;
    tmp.write_all(&encoded)?;
    tmp.as_file().sync_all()?;
    let committed=tmp.persist_noclobber(path(root,t.epoch))?;
    committed.sync_all()?;
    #[cfg(unix)]
    File::open(root)?.sync_all()?;
    Ok(())
}
/// Verify an explicitly named committed generation using a trusted epoch
/// and cluster identity. Do not select the newest file from disk.
pub fn load(root:&Path,expected_cluster:&str,expected_epoch:u64,
            key:&[u8;32])->Res<(Topology,Enrollment)>{
    trusted_root(root)?;
    if expected_epoch==0||!valid_id(expected_cluster){return Err("Invalid trusted topology context".into());}
    let p=path(root,expected_epoch);
    let meta=fs::symlink_metadata(&p)?;
    if !meta.is_file() || meta.file_type().is_symlink() || meta.len()>MAX_BYTES as u64 {
        return Err("Invalid topology snapshot file".into());
    }
    let f=File::open(&p)?;
    let mut bytes=Vec::new();
    f.take((MAX_BYTES+1) as u64).read_to_end(&mut bytes)?;
    if bytes.len()>MAX_BYTES {return Err("Oversized topology snapshot".into());}
    let s:SignedTopology=serde_json::from_slice(&bytes)?;
    let tag=hex::decode(&s.mac)?;
    mac(&s.topology,key)?.verify_slice(&tag).map_err(|_|"Unauthenticated topology")?;
    if s.topology.cluster_id!=expected_cluster||s.topology.epoch!=expected_epoch{
        return Err("Wrong cluster or stale topology epoch".into());
    }
    let e=validate(&s.topology)?;
    Ok((s.topology,e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cluster_vault::{ClusterOffer,FailureDomain,Profile};
    fn node(i:usize,site:&str,mode:FailureDomain)->Node {
        Node{node_id:format!("n{i}"),hostname:format!("n{i}.{site}"),site:site.into(),
            local_vault_ids:vec![],clustered:Some(ClusterOffer{failure_domain:mode,storage_ids:vec![format!("d{i}")]})}
    }
    fn topology()->Topology{
        Topology{version:1,cluster_id:"lab-cluster".into(),epoch:1,nodes:vec![
            node(0,"a.example",FailureDomain::Site),node(1,"a.example",FailureDomain::Site),
            node(2,"b.example",FailureDomain::Server),node(3,"b.example",FailureDomain::Server)]}
    }
    #[test] fn immutable_generations_and_explicit_activation() {
        let d=tempfile::tempdir().unwrap();let key=[17;32];
        let first=topology();
        stage(d.path(),"lab-cluster",0,&first,&key).unwrap();
        assert!(stage(d.path(),"lab-cluster",0,&first,&key).is_err());
        let mut next=first.clone();next.epoch=2;
        next.nodes[1].clustered=None;
        stage(d.path(),"lab-cluster",1,&next,&key).unwrap();
        // Staging is not activation: the old trusted epoch remains readable.
        let (old,e)=load(d.path(),"lab-cluster",1,&key).unwrap();
        assert!(old.nodes[1].clustered.is_some());
        assert_eq!(e.profiles(&["d0".into(),"d1".into(),"d2".into(),"d3".into()]).unwrap(),vec![Profile{k:2,m:1}]);
        let (new,e)=load(d.path(),"lab-cluster",2,&key).unwrap();
        assert!(new.nodes[1].clustered.is_none());
        assert!(e.eligible(&["d1".into()]).is_err());
        assert!(load(d.path(),"lab-cluster",3,&key).is_err());
        assert!(load(d.path(),"other",1,&key).is_err());
        assert!(load(d.path(),"lab-cluster",1,&[18;32]).is_err());
        fs::copy(path(d.path(),1),path(d.path(),2)).unwrap();
        assert!(load(d.path(),"lab-cluster",2,&key).is_err());
    }
    #[test] fn conflict_and_tamper_are_rejected() {
        let d=tempfile::tempdir().unwrap();let key=[29;32];let first=topology();
        stage(d.path(),"lab-cluster",0,&first,&key).unwrap();
        let mut next=first.clone();next.epoch=2;
        next.nodes[1].clustered.as_mut().unwrap().failure_domain=FailureDomain::Server;
        assert!(stage(d.path(),"lab-cluster",1,&next,&key).is_err());
        assert!(!path(d.path(),2).exists());
        let f=path(d.path(),1);
        let bytes=fs::read_to_string(&f).unwrap().replace("n0.a.example","n9.a.example");
        fs::write(&f,bytes).unwrap();
        assert!(load(d.path(),"lab-cluster",1,&key).is_err());
    }
}
