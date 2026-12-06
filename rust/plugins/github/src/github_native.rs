//! Signed GitHub execution: only exact per-task scoped credentials; no ambient CLI fallback.
//! Full-account backup/retention and unscoped restore are not compiled into this adapter.
use multi_backup_core::archive;
use serde_json::{json,Value};
use sha2::{Digest,Sha256};
use std::{fs::{self,File},io::{Read,Write},path::{Path,PathBuf},process::{Command,Stdio},cell::RefCell};
use tempfile::TempDir;
use zeroize::Zeroizing;
type GithubResult<T>=Result<T,Box<dyn std::error::Error+Send+Sync>>;
struct ScopedAuth{token:Zeroizing<String>,home:PathBuf}
thread_local!{static SCOPED_AUTH:RefCell<Option<ScopedAuth>>=const{RefCell::new(None)};}
fn scoped()->bool{SCOPED_AUTH.with(|s|s.borrow().is_some())}
fn with_scoped_auth<T>(token_file:&Path,operation:impl FnOnce()->GithubResult<T>)->GithubResult<T>{
    if scoped(){return Err(err("Nested GitHub credential scope denied"))}
    let raw=Zeroizing::new(multi_backup_core::protected_config::read_owner_only(token_file,16384)?);
    let token=std::str::from_utf8(&raw)?.trim();
    if token.len()<16||token.len()>16000||!token.bytes().all(|b|b.is_ascii_graphic()){return Err(err("Invalid scoped GitHub token"))}
    let home=TempDir::new()?;
    SCOPED_AUTH.with(|s|*s.borrow_mut()=Some(ScopedAuth{token:Zeroizing::new(token.to_owned()),home:home.path().to_owned()}));
    struct Reset;
    impl Drop for Reset{fn drop(&mut self){SCOPED_AUTH.with(|s|{s.borrow_mut().take();});}}
    let _reset=Reset;operation()
}

fn scoped_command(program:&str)->GithubResult<Command>{
    let bin=match program{"git"=>"/usr/bin/git","gh"=>"/usr/bin/gh",_=>return Err(err("Unauthorized helper executable"))};
    SCOPED_AUTH.with(|s|{
        let state=s.borrow();
        let auth=state.as_ref().ok_or("Explicit scoped GitHub authority required")?;
        let mut c=Command::new(bin);
        c.env_clear().env("PATH","/usr/bin:/bin").env("LC_ALL","C").env("HOME",&auth.home)
         .env("GH_CONFIG_DIR",&auth.home).env("GH_HOST","github.com").env("GH_PROMPT_DISABLED","1")
         .env("GH_TOKEN",auth.token.as_str()).env("GIT_CONFIG_NOSYSTEM","1").env("GIT_CONFIG_GLOBAL","/dev/null")
         .env("GIT_TERMINAL_PROMPT","0").env("GIT_NO_REPLACE_OBJECTS","1")
         .env("GIT_LFS_SKIP_SMUDGE","1").env("GIT_ALLOW_PROTOCOL","https:file");
        Ok(c)
    })
}

pub fn backup_single_scoped(output:&Path,recipient:&str,identity:&Path,slug:&str,repo_id:u64,user_id:u64,token:&Path)->GithubResult<Value>{
    safe_slug(slug)?;
    if repo_id==0||user_id==0{return Err(err("Explicit GitHub account and repository numeric IDs required"))}
    with_scoped_auth(token,||{
        let me=recovery_gh("GET","/user",None)?;
        if me["id"].as_u64()!=Some(user_id){return Err(err("GitHub backup principal mismatch"))}
        let before=recovery_gh("GET",&format!("/repos/{slug}"),None)?;
        if before["id"].as_u64()!=Some(repo_id)||before["full_name"].as_str()!=Some(slug){return Err(err("GitHub repository identity mismatch"))}
        let r=backup_single_repository(output,recipient,identity,slug)?;
        let after=recovery_gh("GET",&format!("/repos/{slug}"),None)?;
        if after["id"].as_u64()!=Some(repo_id)||after["full_name"].as_str()!=Some(slug){return Err(err("GitHub source changed during backup"))}
        Ok(r)
    })
}

