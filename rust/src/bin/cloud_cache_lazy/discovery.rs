// Metadata discovery and explicit catalog-to-tree review. No content hash
// is derived from provider metadata; the resulting tree still needs independent pins.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DiscoveryPlan{
    schema:u32,provider:String,module_root:PathBuf,policy:PathBuf,host:PathBuf,module_sha256:String,
    principal_id:String,drive_id:Option<String>,timeout_seconds:u64,page_timeout_seconds:u64,
    folders:Vec<DiscoveryFolder>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DiscoveryFolder{
    id:String,parent:Option<usize>,profile:PathBuf,profile_sha256:String,config_sha256:String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DiscoveryProfile{provider:String,access:String,config:PathBuf}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DiscoveryConfig{provider:String,principal_id:String,parent_id:String,drive_id:Option<String>,token_file:PathBuf}
fn discovery_valid(p:&DiscoveryPlan)->bool{
    if p.schema!=1||!matches!(p.provider.as_str(),"google-drive"|"onedrive"|"dropbox"|"box")||
        !digest(&p.module_sha256)||!scope_token(&p.principal_id)||
        p.drive_id.as_ref().is_some_and(|v|!scope_token(v))||(p.provider=="onedrive")!=p.drive_id.is_some()||
        ![&p.module_root,&p.policy,&p.host].iter().all(|v|safe_path(v))||
        !(1..=1800).contains(&p.timeout_seconds)||!(1..=p.timeout_seconds).contains(&p.page_timeout_seconds)||
        p.folders.is_empty()||p.folders.len()>32{return false;}
    let mut ids=BTreeSet::new();
    for (i,f) in p.folders.iter().enumerate(){
        if !scope_token(&f.id)||!ids.insert(&f.id)||!safe_path(&f.profile)||
            !digest(&f.profile_sha256)||!digest(&f.config_sha256)||
            (i==0&&f.parent.is_some())||(i>0&&!f.parent.is_some_and(|parent|parent<i)){return false;}
    }
    true
}
fn browse_page_check(p:&DiscoveryPlan,f:&DiscoveryFolder,r:&serde_json::Value,offset:usize,
    pin:Option<&str>,total:Option<usize>,excluded:Option<u64>)->Result<(String,usize,u64,Vec<serde_json::Value>,Option<usize>)>{
    if r["plugin"]!=p.provider||r["direction"]!="b-in"||r["operation"]!="cloud-folder-browse-v1"||
        r["parent_id"]!=f.id||r["principal_id"]!=p.principal_id||
        r["drive_id"]!=serde_json::json!(p.drive_id)||r["offset"].as_u64()!=Some(offset as u64)||
        r["independent_listing_match"]!=true||r["remote_modified"]!=false||r["content_hashes_verified"]!=false{
        return Err("Discovery receipt scope or metadata-only evidence mismatch".into());
    }
    let sha=r["snapshot_sha256"].as_str().filter(|v|digest(v)).ok_or("Missing discovery snapshot digest")?;
    let n=r["total"].as_u64().filter(|&v|v<=4096).ok_or("Invalid discovery total")? as usize;
    let skip=r["excluded_unsupported"].as_u64().filter(|&v|v<=4096&&v+n as u64<=4096).ok_or("Invalid excluded count")?;
    if pin.is_some_and(|v|v!=sha)||total.is_some_and(|v|v!=n)||excluded.is_some_and(|v|v!=skip)||offset>n{
        return Err("Discovery snapshot changed between pages".into());
    }
    let items=r["items"].as_array().ok_or("Missing discovery items")?;
    let end=offset.checked_add(items.len()).ok_or("Page length overflow")?;
    if items.len()!=40.min(n-offset)||end>n{return Err("Invalid discovery page length".into());}
    let next=if end<n{Some(end)}else{None};
    if r["next_offset"]!=serde_json::json!(next)||r["truncated"]!=serde_json::json!(next.is_some()){
        return Err("Discovery continuation mismatch".into());
    }
    for item in items{
        let id=item["id"].as_str().filter(|v|scope_token(v)).ok_or("Invalid discovery ID")?;
        let name=item["name"].as_str().filter(|v|!v.is_empty()&&v.len()<=1024&&!v.chars().any(char::is_control)).ok_or("Invalid discovery name")?;
        let _=(id,name);
        match item["kind"].as_str(){
            Some("folder") if item.as_object().is_some_and(|v|v.len()==3)=>{},
            Some("file") if item.as_object().is_some_and(|v|v.len()==5)&&
                item["version"].as_str().is_some_and(scope_token)&&item["bytes"].as_u64().is_some()=>{},
            _=>return Err("Invalid normalized discovery item".into())
        }
    }
    Ok((sha.to_owned(),n,skip,items.clone(),next))
}
fn discover(p:&DiscoveryPlan,manifest:&Path)->Result<serde_json::Value>{
    discover_with(p,manifest,|request,timeout|multi_backup_core::dynamic_plugins::execute_local_pinned(
        &p.module_root,&p.policy,&p.provider,multi_backup_core::dynamic_task::Role::BackupInput,
        &p.host,request,timeout,&p.module_sha256))
}
fn discover_with(p:&DiscoveryPlan,manifest:&Path,mut dispatch:impl FnMut(&[u8],Duration)->Result<serde_json::Value>)->Result<serde_json::Value>{
    use std::os::unix::fs::PermissionsExt;
    if unsafe{libc::geteuid()}==0||unsafe{libc::getuid()}!=unsafe{libc::geteuid()}||!discovery_valid(p){
        return Err("Explicit non-root bounded discovery plan required".into());
    }
    for path in [p.module_root.as_path(),p.policy.as_path(),p.host.as_path(),manifest]{
        if path.canonicalize()?!=path{return Err("Canonical discovery authority paths required".into());}
    }
    let temp=tempfile::tempdir()?;
    fs::set_permissions(temp.path(),fs::Permissions::from_mode(0o700))?;
    let deadline=Instant::now()+Duration::from_secs(p.timeout_seconds);
    let mut folders=Vec::<serde_json::Value>::new();let mut total_items=0usize;let mut total_bytes=0usize;
    for (index,f) in p.folders.iter().enumerate(){
        if let Some(parent)=f.parent{
            if !folders[parent]["items"].as_array().is_some_and(|rows|rows.iter().any(|r|r["kind"]=="folder"&&r["id"]==f.id)){
                return Err("Child discovery scope is not an observed direct folder".into());
            }
        }
        if f.profile.canonicalize()?!=f.profile{return Err("Canonical browse profile required".into());}
        let raw=Zeroizing::new(protected_config::read_owner_only(&f.profile,65536)?);
        if hex::encode(Sha256::digest(raw.as_slice()))!=f.profile_sha256{return Err("Browse profile digest differs".into());}
        let profile:DiscoveryProfile=serde_json::from_slice(&raw)?;
        if profile.provider!=p.provider||profile.access!="browse-read"||!safe_path(&profile.config)||
            profile.config==f.profile||profile.config.canonicalize()?!=profile.config{
            return Err("Exact dedicated browse profile required".into());
        }
        let config=Zeroizing::new(protected_config::read_owner_only(&profile.config,16384)?);
        if hex::encode(Sha256::digest(config.as_slice()))!=f.config_sha256{return Err("Browse config digest differs".into());}
        let cfg:DiscoveryConfig=serde_json::from_slice(&config)?;
        if cfg.provider!=p.provider||cfg.principal_id!=p.principal_id||cfg.parent_id!=f.id||
            cfg.drive_id!=p.drive_id||!safe_path(&cfg.token_file)||cfg.token_file==profile.config||cfg.token_file==f.profile{
            return Err("Browse configuration scope differs".into());
        }
        // Snapshot only config and profile bytes; the module validates the
        // separately protected credential path and provider identity itself.
        let config_path=temp.path().join(format!("config-{index}.json"));
        let profile_path=temp.path().join(format!("profile-{index}.json"));
        let profile_bytes=serde_json::to_vec(&serde_json::json!({"provider":p.provider,"access":"browse-read","config":config_path}))?;
        for (path,bytes) in [(&config_path,config.as_slice()),(&profile_path,profile_bytes.as_slice())]{
            let mut out=OpenOptions::new().write(true).create_new(true).mode(0o600).open(path)?;
            out.write_all(bytes)?;out.sync_all()?;
        }
        let confirm=format!("BROWSE-CLOUD:{}:{}:{}:{}",p.provider,p.principal_id,p.drive_id.as_deref().unwrap_or("-"),f.id);
        let mut offset=0usize;let mut pin:Option<String>=None;let mut n=None;let mut skip=None;
        let mut items=Vec::new();let mut ids=BTreeSet::new();
        loop{
            let remaining=deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero(){return Err("Discovery deadline reached".into());}
            let body=serde_json::to_vec(&serde_json::json!({"operation":"cloud-folder-browse-v1",
                "profile":profile_path,"limit":40,"confirm":confirm,"offset":offset,"snapshot_sha256":pin}))?;
            let receipt=dispatch(&body,remaining.min(Duration::from_secs(p.page_timeout_seconds)))?;
            if Instant::now()>=deadline{return Err("Discovery deadline reached after dispatch".into());}
            let (sha,total,excluded,page,next)=browse_page_check(p,f,&receipt,offset,pin.as_deref(),n,skip)?;
            pin=Some(sha);n=Some(total);skip=Some(excluded);
            for item in page{
                if !ids.insert(item["id"].as_str().unwrap().to_owned()){return Err("Duplicate discovery object ID".into());}
                total_items+=1;total_bytes+=serde_json::to_vec(&item)?.len()+1;
                if total_items>4096||total_bytes>1024*1024{return Err("Aggregate discovery metadata bound exceeded".into());}
                items.push(item);
            }
            match next{Some(v)=>offset=v,None=>break}
        }
        let snapshot=serde_json::json!({"items":items,"excluded_unsupported":skip.ok_or("Missing excluded count")?,
            "raw_count":n.ok_or("Missing total")? as u64+skip.unwrap()});
        let computed=hex::encode(Sha256::digest(serde_json::to_vec(&serde_json::json!({
            "provider":p.provider,"principal_id":p.principal_id,"drive_id":p.drive_id,"parent_id":f.id,"snapshot":snapshot
        }))?));
        if pin.as_deref()!=Some(computed.as_str()){return Err("Reconstructed discovery snapshot digest differs".into());}
        folders.push(serde_json::json!({"id":f.id,"parent":f.parent,"snapshot_sha256":computed,
            "excluded_unsupported":skip,"items":items}));
    }
    let result=serde_json::json!({"schema":1,"operation":"cloud-discovery-v1","provider":p.provider,
        "principal_id":p.principal_id,"drive_id":p.drive_id,"module_sha256":p.module_sha256,
        "folders":folders,"content_hashes_verified":false,"remote_modified":false,"mount_authorized":false});
    if serde_json::to_vec(&result)?.len()>1024*1024{return Err("Discovery catalog exceeds 1 MiB".into());}
    Ok(result)
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PrepareTree{schema:u32,catalog:PathBuf,catalog_sha256:String,tree:serde_json::Value}
fn review_tree(catalog:&serde_json::Value,tree:&serde_json::Value)->Result<()>{
    let p:LazyTreePlan=serde_json::from_value(tree.clone())?;
    let scopes:Vec<_>=p.files.iter().map(|f|(f.path.as_str(),&f.scope)).collect();
    if p.schema!=1||!tree_valid(&scopes)||!safe_path(&p.frontend)||!digest(&p.frontend_sha256)||
        catalog["schema"]!=1||catalog["operation"]!="cloud-discovery-v1"||
        catalog["content_hashes_verified"]!=false||catalog["remote_modified"]!=false||catalog["mount_authorized"]!=false{
        return Err("Valid reviewed metadata catalog and complete independent tree required".into());
    }
    let folders=catalog["folders"].as_array().filter(|v|!v.is_empty()&&v.len()<=32).ok_or("Invalid catalog folders")?;
    for (_,s) in scopes{
        if catalog["provider"]!=s.provider||catalog["principal_id"]!=s.principal_id||
            catalog["drive_id"]!=serde_json::json!(s.drive_id)||catalog["module_sha256"]!=s.module_sha256{
            return Err("Tree authority differs from discovered catalog".into());
        }
        let matches=folders.iter().filter(|f|f["id"]==s.parent_id&&f["snapshot_sha256"].as_str().is_some_and(digest))
            .flat_map(|f|f["items"].as_array().into_iter().flatten())
            .filter(|item|item["kind"]=="file"&&item["id"]==s.id&&item["version"]==s.version&&item["bytes"].as_u64()==Some(s.object_bytes)).count();
        if matches!=1{return Err("Tree object absent, changed or ambiguous in reviewed catalog".into());}
    }
    Ok(())
}
fn prepare_tree(p:&PrepareTree)->Result<serde_json::Value>{
    if p.schema!=1||!safe_path(&p.catalog)||p.catalog.canonicalize()?!=p.catalog||!digest(&p.catalog_sha256){
        return Err("Exact private discovery catalog pin required".into());
    }
    let raw=Zeroizing::new(protected_config::read_owner_only(&p.catalog,1024*1024+1)?);
    if hex::encode(Sha256::digest(raw.as_slice()))!=p.catalog_sha256{return Err("Discovery catalog digest differs".into());}
    let catalog:serde_json::Value=serde_json::from_slice(&raw)?;
    review_tree(&catalog,&p.tree)?;
    // The operator must independently review and pin the resulting tree.
    // No implicit mount, no generated content hashes, no remote access.
    Ok(p.tree.clone())
}

#[cfg(test)]
mod discovery_tests{
    use super::*;
    fn plan()->DiscoveryPlan{
        serde_json::from_value(serde_json::json!({"schema":1,"provider":"box","module_root":"/private/modules",
            "policy":"/private/policy.json","host":"/private/host","module_sha256":"a".repeat(64),
            "principal_id":"12","drive_id":null,"timeout_seconds":60,"page_timeout_seconds":10,
            "folders":[{"id":"34","parent":null,"profile":"/private/browse.json","profile_sha256":"b".repeat(64),
                "config_sha256":"c".repeat(64)}]})).unwrap()
    }
    fn receipt()->serde_json::Value{
        serde_json::json!({"plugin":"box","direction":"b-in","operation":"cloud-folder-browse-v1",
            "parent_id":"34","principal_id":"12","drive_id":null,"offset":0,"total":1,
            "excluded_unsupported":0,"snapshot_sha256":"d".repeat(64),"next_offset":null,"truncated":false,
            "independent_listing_match":true,"remote_modified":false,"content_hashes_verified":false,
            "items":[{"kind":"file","id":"56","name":"report","version":"78","bytes":3}]})
    }
    #[test]fn discovery_rejects_bad_scope_snapshot_cursor_and_forged_hash_claim(){
        let mut p=plan();assert!(discovery_valid(&p));
        let f=&p.folders[0];let r=receipt();
        assert!(browse_page_check(&p,f,&r,0,None,None,None).is_ok());
        for (key,value) in [("principal_id",serde_json::json!("99")),("parent_id",serde_json::json!("99")),
            ("content_hashes_verified",serde_json::json!(true)),("next_offset",serde_json::json!(1)),
            ("total",serde_json::json!(2)),("remote_modified",serde_json::json!(true))]{
            let mut bad=r.clone();bad[key]=value;
            assert!(browse_page_check(&p,f,&bad,0,None,None,None).is_err());
        }
        assert!(browse_page_check(&p,f,&r,0,Some(&"e".repeat(64)),None,None).is_err());
        p.folders[0].parent=Some(0);assert!(!discovery_valid(&p));
    }
    #[test]
    #[ignore="requires dedicated non-root Linux fixture"]
    fn discovery_paginates_and_checks_child_binding_with_synthetic_dispatch(){
        use std::os::unix::fs::PermissionsExt;
        let temp=tempfile::tempdir().unwrap();let root=temp.path().canonicalize().unwrap();
        let write=|name:&str,v:serde_json::Value|->(PathBuf,String){
            let path=root.join(name);let bytes=serde_json::to_vec(&v).unwrap();
            fs::write(&path,&bytes).unwrap();fs::set_permissions(&path,fs::Permissions::from_mode(0o600)).unwrap();
            (path,hex::encode(Sha256::digest(bytes)))
        };
        let mut p=plan();p.module_root=root.join("modules");fs::create_dir(&p.module_root).unwrap();
        p.policy=write("policy.json",serde_json::json!({})).0;p.host=write("host",serde_json::json!({})).0;
        let manifest=write("plan.json",serde_json::json!({})).0;
        p.folders.clear();
        for (i,id) in ["34","35"].iter().enumerate(){
            let (config,config_sha256)=write(&format!("config-{i}"),serde_json::json!({
                "provider":"box","principal_id":"12","parent_id":id,"drive_id":null,"token_file":root.join("token")}));
            let (profile,profile_sha256)=write(&format!("profile-{i}"),serde_json::json!({"provider":"box","access":"browse-read","config":config}));
            p.folders.push(DiscoveryFolder{id:id.to_string(),parent:if i==0{None}else{Some(0)},profile,profile_sha256,config_sha256});
        }
        let mut rows:Vec<_>=(0..40).map(|i|serde_json::json!({"kind":"file","id":format!("f{i}"),
            "name":format!("file{i:02}"),"version":"1","bytes":3})).collect();
        rows.push(serde_json::json!({"kind":"folder","id":"35","name":"nested"}));
        let children=vec![serde_json::json!({"kind":"file","id":"99","name":"child","version":"2","bytes":5})];
        let mut calls=Vec::new();
        let catalog=discover_with(&p,&manifest,|body,timeout|{
            assert!(!timeout.is_zero()&&timeout<=Duration::from_secs(10));
            let req:serde_json::Value=serde_json::from_slice(body)?;
            let id=if req["confirm"]=="BROWSE-CLOUD:box:12:-:34"{"34"}else{
                assert_eq!(req["confirm"],"BROWSE-CLOUD:box:12:-:35");"35"};
            let items=if id=="34"{&rows}else{&children};
            let offset=req["offset"].as_u64().unwrap() as usize;calls.push((id.to_owned(),offset));
            let snapshot=serde_json::json!({"items":items,"excluded_unsupported":0,"raw_count":items.len()});
            let sha=hex::encode(Sha256::digest(serde_json::to_vec(&serde_json::json!({
                "provider":"box","principal_id":"12","drive_id":null,"parent_id":id,"snapshot":snapshot}))?));
            if offset>0{assert_eq!(req["snapshot_sha256"],sha);}else{assert!(req["snapshot_sha256"].is_null());}
            let end=(offset+40).min(items.len());let next=if end<items.len(){Some(end)}else{None};
            Ok(serde_json::json!({"plugin":"box","direction":"b-in","operation":"cloud-folder-browse-v1",
                "parent_id":id,"principal_id":"12","drive_id":null,"offset":offset,"total":items.len(),
                "excluded_unsupported":0,"snapshot_sha256":sha,"next_offset":next,"truncated":next.is_some(),
                "independent_listing_match":true,"remote_modified":false,"content_hashes_verified":false,
                "items":&items[offset..end]}))
        }).unwrap();
        assert_eq!(calls,vec![("34".into(),0),("34".into(),40),("35".into(),0)]);
        assert_eq!(catalog["folders"][1]["items"][0]["id"],"99");
        assert_eq!(catalog["mount_authorized"],false);
    }
    #[test]fn review_rejects_changed_object_version_size_and_unpinned_segments(){
        let catalog=serde_json::json!({"schema":1,"operation":"cloud-discovery-v1","provider":"box",
            "principal_id":"12","drive_id":null,"module_sha256":"a".repeat(64),"content_hashes_verified":false,
            "remote_modified":false,"mount_authorized":false,"folders":[{"id":"34","snapshot_sha256":"d".repeat(64),"items":receipt()["items"]}]});
        let mut tree=serde_json::json!({"schema":1,"frontend":"/private/frontend","frontend_sha256":"f".repeat(64),
            "files":[{"path":"docs/report","scope":{"schema":1,"provider":"box","module_root":"/private/modules",
                "policy":"/private/policy.json","host":"/private/host","module_sha256":"a".repeat(64),
                "profile":"/private/ram.json","profile_sha256":"b".repeat(64),"principal_id":"12","drive_id":null,
                "parent_id":"34","id":"56","version":"78","timeout_seconds":60,"segment_timeout_seconds":10,
                "source":"/private/cache/one","output":"/private/mount","object_bytes":3,
                "segments":[{"name":"first","offset":0,"bytes":3,"sha256":"c".repeat(64)}],"windows":[]}}]});
        assert!(review_tree(&catalog,&tree).is_ok());
        tree["files"][0]["scope"]["version"]=serde_json::json!("79");assert!(review_tree(&catalog,&tree).is_err());
        tree["files"][0]["scope"]["version"]=serde_json::json!("78");
        tree["files"][0]["scope"]["object_bytes"]=serde_json::json!(4);assert!(review_tree(&catalog,&tree).is_err());
        tree["files"][0]["scope"]["object_bytes"]=serde_json::json!(3);
        tree["files"][0]["scope"]["segments"][0]["sha256"]=serde_json::json!("");assert!(review_tree(&catalog,&tree).is_err());
    }
}
