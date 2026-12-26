//! Multi Backup unattended Rust agent (AFS first, extensible per-plugin).
//! No inbound listener. Pull = outbound TLS poll for approved local profiles;
//! push = locally initiated signed TLS upload. No Python or shell evaluation.
use multi_backup_core::{afs_volume::{self,VolumeJob,Execution},
    agent_protocol as wire,protected_config,execution_policy::{ExecutionLimits,ThrottledReader}};
use base64::{engine::general_purpose::STANDARD as B64,Engine as _};
use serde::{Serialize,Deserialize};
use serde_json::{json,Value};
use sha2::{Digest,Sha256};
use std::{
    collections::BTreeMap,
    env,fs::{self,File,OpenOptions},
    io::{Read,Seek,Write},
    path::{Path,PathBuf},
    time::Duration
};

type Res<T>=Result<T,String>;
#[derive(Clone,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    agent_id:String,user:String,server_url:String,
    signing_key:PathBuf,token_file:PathBuf,sequence_file:PathBuf,
    profiles_dir:PathBuf,spool_dir:PathBuf,
    #[serde(default)] limits:ExecutionLimits,
    /// Local operator ceiling across *all* concurrent upload processes.
    /// Never taken from a remote job path or user-controlled request body.
    #[serde(default)] max_host_transfer_bytes_per_sec:Option<u64>,
}
#[derive(Clone,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct AgentProfile {
    id:String,
    recipient:String,
    job:VolumeJob,
    #[serde(default)] enable_push:bool,
}
#[derive(Serialize)]
struct UploadManifest<'a> {
    backup_id:&'a str,
    profile_id:&'a str,
    profile_sha256:&'a str,
    provider:&'static str,
    cell:&'a str,
    volume:&'a str,
    encrypted_bytes:u64,
    recipient:&'a str,
    #[serde(skip_serializing_if="Option::is_none")]
    pull_job_id:Option<&'a str>,
    #[serde(skip_serializing_if="Option::is_none")]
    pull_lease_until_us:Option<i64>,
}
fn err<T:ToString>(value:T)->String{value.to_string()}
fn arguments(args:&[String])->Res<BTreeMap<String,String>>{
    let mut map=BTreeMap::new();
    let mut iter=args.iter();
    while let Some(key)=iter.next(){
        if !key.starts_with("--"){return Err(format!("Unexpected option {key}"));}
        let value=iter.next().ok_or_else(||format!("Missing value for {key}"))?;
        if value.starts_with("--")||map.insert(key.clone(),value.clone()).is_some(){
            return Err(format!("Unsafe or duplicate option {key}"));
        }
    }
    Ok(map)
}
fn required<'a>(m:&'a BTreeMap<String,String>,name:&str)->Res<&'a str>{
    m.get(name).map(String::as_str).ok_or_else(||format!("Missing {name}"))
}
fn path(m:&BTreeMap<String,String>,name:&str)->Res<PathBuf>{
    Ok(PathBuf::from(required(m,name)?))
}
fn private_file(file:&Path)->Res<Vec<u8>>{
    // Shared native core: bounded opened descriptor, strict 0600 on Unix,
    // no symlink-following or race between file metadata and read.
    protected_config::read_owner_only(file,65_536)
        .map_err(|_|"Unsafe or oversized owner-only agent credential".to_string())
}
fn atomic_private(path:&Path,bytes:&[u8])->Res<()>{
    let parent=path.parent().ok_or("Missing private configuration parent")?;
    if !parent.is_dir(){return Err("Private configuration parent does not exist".into());}
    let mut file=tempfile::NamedTempFile::new_in(parent).map_err(err)?;
    file.write_all(bytes).map_err(err)?;
    file.as_file().sync_all().map_err(err)?;
    #[cfg(unix)]{
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(file.path(),fs::Permissions::from_mode(0o600)).map_err(err)?;
    }
    file.persist(path).map_err(|e|err(e.error))?;
    Ok(())
}
/// First-use identities are never allowed to replace a path created by a
/// concurrent process between exists() and the temporary-file rename.
fn atomic_private_new(path:&Path,bytes:&[u8])->Res<()>{
    let parent=path.parent().ok_or("Missing private configuration parent")?;
    let mut file=tempfile::NamedTempFile::new_in(parent).map_err(err)?;
    file.write_all(bytes).map_err(err)?;
    file.as_file().sync_all().map_err(err)?;
    #[cfg(unix)]{
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(file.path(),fs::Permissions::from_mode(0o600)).map_err(err)?;
    }
    file.persist_noclobber(path).map_err(|e|err(e.error))?;
    Ok(())
}
fn init(opts:&BTreeMap<String,String>)->Res<()>{
    let agent_id=required(opts,"--id")?;
    let user=required(opts,"--user")?;
    let server_url=required(opts,"--server")?;
    if !wire::valid_id(agent_id)||!wire::valid_user(user)||!wire::valid_tls_endpoint(server_url){
        return Err("Agent identity or HTTPS endpoint invalid".into());
    }
    let location=path(opts,"--config")?;
    if location.exists(){return Err("Refusing to overwrite existing agent identity".into());}
    let parent=location.parent().ok_or("Missing config directory")?;
    let parent=fs::canonicalize(parent).map_err(err)?;
    #[cfg(unix)]{
        use std::os::unix::fs::PermissionsExt;
        if fs::metadata(&parent).map_err(err)?.permissions().mode()&0o077!=0{
            return Err("Agent config directory must be accessible only by its owner (0700)".into());
        }
    }
    let key=parent.join("agent-device-ed25519.key");
    let (secret,public)=wire::device_keypair();
    if key.exists(){return Err("Existing device key; refusing to rotate silently".into());}
    atomic_private_new(&key,&secret)?;
    let profiles=parent.join("profiles");
    let spool=parent.join("encrypted-spool");
    fs::create_dir_all(&profiles).map_err(err)?;
    fs::create_dir_all(&spool).map_err(err)?;
    #[cfg(unix)]{
        use std::os::unix::fs::PermissionsExt;
        for dir in [&profiles,&spool]{
            fs::set_permissions(dir,fs::Permissions::from_mode(0o700)).map_err(err)?;
        }
    }
    let cfg=Config{agent_id:agent_id.into(),user:user.into(),
        server_url:server_url.into(),signing_key:key,
        token_file:parent.join("agent-server-token.txt"),
        sequence_file:parent.join("agent-sequence.txt"),
        profiles_dir:profiles,spool_dir:spool,
        limits:ExecutionLimits::default(),
        max_host_transfer_bytes_per_sec:None};
    atomic_private_new(&location,&serde_json::to_vec_pretty(&cfg).map_err(err)?)?;
    println!("{}",serde_json::to_string_pretty(&json!({
        "agent_id":agent_id,"user":user,"public_key":public,
        "status":"pending server registration and admin approval",
        "next":"Have server administrator register this device public key and provide a high-entropy token in the private token_file; never transmit private key."
    })).map_err(err)?);
    Ok(())
}
fn load(opts:&BTreeMap<String,String>)->Res<Config>{
    let c:Config=serde_json::from_slice(&private_file(&path(opts,"--config")? )?).map_err(err)?;
    if !wire::valid_id(&c.agent_id)||!wire::valid_user(&c.user)||
       !wire::valid_tls_endpoint(&c.server_url){
        return Err("Invalid agent identity or HTTPS server endpoint".into());
    }
    c.limits.validate()?;
    if c.max_host_transfer_bytes_per_sec.is_some_and(|cap|cap<1024){
        return Err("Aggregate host upload cap must be >= 1024 bytes/s".into());
    }
    Ok(c)
}
/// Bind the job and its approval to one bounded read, including JSON whitespace.
struct ProfileSnapshot {
    profile: AgentProfile,
    sha256: String,
}
impl ProfileSnapshot {
    fn require_digest(&self, expected: &str) -> Res<()> {
        if self.sha256 != expected {
            return Err("Server job differs from locally approved profile".into());
        }
        Ok(())
    }
    fn require_current(&self, config: &Config) -> Res<()> {
        let current = profile(config, &self.profile.id)?;
        if current.sha256 != self.sha256 {
            return Err("Agent profile changed since admission, refusing operation".into());
        }
        Ok(())
    }
}
fn profile(config:&Config,id:&str)->Res<ProfileSnapshot>{
    if !wire::valid_id(id){return Err("Invalid approved profile identifier".into());}
    let location=config.profiles_dir.join(format!("{id}.json"));
    let body=zeroize::Zeroizing::new(protected_config::read_owner_only(&location,32*1024)
        .map_err(|_|"Unsafe, missing or oversized agent job profile".to_string())?);
    let p:AgentProfile=serde_json::from_slice(&body).map_err(err)?;
    if p.id!=id||p.job.id!=id||!multi_backup_core::age_format::recipient_with_legacy(&p.recipient,
       p.recipient.starts_with("age1")&&p.recipient.len()<=120&&p.recipient.bytes().all(|b|b.is_ascii_alphanumeric())){
        return Err("Invalid pinned agent volume profile".into());
    }
    match &p.job.execution{
        Execution::ManagedAgent{agent_id} if agent_id==&config.agent_id=>{},
        _=>return Err("Profile is not pinned to this exact agent ID".into()),
    };
    // Configured profile is trusted locally; remote job may only select this
    // exact profile and must provide matching profile_sha256 to start it.
    Ok(ProfileSnapshot{profile:p,sha256:wire::hex_sha(&body)})
}
fn credentials(config:&Config)->Res<(String,[u8;32])>{
    let token=String::from_utf8(private_file(&config.token_file)?)
        .map_err(err)?.trim_end_matches(['\r','\n']).to_owned();
    if token.len()<43||token.len()>256 ||token.chars().any(char::is_whitespace){
        return Err("Agent server token missing, weak or malformed".into());
    }
    let keybytes=zeroize::Zeroizing::new(private_file(&config.signing_key)?);
    let key:[u8;32]=keybytes.as_slice().try_into()
        .map_err(|_|"Invalid Ed25519 private key file")?;
    Ok((token,key))
}
fn next_sequence(config: &Config, comparison: bool) -> Res<u64> {
    let path = &config.sequence_file;
    let lock_path = path.with_extension("lock");
    if lock_path == *path { return Err("Invalid sequence path".into()); }
    let mut options = OpenOptions::new();
    options.write(true);
    #[cfg(unix)] {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600).custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    // Only the creator of a new lock may initialize a missing counter.
    // Once the lock exists, losing the sequence must never restart it at one.
    let (lock, first_use) = if comparison {
        (options.open(&lock_path).map_err(err)?, false)
    } else {
        match options.create_new(true).open(&lock_path) {
            Ok(file) => (file, true),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists =>
                (options.create_new(false).open(&lock_path).map_err(err)?, false),
            Err(e) => return Err(err(e)),
        }
    };
    fs2::FileExt::lock_exclusive(&lock).map_err(err)?;
    let check_lock = || -> Res<()> {
        let held = lock.metadata().map_err(err)?;
        let current = fs::symlink_metadata(&lock_path).map_err(err)?;
        if !current.is_file() || !held.is_file() || held.len() != 0 {
            return Err("Unsafe sequence lock".into());
        }
        #[cfg(unix)] {
            use std::os::unix::fs::MetadataExt;
            // SAFETY: geteuid has no arguments or preconditions.
            if held.uid() != unsafe { libc::geteuid() } || held.nlink() != 1
                || held.mode() & 0o022 != 0 || current.dev() != held.dev()
                || current.ino() != held.ino() {
                return Err("Unsafe sequence lock".into());
            }
        }
        Ok(())
    };
    check_lock()?;
    let old = match fs::symlink_metadata(path) {
        Err(e) if first_use && e.kind() == std::io::ErrorKind::NotFound => 0,
        Err(_) => return Err("Missing request sequence".into()),
        Ok(_) => {
            let bytes = protected_config::read_owner_only(path, 20)
                .map_err(|_| "Unsafe request sequence")?;
            if bytes.first() == Some(&b'0') || !bytes.iter().all(u8::is_ascii_digit) {
                return Err("Malformed request sequence".into());
            }
            std::str::from_utf8(&bytes).map_err(err)?.parse::<u64>().map_err(err)?
        }
    };
    let next = old.checked_add(1).ok_or("Agent request sequence exhausted")?;
    check_lock()?;
    if old == 0 { atomic_private_new(path, b"1")?; }
    else { atomic_private(path, next.to_string().as_bytes())?; }
    check_lock()?;
    fs2::FileExt::unlock(&lock).map_err(err)?;
    Ok(next)
}
fn signed_headers(config:&Config,method:&str,route:&str,
                  body_sha:&str,metadata:&[u8])->Res<(Vec<(String,String)>,wire::AgentProof)>{
    let (token,private)=credentials(config)?;
    let private=zeroize::Zeroizing::new(private);
    #[cfg(windows)]
    let sequence=if route == wire::copy::ROUTE {
        wire::copy::reserve_sequence(&config.sequence_file)?
    } else { next_sequence(config, false)? };
    #[cfg(not(windows))]
    let sequence=next_sequence(config, route == wire::copy::ROUTE)?;
    let proof=wire::sign(&private,method,route,&config.agent_id,
        &config.user,sequence,wire::now(),body_sha,metadata)?;
    Ok((vec![
        ("Authorization".into(),format!("Bearer {token}")),
        ("X-MB-Agent-Proof".into(),B64.encode(serde_json::to_vec(&proof).map_err(err)?)),
        ("X-MB-Agent-Metadata".into(),B64.encode(metadata)),
    ],proof))
}
/// Keep the worker-verified ciphertext descriptor through signing and transfer.
/// A later name lookup can invalidate the transfer, never redirect its input.
struct VerifiedSpool {
    path: PathBuf,
    file: File,
    original: fs::Metadata,
    sha256: String,
    volume_id: u32,
    plaintext_bytes: u64,
}
impl VerifiedSpool {
    fn check(&self) -> Res<()> {
        let current = fs::symlink_metadata(&self.path).map_err(err)?;
        let original = &self.original;
        if !current.is_file() || current.len() != original.len() || current.len() == 0 {
            return Err("Encrypted spool changed".into());
        }
        #[cfg(unix)] {
            use std::os::unix::fs::MetadataExt;
            if current.dev() != original.dev() || current.ino() != original.ino()
                || current.uid() != unsafe { libc::geteuid() } || current.nlink() != 1
                || current.mode() & 0o077 != 0 || current.ctime() != original.ctime()
                || current.ctime_nsec() != original.ctime_nsec() || current.mtime() != original.mtime()
                || current.mtime_nsec() != original.mtime_nsec() {
                return Err("Encrypted spool identity or metadata changed".into());
            }
        }
        Ok(())
    }
    fn verified(path: PathBuf, receipt: &Value) -> Res<Self> {
        let mut file = multi_backup_core::cloud_drive::private_cipher(&path).map_err(err)?;
        let original = file.metadata().map_err(err)?;
        let bytes = original.len();
        if bytes == 0 || receipt["ciphertext_bytes"].as_u64() != Some(bytes) {
            return Err("Signed AFS spool length mismatch".into());
        }
        let mut sha = Sha256::new();
        let mut buf = [0u8; 65536];
        let mut remaining = bytes;
        while remaining != 0 {
            let count = remaining.min(buf.len() as u64) as usize;
            file.read_exact(&mut buf[..count]).map_err(err)?;
            sha.update(&buf[..count]);
            remaining -= count as u64;
        }
        let sha256 = hex::encode(sha.finalize());
        if receipt["ciphertext_sha256"].as_str() != Some(sha256.as_str()) {
            return Err("Signed AFS spool digest mismatch".into());
        }
        file.rewind().map_err(err)?;
        let volume_id = receipt["volume_id"].as_u64().and_then(|v| u32::try_from(v).ok())
            .filter(|&v| v != 0).ok_or("Missing or invalid signed AFS volume ID")?;
        let plaintext_bytes = receipt["plaintext_bytes"].as_u64()
            .filter(|&v| v > 0 && v <= 32 * 1024 * 1024 * 1024)
            .ok_or("Invalid signed AFS plaintext size")?;
        let spool = Self { path, file, original, sha256, volume_id, plaintext_bytes };
        spool.check()?;
        Ok(spool)
    }
}
fn exact_response<T: serde::de::DeserializeOwned + PartialEq>(
    status: u16, required_status: u16, length: Option<u64>, reader: impl Read, expected: &T
) -> Res<()> {
    const LIMIT: u64 = 4096;
    if status != required_status {
        return Err("Unexpected HTTPS confirmation status".into());
    }
    let mut bytes = Vec::new();
    reader.take(LIMIT + 1).read_to_end(&mut bytes)
        .map_err(|_| "Incomplete HTTPS confirmation")?;
    // Deserialize directly from bytes. A Value intermediary would collapse
    // duplicate keys, and serde structs also accept positional JSON arrays.
    if bytes.len() > LIMIT as usize || length.is_some_and(|n| n != bytes.len() as u64)
        || bytes.iter().find(|b| !b.is_ascii_whitespace()) != Some(&b'{') {
        return Err("Invalid HTTPS confirmation envelope".into());
    }
    let receipt: T = serde_json::from_slice(&bytes)
        .map_err(|_| "Malformed HTTPS confirmation")?;
    if &receipt != expected {
        return Err("HTTPS confirmation does not match signed request".into());
    }
    Ok(())
}