pub fn restore_single_scoped(archive:&Path,identity:&Path,source:&str,target:&str,user_id:u64,confirm:&str,token:&Path)->GithubResult<Value>{
    with_scoped_auth(token,||restore_single_remote(archive,identity,source,target,user_id,confirm))
}

fn err(message: &'static str) -> Box<dyn std::error::Error + Send + Sync> {
    message.into()
}

fn safe_slug(slug: &str) -> GithubResult<(&str, &str)> {
    let parts: Vec<_> = slug.split('/').collect();
    if parts.len() != 2 || parts.iter().any(|part| {
        part.is_empty() || part.len() > 100 || *part == "." || *part == ".." ||
        !part.bytes().all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
    }) {
        return Err(err("Invalid GitHub owner/repository slug"));
    }
    Ok((parts[0], parts[1]))
}

fn private_dir(path: &Path) -> GithubResult<()> {
    let new_directory = fs::symlink_metadata(path).is_err();
    if fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err(err("Unsafe symlinked backup directory"));
    }
    fs::create_dir_all(path)?;
    #[cfg(unix)] {
        use std::os::unix::fs::PermissionsExt;
        if new_directory { fs::set_permissions(path, fs::Permissions::from_mode(0o700))?; }
    }
    #[cfg(unix)] {
        use std::os::unix::fs::PermissionsExt;
        if fs::metadata(path)?.permissions().mode() & 0o077 != 0 {
            return Err(err("Backup directories must have 0700 permissions"));
        }
    }
    Ok(())
}

fn scoped_capture(mut command:Command,cap:u64)->GithubResult<Vec<u8>>{
    let mut child=command.stdout(Stdio::piped()).stderr(Stdio::null()).stdin(Stdio::null()).spawn()?;
    let mut result=Vec::new();
    let read=child.stdout.take().ok_or("Missing scoped helper result")?.take(cap+1).read_to_end(&mut result);
    if read.is_err()||result.len() as u64>cap{let _=child.kill();}
    let status=child.wait()?;read?;
    if !status.success()||result.len() as u64>cap{return Err(err("Scoped GitHub helper failed or exceeded bound"))}
    Ok(result)
}

fn run_capture(program:&str,args:&[&str],cwd:Option<&Path>)->GithubResult<Vec<u8>>{
    let mut command=scoped_command(program)?;
    command.args(args);
    if let Some(cwd)=cwd{command.current_dir(cwd);}
    scoped_capture(command,32*1024*1024)
}

fn api(endpoint:&str)->GithubResult<Value>{
    if !endpoint.starts_with('/')||endpoint.contains('\n')||endpoint.contains('\r')||endpoint.contains('\\')||endpoint.len()>4096{
        return Err(err("Invalid GitHub API path"));
    }
    recovery_gh("GET",endpoint,None)
}

fn json_file(path: &Path, data: &Value) -> GithubResult<()> {
    let parent = path.parent().ok_or_else(|| err("No metadata parent directory"))?;
    private_dir(parent)?;
    let mut file = File::create(path)?;
    #[cfg(unix)] {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(fs::Permissions::from_mode(0o600))?;
    }
    serde_json::to_writer_pretty(&mut file, data)?;
    writeln!(file)?;
    file.sync_all()?;
    Ok(())
}

