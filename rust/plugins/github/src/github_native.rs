//! Signed GitHub execution: only exact per-task scoped credentials; no ambient CLI fallback.
//! Full-account backup/retention and unscoped restore are not compiled into this adapter.
use multi_backup_core::{archive,archive_management,journal};
use serde_json::{json,Value};
use sha2::{Digest,Sha256};
use std::{fs::{self,File},io::{Read,Write},path::{Path,PathBuf},process::{Command,Stdio},cell::RefCell};
use tempfile::TempDir;
use zeroize::Zeroizing;
type GithubResult<T>=Result<T,Box<dyn std::error::Error+Send+Sync>>;
struct ScopedAuth{token:Zeroizing<String>,home:PathBuf,public_only:bool}
thread_local!{static SCOPED_AUTH:RefCell<Option<ScopedAuth>>=const{RefCell::new(None)};}
fn scoped()->bool{SCOPED_AUTH.with(|s|s.borrow().is_some())}
fn with_scoped_auth<T>(token_file:&Path,operation:impl FnOnce()->GithubResult<T>)->GithubResult<T>{
    scoped_session(token_file,false,operation)
}

fn scoped_session<T>(token_file:&Path,public_only:bool,operation:impl FnOnce()->GithubResult<T>)->GithubResult<T>{
    if scoped(){return Err(err("Nested GitHub credential scope denied"))}
    let raw=Zeroizing::new(multi_backup_core::protected_config::read_owner_only(token_file,16384)?);
    let token=std::str::from_utf8(&raw)?.trim();
    if token.len()<16||token.len()>16000||!token.bytes().all(|b|b.is_ascii_graphic()){return Err(err("Invalid scoped GitHub token"))}
    let home=TempDir::new()?;
    SCOPED_AUTH.with(|s|*s.borrow_mut()=Some(ScopedAuth{token:Zeroizing::new(token.to_owned()),home:home.path().to_owned(),public_only}));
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
         .env("GIT_CONFIG_NOSYSTEM","1").env("GIT_CONFIG_GLOBAL","/dev/null")
         .env("GIT_TERMINAL_PROMPT","0").env("GIT_NO_REPLACE_OBJECTS","1")
         .env("GIT_LFS_SKIP_SMUDGE","1").env("GIT_ALLOW_PROTOCOL","https:file");
        // The metadata token never reaches git, its credential helper or LFS
        // in public-only mode. Private mirrors keep their existing GitHub scope.
        if program=="gh"||!auth.public_only{c.env("GH_TOKEN",auth.token.as_str());}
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
        let r=backup_single_repository(output,recipient,identity,slug,repo_id,None)?;
        let after=recovery_gh("GET",&format!("/repos/{slug}"),None)?;
        if after["id"].as_u64()!=Some(repo_id)||after["full_name"].as_str()!=Some(slug){return Err(err("GitHub source changed during backup"))}
        Ok(r)
    })
}

fn check_source(remote:&Value, slug:&str, repo_id:u64, public_owner:Option<u64>)->GithubResult<()>{
    if repo_id==0 || remote["id"].as_u64()!=Some(repo_id) || remote["full_name"].as_str()!=Some(slug){
        return Err(err("GitHub repository identity mismatch"));
    }
    if let Some(owner)=public_owner{
        if owner==0 || remote["owner"]["id"].as_u64()!=Some(owner) ||
           remote["private"].as_bool()!=Some(false) || remote["visibility"].as_str()!=Some("public"){
            return Err(err("Expected pinned public GitHub repository"));
        }
    }
    Ok(())
}

