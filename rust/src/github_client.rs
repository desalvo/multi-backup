//! Rust-native GitHub mirror and read-only metadata backup, invoking the
//! official gh/git clients without shells or tokens in process arguments.
//! Remote deletion and organization write APIs are intentionally absent.
use crate::{archive, archive_management, journal};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{fs::{self, File}, io::{Read, Write}, path::Path, process::{Command, Stdio}};
use tempfile::TempDir;
use zeroize::Zeroizing;
use std::{cell::RefCell,path::PathBuf};
struct ScopedAuth{token:Zeroizing<String>,home:PathBuf}
thread_local!{static SCOPED_AUTH:RefCell<Option<ScopedAuth>>=const{RefCell::new(None)};}
fn scoped()->bool{SCOPED_AUTH.with(|s|s.borrow().is_some())}
fn with_scoped_auth<T>(token_file:&Path,operation:impl FnOnce()->GithubResult<T>)->GithubResult<T>{
    if scoped(){return Err(err("Nested GitHub credential scope denied"))}
    let raw=Zeroizing::new(crate::protected_config::read_owner_only(token_file,16384)?);
    let token=std::str::from_utf8(&raw)?.trim();
    if token.len()<16||token.len()>16000||!token.bytes().all(|b|b.is_ascii_graphic()){return Err(err("Invalid scoped GitHub token"))}
    let home=TempDir::new()?;
    SCOPED_AUTH.with(|s|*s.borrow_mut()=Some(ScopedAuth{token:Zeroizing::new(token.to_owned()),home:home.path().to_owned()}));
    struct Reset;
    impl Drop for Reset{fn drop(&mut self){SCOPED_AUTH.with(|s|{s.borrow_mut().take();});}}
    let _reset=Reset;operation()
}
fn scoped_command(program:&str)->Command{
    SCOPED_AUTH.with(|s|{
        let state=s.borrow();
        if let Some(auth)=state.as_ref(){
            let mut c=Command::new(if program=="git"{"/usr/bin/git"}else{"/usr/bin/gh"});
            c.env_clear().env("PATH","/usr/bin:/bin").env("LC_ALL","C").env("HOME",&auth.home)
             .env("GH_CONFIG_DIR",&auth.home).env("GH_HOST","github.com").env("GH_PROMPT_DISABLED","1")
             .env("GH_TOKEN",auth.token.as_str()).env("GIT_CONFIG_NOSYSTEM","1").env("GIT_CONFIG_GLOBAL","/dev/null")
             .env("GIT_TERMINAL_PROMPT","0").env("GIT_NO_REPLACE_OBJECTS","1")
             .env("GIT_LFS_SKIP_SMUDGE","1").env("GIT_ALLOW_PROTOCOL","https:file");
            c
        }else{Command::new(program)}
    })
}
/// Bind one short-lived token to a pinned account and repository. No token in
/// arguments or mutation of the parent process environment.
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


pub type GithubResult<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;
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
fn run_capture(program: &str, args: &[&str], cwd: Option<&Path>) -> GithubResult<Vec<u8>> {
    if !["gh", "git"].contains(&program) { return Err(err("Unauthorized helper executable")); }
    let mut command = scoped_command(program);
    command.args(args);
    if let Some(cwd) = cwd { command.current_dir(cwd); }
    command.stdin(Stdio::null()).stderr(Stdio::null());
    if scoped(){return scoped_capture(command,32*1024*1024)}
    let output = command.output()?;
    if !output.status.success() {
        // gh can include credentials or private information in stderr; never
        // include it in user-visible errors.
        return Err(err("Authenticated GitHub/Git command failed"));
    }
    if output.stdout.len() > 32 * 1024 * 1024 {
        return Err(err("GitHub API JSON exceeded response limit"));
    }
    Ok(output.stdout)
}
fn api(endpoint: &str) -> GithubResult<Value> {
    if !endpoint.starts_with('/') || endpoint.contains('\n') ||
       endpoint.contains('\r') || endpoint.contains('\\') ||
       endpoint.len() > 4096 {
        return Err(err("Invalid GitHub API path"));
    }
    if scoped(){return recovery_gh("GET",endpoint,None)}
    Ok(serde_json::from_slice(&run_capture("gh", &["api", endpoint], None)?)?)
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
        if values.len() < 100 { break; }
    }
    Ok(all)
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
/// Reusing an immutable encrypted archive is safe only after authenticating
/// its local SHA-256 sidecar. Never silently skip an existing corrupt shard.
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

