// Derive segment pins only from an explicitly trusted independent reference,
// never from the provider listing or the same untrusted remote download.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PinTreePlan{
    schema:u32,catalog:PathBuf,catalog_sha256:String,tree:serde_json::Value,
    segment_bytes:u64,timeout_seconds:u64,references:Vec<PinReference>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PinReference{path:String,reference:PathBuf,whole_sha256:String}
const MAX_PIN_TREE:u64=4096*MAX_SEGMENT;
fn segment_layout(bytes:u64,chunk:u64)->Result<Vec<serde_json::Value>>{
    if bytes==0||bytes>MAX_PIN_TREE||chunk==0||chunk>MAX_SEGMENT||bytes.div_ceil(chunk)>4096{
        return Err("Invalid bounded reference segment layout".into());
    }
    let mut offset=0;let mut result=Vec::new();
    while offset<bytes{
        let n=chunk.min(bytes-offset);
        result.push(serde_json::json!({"name":format!("segment-{:04}",result.len()),"offset":offset,
            "bytes":n,"sha256":"0".repeat(64)}));
        offset+=n;
    }
    Ok(result)
}
fn reference_segments(path:&Path,bytes:u64,chunk:u64,whole:&str,deadline:Instant)->Result<Vec<serde_json::Value>>{
    if !safe_path(path)||path.canonicalize()?!=path||!digest(whole){
        return Err("Exact canonical reference path and trusted whole SHA256 required".into());
    }
    let mut f=OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK|libc::O_CLOEXEC).open(path)?;
    let before=f.metadata()?;
    if !before.is_file()||before.uid()!=unsafe{libc::geteuid()}||before.mode()&0o077!=0||
        before.nlink()!=1||before.len()!=bytes{
        return Err("Independent reference must be an exact owner-private regular single-link file".into());
    }
    let mut layout=segment_layout(bytes,chunk)?;
    let mut whole_hash=Sha256::new();
    let mut buf=Zeroizing::new([0u8;65536]);
    for segment in &mut layout{
        let mut left=segment["bytes"].as_u64().ok_or("Missing segment length")?;
        let mut hash=Sha256::new();
        while left>0{
            if Instant::now()>=deadline{return Err("Reference hashing deadline reached".into());}
            let n=left.min(buf.len() as u64) as usize;
            f.read_exact(&mut buf[..n])?;
            hash.update(&buf[..n]);whole_hash.update(&buf[..n]);left-=n as u64;
        }
        segment["sha256"]=serde_json::json!(hex::encode(hash.finalize()));
    }
    if f.read(&mut buf[..1])?!=0||hex::encode(whole_hash.finalize())!=whole||
        !stable(&before,&f.metadata()?)||!stable(&before,&fs::symlink_metadata(path)?)||
        path.canonicalize()?!=path||Instant::now()>=deadline{
        return Err("Reference content, identity or trusted whole digest differs".into());
    }
    Ok(layout)
}
fn pin_tree(p:&PinTreePlan,manifest:&Path)->Result<serde_json::Value>{
    if unsafe{libc::geteuid()}==0||unsafe{libc::getuid()}!=unsafe{libc::geteuid()}||
        p.schema!=1||!(1..=MAX_SEGMENT).contains(&p.segment_bytes)||
        !(1..=1800).contains(&p.timeout_seconds)||!safe_path(&p.catalog)||
        p.catalog.canonicalize()?!=p.catalog||!digest(&p.catalog_sha256){
        return Err("Explicit local bounded independent reference plan required".into());
    }
    guard_plaintext()?;
    let raw=Zeroizing::new(protected_config::read_owner_only(&p.catalog,1024*1024+1)?);
    if hex::encode(Sha256::digest(raw.as_slice()))!=p.catalog_sha256{return Err("Reference catalog digest differs".into());}
    let catalog:serde_json::Value=serde_json::from_slice(&raw)?;
    let mut tree=p.tree.clone();
    let files=tree["files"].as_array_mut().filter(|v|!v.is_empty()&&v.len()<=32).ok_or("Invalid reference tree files")?;
    if p.references.len()!=files.len(){return Err("Exactly one independent reference per tree path required".into());}
    let mut names=BTreeSet::new();let mut paths=BTreeSet::new();
    for r in &p.references{
        if !tree_name(&r.path)||!names.insert(r.path.as_str())||!paths.insert(&r.reference)||
            !safe_path(&r.reference)||!digest(&r.whole_sha256)||r.reference==p.catalog||r.reference==manifest{
            return Err("Invalid or duplicate independent reference".into());
        }
    }
    // Validate the entire tree and catalog before reading content. Temporary
    // placeholder digests are structural only, never returned or mounted.
    let mut count=0usize;
    for file in files.iter_mut(){
        let name=file["path"].as_str().ok_or("Missing reference tree path")?;
        if !names.contains(name)||file["scope"]["segments"].as_array().is_none_or(|v|!v.is_empty()){
            return Err("Reference plan requires empty segment lists and exact path binding".into());
        }
        let bytes=file["scope"]["object_bytes"].as_u64().ok_or("Missing reference size")?;
        let segments=segment_layout(bytes,p.segment_bytes)?;
        count+=segments.len();
        if count>4096{return Err("Aggregate reference segment bound exceeded".into());}
        file["scope"]["segments"]=serde_json::json!(segments);
    }
    review_tree(&catalog,&tree)?;
    let parsed:LazyTreePlan=serde_json::from_value(tree.clone())?;
    for r in &p.references{
        for f in &parsed.files{
            let s=&f.scope;
            if !disjoint(&r.reference,&s.source)||!disjoint(&r.reference,&s.output)||
                [&s.profile,&s.policy,&s.host,&s.module_root,&parsed.frontend].iter().any(|path|!disjoint(&r.reference,path)){
                return Err("Independent reference must be outside caches, mount and authority paths".into());
            }
        }
    }
    let deadline=Instant::now()+Duration::from_secs(p.timeout_seconds);
    let mut seen=BTreeSet::new();
    for file in tree["files"].as_array_mut().ok_or("Missing tree files")?{
        let name=file["path"].as_str().ok_or("Missing reference path")?;
        let r=p.references.iter().find(|r|r.path==name).ok_or("Missing reference mapping")?;
        if !seen.insert(r.path.clone()){return Err("Duplicate reference path mapping".into());}
        no_swap()?;
        let bytes=file["scope"]["object_bytes"].as_u64().ok_or("Missing reference size")?;
        let segments=reference_segments(&r.reference,bytes,p.segment_bytes,&r.whole_sha256,deadline)?;
        file["scope"]["segments"]=serde_json::json!(segments);
    }
    no_swap()?;
    review_tree(&catalog,&tree)?;
    if serde_json::to_vec(&tree)?.len()>1024*1024{return Err("Generated tree exceeds manifest limit".into());}
    Ok(tree)
}
#[cfg(test)]
mod reference_tests{
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    #[test]
    #[ignore="requires dedicated non-root no-swap fixture"]
    fn independent_reference_tree_generation(){
        let dir=tempfile::tempdir().unwrap();let root=dir.path().canonicalize().unwrap();
        let private=|name:&str,data:&[u8]|->PathBuf{
            let path=root.join(name);fs::write(&path,data).unwrap();
            fs::set_permissions(&path,fs::Permissions::from_mode(0o600)).unwrap();path
        };
        let hash=|data:&[u8]|hex::encode(Sha256::digest(data));
        let reference=private("reference",b"abcdefg");
        let catalog=serde_json::json!({"schema":1,"operation":"cloud-discovery-v1","provider":"box",
            "principal_id":"12","drive_id":null,"module_sha256":"a".repeat(64),"content_hashes_verified":false,
            "remote_modified":false,"mount_authorized":false,"folders":[{"id":"34","snapshot_sha256":"d".repeat(64),
            "items":[{"kind":"file","id":"56","name":"report","version":"78","bytes":7}]}]});
        let data=serde_json::to_vec(&catalog).unwrap();let catalog_path=private("catalog.json",&data);
        let manifest=private("manifest.json",b"test fixture");
        let tree=serde_json::json!({"schema":1,"frontend":root.join("frontend"),"frontend_sha256":"f".repeat(64),
            "files":[{"path":"docs/report","scope":{"schema":1,"provider":"box","module_root":root.join("modules"),
                "policy":root.join("policy.json"),"host":root.join("host"),"module_sha256":"a".repeat(64),
                "profile":root.join("ram.json"),"profile_sha256":"b".repeat(64),"principal_id":"12","drive_id":null,
                "parent_id":"34","id":"56","version":"78","timeout_seconds":60,"segment_timeout_seconds":10,
                "source":root.join("cache/one"),"output":root.join("mount"),"object_bytes":7,
                "segments":[],"windows":[]}}]});
        let mut p:PinTreePlan=serde_json::from_value(serde_json::json!({"schema":1,"catalog":catalog_path,
            "catalog_sha256":hash(&data),"tree":tree,"segment_bytes":3,"timeout_seconds":10,
            "references":[{"path":"docs/report","reference":reference,"whole_sha256":hash(b"abcdefg")}]})).unwrap();
        let generated=pin_tree(&p,&manifest).unwrap();
        review_tree(&catalog,&generated).unwrap();
        assert_eq!(generated["files"][0]["scope"]["segments"][1]["sha256"],hash(b"def"));
        assert_eq!(generated["files"][0]["scope"]["segments"][2]["sha256"],hash(b"g"));
        assert_eq!(p.tree["files"][0]["scope"]["segments"],serde_json::json!([]));
        assert_eq!(fs::read(&reference).unwrap(),b"abcdefg");
        assert!(!serde_json::to_string(&generated).unwrap().contains(reference.to_str().unwrap()));
        p.references[0].whole_sha256=hash(b"wrong");assert!(pin_tree(&p,&manifest).is_err());
        p.references[0].whole_sha256=hash(b"abcdefg");
        p.tree["files"][0]["scope"]["version"]=serde_json::json!("79");assert!(pin_tree(&p,&manifest).is_err());
    }
    #[test]fn reference_hashes_exact_contiguous_segments_and_rejects_wrong_whole_digest(){
        let dir=tempfile::tempdir().unwrap();
        let path=dir.path().canonicalize().unwrap().join("reference");
        fs::write(&path,b"abcdefgh").unwrap();fs::set_permissions(&path,fs::Permissions::from_mode(0o600)).unwrap();
        let hash=|data:&[u8]|hex::encode(Sha256::digest(data));
        let deadline=Instant::now()+Duration::from_secs(10);
        let segments=reference_segments(&path,8,3,&hash(b"abcdefgh"),deadline).unwrap();
        assert_eq!(segments.len(),3);
        for (i,(offset,part)) in [(0,b"abc".as_slice()),(3,b"def".as_slice()),(6,b"gh".as_slice())].iter().enumerate(){
            assert_eq!(segments[i]["offset"],*offset);
            assert_eq!(segments[i]["bytes"],part.len());
            assert_eq!(segments[i]["sha256"],hash(part));
        }
        assert!(reference_segments(&path,8,3,&hash(b"abcdefgh!"),deadline).is_err());
        assert!(reference_segments(&path,9,3,&hash(b"abcdefgh"),deadline).is_err());
        assert!(reference_segments(&path,8,3,&hash(b"abcdefgh"),Instant::now()).is_err());
        let alias=path.with_file_name("alias");fs::hard_link(&path,&alias).unwrap();
        assert!(reference_segments(&path,8,3,&hash(b"abcdefgh"),deadline).is_err());
        fs::remove_file(alias).unwrap();fs::set_permissions(&path,fs::Permissions::from_mode(0o644)).unwrap();
        assert!(reference_segments(&path,8,3,&hash(b"abcdefgh"),deadline).is_err());
        assert!(segment_layout(0,1).is_err());assert!(segment_layout(4097,1).is_err());
        assert!(segment_layout(MAX_PIN_TREE+1,MAX_SEGMENT).is_err());
    }
}