fn verify_existing_archive(path: &Path) -> GithubResult<()> {
    let meta = fs::symlink_metadata(path)?;
    if !meta.file_type().is_file() || !path.to_string_lossy().ends_with(".tar.gz.age") {
        return Err(err("Unsafe encrypted Git snapshot"));
    }
    let sidecar = std::path::PathBuf::from(format!("{}.sha256", path.display()));
    if !fs::symlink_metadata(&sidecar)?.file_type().is_file() {
        return Err(err("Missing or symlinked encrypted archive checksum"));
    }
    let reference = fs::read_to_string(&sidecar)?;
    let expected = reference.split_whitespace().next()
        .ok_or_else(|| err("Missing encrypted archive SHA-256"))?;
    if expected.len() != 64 || !expected.bytes().all(|b|b.is_ascii_hexdigit()) {
        return Err(err("Malformed encrypted archive checksum"));
    }
    let mut stream = File::open(path)?;
    let mut hash = Sha256::new();
    let mut bytes = [0u8; 65536];
    loop {
        let count = stream.read(&mut bytes)?;
        if count == 0 { break; }
        hash.update(&bytes[..count]);
    }
    let actual = format!("{:x}", hash.finalize());
    if actual != expected.to_ascii_lowercase() {
        return Err(err("Encrypted Git snapshot SHA-256 mismatch"));
    }
    Ok(())
}

fn checked_clone(slug:&str,into:&Path)->GithubResult<()>{
    safe_slug(slug)?;
    if into.exists(){return Err(err("Git mirror staging directory already exists"));}
    let target=into.to_str().ok_or("Non-UTF8 mirror staging path")?;
    let parent=into.parent().ok_or("Missing private clone parent")?;
    let url=format!("https://github.com/{slug}.git");
    recovery_git(&["clone","--mirror","--template=",&url,target],parent)?;
    recovery_git(&["fsck","--full"],into)?;
    let lfs=format!("lfs.url=https://github.com/{slug}.git/info/lfs");
    recovery_git(&["-c",&lfs,"-c","lfs.allowincompletepush=false","lfs","fetch","--all","origin"],into)?;
    Ok(())
}

fn fingerprint(mirror: &Path) -> GithubResult<String> {
    let target = mirror.to_str().ok_or_else(|| err("Git path not UTF8"))?;
    let refs = run_capture("git", &["-C", target, "for-each-ref",
        "--format=%(refname):%(objectname)"], None)?;
    let head = run_capture("git", &["-C", target, "symbolic-ref", "HEAD"], None)
        .unwrap_or_default();
    let mut digest = Sha256::new();
    digest.update(&refs);
    digest.update(&head);
    Ok(format!("{:x}", digest.finalize()))
}

fn backup_single_repository(output:&Path,recipient:&str,identity:&Path,
                                slug:&str)->GithubResult<Value>{
    safe_slug(slug)?;
    if !recipient.starts_with("age1") || recipient.len()<24{
        return Err(err("Scoped GitHub backup requires a public age recipient"));
    }
    private_dir(output)?;
    let stage=TempDir::new_in(output)?;
    let git_root=stage.path().join("git");
    private_dir(&git_root)?;
    let repository_name=slug.rsplit('/').next().ok_or_else(||err("Invalid GitHub repository"))?;
    let mirror=git_root.join(format!("{repository_name}.git"));
    // Read-only authenticated GitHub API and Git mirror; no repo mutation.
    let remote=api(&format!("/repos/{slug}"))?;
    if remote["full_name"].as_str()!=Some(slug){
        return Err(err("Authenticated GitHub repository identity mismatch"));
    }
    checked_clone(slug,&mirror)?;
    let hash=fingerprint(&mirror)?;
    let target=output.join("repositories").join(slug).join("native-snapshots");
    private_dir(&target)?;
    let archive_path=target.join(format!("{hash}.tar.gz.age"));
    if fs::symlink_metadata(&archive_path).is_err(){
        archive::create(&git_root,&archive_path,recipient,
                        &format!("multi-backup/repositories/{slug}/git"))?;
    }
    verify_existing_archive(&archive_path)?;
    let git_members=archive::verify(&archive_path,identity)?;
    if git_members==0{return Err(err("Empty GitHub clone ciphertext"));}

    // Metadata from GitHub authenticated API is encrypted, not kept plain.
    let meta_stage=TempDir::new_in(output)?;
    let meta_root=meta_stage.path().join("metadata");
    private_dir(&meta_root)?;
    json_file(&meta_root.join("repository.json"),&remote)?;
    let refs=run_capture("git",&["-C",mirror.to_str()
          .ok_or_else(||err("Non-UTF8 Git mirror path"))?,
          "for-each-ref","--format=%(refname):%(objectname)"],None)?;
    let mut refs_file=File::create(meta_root.join("references.txt"))?;
    refs_file.write_all(&refs)?;refs_file.sync_all()?;drop(refs_file);
    let meta_folder=output.join("metadata").join("repositories").join(slug);
    private_dir(&meta_folder)?;
    let metadata_hash=format!("{:x}",Sha256::digest(serde_json::to_vec(&remote)?));
    let meta_path=meta_folder.join(format!("{hash}-{metadata_hash}-metadata.tar.gz.age"));
    if fs::symlink_metadata(&meta_path).is_err(){
        archive::create(&meta_root,&meta_path,recipient,
                        &format!("multi-backup/repositories/{slug}/metadata"))?;
    }
    verify_existing_archive(&meta_path)?;
    let meta_members=archive::verify(&meta_path,identity)?;
    if meta_members<2{return Err(err("Incomplete authenticated GitHub metadata"));}

    Ok(json!({"provider":"github","repository":slug,
        "fingerprint_sha256":hash,"encrypted":true,
        "git_archive":archive_path.display().to_string(),
        "metadata_archive":meta_path.display().to_string(),
        "git_members":git_members,"metadata_members":meta_members,
        "remote_modified":false,"verified":true}))
}