fn verify_upload_response(status: u16, length: Option<u64>, reader: impl Read,
                          expected: &wire::UploadReceipt) -> Res<Value> {
    exact_response(status, 201, length, reader, expected)?;
    let receipt = expected;
    // Keep the existing CLI output minimal. Do not copy peer diagnostics,
    // agent identity or the metadata fingerprint to stdout.
    Ok(json!({"accepted":true,"backup_id":receipt.backup_id,
              "encrypted_bytes":receipt.encrypted_bytes}))
}

fn request(config:&Config,method:&str,route:&str,body:Option<(&VerifiedSpool,&str)>,
           metadata:&[u8],limits:&ExecutionLimits)->Res<Value>{
    limits.validate()?;
    limits.check_host()?;
    if !wire::valid_tls_endpoint(&config.server_url){
        return Err("Refusing non-HTTPS agent connection".into());
    }
    let expected=if let Some((spool,_))=body{
        spool.check()?;
        spool.sha256.clone()
    }else{wire::hex_sha(b"")};
    let (headers,proof)=signed_headers(config,method,route,&expected,metadata)?;
    let endpoint=format!("{}{}",config.server_url.trim_end_matches('/'),route);
    let read_seconds = if route == wire::copy::ROUTE {
        let q: wire::copy::Query = serde_json::from_slice(metadata).map_err(err)?;
        if !q.valid() { return Err("Invalid comparison metadata".into()); }
        q.server_seconds + 60
    } else { 300 };
    let agent=multi_backup_core::http_tls::agent_builder().timeout_connect(Duration::from_secs(20))
        .timeout_read(Duration::from_secs(read_seconds))
        .timeout_write(Duration::from_secs(300)).redirects(0).build();
    let mut r=agent.request(method,&endpoint);
    for (key,value) in headers {r=r.set(&key,&value);}
    if let Some((spool,id))=body{
        spool.check()?;
        let mut upload=ThrottledReader::new(
            (&spool.file).take(spool.original.len()),limits.clone())?;
        if let Some(rate)=config.max_host_transfer_bytes_per_sec{
            upload=upload.with_host_upload_budget(&config.spool_dir,rate).map_err(err)?;
        }
        let response=r.set("Content-Type","application/octet-stream")
            .set("Accept-Encoding","identity").send(upload).map_err(err)?;
        let receipt=wire::UploadReceipt::committed(&proof,id,spool.original.len());
        let length=response.header("Content-Length").map(str::parse::<u64>).transpose()
            .map_err(|_|"Invalid upload confirmation length")?;
        return verify_upload_response(response.status(),length,response.into_reader(),&receipt);
    }
    if route == wire::copy::ROUTE {
        let response = r.set("Accept-Encoding", "identity").call()
            .map_err(|_| "Remote copy unconfirmed, preserve the encrypted spool")?;
        let length = response.header("Content-Length").map(str::parse::<u64>).transpose()
            .map_err(|_| "Invalid copy confirmation length")?;
        exact_response(response.status(), 200, length, response.into_reader(),
                       &wire::copy::Match::for_query(&proof))?;
        return Ok(Value::Null);
    }
    r.call().map_err(err)?.into_json::<Value>().map_err(err)
}
/// Process-wide, crash-released slot permits. Each configured agent enforces
/// concurrent jobs across multiple CLI commands/processes, not only across
/// threads created by its own poll loop. Slots are files inside the private
/// agent spool directory, held open for the full backup+upload lifecycle.
struct SlotGuard(File);
impl Drop for SlotGuard {
    fn drop(&mut self){let _=fs2::FileExt::unlock(&self.0);}
}
fn acquire_slot(config:&Config,limits:&ExecutionLimits)->Res<SlotGuard>{
    limits.validate()?;
    let root=fs::canonicalize(&config.spool_dir).map_err(err)?;
    if !fs::symlink_metadata(&root).map_err(err)?.file_type().is_dir(){
        return Err("Unsafe agent concurrency directory".into());
    }
    for index in 0..limits.max_concurrent_jobs{
        let filename=root.join(format!(".backup-slot-{index:03}.lock"));
        let lock=OpenOptions::new().read(true).write(true).create(true)
            .open(&filename).map_err(err)?;
        if !fs::symlink_metadata(&filename).map_err(err)?.file_type().is_file(){
            return Err("Unsafe non-regular agent worker slot".into());
        }
        if fs2::FileExt::try_lock_exclusive(&lock).is_ok(){
            return Ok(SlotGuard(lock));
        }
    }
    Err("Agent concurrent job ceiling reached: no free worker slot".into())
}
fn upload_spool_path(root: &Path, id: &str) -> Res<PathBuf> {
    if !wire::copy::valid_digest(id) { return Err("Invalid backup ID".into()); }
    Ok(root.join(format!("pending-afs-{id}.age")))
}