fn checked_clone(slug: &str, into: &Path) -> GithubResult<()> {
    safe_slug(slug)?;
    if into.exists() { return Err(err("Git mirror staging directory already exists")); }
    let target = into.to_str().ok_or_else(|| err("Non-UTF8 mirror staging path"))?;
    if scoped(){
        let parent=into.parent().ok_or("Missing private clone parent")?;
        let url=format!("https://github.com/{slug}.git");
        recovery_git(&["clone","--mirror","--template=",&url,target],parent)?;
    }else{run_capture("gh", &["repo", "clone", slug, target, "--", "--mirror"], None)?;}
    if scoped(){recovery_git(&["fsck","--full"],into)?;}else{run_capture("git", &["-C", target, "fsck", "--full"], None)?;}
    // Git LFS content is not included by a plain --mirror clone. Fetch all
    // objects while online, or fail rather than producing an incomplete mirror.
    if scoped(){let url=format!("lfs.url=https://github.com/{slug}.git/info/lfs");recovery_git(&["-c",&url,"-c","lfs.allowincompletepush=false","lfs","fetch","--all","origin"],into)?;}
    else{let status = Command::new("git").args(["-C", target, "lfs", "fetch", "--all"])
        .stdout(Stdio::null()).stderr(Stdio::null()).status()?;
        if !status.success() { return Err(err("Unable to fetch all Git LFS objects")); }}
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
/// Keep only the most recent N *distinct* immutable Git snapshots.
/// It runs exclusively after successful journal finalization so no active
/// checkpoint can point to an archive being removed. Each deletion is
/// catalog-scoped and recorded by the audited local-only Rust delete path.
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
    let target = if max_runs == 0 { candidates.len() } else { max_runs.min(candidates.len()) };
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
        let status = Command::new("gh")
            .args(["api", &format!("/repos/{slug}/actions/runs/{id}/logs")])
            .stdout(Stdio::from(sink)).stderr(Stdio::null()).status();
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

pub fn backup_with_progress<F: FnMut(usize, usize, &str)>(
    output: &Path, recipient: &str, resume: bool, max_runs: usize,
    mut on_progress: F,
) -> GithubResult<Value> {
    if !recipient.starts_with("age1") || recipient.len() < 24 {
        return Err(err("A valid public age recipient is required"));
    }
    private_dir(output)?;
    // Rust's own schema-1 checkpoint remains fully readable by the Python
    // journal auditor. The native config is explicit, so do not accidentally
    // adopt an unrelated prior Python job with different backup switches.
    let config = json!({
        "recipient":recipient, "source":"github-native", "max_runs_per_repo":max_runs
    });
    let mut session = journal::Journal::start(&output.join(".state"), &config,
                                             !resume, resume)?;
    let user = api("/user")?;
    let login = user["login"].as_str().ok_or_else(|| err("GitHub authenticated login missing"))?;
    if login.len() > 100 { return Err(err("Unsafe GitHub login")); }
    let repositories = pages("/user/repos?affiliation=owner,collaborator,organization_member",
                             None, 5000)?;
    if repositories.is_empty() { return Err(err("No GitHub repositories available")); }
    let mut outcomes = Vec::new();
    let cycle = session.cycle()?.to_owned();
    let total = repositories.len();
    on_progress(0, total, "Repository GitHub enumerati");
    for (index, repo) in repositories.into_iter().enumerate() {
        let slug = repo["full_name"].as_str().ok_or_else(|| err("GitHub repository full_name missing"))?;
        safe_slug(slug)?;
        let step = format!("repo:{slug}:native");
        if session.done(&step) {
            outcomes.push(json!({"repository":slug,"resumed":true}));
            on_progress(index + 1, total, "Checkpoint repository riutilizzato");
            continue;
        }
        let stage = TempDir::new_in(output)?;
        let mirror = stage.path().join("git").join(format!("{}.git", slug.split('/').last().unwrap()));
        private_dir(mirror.parent().ok_or_else(|| err("Missing Git mirror parent"))?)?;
        checked_clone(slug, &mirror)?;
        let fp = fingerprint(&mirror)?;
        let permanent = output.join("repositories").join(slug).join("native-snapshots");
        private_dir(&permanent)?;
        let archive_name = format!("{fp}.tar.gz.age");
        let dest = permanent.join(archive_name);
        if !dest.exists() {
            archive::create(&stage.path().join("git"), &dest, recipient,
                &format!("multi-backup/repositories/{slug}/git"))?;
        }
        verify_existing_archive(&dest)?;
        let meta_stage = TempDir::new_in(output)?;
        let info = metadata_for(slug, meta_stage.path(), max_runs)?;
        let info_folder = meta_stage.path().join("repositories").join(slug);
        let meta_dest = output.join("metadata").join("cycles").join(&cycle)
            .join("repositories").join(slug).join("native-metadata.tar.gz.age");
        private_dir(meta_dest.parent().ok_or_else(|| err("Missing metadata destination parent"))?)?;
        if !meta_dest.exists() {
            archive::create(&info_folder, &meta_dest, recipient,
                &format!("multi-backup/repositories/{slug}"))?;
        }
        verify_existing_archive(&meta_dest)?;
        session.record(&step, &meta_dest)?;
        outcomes.push(json!({"repository":slug, "fingerprint":fp, "metadata":info}));
        on_progress(index + 1, total, "Mirror e metadati cifrati");
    }
    let result = json!({
        "schema":1, "backend":"github", "cycle":cycle, "account":login,
        "repositories":outcomes,
        // Optional read-denied resources are archived as omissions, not
        // fabricated as complete metadata. The native GUI surfaces them.
        "complete":outcomes.iter().all(|repo: &Value| {
            repo["resumed"] == true ||
            repo["metadata"]["metadata"].as_array().is_some_and(|items|
                items.iter().all(|item| item["ok"] == true))
        }),
        "remote_cleanup":"disabled"
    });
    let summary_dir = output.join("metadata").join("cycles").join(&cycle);
    private_dir(&summary_dir)?;
    json_file(&summary_dir.join("native-github-summary.json"), &result)?;
    session.record("native-summary",&summary_dir.join("native-github-summary.json"))?;
    session.finish()?;
    // The user's legacy default is five DISTINCT Git snapshots per repo.
    // Identical fingerprints are reused, never duplicated. Only successful,
    // verified snapshots are eligible for this post-finalization cleanup.
    let mut pruned = 0usize;
    for repo in result["repositories"].as_array()
        .ok_or_else(|| err("Missing final repository list"))? {
        let slug = repo["repository"].as_str()
            .ok_or_else(|| err("Missing snapshot repository slug"))?;
        pruned += enforce_snapshot_retention(output, slug, 5)?;
    }
    if pruned > 0 {
        on_progress(total, total,
            "Cancellazione controllata delle copie distinte eccedenti (audit locale)");
    }
    Ok(result)
}
/// Exact ONE-repository live GitHub B-In. Does not enumerate/modify other repos.
/// Git mirror (all refs + LFS) and sensitive metadata are encrypted separately.
pub fn backup_single_repository(output:&Path,recipient:&str,identity:&Path,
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

/// Restore full Git mirror into strictly NEW local directory; git fsck verifies
/// the restored object graph. Does not write/create a GitHub remote repository.
pub fn restore_single_offline(archive_path:&Path,identity:&Path,
                              destination:&Path,slug:&str)->GithubResult<Value>{
    safe_slug(slug)?;
    if !destination.is_absolute() || fs::symlink_metadata(destination).is_ok(){
        return Err(err("GitHub offline restore requires a NEW absolute directory"));
    }
    verify_existing_archive(archive_path)?;
    let inventory=archive::list(archive_path,identity)?;
    let prefix=format!("multi-backup/repositories/{slug}/git/");
    let root=prefix.trim_end_matches('/');
    if inventory.is_empty()||inventory.iter().any(|m|!m.path.starts_with(&prefix)&&m.path.trim_end_matches('/')!=root){
        return Err(err("Encrypted archive does not represent the requested repository"));
    }
    let parent=destination.parent().ok_or_else(||err("Missing restore parent"))?.canonicalize()?;
    let staging=TempDir::new_in(&parent)?;
    let recovered=staging.path().join("mirror");
    let expected=inventory.len();
    let members=archive::extract(archive_path,identity,&recovered)?;
    if expected!=members.len()||members.is_empty(){
        return Err(err("GitHub mirror member count failed verification"));
    }
    let repo_name=slug.rsplit('/').next().ok_or_else(||err("Invalid repo name"))?;
    let mirror=recovered.join("multi-backup").join("repositories")
        .join(slug).join("git").join(format!("{repo_name}.git"));
    if !mirror.is_dir(){return Err(err("Authenticated Git mirror missing in restore"));}
    run_capture("git",&["-C",mirror.to_str()
        .ok_or_else(||err("Non-UTF8 restored Git mirror"))?,"fsck","--full"],None)?;
    if fs::symlink_metadata(destination).is_ok(){return Err(err("Destination appeared during restore"));}
    fs::rename(&recovered,destination)?;
    Ok(json!({"provider":"github","repository":slug,"restored_members":members.len(),
        "full_git_fsck":true,"create_only_local_restore":true,
        "remote_repository_recreated":false}))
}


/// A deliberately narrow Git-only remote recovery. Archive metadata, hooks,
/// remotes, credentials and arbitrary config are NOT executed or restored.
/// Private repository in the authenticated personal account, Actions disabled,
/// no overwrite of existing repo or ref. LFS objects are excluded.
fn recovery_git(args:&[&str],cwd:&Path)->GithubResult<Vec<u8>>{
    let mut cmd=scoped_command("git");
    if !scoped(){for (key,_) in std::env::vars_os(){
        if key.to_string_lossy().to_ascii_uppercase().starts_with("GIT_"){cmd.env_remove(key);}
    }}
    cmd.env("GIT_CONFIG_NOSYSTEM","1").env("GIT_CONFIG_GLOBAL",if cfg!(windows){"NUL"}else{"/dev/null"})
        .env("GIT_TERMINAL_PROMPT","0").env("GIT_LFS_SKIP_SMUDGE","1").env("GIT_NO_REPLACE_OBJECTS","1")
        .env("GH_HOST","github.com")
        .args(["-c","credential.helper=","-c","credential.helper=!gh auth git-credential",
            "-c","http.followRedirects=false","-c","core.hooksPath="])
        .args(args).current_dir(cwd).stdin(Stdio::null()).stderr(Stdio::null());
    if scoped(){return scoped_capture(cmd,8*1024*1024)}
    let o=cmd.output()?;
    if !o.status.success()||o.stdout.len()>8*1024*1024{
        return Err(err("Isolated Git recovery command failed; inspect any newly created target"));
    }
    Ok(o.stdout)
}
fn recovery_gh(method:&str,path:&str,body:Option<Value>)->GithubResult<Value>{
    let mut cmd=scoped_command("gh");
    cmd.env("GH_HOST","github.com").env("GH_PROMPT_DISABLED","1")
        .args(["api","--hostname","github.com","--method",method,path])
        .stderr(Stdio::null()).stdout(Stdio::piped());
    if let Some(value)=body{
        cmd.args(["--input","-"]).stdin(Stdio::piped());
        let mut child=cmd.spawn()?;
        let written=child.stdin.take().ok_or("Missing GitHub input")?.write_all(&serde_json::to_vec(&value)?);
        if written.is_err(){let _=child.kill();}
        let out=child.wait_with_output()?;written?;
        if !out.status.success()||out.stdout.len()>2*1024*1024{
            return Err(err("GitHub create or security configuration refused/uncertain; inspect target, do not retry blindly"))
        }
        if out.stdout.is_empty(){return Ok(Value::Null)}
        return Ok(serde_json::from_slice(&out.stdout)?)
    }
    if scoped(){return Ok(serde_json::from_slice(&scoped_capture(cmd,2*1024*1024)?)?)}
    let out=cmd.stdin(Stdio::null()).output()?;
    if !out.status.success()||out.stdout.len()>2*1024*1024{return Err(err("GitHub identity or target inspection failed"))}
    Ok(serde_json::from_slice(&out.stdout)?)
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
pub fn restore_single_remote(archive_path:&Path,identity:&Path,source:&str,target:&str,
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

pub fn backup(output: &Path, recipient: &str, resume: bool, max_runs: usize)
    -> GithubResult<Value> {
    backup_with_progress(output, recipient, resume, max_runs, |_,_,_|{})
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn real_git_create_only_ref_roundtrip(){
        let tmp=tempfile::tempdir().unwrap();
        let work=tmp.path().join("work");fs::create_dir(&work).unwrap();
        recovery_git(&["init","--initial-branch=main","--template="],&work).unwrap();
        fs::write(work.join("example.txt"),b"verified fixture").unwrap();
        recovery_git(&["add","example.txt"],&work).unwrap();
        recovery_git(&["-c","user.name=CI","-c","user.email=ci@example.invalid","commit","-m","fixture"],&work).unwrap();
        recovery_git(&["tag","v1"],&work).unwrap();
        let source=tmp.path().join("original.git");
        recovery_git(&["clone","--mirror",work.to_str().unwrap(),source.to_str().unwrap()],tmp.path()).unwrap();
        // Archived config must never affect the clean mirror.
        fs::write(source.join("config"),b"[core]\n bare=true\n[remote \"origin\"]\n url=https://example.invalid/\n").unwrap();
        let clean=tmp.path().join("clean.git");
        let refs=prepare_clean_mirror(&source,&clean).unwrap();
        assert_eq!(refs.len(),2);
        let remote=tmp.path().join("remote.git");fs::create_dir(&remote).unwrap();
        recovery_git(&["init","--bare","--template="],&remote).unwrap();
        push_new_refs(&clean,remote.to_str().unwrap(),&refs).unwrap();
        assert!(push_new_refs(&clean,remote.to_str().unwrap(),&refs).is_err());
        assert_eq!(remote_git_refs(&recovery_git(&["ls-remote","--refs",remote.to_str().unwrap()],&clean).unwrap()).unwrap(),refs);
    }
    #[test] fn scoped_credentials_are_not_in_command_arguments_or_other_threads(){
        let t=tempfile::tempdir().unwrap();
        let token=t.path().join("token");fs::write(&token,b"synthetic-token-for-test-only").unwrap();
        #[cfg(unix)]{use std::os::unix::fs::PermissionsExt;fs::set_permissions(&token,fs::Permissions::from_mode(0o600)).unwrap();}
        with_scoped_auth(&token,||{
            assert!(scoped());assert!(!std::thread::spawn(scoped).join().unwrap());
            let cmd=scoped_command("gh");
            assert!(cmd.get_args().next().is_none());
            assert!(with_scoped_auth(&token,||Ok(())).is_err());
            Ok(())
        }).unwrap();assert!(!scoped());
    }
    #[test] fn rejects_unsafe_repo_slugs() {
        for value in ["../root","foo/../bar","foo","a/b/c","owner/\\bad","a/.","a/.."] {
            assert!(safe_slug(value).is_err(), "{value}");
        }
        assert_eq!(safe_slug("team/repo.name").unwrap(), ("team","repo.name"));
    }
    #[test] fn corrupt_or_unverified_existing_archive_never_reused() {
        let dir=tempfile::tempdir().unwrap();
        let item=dir.path().join("one.tar.gz.age");
        fs::write(&item, b"encrypted").unwrap();
        assert!(verify_existing_archive(&item).is_err());
        let checksum=std::path::PathBuf::from(format!("{}.sha256",item.display()));
        fs::write(&checksum, format!("{:x}  one.tar.gz.age\n",
            Sha256::digest(b"encrypted"))).unwrap();
        assert!(verify_existing_archive(&item).is_ok());
        fs::write(&item, b"modified!").unwrap();
        assert!(verify_existing_archive(&item).is_err());
    }
    #[test] fn retain_five_latest_distinct_snapshots_with_audit() {
        let tmp=tempfile::tempdir().unwrap();
        let root=tmp.path();
        let snapshots=root.join("repositories/team/sample/native-snapshots");
        fs::create_dir_all(&snapshots).unwrap();
        for index in 0..7 {
            let path=snapshots.join(format!("{index:064x}.tar.gz.age"));
            let body=format!("encrypted-{index}");
            fs::write(&path, body.as_bytes()).unwrap();
            fs::write(format!("{}.sha256", path.display()),
                format!("{:x}  snapshot.tar.gz.age\n",
                    Sha256::digest(body.as_bytes()))).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
        assert_eq!(enforce_snapshot_retention(root, "team/sample", 5).unwrap(), 2);
        let kept=fs::read_dir(&snapshots).unwrap().filter_map(Result::ok)
            .filter(|entry|entry.path().to_string_lossy().ends_with(".tar.gz.age"))
            .count();
        assert_eq!(kept,5);
        assert!(root.join(".state/archive-deletions.jsonl").is_file());
    }
    #[test] fn disallows_shell_program_execution() {
        assert!(run_capture("sh", &["-c","echo unsafe"], None).is_err());
        assert!(run_capture("bash", &["-c","echo unsafe"], None).is_err());
    }
}