fn recovery_git(args:&[&str],cwd:&Path)->GithubResult<Vec<u8>>{
    let mut cmd=scoped_command("git")?;
    cmd.args(["-c","credential.helper=","-c","credential.helper=!gh auth git-credential",
            "-c","http.followRedirects=false","-c","core.hooksPath="])
        .args(args).current_dir(cwd);
    scoped_capture(cmd,8*1024*1024)
}

fn recovery_gh(method:&str,path:&str,body:Option<Value>)->GithubResult<Value>{
    if !matches!(method,"GET"|"POST"|"PUT")||!path.starts_with('/')||path.len()>4096||path.bytes().any(|b|b.is_ascii_control()||b==b'\\'){
        return Err(err("Invalid scoped GitHub API operation"));
    }
    let mut cmd=scoped_command("gh")?;
    cmd.args(["api","--hostname","github.com","--method",method,path]).stderr(Stdio::null()).stdout(Stdio::piped());
    if let Some(value)=body{
        cmd.args(["--input","-"]).stdin(Stdio::piped());
        let input=serde_json::to_vec(&value)?;
        if input.len()>65536{return Err(err("GitHub request exceeds limit"));}
        let mut child=cmd.spawn()?;
        let written=match child.stdin.take(){Some(mut pipe)=>pipe.write_all(&input),None=>Err(std::io::Error::other("Missing request pipe"))};
        if let Err(e)=written{let _=child.kill();let _=child.wait();return Err(e.into());}
        let mut out=Vec::new();
        let read=match child.stdout.take(){Some(pipe)=>pipe.take(2*1024*1024+1).read_to_end(&mut out),None=>Err(std::io::Error::other("Missing response pipe"))};
        if read.is_err()||out.len()>2*1024*1024{let _=child.kill();}
        let status=child.wait()?;read?;
        if !status.success()||out.len()>2*1024*1024{return Err(err("GitHub mutation refused or uncertain; inspect target, do not retry"));}
        if out.is_empty(){return Ok(Value::Null);}
        return Ok(serde_json::from_slice(&out)?);
    }
    Ok(serde_json::from_slice(&scoped_capture(cmd,2*1024*1024)?)?)
}

fn copy_recovery_tree(source:&Path,dest:&Path)->GithubResult<()>{
    let meta=fs::symlink_metadata(source)?;
    if meta.is_dir(){
        fs::create_dir_all(dest)?;
        for item in fs::read_dir(source)?{
            let item=item?;copy_recovery_tree(&item.path(),&dest.join(item.file_name()))?;
        }
    }else if meta.is_file(){fs::copy(source,dest)?;}
    else{return Err(err("Unsafe special Git archive member"))}
    Ok(())
}

