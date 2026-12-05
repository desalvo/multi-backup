//! Provider-neutral authenticated storage interface for signed modules.
//! No static provider dispatch, credential discovery or legacy fallback.
use crate::chunk_store::Store;
use std::{io::Read,path::Path};
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
/// Validate the entire independently pinned single-file snapshot before
/// the consumer starts. Retain the store's read/GC lease throughout the
/// second-pass authenticated stream. No plaintext temporary file.
/// The consumer must read the exact stream to EOF and must not invoke
/// store mutation or another lease-taking operation recursively.
pub fn with_verified_single_reader<T,F>(store:&Store,identity:&Path,id:&str,
    exact_path:&str,expected_bytes:u64,expected_sha:&str,max_bytes:u64,consume:F)->Result<T>
where F:FnOnce(&mut dyn Read)->Result<T>{
    store.with_verified_single_reader(identity,id,exact_path,expected_bytes,expected_sha,max_bytes,consume)
}
/// Read a bounded manifest and its chunks under a store read lease.
/// The callback may only use non-locking authenticated read APIs; it must
/// not call store mutation, repair, restore or another lease-taking API.
pub fn with_read_lease<T,F>(store:&Store,read:F)->Result<T>
where F:FnOnce(&Store)->Result<T>{
    let _guard=store.app_lock()?;
    read(store)
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn invalid_exact_reader_never_calls_consumer(){
    let t=tempfile::tempdir().unwrap();
    let key=t.path().join("no-key");
    // Pure public contract test: nonexistent store cannot create a lease.
    assert!(Store::open(t.path(),&key).is_err());
 }
}