// Agent init stores canonical drive names with the Win32 verbatim prefix.
// Convert only that form. Pinned checks the ordinary path and exact spelling.
#[cfg(windows)]
fn recovery_config(options: &BTreeMap<String,String>, id: &str)
    -> Res<(Config, Vec<wire::copy::Pinned>)>
{
    use wire::copy::Pinned;
    if !wire::valid_id(id) { return Err("Invalid approved profile identifier".into()); }
    let settings = Pinned::input(&path(options, "--config")?)?;
    let mut cfg = load(options).map_err(|_| "Invalid private agent settings")?;
    settings.check()?;
    for location in [&mut cfg.profiles_dir, &mut cfg.spool_dir, &mut cfg.signing_key,
                     &mut cfg.token_file, &mut cfg.sequence_file] {
        if let Some(raw) = location.to_str().and_then(|s| s.strip_prefix(r"\\?\")) {
            if !raw.as_bytes().get(1..3).is_some_and(|p| p == b":\\") {
                return Err("Invalid private agent location".into());
            }
            *location = PathBuf::from(raw);
        }
    }
    let inputs = vec![
        settings,
        Pinned::input(&cfg.profiles_dir.join(format!("{id}.json")))?,
        Pinned::input(&cfg.signing_key)?,
        Pinned::input(&cfg.token_file)?,
        // A retained upload has already acquired slot zero. Require a quiet
        // recovery window and never initialize lock files through an alias.
        Pinned::lock(&cfg.spool_dir.join(".backup-slot-000.lock"))?,
    ];
    Ok((cfg, inputs))
}

/// A positive comparison is never an upload receipt. Keep the local copy
/// even on success. No job execution, decryption or ciphertext transmission.
fn reconcile(options: &BTreeMap<String,String>, profile_id: &str, id: &str, server_seconds: u64) -> Res<Value> {
    use wire::copy;
    if !copy::valid_digest(id) { return Err("Invalid backup ID".into()); }
    #[cfg(windows)]
    let (cfg, inputs) = recovery_config(options, profile_id)?;
    #[cfg(not(windows))]
    let cfg = load(options)?;
    let config = &cfg;
    let path = upload_spool_path(&config.spool_dir, id)?;
    #[cfg(not(windows))]
    copy::private_root(&config.spool_dir)?;
    let snapshot = profile(config, profile_id).map_err(|_| "Invalid recovery profile")?;
    #[cfg(not(windows))]
    let _slot = acquire_slot(config, &config.limits)?;
    #[cfg(not(windows))]
    let local = copy::Snapshot::read(path, None, &config.limits,
                                     config.limits.max_transfer_bytes_per_sec, || false)?;
    #[cfg(windows)]
    let local = copy::Snapshot::read_for_agent(path, &config.limits)?;
    let check = || -> Res<()> {
        #[cfg(windows)]
        for input in &inputs { input.check()?; }
        snapshot.require_current(config)?;
        local.check()?;
        Ok(())
    };
    let p = &snapshot.profile;
    let query = copy::Query {
        server_seconds,
        schema: 1,
        backup_id: id.into(),
        profile_id: p.id.clone(),
        profile_sha256: snapshot.sha256.clone(),
        source_sha256: copy::source_hash(&p.job.cell, &p.job.volume, &p.recipient),
        encrypted_bytes: local.len_bytes(),
        ciphertext_sha256: local.sha256.clone(),
    };
    if !query.valid() { return Err("Invalid comparison metadata".into()); }
    check()?;
    let meta = serde_json::to_vec(&query).map_err(err)?;
    request(config, "POST", copy::ROUTE, None, &meta, &config.limits)?;
    check()?;
    Ok(json!({"registered_copy_matches":true, "local_retained":true,
              "backup_id":id, "encrypted_bytes":local.len_bytes()}))
}

fn age_encrypt_to_spool(config:&Config,p:&AgentProfile,limits:&ExecutionLimits,
                        upload_id: Option<&str>)->Res<VerifiedSpool>{
    use multi_backup_core::{dynamic_plugins,dynamic_task::Role};
    #[derive(Deserialize)]#[serde(deny_unknown_fields)]
    struct Provision{module_root:PathBuf,policy:PathBuf,host:PathBuf,module_digest:String,
        profiles_dir:PathBuf,timeout_seconds:u64}
    limits.validate()?;limits.check_host()?;
    let path=env::var_os("MULTI_BACKUP_AFS_AGENT_SIGNED_CONFIG").ok_or("Signed AFS agent provision required; no static fallback")?;
    let path=Path::new(&path);
    if !path.is_absolute()||path.canonicalize().map_err(err)?!=path{return Err("Canonical private agent provision required".into());}
    let raw=zeroize::Zeroizing::new(protected_config::read_owner_only(path,16384).map_err(err)?);
    let q:Provision=serde_json::from_slice(&raw).map_err(err)?;
    if !(1..=1800).contains(&q.timeout_seconds)||q.profiles_dir.canonicalize().map_err(err)?!=q.profiles_dir{
        return Err("Invalid signed agent deadline or profile directory".into());
    }
    let signed_profile=q.profiles_dir.join(format!("{}.json",p.id));
    let spool=config.spool_dir.canonicalize().map_err(err)?;
    let target=match upload_id {
        Some(id) => upload_spool_path(&spool, id)?,
        None => spool.join(format!("pending-afs-{}.age",hex::encode(rand::random::<[u8;16]>())))
    };
    let req=json!({"operation":"afs-agent-dump-v1","profile":signed_profile,"agent_id":config.agent_id,
        "job":p.job,"recipient":p.recipient,"destination":target,"limits":limits});
    let v=dynamic_plugins::execute_local_pinned(&q.module_root,&q.policy,"afs",Role::BackupInput,&q.host,
        &serde_json::to_vec(&req).map_err(err)?,Duration::from_secs(q.timeout_seconds),&q.module_digest).map_err(err)?;
    if v["plugin"]!="afs"||v["direction"]!="b-in"||v["operation"]!="afs-agent-dump-v1"||
        v["agent_id"]!=config.agent_id||v["recipient"]!=p.recipient||
        v["destination"]!=json!(target)||v["encrypted"]!=true||v["producer_exit_verified"]!=true||
        v["create_only_local"]!=true||v["remote_modified"]!=false{return Err("Signed AFS agent receipt mismatch".into());}
    VerifiedSpool::verified(target,&v)
}
fn push(config:&Config,snapshot:&ProfileSnapshot,limits:&ExecutionLimits,
        lease:Option<(&str,i64)>)->Res<()>{
    let p=&snapshot.profile;
    if !p.enable_push&&lease.is_none() {return Err("This agent profile has push disabled".into());}
    // Only the poll path supplies a validated lease and pre-intersected limits.
    let effective=if lease.is_some(){
        limits.clone() // Already intersected with server policy by signed poll.
    }else{
        let policy=request(config,"GET","/api/agents/policy",None,b"",limits)?;
        if policy["approved"]!=true{return Err("Agent is not approved".into());}
        let server:ExecutionLimits=serde_json::from_value(
            policy.get("limits").cloned().ok_or("Missing server resource policy")?
        ).map_err(err)?;
        ExecutionLimits::strictest(&server,&config.limits)?
    };
    let _worker_slot=acquire_slot(config,&effective)?;
    snapshot.require_current(config)?;
    // Give the local spool the remote ID before any network upload so a
    // restart after ACK loss needs neither a sidecar nor a second dump.
    let id=hex::encode(rand::random::<[u8;32]>());
    let encrypted=age_encrypt_to_spool(config,p,&effective,Some(&id))?;
    upload_verified(config,snapshot,&effective,lease,&encrypted,&id)
}
fn upload_verified(config:&Config,snapshot:&ProfileSnapshot,limits:&ExecutionLimits,
                   lease:Option<(&str,i64)>,encrypted:&VerifiedSpool,id:&str)->Res<()>{
    let p=&snapshot.profile;
    let size=encrypted.original.len();
    let manifest=UploadManifest{backup_id:id,profile_id:&p.id,
        profile_sha256:&snapshot.sha256,provider:"afs",
        cell:&p.job.cell,volume:&p.job.volume,encrypted_bytes:size,
        recipient:&p.recipient,pull_job_id:lease.map(|l|l.0),pull_lease_until_us:lease.map(|l|l.1)};
    let meta=serde_json::to_vec(&manifest).map_err(err)?;
    // A changed or withdrawn profile must leave the ciphertext for review.
    let result=snapshot.require_current(config).and_then(|_|{
        request(config,"POST","/api/agents/upload",Some((encrypted,id)),&meta,limits)
    });
    match result{
        Ok(result)=>{
            encrypted.check()?;
            fs::remove_file(&encrypted.path).map_err(err)?;
            println!("{}",result);
            Ok(())
        },
        Err(error)=>{
            eprintln!("Upload stopped. Keep the private spool and use reconcile before retrying.");
            Err(error)
        }
    }
}
fn poll(config:&Config,once:bool,interval:u64)->Res<()>{
    if !(10..=3600).contains(&interval){return Err("Poll seconds must be 10..3600".into());}
    loop{
        match request(config,"GET","/api/agents/poll",None,wire::LEASE_POLL,&config.limits){
            Ok(json)=>{
                if json["approved"]!=true {return Err("Agent is not approved by server".into());}
                let server_limits:ExecutionLimits=serde_json::from_value(
                    json.get("limits").cloned().ok_or(
                        "Server poll omitted mandatory resource limits")?
                    ).map_err(err)?;
                let effective=ExecutionLimits::strictest(&server_limits,&config.limits)?;
                if let Some(jobs)=json["jobs"].as_array(){
                    let mut ready=Vec::new();
                    for job in jobs{
                        let id=job["profile_id"].as_str().ok_or("Missing profile")?;
                        let snapshot=profile(config,id)?;
                        snapshot.require_digest(job["profile_sha256"].as_str().unwrap_or(""))?;
                        let task=job["job_id"].as_str().ok_or("Missing pull lease ID")?;
                        if task.len()!=64||!task.bytes().all(|b|b.is_ascii_hexdigit()){
                            return Err("Invalid remote pull ID".into());
                        }
                        let deadline=job["lease_until_us"].as_i64().filter(|v|*v>0)
                            .ok_or("Missing pull lease generation")?;
                        ready.push((snapshot,task.to_owned(),deadline));
                    }
                    // Distinct AFS volumes are independent streams. Bounded
                    // parallel workers cannot split an individual vos dump.
                    // Each upload carries its own signed nonce and a lease ID.
                    let max=effective.max_concurrent_jobs as usize;
                    std::thread::scope(|scope|->Res<()>{
                        for group in ready.chunks(max){
                            let mut handles=Vec::new();
                            for (snapshot,task,deadline) in group{
                                let l=effective.clone();
                                handles.push(scope.spawn(move||
                                    push(config,snapshot,&l,Some((task,*deadline)))));
                            }
                            for worker in handles{
                                worker.join().map_err(|_|"Agent worker panicked")??;
                            }
                        }
                        Ok(())
                    })?;
                }
            },
            Err(e)=>eprintln!("Agent poll failed (no job will run): {e}"),
        }
        if once {return Ok(());}
        std::thread::sleep(Duration::from_secs(interval));
    }
}
fn run()->Res<()>{
    let args:Vec<_>=env::args().skip(1).collect();
    if args.len()==1&&args[0]=="--version"{
        println!("multi-backup-agent {}-r057-native-preview (build {})",env!("CARGO_PKG_VERSION"),match option_env!("GITHUB_SHA"){Some(v)=>v,None=>"local"});return Ok(());
    }
    if args.is_empty(){return Err("Usage: multi-backup-agent compare-retained --spool-dir DIR --export-dir DIR --backup-id HEX or init|status|preview|run|push|poll|reconcile [--config FILE] [--profile ID] [--backup-id HEX] [--server-seconds 240..3600]".into());}
    let cmd=&args[0];let opts=arguments(&args[1..])?;
    match cmd.as_str(){
        "init"=>init(&opts),
        "status"=>{
            let cfg=load(&opts)?;
            println!("{}",serde_json::to_string_pretty(&json!({
                "agent_id":cfg.agent_id,"user":cfg.user,"server":cfg.server_url,
                "mode":"agent-outbound-push-or-pull",
                "token_configured":cfg.token_file.exists(),
                "server_approval":"must be confirmed via signed poll",
                "max_host_transfer_bytes_per_sec":cfg.max_host_transfer_bytes_per_sec
            })).map_err(err)?);Ok(())
        }
        "preview"=>{
            let cfg=load(&opts)?;
            let profile_id=required(&opts,"--profile")?;
            let snapshot=profile(&cfg,profile_id)?;
            let mut job=snapshot.profile.job;
            job.execution=Execution::Local;
            let command=afs_volume::plan(&job)?;
            let profile_sha256=snapshot.sha256;
            println!("{}",serde_json::to_string_pretty(&json!({
                "agent_id":cfg.agent_id,
                "profile_id":profile_id,
                "profile_sha256":profile_sha256,
                "requires_admin_approval":true,
                "command_plan":command
            })).map_err(err)?);
            Ok(())
        }
        "run"=>{
            let cfg=load(&opts)?;let p=profile(&cfg,required(&opts,"--profile")?)?;
            let _worker_slot=acquire_slot(&cfg,&cfg.limits)?;
            p.require_current(&cfg)?;
            let outfile=age_encrypt_to_spool(&cfg,&p.profile,&cfg.limits,None)?;
            if opts.get("--json").is_some_and(|v|v=="true") {
                println!("{}",json!({"profile_sha256":p.sha256,"volume_id":outfile.volume_id,
                    "plaintext_bytes":outfile.plaintext_bytes,"ciphertext_bytes":outfile.original.len(),
                    "ciphertext_sha256":outfile.sha256,"encrypted":true,"uploaded":false}));
            } else {
                println!("Encrypted standalone AFS volume dump: {}",outfile.path.display());
            }
            Ok(())
        }
        "compare-retained"=>{
            if opts.keys().any(|k| !matches!(k.as_str(), "--spool-dir" | "--export-dir" | "--backup-id")) {
                return Err("Unexpected offline comparison option".into());
            }
            let bytes=wire::copy::compare_retained(&path(&opts,"--spool-dir")?,
                &path(&opts,"--export-dir")?,required(&opts,"--backup-id")?,||false)
                .map_err(|_|"Local copies unconfirmed. Keep both files.".to_string())?;
            println!("{}",json!({"local_bytes_match":true,"encrypted_bytes":bytes,
                                "both_retained":true,"registry_checked":false}));
            Ok(())
        },
        "reconcile"=>{
            if opts.keys().any(|k| !matches!(k.as_str(), "--profile" | "--config" | "--backup-id" | "--server-seconds")) {
                return Err("Unexpected comparison option".into());
            }
            let seconds = wire::copy::seconds(opts.get("--server-seconds").map(String::as_str))?;
            println!("{}",reconcile(&opts,required(&opts,"--profile")?,required(&opts,"--backup-id")?,seconds)?);
            Ok(())
        },
        "push"=>{
            let cfg=load(&opts)?;
            let snapshot=profile(&cfg,required(&opts,"--profile")?)?;
            push(&cfg,&snapshot,&cfg.limits,None)
        },
        "poll"=>{
            let interval=opts.get("--poll-seconds").map(|x|x.parse::<u64>().map_err(err))
                .transpose()?.unwrap_or(60);
            let once=opts.get("--once").is_some_and(|v|v=="true");
            poll(&load(&opts)?,once,interval)
        }
        _=>Err("Unknown agent subcommand".into())
    }
}
fn main(){if let Err(error)=run(){eprintln!("Agent error: {error}");std::process::exit(1)}}


#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn copy_checks_never_authorize_cleanup_or_another_query() {
        let root = Path::new("root");
        let id = "e".repeat(64);
        assert_eq!(upload_spool_path(root, &id).unwrap(), root.join(format!("pending-afs-{id}.age")));
        for bad in ["", "../backup", &"e".repeat(32), &"e".repeat(65), &"A".repeat(64)] {
            assert!(upload_spool_path(root, bad).is_err());
        }
        let proof=wire::sign(&[9;32],"POST",wire::copy::ROUTE,"test-one","operator",
            32,wire::now(),&wire::hex_sha(b""),b"query").unwrap();
        let reply=wire::copy::Match::for_query(&proof);
        let valid=serde_json::to_vec(&reply).unwrap();
        let upload=wire::UploadReceipt::committed(&proof,&id,5000);
        let other=serde_json::to_vec(&upload).unwrap();
        assert!(exact_response(200,200,None,&valid[..],&reply).is_ok());
        assert!(exact_response(201,200,None,&valid[..],&reply).is_err());
        assert!(exact_response(200,200,None,&other[..],&reply).is_err());
        assert!(verify_upload_response(201,None,&valid[..],&upload).is_err());
        for (key,bad) in [("schema",json!(2)),("registered_copy_matches",json!(false)),
                ("agent_id",json!("other")),("sequence",json!(33)),
                ("query_sha256",json!(wire::hex_sha(b"other"))),("accepted",json!(true))] {
            let mut value=serde_json::to_value(&reply).unwrap();
            value[key]=bad;
            assert!(exact_response(200,200,None,value.to_string().as_bytes(),&reply).is_err());
        }
    }

    #[test]
    fn only_a_complete_exact_created_receipt_confirms_the_signed_upload() {
        let proof=wire::sign(&[9;32],"POST","/api/agents/upload","test-one","operator",
            32,wire::now(),&wire::hex_sha(b"cipher"),b"manifest").unwrap();
        let expected=wire::UploadReceipt::committed(&proof,&"a".repeat(64),6);
        let valid=serde_json::to_string(&expected).unwrap();
        let check=|s:u16,b:&str|verify_upload_response(s,None,b.as_bytes(),&expected);
        assert!(check(201,&valid).is_ok());
        for status in [200,202,204,302,409,503] {
            assert!(check(status,&valid).is_err());
        }
        assert!(verify_upload_response(201,Some(valid.len() as u64+1),
            valid.as_bytes(),&expected).is_err());
        for bad in ["","{}","null","[]","{\"accepted\":false}",&valid[..valid.len()-1],
            &format!("{valid}{{}}"),&format!("{valid}{}", " ".repeat(4096)),
            &valid.replacen('{',"{\"accepted\":true,",1)] {
            assert!(check(201,bad).is_err());
        }
        for (field,wrong) in [("schema",json!(2)),("agent_id",json!("test-two")),
            ("sequence",json!(33)),("accepted",json!(false)),("backup_id",json!("b".repeat(64))),
            ("encrypted_bytes",json!(7)),("ciphertext_sha256",json!("0".repeat(64))),
            ("metadata_sha256",json!(wire::hex_sha(b"other lease"))),("extra",json!(true))] {
            let mut item=serde_json::to_value(&expected).unwrap();
            item[field]=wrong;
            assert!(check(201,&item.to_string()).is_err());
            if field!="extra" {
                item.as_object_mut().unwrap().remove(field);
                assert!(check(201,&item.to_string()).is_err());
            }
        }
    }

    // Test harness only. A real age file replaces the external AFS producer.
    // Use the normal private profile, proof, HTTPS client and cleanup path.
    #[cfg(any(unix, windows))]
    #[test]
    #[ignore = "requires disposable loopback TLS and PostgreSQL test server"]
    fn loopback_agent_upload() {
        let root=PathBuf::from(env::var_os("MB_TEST_DIR").unwrap());
        let case=env::var("MB_TEST_CASE").unwrap();
        let port=env::var("MB_TEST_PORT").unwrap().parse::<u16>().unwrap();
        let cfg=Config{
            agent_id:env::var("MB_TEST_AGENT").unwrap(),user:"operator".into(),
            server_url:format!("https://127.0.0.1:{port}"),
            signing_key:root.join("key"),token_file:root.join("token"),
            sequence_file:root.join("sequence"),profiles_dir:root.clone(),
            spool_dir:root.clone(),limits:ExecutionLimits::default(),
            max_host_transfer_bytes_per_sec:None,
        };
        let snapshot=profile(&cfg,"daily").unwrap();
        let path=upload_spool_path(&root,&env::var("MB_TEST_BACKUP").unwrap()).unwrap();
        let data=fs::read(&path).unwrap();
        let encrypted=VerifiedSpool::verified(path.clone(),&json!({
            "ciphertext_sha256":wire::hex_sha(&data),"ciphertext_bytes":data.len(),
            "volume_id":7,"plaintext_bytes":42
        })).unwrap();
        let poll_server=||request(&cfg,"GET","/api/agents/poll",None,wire::LEASE_POLL,&cfg.limits);
        let mut job=None;
        if !matches!(case.as_str(),"push"|"untrusted"|"lost_push") {
            let payload=poll_server().unwrap();
            assert_eq!(payload["approved"],true);
            let jobs=payload["jobs"].as_array().unwrap();
            if case=="revoked_queued" || case=="changed_queued" {
                assert!(jobs.is_empty());
                assert_eq!(fs::read(&path).unwrap(),data);
                println!("MB_AGENT_FIXTURE_OK");
                return;
            }
            assert_eq!(jobs.len(),1);
            assert_eq!(jobs[0]["profile_id"],"daily");
            snapshot.require_digest(jobs[0]["profile_sha256"].as_str().unwrap()).unwrap();
            let task=jobs[0]["job_id"].as_str().unwrap().to_owned();
            let deadline=jobs[0]["lease_until_us"].as_i64().unwrap();
            if case=="reissued" {
                let new=poll_server().unwrap();
                assert_eq!(new["jobs"][0]["job_id"],task);
                assert_ne!(new["jobs"][0]["lease_until_us"].as_i64().unwrap(),deadline);
            }
            job=Some((task,deadline));
        }
        let lease=job.as_ref().map(|(id,until)|(id.as_str(),*until));
        let result=upload_verified(&cfg,&snapshot,&cfg.limits,lease,&encrypted,
            &env::var("MB_TEST_BACKUP").unwrap());
        if case=="pull" || case=="push" {
            result.unwrap();
            assert!(!path.exists());
        } else {
            assert!(result.is_err());
            assert_eq!(fs::read(&path).unwrap(),data);
        }
        println!("MB_AGENT_FIXTURE_OK");
    }

    fn agent_fixture(root:&tempfile::TempDir)->Config {
        Config{
            agent_id:"test-one".into(),user:"operator".into(),
            server_url:"https://backup.example.org/".into(),
            signing_key:root.path().join("key"),
            token_file:root.path().join("token"),
            sequence_file:root.path().join("seq"),
            profiles_dir:root.path().join("profiles"),
            spool_dir:root.path().to_path_buf(),
            limits:ExecutionLimits{max_concurrent_jobs:1,
                ..ExecutionLimits::default()},
            max_host_transfer_bytes_per_sec:None,
        }
    }

    #[cfg(unix)]
    #[test]
    fn sequence_refuses_missing_state_aliases_and_corruption() {
        let root = tempfile::tempdir().unwrap();
        let cfg = agent_fixture(&root);
        let seq = &cfg.sequence_file;
        let lock = seq.with_extension("lock");
        assert!(next_sequence(&cfg, true).is_err());
        assert_eq!(next_sequence(&cfg, false).unwrap(), 1);
        assert_eq!(next_sequence(&cfg, true).unwrap(), 2);
        let alias = root.path().join("alias");
        for file in [seq, &lock] {
            fs::hard_link(file, &alias).unwrap();
            assert!(next_sequence(&cfg, true).is_err());
            fs::remove_file(&alias).unwrap();
            assert_eq!(fs::read(seq).unwrap(), b"2");
        }
        for bad in ["0","01","7\n","18446744073709551615","123456789012345678901",""] {
            fs::write(seq, bad).unwrap();
            assert!(next_sequence(&cfg, false).is_err());
            assert_eq!(fs::read(seq).unwrap(), bad.as_bytes());
        }
        fs::remove_file(seq).unwrap();
        assert!(next_sequence(&cfg, true).is_err());
        assert!(next_sequence(&cfg, false).is_err());
        assert!(!seq.exists());
        std::os::unix::fs::symlink(root.path().join("missing"), seq).unwrap();
        assert!(next_sequence(&cfg, false).is_err());
        assert!(seq.is_symlink());
    }

    fn fixture_body() -> Vec<u8> {
        serde_json::to_vec(&json!({"id":"daily","recipient":"age1abcdefghijklmnopqrstuvwxyz",
            "job":{"id":"daily","cell":"example.com","volume":"test",
                "auth":{"type":"existing_token"},"execution":{"type":"managed_agent","agent_id":"test-one"},
                "mode":{"kind":"full"}}})).unwrap()
    }

    #[test]
    fn exact_profile_bytes_survive_queue_and_changes_abort_before_execution() {
        let root=tempfile::tempdir().unwrap();
        let cfg=agent_fixture(&root);
        fs::create_dir(&cfg.profiles_dir).unwrap();
        let path=cfg.profiles_dir.join("daily.json");
        let body=fixture_body();
        atomic_private_new(&path,&body).unwrap();
        let admitted=profile(&cfg,"daily").unwrap();
        admitted.require_digest(&wire::hex_sha(&body)).unwrap();
        assert!(admitted.require_digest("").is_err());
        assert!(admitted.require_digest(&"0".repeat(64)).is_err());
        admitted.require_current(&cfg).unwrap();
        let mut replacement=body.clone();
        replacement.push(b' ');
        atomic_private(&path,&replacement).unwrap();
        assert!(admitted.require_current(&cfg).is_err());
        assert_eq!(admitted.sha256,wire::hex_sha(&body));
        assert_eq!(profile(&cfg,"daily").unwrap().sha256,wire::hex_sha(&replacement));
        assert!(push(&cfg,&admitted,&cfg.limits,Some(("pull-id",1))).unwrap_err().contains("profile changed"));
        fs::remove_file(&path).unwrap();
        assert!(admitted.require_current(&cfg).is_err());
        atomic_private_new(&path,&vec![b' ';32769]).unwrap();
        assert!(profile(&cfg,"daily").is_err());
    }

    #[cfg(unix)]
    #[test]
    fn profile_refuses_links_and_shared_permissions() {
        use std::os::unix::fs::{symlink,PermissionsExt};
        let root=tempfile::tempdir().unwrap();
        let cfg=agent_fixture(&root);
        fs::create_dir(&cfg.profiles_dir).unwrap();
        let path=cfg.profiles_dir.join("daily.json");
        let other=root.path().join("other");
        atomic_private_new(&other,&fixture_body()).unwrap();
        symlink(&other,&path).unwrap();
        assert!(profile(&cfg,"daily").is_err());
        fs::remove_file(&path).unwrap();
        fs::hard_link(&other,&path).unwrap();
        assert!(profile(&cfg,"daily").is_err());
        fs::remove_file(&other).unwrap();
        fs::set_permissions(&path,fs::Permissions::from_mode(0o644)).unwrap();
        assert!(profile(&cfg,"daily").is_err());
    }

    #[cfg(unix)]
    #[test]
    fn spool_uses_the_verified_descriptor_and_denies_same_length_replacement() {
        let root=tempfile::tempdir().unwrap();
        let path=root.path().join("cipher.age");
        let bytes=b"fixture bytes";
        let receipt=json!({"ciphertext_sha256":wire::hex_sha(bytes),"ciphertext_bytes":bytes.len(),
            "volume_id":7,"plaintext_bytes":4});
        atomic_private_new(&path,bytes).unwrap();
        for (field, invalid) in [("ciphertext_sha256",json!("0".repeat(64))),
            ("volume_id",json!(0)),("plaintext_bytes",json!(0)),("ciphertext_bytes",json!(2))] {
            let mut bad=receipt.clone();
            bad[field]=invalid;
            assert!(VerifiedSpool::verified(path.clone(),&bad).is_err());
        }
        let spool=VerifiedSpool::verified(path.clone(),&receipt).unwrap();
        spool.check().unwrap();
        atomic_private(&path,b"changed bytes").unwrap();
        assert!(spool.check().is_err());
        let mut data=Vec::new();
        (&spool.file).take(spool.original.len()).read_to_end(&mut data).unwrap();
        assert_eq!(data.as_slice(),bytes);
        assert_eq!(fs::read(path).unwrap(),b"changed bytes");
    }

    #[test]
    fn file_slots_enforce_concurrent_process_ceiling_and_release_on_drop(){
        let root=tempfile::tempdir().unwrap();
        let cfg=agent_fixture(&root);
        let first=acquire_slot(&cfg,&cfg.limits).unwrap();
        assert!(acquire_slot(&cfg,&cfg.limits).is_err());
        drop(first);
        assert!(acquire_slot(&cfg,&cfg.limits).is_ok());
    }
    #[test]
    fn cannot_create_agent_without_https_or_pinned_device_id(){
        assert!(!wire::valid_tls_endpoint("http://untrusted.example.org"));
        assert!(!wire::valid_id("../../../backup"));
    }
}