fn pinned_git_refs(raw:&[u8])->GithubResult<Vec<(String,String)>>{
    let mut refs:Vec<(String,String)>=Vec::new();
    for line in std::str::from_utf8(raw)?.lines(){
        let mut parts=line.splitn(3,' ');
        let name=parts.next().unwrap_or("");
        let oid=parts.next().unwrap_or("");
        let sym=parts.next().unwrap_or("");
        if !(name.starts_with("refs/heads/")||name.starts_with("refs/tags/"))||name.len()>160||
            !name.is_ascii()||name.bytes().any(|b|b.is_ascii_whitespace()||b.is_ascii_control())||
            name.contains(':')||name.contains("..")||!sym.is_empty()||
            oid.len()!=40||!oid.bytes().all(|b|b.is_ascii_hexdigit()){
            return Err(err("Unsupported Git branch/tag ref, symbolic ref or object format"))
        }
        refs.push((name.into(),oid.to_ascii_lowercase()));
    }
    refs.sort();
    if refs.is_empty()||refs.len()>64||!refs.iter().any(|(n,_)|n.starts_with("refs/heads/"))||
        refs.windows(2).any(|p|p[0].0==p[1].0)||refs.iter().map(|(n,_)|2*n.len()+50).sum::<usize>()>10000{
        return Err(err("Recovery requires 1..64 bounded refs, at least one branch, no duplicates"))
    }
    Ok(refs)
}

fn prepare_clean_mirror(source:&Path,clean:&Path)->GithubResult<Vec<(String,String)>>{
    // Never use archived Git config, hooks, external object stores or
    // replacement objects. Only SHA-1 loose/pack data and refs are copied.
    for forbidden in ["shallow","commondir","objects/info/alternates","objects/info/http-alternates",
                      "info/grafts","refs/replace","lfs/objects"]{
        if fs::symlink_metadata(source.join(forbidden)).is_ok(){
            // An empty LFS directory is harmless, any other entry fails closed.
            if forbidden=="lfs/objects"&&fs::read_dir(source.join(forbidden))?.next().is_none(){continue}
            return Err(err("Unsupported shallow, alternate, graft, replacement or LFS object store"))
        }
    }
    fs::create_dir(clean)?;
    recovery_git(&["init","--bare","--object-format=sha1","--template="],clean)?;
    for item in fs::read_dir(source.join("objects"))?{
        let item=item?;let name=item.file_name();let n=name.to_str().ok_or("Non-UTF8 Git object directory")?;
        if n=="info"{continue}
        if n=="pack"{
            for pack in fs::read_dir(item.path())?{
                let pack=pack?;let name=pack.file_name();let n=name.to_str().ok_or("Non-UTF8 pack name")?;
                if n.ends_with(".promisor"){return Err(err("Partial Git clone is not a full backup"))}
                if !n.starts_with("pack-")||!matches!(n.rsplit('.').next(),Some("pack"|"idx"|"rev"|"bitmap")){
                    return Err(err("Unrecognized Git pack member"))
                }
                copy_recovery_tree(&pack.path(),&clean.join("objects/pack").join(name))?;
            }
        }else{
            if n.len()!=2||!n.bytes().all(|b|b.is_ascii_hexdigit()){return Err(err("Unrecognized loose Git object directory"))}
            copy_recovery_tree(&item.path(),&clean.join("objects").join(name))?;
        }
    }
    for file in ["refs","packed-refs","HEAD"]{
        let path=source.join(file);
        if fs::symlink_metadata(&path).is_ok(){copy_recovery_tree(&path,&clean.join(file))?;}
    }
    recovery_git(&["fsck","--full"],clean)?;
    let raw=recovery_git(&["for-each-ref","--format=%(refname) %(objectname) %(symref)","refs/heads","refs/tags"],clean)?;
    let refs=pinned_git_refs(&raw)?;
    for (name,_) in &refs{recovery_git(&["check-ref-format",name],clean)?;}
    Ok(refs)
}