// Installation tokens cannot attest to a personal /user identity. A separate
// public-only grant binds the owner, repository ID and name. No account access.
pub fn backup_public_scoped(output:&Path,recipient:&str,identity:&Path,slug:&str,repo_id:u64,owner:u64,token:&Path)->GithubResult<Value>{
    safe_slug(slug)?;
    if repo_id==0||owner==0{return Err(err("Public GitHub pins required"))}
    scoped_session(token,true,||{
        let r=backup_single_repository(output,recipient,identity,slug,repo_id,Some(owner))?;
        check_source(&api(&format!("/repos/{slug}"))?,slug,repo_id,Some(owner))?;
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

fn pages(endpoint: &str, collection: Option<&str>, max: usize) -> GithubResult<Vec<Value>> {
    let mut all = Vec::new();
    for page in 1..=500 {
        let separator = if endpoint.contains('?') { '&' } else { '?' };
        let url = format!("{endpoint}{separator}per_page=100&page={page}");
        let response = api(&url)?;
        let values = match collection {
            Some(name) => response[name].as_array().ok_or_else(|| err("GitHub API collection missing"))?,
            None => response.as_array().ok_or_else(|| err("GitHub API array missing"))?,
        };
        if all.len().saturating_add(values.len()) > max {
            return Err(err("GitHub resource enumeration exceeded safety limit"));
        }
        all.extend(values.iter().cloned());
        if values.len() < 100 { return Ok(all); }
        if page==500{return Err(err("GitHub enumeration did not reach a final page"));}
    }
    Ok(all)
}
fn enforce_snapshot_retention(root: &Path, slug: &str, keep: usize)
    -> GithubResult<usize>
{
    safe_slug(slug)?;
    if keep == 0 { return Err(err("At least one distinct snapshot must be retained")); }
    let parent = root.join("repositories").join(slug).join("native-snapshots");
    if !parent.exists() { return Ok(0); }
    let mut entries = Vec::new();
    for item in fs::read_dir(&parent)? {
        let item = item?;
        let path = item.path();
        if !path.to_string_lossy().ends_with(".tar.gz.age") { continue; }
        let meta = fs::symlink_metadata(&path)?;
        if !meta.file_type().is_file() {
            return Err(err("Unsafe repository snapshot in retention catalog"));
        }
        entries.push((meta.modified()?, path));
    }
    // SystemTime ordering descending; retain the latest complete files.
    entries.sort_by(|a,b| b.0.cmp(&a.0));
    if entries.len() <= keep { return Ok(0); }
    // Preflight ALL older candidates before ANY local deletion. A corrupt
    // old archive must be preserved for manual recovery, not silently removed.
    for (_, path) in entries.iter().skip(keep) {
        verify_existing_archive(path)?;
        archive_management::plan(root, path)?;
    }
    let mut deleted = 0;
    for (_, path) in entries.iter().skip(keep) {
        let name = path.file_name().and_then(|n|n.to_str())
            .ok_or_else(|| err("Invalid snapshot file name"))?;
        archive_management::delete(root, path, name, false)?;
        deleted += 1;
    }
    Ok(deleted)
}

fn metadata_for(slug: &str, root: &Path, max_runs: usize) -> GithubResult<Value> {
    safe_slug(slug)?;
    let base = root.join("repositories").join(slug);
    private_dir(&base)?;
    let repo = api(&format!("/repos/{slug}"))?;
    json_file(&base.join("repository.json"), &repo)?;
    let resources: &[(&str, &str)] = &[
        ("branches","branches"),("tags","tags"),
        ("releases","releases"),("issues","issues"),
        ("pulls","pulls"),("actions/workflows","workflows"),
        ("actions/secrets","secrets_METADATA_ONLY"),
        ("actions/variables","variables_METADATA_ONLY"),
    ];
    let mut status = Vec::new();
    for (endpoint, name) in resources {
        // Only read-only metadata endpoints. A 403/404 is recorded as an
        // explicit omission, not falsified as an empty successful collection.
        match pages(&format!("/repos/{slug}/{endpoint}"),
                    if *endpoint=="actions/workflows" {Some("workflows")}
                    else if *endpoint=="actions/secrets" {Some("secrets")}
                    else if *endpoint=="actions/variables" {Some("variables")}
                    else {None}, 100_000) {
            Ok(items) => {
                json_file(&base.join(format!("{name}.json")), &json!(items))?;
                status.push(json!({"resource":name,"ok":true,"count":items.len()}));
            }
            Err(_) => status.push(json!({"resource":name,"ok":false,"reason":"API read failed"})),
        }
    }
    let candidates = pages(&format!("/repos/{slug}/actions/runs"), Some("workflow_runs"), 100_000)?;
    json_file(&base.join("ci-runs-candidates.json"), &json!(candidates))?;
    let ci_dir = base.join("ci").join("runs");
    private_dir(&ci_dir)?;
    let mut archived = 0usize;
    let mut rejected = Vec::new();
    let successful=candidates.iter().filter(|r|r["status"]=="completed"&&r["conclusion"]=="success").count();
    let target = if max_runs == 0 { successful } else { max_runs.min(successful) };
    for run in &candidates {
        if archived >= target { break; }
        if run["status"] != "completed" || run["conclusion"] != "success" {
            continue;
        }
        let Some(id) = run["id"].as_u64() else { continue };
        let where_to = ci_dir.join(id.to_string());
        private_dir(&where_to)?;
        json_file(&where_to.join("run.json"), run)?;
        // CI download is conservative: never count a run as complete when its
        // declared artifacts cannot be downloaded. An older run backfills it.
        let artifacts = api(&format!(
            "/repos/{slug}/actions/runs/{id}/artifacts?per_page=100"))?;
        let artifact_count = artifacts["total_count"].as_u64()
            .ok_or_else(|| err("Actions artifact inventory missing total_count"))?;
        if artifact_count > 0 {
            let directory = where_to.join("artifacts");
            private_dir(&directory)?;
            let Some(dest) = directory.to_str() else { return Err(err("Invalid CI artifact staging path")); };
            if run_capture("gh", &["run", "download", &id.to_string(),
                             "-R", slug, "--dir", dest], None).is_err() {
                rejected.push(id);
                continue;
            }
        }
        // Store run metadata for all successful candidates. Logs are
        // retrieved by a dedicated read-only GitHub API endpoint.
        // Archive logs directly to disk; never collect arbitrarily large
        // Actions log ZIPs in Rust process memory.
        let path = where_to.join("logs.zip");
        let sink = File::create(&path)?;
        let status = scoped_command("gh")?
            .args(["api", &format!("/repos/{slug}/actions/runs/{id}/logs")])
            .stdin(Stdio::null()).stdout(Stdio::from(sink)).stderr(Stdio::null()).status();
        if !matches!(status, Ok(s) if s.success()) ||
           fs::metadata(&path)?.len() == 0 {
            let _ = fs::remove_file(path);
            rejected.push(id);
            continue;
        }
        archived += 1;
    }
    if archived < target {
        return Err(err("CI backup shortfall: insufficient verified successful runs"));
    }
    let summary = json!({
        "backend":"github", "repository":slug,
        "ci_target":target, "ci_complete":archived, "ci_rejected":rejected,
        "metadata":status
    });
    json_file(&base.join("backup_status.json"), &summary)?;
    Ok(summary)
}

/// Full-account operation under the same isolated explicit token scope.
pub fn backup_account_scoped(output:&Path,recipient:&str,identity:&Path,resume:bool,max_runs:usize,user_id:u64,token:&Path)->GithubResult<Value>{
    if user_id==0||max_runs>100_000||!multi_backup_core::age_format::recipient_with_legacy(recipient,recipient.starts_with("age1")&&recipient.len()>=24){return Err(err("Explicit account backup scope required"));}
    with_scoped_auth(token,||{
        private_dir(output)?;
        let me=api("/user")?;
        if me["id"].as_u64()!=Some(user_id){return Err(err("GitHub backup principal mismatch"));}
        let login=me["login"].as_str().ok_or("Missing account login")?;
        let repos=pages("/user/repos?affiliation=owner,collaborator,organization_member",None,5000)?;
        let mut pinned=std::collections::BTreeMap::new();
        let mut ids=std::collections::BTreeSet::new();
        for r in repos{
            let slug=r["full_name"].as_str().ok_or("Missing repository slug")?;
            safe_slug(slug)?;
            let id=r["id"].as_u64().filter(|v|*v>0).ok_or("Missing repository ID")?;
            if !ids.insert(id)||pinned.insert(slug.to_owned(),id).is_some(){return Err(err("Duplicate GitHub repository identity"));}
        }
        if pinned.is_empty(){return Err(err("No GitHub repositories available"));}
        let config=json!({"recipient":recipient,"source":"github-signed-account-v1","user_id":user_id,"repositories":pinned,"max_runs_per_repo":max_runs});
        let mut session=journal::Journal::start(&output.join(".state"),&config,!resume,resume)?;
        let cycle=session.cycle()?.to_owned();
        let mut outcomes=Vec::new();
        for (slug,id) in &pinned{
            let check=||->GithubResult<()>{let v=api(&format!("/repos/{slug}"))?;
                if v["id"].as_u64()!=Some(*id)||v["full_name"].as_str()!=Some(slug.as_str()){return Err(err("GitHub pinned repository identity changed"));}Ok(())};
            check()?;
            let git_step=format!("repo:{slug}:git");let meta_step=format!("repo:{slug}:metadata");
            if session.done(&git_step)&&session.done(&meta_step){
                for step in [&git_step,&meta_step]{
                    let p=session.status()["steps"][step.as_str()]["path"].as_str().ok_or("Missing checkpoint archive")?;
                    let p=Path::new(p);if !p.starts_with(output){return Err(err("Checkpoint archive outside approved output"));}
                    verify_existing_archive(p)?;if archive::verify(p,identity)?==0{return Err(err("Empty resumed archive"));}
                }
                check()?;outcomes.push(json!({"repository":slug,"repository_id":id,"resumed":true}));continue;
            }
            let stage=TempDir::new_in(output)?;
            let mirror=stage.path().join("git").join(format!("{}.git",slug.rsplit('/').next().unwrap()));
            private_dir(mirror.parent().ok_or("Missing mirror parent")?)?;
            checked_clone(slug,&mirror)?;
            let fp=fingerprint(&mirror)?;
            let permanent=output.join("repositories").join(slug).join("native-snapshots");private_dir(&permanent)?;
            let dest=permanent.join(format!("{fp}.tar.gz.age"));
            if fs::symlink_metadata(&dest).is_err(){archive::create(&stage.path().join("git"),&dest,recipient,&format!("multi-backup/repositories/{slug}/git"))?;}
            verify_existing_archive(&dest)?;if archive::verify(&dest,identity)?==0{return Err(err("Empty Git archive"));}
            let meta_stage=TempDir::new_in(output)?;
            let info=metadata_for(slug,meta_stage.path(),max_runs)?;
            let meta_dest=output.join("metadata").join("cycles").join(&cycle).join("repositories").join(slug).join("native-metadata.tar.gz.age");
            private_dir(meta_dest.parent().ok_or("Missing metadata parent")?)?;
            if fs::symlink_metadata(&meta_dest).is_ok(){
                // An interrupted unrecorded metadata publication is uncertain.
                // Keep it intact; require Start instead of silently adopting it.
                return Err(err("Uncommitted metadata archive exists; preserve and inspect before starting a new cycle"));
            }
            archive::create(&meta_stage.path().join("repositories").join(slug),&meta_dest,recipient,&format!("multi-backup/repositories/{slug}"))?;
            verify_existing_archive(&meta_dest)?;if archive::verify(&meta_dest,identity)?==0{return Err(err("Empty metadata archive"));}
            check()?;session.record(&git_step,&dest)?;session.record(&meta_step,&meta_dest)?;
            outcomes.push(json!({"repository":slug,"repository_id":id,"fingerprint":fp,"metadata":info}));
        }
        let after=api("/user")?;if after["id"].as_u64()!=Some(user_id){return Err(err("GitHub principal changed"));}
        let summary=output.join("metadata").join("cycles").join(&cycle).join("native-github-summary.json");
        let complete=outcomes.iter().all(|v|v["resumed"]!=true&&v["metadata"]["metadata"].as_array().is_some_and(|a|a.iter().all(|r|r["ok"]==true)));
        let result=json!({"schema":1,"backend":"github","cycle":cycle,"account":login,"account_id":user_id,"repositories":outcomes,"complete":complete,"remote_cleanup":"disabled"});
        if fs::symlink_metadata(&summary).is_ok(){return Err(err("Uncommitted summary exists; inspect checkpoint"));}
        json_file(&summary,&result)?;session.record("native-summary",&summary)?;session.finish()?;
        let mut pruned=0;for slug in pinned.keys(){pruned+=enforce_snapshot_retention(output,slug,5)?;}
        Ok(json!({"plugin":"github","direction":"b-in","operation":"github-account-backup-v1","backend":"github","account_id":user_id,
            "cycle":cycle,"repository_count":pinned.len(),"summary":summary,"complete":complete,"encrypted":true,"remote_modified":false,"retention_pruned":pruned}))
    })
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
                                slug:&str,repo_id:u64,public_owner:Option<u64>)->GithubResult<Value>{
    safe_slug(slug)?;
    if !multi_backup_core::age_format::recipient_with_legacy(recipient,recipient.starts_with("age1")&&recipient.len()>=24){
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
    check_source(&remote,slug,repo_id,public_owner)?;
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
    cmd.args(["-c","credential.helper="]);
    if SCOPED_AUTH.with(|s|s.borrow().as_ref().is_some_and(|a|!a.public_only)){
        cmd.args(["-c","credential.helper=!gh auth git-credential"]);
    }
    cmd.args(["-c","http.followRedirects=false","-c","core.hooksPath="])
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

#[cfg(test)]
mod public_tests {
    use super::*;

    #[test]
    fn public_source_requires_all_pins() {
        let v = json!({"full_name":"a/b","id":9,"owner":{"id":4},"private":false,"visibility":"public"});
        assert!(check_source(&v, "a/b", 9, Some(4)).is_ok());
        assert!(check_source(&v, "a/B", 9, Some(4)).is_err());
        assert!(check_source(&v, "a/b", 8, Some(4)).is_err());
        assert!(check_source(&v, "a/b", 9, Some(5)).is_err());
        for (field, value) in [("private",json!(true)), ("visibility",json!("internal")), ("owner",Value::Null), ("private",Value::Null)] {
            let mut other = v.clone();
            other[field] = value;
            assert!(check_source(&other, "a/b", 9, Some(4)).is_err());
        }
    }

    #[test]
    fn public_git_and_lfs_inherit_no_authority() {
        let dir = TempDir::new().unwrap();
        let token = dir.path().join("token");
        let mut f = File::create_new(&token).unwrap();
        use std::os::unix::fs::PermissionsExt;
        f.set_permissions(fs::Permissions::from_mode(0o600)).unwrap();
        f.write_all(&[b'x'; 24]).unwrap();
        drop(f);
        scoped_session(&token, true, || {
            for program in ["gh","git"] {
                let cmd = scoped_command(program)?;
                assert_eq!(cmd.get_envs().any(|(k,v)| k=="GH_TOKEN" && v.is_some()), program=="gh");
            }
            Ok(())
        }).unwrap();
        assert!(scoped_command("gh").is_err());
    }

    // Only the genuine read-only lab invokes this test. Reuse an existing
    // snapshot within one private store, never through an overwrite request.
    #[test]
    #[ignore = "requires hosted GitHub public fixture"]
    fn public_reuse() {
        let root = PathBuf::from(std::env::var("MB_PUBLIC_LAB").unwrap());
        let target = root.join("reuse");
        let read = || backup_public_scoped(&target, &std::env::var("MB_RECIPIENT").unwrap(),
            &root.join("agekey"), "octocat/Hello-World", 1296269, 583231, &root.join("token")).unwrap();
        let a = read();
        let file = a["git_archive"].as_str().unwrap();
        let original = fs::read(file).unwrap();
        let b = read();
        assert_eq!(a["fingerprint_sha256"], b["fingerprint_sha256"]);
        assert_eq!(a["git_archive"], b["git_archive"]);
        assert!(fs::read(file).unwrap()==original);
    }
}
