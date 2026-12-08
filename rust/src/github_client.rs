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
/// Retired direct provider entry points.
pub fn backup_single_scoped(_output:&Path,_recipient:&str,_identity:&Path,_slug:&str,_repo_id:u64,_user_id:u64,_token:&Path)->GithubResult<Value>{Err(err("Static GitHub execution retired; approved signed module required"))}
pub fn restore_single_scoped(_archive:&Path,_identity:&Path,_source:&str,_target:&str,_user_id:u64,_confirm:&str,_token:&Path)->GithubResult<Value>{Err(err("Static GitHub execution retired; approved signed module required"))}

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

/// Native CLI and desktop use a fixed private signed account provision.
pub fn backup_with_progress<F:FnMut(usize,usize,&str)>(output:&Path,recipient:&str,resume:bool,max_runs:usize,mut _progress:F)->GithubResult<Value>{
    use crate::{dynamic_plugins,dynamic_task::Role,protected_config};
    use serde::Deserialize;
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Provision{module_root:PathBuf,policy:PathBuf,host:PathBuf,module_digest:String,profile:PathBuf,
        output:PathBuf,identity:PathBuf,recipient:String,user_id:u64,max_runs:usize,timeout_seconds:u64}
    let path=std::env::var_os("MULTI_BACKUP_GITHUB_ACCOUNT_SIGNED_CONFIG").ok_or("Signed GitHub account provision required; no static fallback")?;
    let path=Path::new(&path);if !path.is_absolute()||path.canonicalize()?!=path{return Err(err("Canonical private GitHub provision required"));}
    let raw=Zeroizing::new(protected_config::read_owner_only(path,16384)?);
    let p:Provision=serde_json::from_slice(&raw)?;
    if p.output!=output||p.recipient!=recipient||p.max_runs!=max_runs||p.user_id==0||!(1..=1800).contains(&p.timeout_seconds){
        return Err(err("GitHub task differs from signed provision"));
    }
    let confirm=format!("GITHUB-ACCOUNT:{}:{}:{}:{}",p.user_id,output.display(),recipient,max_runs);
    let req=json!({"operation":"github-account-backup-v1","profile":p.profile,"output":output,"identity":p.identity,
        "recipient":recipient,"resume":resume,"max_runs":max_runs,"confirm":confirm});
    let v=dynamic_plugins::execute_local_pinned(&p.module_root,&p.policy,"github",Role::BackupInput,&p.host,
        &serde_json::to_vec(&req)?,std::time::Duration::from_secs(p.timeout_seconds),&p.module_digest)?;
    if v["plugin"]!="github"||v["direction"]!="b-in"||v["operation"]!="github-account-backup-v1"||
        v["account_id"].as_u64()!=Some(p.user_id)||v["encrypted"]!=true||v["remote_modified"]!=false||
        !v["repository_count"].as_u64().is_some_and(|n|n>0){
        return Err(err("Invalid signed GitHub account receipt; inspect checkpoint"));
    }
    Ok(v)
}
pub fn backup_single_repository(_output:&Path,_recipient:&str,_identity:&Path,_slug:&str)->GithubResult<Value>{
    Err(err("Static GitHub execution retired; approved signed module required"))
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
pub fn restore_single_remote(_archive_path:&Path,_identity:&Path,_source:&str,_target:&str,_user_id:u64,_confirm:&str)->GithubResult<Value>{
    Err(err("Static GitHub execution retired; approved signed module required"))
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