fn remote_git_refs(raw:&[u8])->GithubResult<Vec<(String,String)>>{
    let mut refs=Vec::new();
    for line in std::str::from_utf8(raw)?.lines(){
        let (oid,name)=line.split_once('\t').ok_or("Invalid independent Git ref listing")?;
        if oid.len()!=40||!oid.bytes().all(|b|b.is_ascii_hexdigit())||name.len()>160{
            return Err(err("Invalid remote ref identity"))
        }
        refs.push((name.to_owned(),oid.to_ascii_lowercase()));
    }
    refs.sort();Ok(refs)
}

fn push_new_refs(clean:&Path,url:&str,refs:&[(String,String)])->GithubResult<()>{
    if !remote_git_refs(&recovery_git(&["ls-remote","--refs",url],clean)?)?.is_empty(){
        return Err(err("Remote repository not empty: refusing all writes"))
    }
    let mut args=vec!["push".to_owned(),"--atomic".into(),"--no-follow-tags".into()];
    // An empty expected value is a compare-and-swap assertion of absence,
    // never a lease to overwrite an existing ref.
    for (name,_) in refs{args.push(format!("--force-with-lease={name}:"));}
    args.push(url.into());
    for (name,_) in refs{args.push(format!("{name}:{name}"));}
    recovery_git(&args.iter().map(String::as_str).collect::<Vec<_>>(),clean)?;
    if remote_git_refs(&recovery_git(&["ls-remote","--refs",url],clean)?)?!=refs{
        return Err(err("Independent Git ref verification differs; inspect new repository"))
    }
    Ok(())
}

fn restore_single_remote(archive_path:&Path,identity:&Path,source:&str,target:&str,
                             expected_user_id:u64,confirm:&str)->GithubResult<Value>{
    let (_,source_name)=safe_slug(source)?;
    let (owner,name)=safe_slug(target)?;
    if source.eq_ignore_ascii_case(target)||!name.starts_with("restored-")||expected_user_id==0||
        confirm!=format!("NEW-GITHUB-PRIVATE:{owner}:{expected_user_id}:{name}"){
        return Err(err("Exact new private personal repository confirmation required"))
    }
    verify_existing_archive(archive_path)?;
    let prefix=format!("multi-backup/repositories/{source}/git/");
    let inv=archive::list(archive_path,identity)?;
    if inv.is_empty()||inv.iter().any(|m|!m.path.starts_with(&prefix)&&m.path.trim_end_matches('/')!=prefix.trim_end_matches('/')){
        return Err(err("Archive does not represent the pinned source repository"))
    }
    let stage=TempDir::new()?;
    let extracted=stage.path().join("source");
    if archive::extract(archive_path,identity,&extracted)?.len()!=inv.len(){
        return Err(err("Incomplete verified Git recovery"))
    }
    let mirror=extracted.join("multi-backup/repositories").join(source).join("git").join(format!("{source_name}.git"));
    let clean=stage.path().join("clean.git");
    let refs=prepare_clean_mirror(&mirror,&clean)?;
    let account=recovery_gh("GET","/user",None)?;
    if account["login"].as_str()!=Some(owner)||account["id"].as_u64()!=Some(expected_user_id){
        return Err(err("GitHub authenticated account is not the pinned personal owner"))
    }
    // API POST rejects an existing name; never PATCH an existing repository.
    let created=recovery_gh("POST","/user/repos",Some(json!({"name":name,"private":true,"auto_init":false,
        "has_issues":false,"has_projects":false,"has_wiki":false})))?;
    let id=created["id"].as_u64().filter(|v|*v!=0).ok_or("Missing new repository ID")?;
    if created["full_name"].as_str()!=Some(target)||created["private"].as_bool()!=Some(true)||
        created["owner"]["id"].as_u64()!=Some(expected_user_id){
        return Err(err("GitHub new repository identity differs; inspect manually"))
    }
    let path=format!("/repos/{target}/actions/permissions");
    recovery_gh("PUT",&path,Some(json!({"enabled":false})))?;
    if recovery_gh("GET",&path,None)?["enabled"].as_bool()!=Some(false){
        return Err(err("Cannot verify Actions disabled; no Git history pushed"))
    }
    let remote=recovery_gh("GET",&format!("/repos/{target}"),None)?;
    if remote["id"].as_u64()!=Some(id)||remote["private"].as_bool()!=Some(true){
        return Err(err("New private repository identity changed before push"))
    }
    let url=format!("https://github.com/{target}.git");
    push_new_refs(&clean,&url,&refs)?;
    let after=recovery_gh("GET",&format!("/repos/{target}"),None)?;
    if after["id"].as_u64()!=Some(id)||after["private"].as_bool()!=Some(true)||
        recovery_gh("GET",&path,None)?["enabled"].as_bool()!=Some(false){
        return Err(err("GitHub final repository security/identity verification failed"))
    }
    Ok(json!({"provider":"github","direction":"r-out","source_repository":source,"repository":target,
        "repository_id":id,"private":true,"actions_disabled":true,"new_ref_count":refs.len(),
        "independent_ref_readback":true,"create_only":true,"git_history_only":true,
        "metadata_lfs_restored":false,"stage":"preview"}))
}

