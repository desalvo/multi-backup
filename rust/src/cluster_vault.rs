//! Cluster vault ciphertext stripe primitive; no storage or network authority.
//! The caller MUST resolve nodes from an authenticated registry, hold a fenced
//! metadata lease, and provide an independently trusted manifest key/epoch.
//! Never reuse a stripe ID within the same vault generation.
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use rusty_erasure::{coder, compat::reed_solomon_erasure_matrix};
use std::collections::BTreeSet;

type Res<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;
type Auth = Hmac<Sha256>;
const MAX_SHARD: usize = 32 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FailureDomain { Server, Site }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile { pub k: usize, pub m: usize, pub failure_domain: FailureDomain }
impl Profile {
    pub fn validate(self) -> Res<()> {
        if !(2..=8).contains(&self.k) || !(1..=4).contains(&self.m) {
            return Err("Unsupported cluster EC profile; use k=2..8 and m=1..4".into());
        }
        Ok(())
    }
    pub fn total(self) -> Res<usize> { self.validate()?; Ok(self.k+self.m) }
}

/// All valid profiles for the currently eligible independently enrolled domains.
/// UI may sort by data efficiency or protection; no silent degradation.
pub fn available_profiles(domains: usize, failure_domain: FailureDomain) -> Vec<Profile> {
    (2..=8).flat_map(|k| (1..=4).map(move |m| Profile{k,m,failure_domain}))
        .filter(|p| p.k+p.m<=domains).collect()
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Target {
    pub storage_id: String,
    /// Canonical enrolled hostname, not a DNS lookup or user-provided alias.
    pub hostname: String,
    /// Explicit enrolled DNS domain; never infer public suffixes.
    pub site: String,
}

fn id(s: &str) -> bool {
    !s.is_empty() && s.len() <= 128 &&
        s.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}
fn dns(s: &str) -> bool {
    !s.is_empty() && s.len() <= 253 && s.split('.').all(|label|
        !label.is_empty() && label.len() <= 63 &&
        label.as_bytes()[0].is_ascii_alphanumeric() &&
        label.as_bytes()[label.len()-1].is_ascii_alphanumeric() &&
        label.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'))
}
impl Target {
    fn validate(&self) -> Res<()> {
        if !id(&self.storage_id) || !dns(&self.hostname) || !dns(&self.site) ||
            !self.hostname.contains('.') ||
            !self.hostname.strip_suffix(&self.site).is_some_and(|s| s.ends_with('.')) {
            return Err("Invalid enrolled storage identity, canonical hostname or site domain".into());
        }
        Ok(())
    }
    fn domain(&self, policy: FailureDomain) -> &str {
        match policy { FailureDomain::Server => &self.hostname, FailureDomain::Site => &self.site }
    }
}

fn digest(b: &[u8]) -> String { hex::encode(Sha256::digest(b)) }

/// Deterministic stripe-local placement, one shard per enrolled failure domain.
/// Pass only healthy, write-authorized eligible targets. Never use this as a lease.
pub fn place(profile: Profile, vault: &str, stripe: &str, eligible: &[Target]) -> Res<Vec<Target>> {
    let n=profile.total()?;
    if !id(vault) || !id(stripe) || eligible.len()>4096 { return Err("Invalid placement context".into()); }
    let mut ids=BTreeSet::new();
    let mut ranked=Vec::new();
    for t in eligible {
        t.validate()?;
        if !ids.insert(t.storage_id.as_str()) { return Err("Duplicate storage identity".into()); }
        let score=digest(format!("multi-backup/ec-placement/v1/{vault}/{stripe}/{}",t.storage_id).as_bytes());
        ranked.push((score,t));
    }
    ranked.sort_by(|a,b| a.0.cmp(&b.0).then_with(|| a.1.storage_id.cmp(&b.1.storage_id)));
    let mut domains=BTreeSet::new();
    let mut hosts=BTreeSet::new();
    let mut out=Vec::new();
    for (_,t) in ranked {
        if domains.contains(t.domain(profile.failure_domain)) || hosts.contains(t.hostname.as_str()) { continue; }
        domains.insert(t.domain(profile.failure_domain));
        hosts.insert(t.hostname.as_str());
        out.push(t.clone());
        if out.len()==n { return Ok(out); }
    }
    Err("Insufficient independent failure domains for full stripe placement".into())
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shard { pub target: Target, pub length: usize, pub sha256: String }
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub version: u8,
    pub vault: String,
    pub stripe: String,
    pub epoch: u64,
    pub profile: Profile,
    pub shard_size: usize,
    pub shards: Vec<Shard>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SignedManifest { pub manifest: Manifest, pub mac: String }

fn authenticate(m: &Manifest, key: &[u8;32]) -> Res<Auth> {
    let mut mac=<Auth as Mac>::new_from_slice(key).map_err(|_| "Invalid HMAC key")?;
    mac.update(b"multi-backup/cluster-vault/manifest/v1\0");
    mac.update(&serde_json::to_vec(m)?);
    Ok(mac)
}
fn validate(m: &Manifest) -> Res<()> {
    let n=m.profile.total()?;
    if m.version!=1 || !id(&m.vault) || !id(&m.stripe) || m.epoch==0 ||
       m.shard_size==0 || m.shard_size>MAX_SHARD || m.shards.len()!=n {
        return Err("Invalid cluster vault manifest shape".into());
    }
    let mut ids=BTreeSet::new(); let mut domains=BTreeSet::new(); let mut hosts=BTreeSet::new();
    for (i,s) in m.shards.iter().enumerate() {
        s.target.validate()?;
        if !ids.insert(&s.target.storage_id) || !domains.insert(s.target.domain(m.profile.failure_domain)) ||
           !hosts.insert(&s.target.hostname) || s.length==0 || s.length>m.shard_size ||
           (i>=m.profile.k && s.length!=m.shard_size) ||
           s.sha256.len()!=64 || !s.sha256.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) {
            return Err("Invalid shard identity, domain, length or digest".into());
        }
    }
    Ok(())
}
/// Encode exactly k independently encrypted nonempty ciphertext chunks.
/// For the final partial stripe callers must encrypt a dedicated padding chunk;
/// padding identity/length belongs in the authenticated higher-level catalog.
pub fn encode(profile: Profile, vault: &str, stripe: &str, epoch: u64,
              eligible: &[Target], ciphertext: &[Vec<u8>], key: &[u8;32])
              -> Res<(SignedManifest,Vec<Vec<u8>>)> {
    let n=profile.total()?;
    if ciphertext.len()!=profile.k || ciphertext.iter().any(|b| b.is_empty() || b.len()>MAX_SHARD) {
        return Err("Expected exactly k bounded ciphertext chunks".into());
    }
    let targets=place(profile,vault,stripe,eligible)?;
    let size=ciphertext.iter().map(Vec::len).max().ok_or("Missing chunks")?;
    let mut all:Vec<Vec<u8>>=ciphertext.iter().map(|b| {let mut b=b.clone(); b.resize(size,0); b}).collect();
    all.resize_with(n,||vec![0;size]);
    let engine=coder(reed_solomon_erasure_matrix(profile.k,profile.m)?)?;
    let (data,parity)=all.split_at_mut(profile.k);
    let inputs:Vec<&[u8]>=data.iter().map(Vec::as_slice).collect();
    let mut outputs:Vec<&mut [u8]>=parity.iter_mut().map(Vec::as_mut_slice).collect();
    engine.encode(&inputs,&mut outputs)?;
    let shards=targets.into_iter().zip(&all).enumerate().map(|(i,(target,b))| Shard {
        target,length:if i<profile.k {ciphertext[i].len()} else {size},sha256:digest(b)
    }).collect();
    let manifest=Manifest{version:1,vault:vault.into(),stripe:stripe.into(),epoch,profile,shard_size:size,shards};
    validate(&manifest)?;
    let mac=hex::encode(authenticate(&manifest,key)?.finalize().into_bytes());
    Ok((SignedManifest{manifest,mac},all))
}
/// Return verified padded ciphertext shards, never plaintext. The expected
/// generation must come from trusted monotonic catalog state, not the disk.
/// Caller authenticates transport/target identity and indexes inputs accordingly.
pub fn recover(signed: &SignedManifest, expected_vault: &str, expected_stripe: &str,
               expected_epoch: u64, supplied: &[Option<Vec<u8>>], key: &[u8;32]) -> Res<Vec<Vec<u8>>> {
    let m=&signed.manifest;
    validate(m)?;
    let tag=hex::decode(&signed.mac)?;
    authenticate(m,key)?.verify_slice(&tag).map_err(|_|"Unauthenticated manifest")?;
    if m.vault!=expected_vault || m.stripe!=expected_stripe || m.epoch!=expected_epoch ||
        supplied.len()!=m.shards.len() { return Err("Wrong vault, stripe, generation or shard count".into()); }
    let mut all:Vec<Option<Vec<u8>>>=supplied.iter().zip(&m.shards).map(|(v,s)|
        v.as_ref().filter(|b| b.len()==m.shard_size && digest(b)==s.sha256).cloned()).collect();
    let missing:Vec<usize>=all.iter().enumerate().filter_map(|(i,b)|b.is_none().then_some(i)).collect();
    if missing.len()>m.profile.m { return Err("Fewer than k authenticated shards; recovery denied".into()); }
    if !missing.is_empty() {
        let engine=coder(reed_solomon_erasure_matrix(m.profile.k,m.profile.m)?)?;
        let mut rebuilt=vec![vec![0;m.shard_size];missing.len()];
        {
            let inputs:Vec<Option<&[u8]>>=all.iter().map(|b|b.as_deref()).collect();
            let mut outputs:Vec<&mut [u8]>=rebuilt.iter_mut().map(Vec::as_mut_slice).collect();
            engine.recover(&inputs,&missing,&mut outputs)?;
        }
        for (i,b) in missing.into_iter().zip(rebuilt) { all[i]=Some(b); }
    }
    all.into_iter().zip(&m.shards).map(|(b,s)| {
        let b=b.ok_or("Missing shard after recovery")?;
        if digest(&b)!=s.sha256 {return Err("Reconstructed shard digest mismatch".into());}
        Ok(b)
    }).collect()
}

/// Bounded re-encoding batch: caller supplies the trusted catalog ordering,
/// expected old stripe IDs and new IDs. No disk writes, catalog commit or GC.
/// Partial final stripes must be handled by the higher-level padding policy.
pub struct OldStripe<'a> {
    pub expected_id: &'a str,
    pub manifest: &'a SignedManifest,
    pub shards: &'a [Option<Vec<u8>>],
}
pub struct ReencodedBatch {
    pub stripes: Vec<(SignedManifest,Vec<Vec<u8>>)>,
    /// (old stripe ID, old data slot, new stripe ID, new data slot).
    pub mapping: Vec<(String,usize,String,usize)>,
}
pub fn reencode_batch(vault:&str,old_epoch:u64,new_epoch:u64,
                      old:&[OldStripe<'_>],new_profile:Profile,
                      new_ids:&[String],eligible:&[Target],key:&[u8;32])->Res<ReencodedBatch>{
    new_profile.validate()?;
    if old_epoch==0 || new_epoch<=old_epoch || old.is_empty() || old.len()>8 {
        return Err("Require a bounded batch and strictly newer generation".into());
    }
    let mut budget=0usize;
    let mut seen=BTreeSet::new();
    let mut data=Vec::new();
    let mut origins=Vec::new();
    for stripe in old{
        if !seen.insert(stripe.expected_id){return Err("Duplicate source stripe".into());}
        let m=&stripe.manifest.manifest;
        validate(m)?;
        budget=budget.checked_add(m.shard_size.checked_mul(m.shards.len()).ok_or("Batch overflow")?)
            .ok_or("Batch overflow")?;
        if budget>64*1024*1024 {return Err("Reshard source batch exceeds 64 MiB".into());}
        let recovered=recover(stripe.manifest,vault,stripe.expected_id,old_epoch,stripe.shards,key)?;
        for (i,mut bytes) in recovered.into_iter().take(m.profile.k).enumerate(){
            bytes.truncate(m.shards[i].length);
            origins.push((stripe.expected_id.to_string(),i));
            data.push(bytes);
        }
    }
    if data.len()%new_profile.k!=0 || new_ids.len()!=data.len()/new_profile.k{
        return Err("Reshard batch needs exact grouping and new stripe IDs".into());
    }
    let mut mapping=Vec::new();let mut stripes=Vec::new();let mut output_bytes=0usize;
    for (i,chunk) in data.chunks(new_profile.k).enumerate(){
        let new_id=&new_ids[i];
        if !seen.insert(new_id.as_str()){return Err("New stripe IDs must be unique and disjoint".into());}
        let size=chunk.iter().map(Vec::len).max().ok_or("Empty reshard stripe")?;
        output_bytes=output_bytes.checked_add(size.checked_mul(new_profile.total()?).ok_or("Batch overflow")?)
            .ok_or("Batch overflow")?;
        if output_bytes>64*1024*1024{return Err("Reshard output batch exceeds 64 MiB".into());}
        let (manifest,shards)=encode(new_profile,vault,new_id,new_epoch,eligible,chunk,key)?;
        let intact:Vec<_>=shards.iter().cloned().map(Some).collect();
        let checked=recover(&manifest,vault,new_id,new_epoch,&intact,key)?;
        for (j,original) in chunk.iter().enumerate(){
            if checked[j].get(..original.len())!=Some(original.as_slice()){
                return Err("Reencoded ciphertext mismatch".into());
            }
            let (origin,slot)=&origins[i*new_profile.k+j];
            mapping.push((origin.clone(),*slot,new_id.clone(),j));
        }
        stripes.push((manifest,shards));
    }
    Ok(ReencodedBatch{stripes,mapping})
}

#[cfg(test)]
mod tests {
    use super::*;
    fn targets()->Vec<Target> {(0..12).map(|i|Target{storage_id:format!("disk-{i}"),
        hostname:format!("node-{i}.site-{i}.example"),site:format!("site-{i}.example")}).collect()}
    #[test] fn all_profiles_and_erasure_patterns() {
        for k in 2..=8 { for m in 1..=4 {
            let p=Profile{k,m,failure_domain:FailureDomain::Server};
            let data:Vec<_>=(0..k).map(|i| vec![i as u8+1; 257+i*13]).collect();
            let (meta,shards)=encode(p,"vault","stripe",1,&targets(),&data,&[9;32]).unwrap();
            let intact:Vec<_>=shards.iter().cloned().map(Some).collect();
            for mask in 0u32..(1u32<<(k+m)) {
                if mask.count_ones() as usize > m {continue;}
                let mut damaged=intact.clone();
                for (i,slot) in damaged.iter_mut().enumerate() {
                    if mask & (1<<i)!=0 {*slot=None;}
                }
                assert_eq!(recover(&meta,"vault","stripe",1,&damaged,&[9;32]).unwrap(),shards);
            }
            let mut damaged=intact.clone();
            for slot in damaged.iter_mut().take(m+1) {*slot=None;}
            assert!(recover(&meta,"vault","stripe",1,&damaged,&[9;32]).is_err());
            let mut damaged=intact.clone();damaged[0].as_mut().unwrap()[0]^=1;
            assert_eq!(recover(&meta,"vault","stripe",1,&damaged,&[9;32]).unwrap(),shards);
            assert!(recover(&meta,"vault","stripe",2,&intact,&[9;32]).is_err());
            assert!(recover(&meta,"vault","stripe",1,&intact,&[8;32]).is_err());
            let mut tampered=meta.clone();tampered.manifest.shards[0].length-=1;
            assert!(recover(&tampered,"vault","stripe",1,&intact,&[9;32]).is_err());
        }}
    }
    #[test] fn reshard_two_plus_one_to_four_plus_four_without_plaintext(){
        let p=Profile{k:2,m:1,failure_domain:FailureDomain::Server};
        let q=Profile{k:4,m:4,failure_domain:FailureDomain::Site};
        let t=targets();let key=[7;32];
        let (a,av)=encode(p,"v","old-a",1,&t,&[vec![1;13],vec![2;31]],&key).unwrap();
        let (b,bv)=encode(p,"v","old-b",1,&t,&[vec![3;17],vec![4;29]],&key).unwrap();
        let mut aa:Vec<_>=av.into_iter().map(Some).collect();aa[1]=None;
        let bb:Vec<_>=bv.into_iter().map(Some).collect();
        let input=[OldStripe{expected_id:"old-a",manifest:&a,shards:&aa},OldStripe{expected_id:"old-b",manifest:&b,shards:&bb}];
        let ids=["new-a".to_string()];
        let result=reencode_batch("v",1,2,&input,q,&ids,&t,&key).unwrap();
        assert_eq!(result.mapping.len(),4);
        assert_eq!(result.mapping[2],("old-b".into(),0,"new-a".into(),2));
        let (meta,shards)=&result.stripes[0];
        let mut surviving:Vec<_>=shards.iter().cloned().map(Some).collect();
        for slot in surviving.iter_mut().take(4){*slot=None;}
        let restored=recover(meta,"v","new-a",2,&surviving,&key).unwrap();
        assert_eq!(&restored[0][..13],&[1;13]);
        assert_eq!(&restored[3][..29],&[4;29]);
        assert!(reencode_batch("v",1,1,&input,q,&ids,&t,&key).is_err());
        assert!(reencode_batch("v",1,2,&input,q,&["old-a".into()],&t,&key).is_err());
        assert!(reencode_batch("v",1,2,&input[..1],q,&ids,&t,&key).is_err());
    }
    #[test] fn profiles_match_domain_capacity() {
        assert_eq!(available_profiles(2,FailureDomain::Server).len(),0);
        assert_eq!(available_profiles(3,FailureDomain::Server),vec![Profile{k:2,m:1,failure_domain:FailureDomain::Server}]);
        assert_eq!(available_profiles(12,FailureDomain::Site).len(),28);
        assert!(!available_profiles(10,FailureDomain::Server).iter().any(|p|p.k==8&&p.m==4));
    }
    #[test] fn distinct_domains_and_no_duplicate_disks() {
        let p=Profile{k:2,m:1,failure_domain:FailureDomain::Site};
        let mut t=targets();t.truncate(3);
        t[1].site=t[0].site.clone();t[1].hostname="other.site-0.example".into();
        assert!(place(p,"v","s",&t).is_err());
        let server=Profile{failure_domain:FailureDomain::Server,..p};
        assert_eq!(place(server,"v","s",&t).unwrap().len(),3);
        t[1].hostname=t[0].hostname.clone();
        assert!(place(server,"v","s",&t).is_err());
        t[1].storage_id=t[0].storage_id.clone();
        assert!(place(server,"v","s",&t).is_err());
        let mut t=targets();let a=place(p,"v","s",&t).unwrap();t.reverse();
        assert_eq!(a,place(p,"v","s",&t).unwrap());
    }
}