#[cfg(test)]mod tests{
 use super::*;
 #[test]fn no_ambient_authority_or_shell(){
   assert!(scoped_command("git").is_err());
   assert!(scoped_command("gh").is_err());
   let d=tempfile::tempdir().unwrap();let token=d.path().join("token");
   fs::write(&token,b"synthetic-token-for-test-only").unwrap();
   use std::os::unix::fs::PermissionsExt;
   fs::set_permissions(&token,fs::Permissions::from_mode(0o600)).unwrap();
   with_scoped_auth(&token,||{
      assert!(scoped());assert!(!std::thread::spawn(scoped).join().unwrap());
      assert!(scoped_command("sh").is_err());
      assert!(scoped_command("gh")?.get_args().next().is_none());
      assert!(with_scoped_auth(&token,||Ok(())).is_err());
      Ok(())
   }).unwrap();
   assert!(scoped_command("git").is_err());
 }
 #[test]fn local_git_new_refs_and_independent_readback(){
   use std::os::unix::fs::PermissionsExt;
   let t=tempfile::tempdir().unwrap();let token=t.path().join("token");
   fs::write(&token,b"synthetic-token-for-test-only").unwrap();fs::set_permissions(&token,fs::Permissions::from_mode(0o600)).unwrap();
   with_scoped_auth(&token,||{
     let work=t.path().join("work");fs::create_dir(&work)?;
     recovery_git(&["init","--initial-branch=main","--template="],&work)?;
     fs::write(work.join("example.txt"),b"verified fixture")?;
     recovery_git(&["add","example.txt"],&work)?;
     recovery_git(&["-c","user.name=CI","-c","user.email=ci@example.invalid","commit","-m","fixture"],&work)?;
     recovery_git(&["tag","v1"],&work)?;
     let source=t.path().join("source.git");
     recovery_git(&["clone","--mirror",work.to_str().unwrap(),source.to_str().unwrap()],t.path())?;
     let clean=t.path().join("clean.git");let refs=prepare_clean_mirror(&source,&clean)?;
     assert_eq!(refs.len(),2);
     let remote=t.path().join("remote.git");fs::create_dir(&remote)?;
     recovery_git(&["init","--bare","--template="],&remote)?;
     push_new_refs(&clean,remote.to_str().unwrap(),&refs)?;
     assert!(push_new_refs(&clean,remote.to_str().unwrap(),&refs).is_err());
     assert_eq!(remote_git_refs(&recovery_git(&["ls-remote","--refs",remote.to_str().unwrap()],&clean)?)?,refs);
     Ok(())
   }).unwrap();
 }
}
