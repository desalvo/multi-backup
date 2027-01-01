//! Standalone Rust GUI preview. This is NOT a Python/Tk wrapper.
//! Backend functions are the same compiled Rust operations as the native CLI.
use eframe::egui::{self, Align, Color32, Context, RichText, TextureHandle, Vec2};
use multi_backup_core::{chunk_store, portable, archive, archive_management, github_client, progress_rgb, remote_restore, updater, vault, local_vault_broker::LocalVault, plugins, backup_chain, virtualization_inventory, hypervisor_inventory};
use std::{
    path::{Path, PathBuf},
    sync::{mpsc::{self, Receiver}, Arc},
    process::{Command, Stdio},
    io::{Read, Write},
    thread,
    time::{Duration, Instant},
};
use zeroize::{Zeroize, Zeroizing};
#[cfg(target_os="linux")]
mod cloud_view;

const VERSION: &str = concat!(env!("CARGO_PKG_VERSION"), "-r057-native-preview");
const BUILD_SHA: &str = match option_env!("GITHUB_SHA") { Some(v) => v, None => "local" };
const AUTHOR: &str = "Alessandro De Salvo";
const REPO: &str = "https://github.com/desalvo/multi-backup";
const NAVY: Color32 = Color32::from_rgb(10, 26, 60);
const PANEL: Color32 = Color32::from_rgb(34, 54, 105);
const BORDER: Color32 = Color32::from_rgb(97, 119, 190);
const INK: Color32 = Color32::from_rgb(235, 243, 255);
const MUTED: Color32 = Color32::from_rgb(179, 199, 231);
const VIOLET: Color32 = Color32::from_rgb(113, 87, 231);

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Page {
    Dashboard, Backup, Archives, Restore, Storage, Plugins, Server, Vault, Updates, Settings,
}
impl Page {
    const ALL: [Self; 10] = [
        Self::Dashboard, Self::Backup, Self::Archives, Self::Restore, Self::Storage,
        Self::Plugins, Self::Server, Self::Vault, Self::Updates, Self::Settings,
    ];
    fn label(self) -> &'static str {
        match self {
            Self::Dashboard => "Dashboard", Self::Backup => "Backup",
            Self::Archives => "Archivi", Self::Restore => "Ripristina", Self::Storage => "Storage chunk",
            Self::Plugins => "Plugin", Self::Server => "Server e agenti", Self::Vault => "Vault e chiavi",
            Self::Updates => "Aggiornamenti", Self::Settings => "Impostazioni",
        }
    }
}
/// The GUI lists the authoritative Rust registry, not a hardcoded two-item
/// provider subset. Search is read-only and never grants execution rights.
/// Monitor endpoints accept only bare HTTPS origins: credentials are never
/// embedded into the URL, persisted in native settings or used over HTTP.
fn validated_monitor_origin(origin:&str)->Result<url::Url,String>{
    let value=url::Url::parse(origin.trim()).map_err(|_|"Origine server HTTPS non valida")?;
    if value.scheme()!="https"||value.host_str().is_none()||
       !value.username().is_empty()||value.password().is_some()||
       value.query().is_some()||value.fragment().is_some()||
       value.path()!="/"{
        return Err("Richiesta una sola origine HTTPS senza token o percorsi".into());
    }
    Ok(value)
}
/// Fetch only authenticated read-only status. Tokens are read when needed
/// from an owner-only file, never kept in GUI settings or displayed.
fn monitor_server(origin:&str,token_file:&str)->Result<String,String>{
    let base=validated_monitor_origin(origin)?;
    let bytes=multi_backup_core::protected_config::read_owner_only(
        Path::new(token_file),256).map_err(|_|
        "Token monitor.read non accessibile: serve un file privato 0600")?;
    let secret=Zeroizing::new(bytes);
    let token=std::str::from_utf8(secret.as_slice())
        .map_err(|_|"Token REST non valido")?
        .trim_end_matches(['\r','\n']);
    if token.len()!=70 || !token.starts_with("mbmon_") ||
       !token[6..].bytes().all(|c|c.is_ascii_hexdigit()&&!c.is_ascii_uppercase()){
        return Err("Token monitor.read malformato".into());
    }
    let client=multi_backup_core::http_tls::agent_builder().redirects(0)
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(15)).build();
    let get=|route:&str|->Result<serde_json::Value,String>{
        let mut endpoint=base.clone();
        endpoint.set_path(route);
        let reply=client.get(endpoint.as_str())
            .set("Authorization",&format!("Bearer {token}"))
            .set("Accept","application/json")
            .call().map_err(|_|"HTTPS REST: TLS, rete o autorizzazione non validi")?;
        if reply.status()!=200 {return Err("Risposta REST non valida".into());}
        let mut body=Vec::new();
        reply.into_reader().take(1_048_577).read_to_end(&mut body)
            .map_err(|_|"Impossibile leggere la risposta REST")?;
        if body.len()>1_048_576{return Err("Risposta REST oltre il limite".into());}
        serde_json::from_slice(&body).map_err(|_|"Schema REST non valido".into())
    };
    let state=get("/v1/status")?;
    let agents=get("/v1/agents")?;
    summarize_monitor_status(&state,&agents)
}

/// Validate the server REST contract before any values enter native GUI text.
fn summarize_monitor_status(state:&serde_json::Value,agents:&serde_json::Value)->Result<String,String>{
    if state["read_only"]!=true || agents["schema"]!=1 || agents["read_only"]!=true {
        return Err("REST non conforme al protocollo di sola lettura".into());
    }
    let cluster=&state["cluster"];
    let (total,active,queued,running,failed,role)=match state["schema"].as_u64() {
        Some(2)=>{
            let counter=|key:&str|cluster[key].as_u64().ok_or_else(||format!("Contatore cluster {key} mancante"));
            let total=counter("nodes_total")?;
            let active=counter("nodes_healthy")?;
            if active>total { return Err("Conteggio nodi non valido".into()); }
            let role=match state["database"]["primary"].as_u64() {
                Some(1)=>"primary",
                Some(0)=>"non primario",
                _=>return Err("Stato PostgreSQL non valido".into()),
            };
            (total,active,counter("jobs_queued")?,counter("jobs_running")?,counter("jobs_failed")?,role)
        }
        Some(1)=>{
            // Older peers may return personal data. Only render aggregate counters.
            let replicas=cluster["replicas"].as_array().ok_or("Inventario repliche mancante")?;
            let jobs=cluster["jobs"].as_array().ok_or("Inventario job mancante")?;
            let count=|status:&str|jobs.iter().filter(|j|j["status"]==status).count() as u64;
            let role=match state["database"]["database"]["role"].as_str(){
                Some("primary")=>"primary",Some("standby")=>"standby",Some("standalone")=>"standalone",
                _=>"non disponibile",
            };
            (replicas.len() as u64,replicas.iter().filter(|r|r["healthy"]==true).count() as u64,
             count("queued"),count("running"),count("failed"),role)
        }
        _=>return Err("Versione REST sconosciuta".into()),
    };
    let counts=&agents["agents"];
    let count=|field:&str|->Result<u64,String>{
        counts[field].as_u64().ok_or_else(||
            format!("Contatore agente {field} mancante"))
    };
    Ok(format!(
        "Cluster: {} repliche, {} attive\nJob: {} in coda, {} in esecuzione, {} falliti\nPostgreSQL: {}\nAgenti: {} totali, {} online, {} approvati, {} revocati\n",
        total,active,queued,running,failed,role,
        count("total")?,count("online")?,count("approved")?,count("revoked")?
    ))
}
fn matching_providers(query:&str)->Vec<&'static plugins::PluginDescriptor>{
    let needle=query.trim().to_lowercase();
    plugins::CATALOG.iter().filter(|provider|{
        needle.is_empty()||
        provider.id.to_lowercase().contains(&needle)||
        provider.title.to_lowercase().contains(&needle)||
        provider.notes.to_lowercase().contains(&needle)
    }).collect()
}

// Bind each desktop button to its exact signed role and operation.
#[cfg(any(target_os="linux",test))]
fn worm_desktop_role(action:&str,body:&serde_json::Value)->Result<multi_backup_core::dynamic_task::Role,String>{
    use multi_backup_core::dynamic_task::Role;
    if !body.is_object(){return Err("Richiesta WORM non valida".into());}
    let op=body.get("operation").and_then(|v|v.as_str());
    match (action,op){
        ("preflight-writer",Some("worm-preflight-v1"))=>Ok(Role::BackupOutput),
        ("preflight-recovery",Some("worm-preflight-v1"))=>Ok(Role::RestoreInput),
        ("backup",None) if body.get("operation").is_none()&&body.get("source").is_some()=>Ok(Role::BackupOutput),
        ("adopt",Some("worm-adopt-receipt-v1"))=>Ok(Role::RestoreInput),
        ("verify",Some("worm-verify-v1"))=>Ok(Role::RestoreInput),
        ("restore",None) if body.get("operation").is_none()&&body.get("destination").is_some()=>Ok(Role::RestoreInput),
        _=>Err("Operazione della richiesta non corrisponde al pulsante WORM".into())
    }
}
#[cfg(test)]
#[test]
fn desktop_worm_actions_reject_cross_operation(){
    use multi_backup_core::dynamic_task::Role;
    use serde_json::json;
    assert_eq!(worm_desktop_role("backup",&json!({"source":"/lab/source"})).unwrap(),Role::BackupOutput);
    assert_eq!(worm_desktop_role("restore",&json!({"destination":"/lab/new"})).unwrap(),Role::RestoreInput);
    assert!(worm_desktop_role("backup",&json!({"operation":"worm-verify-v1"})).is_err());
    assert!(worm_desktop_role("restore",&json!({"source":"/lab/source"})).is_err());
    assert!(worm_desktop_role("backup",&json!({"operation":null,"source":"/lab/source"})).is_err());
    assert!(worm_desktop_role("verify",&json!({"operation":"worm-adopt-receipt-v1"})).is_err());
}

#[cfg(target_os="linux")]
fn catalog_label(status:&str)->&'static str {
    match status {
        "available"=>"Disponibile",
        "update_available"=>"Aggiornamento disponibile",
        "installed_newer"=>"Versione installata più recente",
        "artifact_conflict"=>"Conflitto tra pacchetti",
        "current"=>"Versione corrispondente",
        _=>"Stato sconosciuto",
    }
}

#[cfg(all(test,target_os="linux"))]
#[test]
fn catalog_display_distinguishes_newer_conflicts_and_unknown_state(){
    assert_eq!(catalog_label("installed_newer"),"Versione installata più recente");
    assert_eq!(catalog_label("artifact_conflict"),"Conflitto tra pacchetti");
    assert_eq!(catalog_label("other"),"Stato sconosciuto");
    assert_ne!(catalog_label("update_available"),catalog_label("current"));
}

enum Event {
    Status(String),
    Progress(f32, String),
    Success(String),
    Failure(String),
    UpdateInfo(updater::ReleaseInfo),
    ChunkCatalog(Vec<chunk_store::LogicalBackup>),
    ProviderInventory(String),
    #[cfg(target_os="linux")]
    Catalog(multi_backup_core::plugin_catalog::Report),
    ServerMonitor(String),
}
#[derive(Default)]
struct Fields {
    output: String,
    recipient: String,
    identity: String,
    selected_archive: String,
    destination: String,
    vault_path: String,
    immutable_vault_root: String,
    immutable_vault_source: String,
    immutable_vault_snapshot: String,
    s3_vault_request: String,
    s3_vault_receipt: String,
    s3_vault_digest: String,
    password: String,
    password_confirm: String,
    recovery_path: String,
    dropbox_path: String,
    max_runs: String,
    automatic_updates: bool,
    remote_repo: String,
    remote_file: String,
    delete_confirm: String,
    chunk_root: String,
    chunk_identity: String,
    chunk_destination: String,
    chunk_git: String,
    chunk_ci: String,
    chunk_metadata: String,
    chunk_dropbox: String,
    chunk_label: String,
    chunk_top_namespace: String,
    chunk_mode: String,
    chunk_verify_full_chain: bool,
    chunk_gc_grace: String,
    chunk_selection: String,
    chunk_legacy_json: String,
    chunk_volume_mib: String,
    chunk_size_mib: String,
    chunk_compressor: String,
    plugin_source: String,
    plugin_input: String,
    plugin_namespace: String,
    plugin_gpfs_access: String,
    plugin_snapshot_attested: bool,
    plugin_mount_profile: String,
    plugin_profile_digest: String,
    plugin_module_digest: String,
    plugin_timeout_seconds: String,
    plugin_search: String,
    #[cfg(target_os="linux")]
    catalog_request: String,
    #[cfg(target_os="linux")]
    catalog_state: String,
    plugin_api_config: String,
    plugin_pve_node: String,
    plugin_pve_storage: String,
    plugin_pve_guest_id: String,
    plugin_pbs_namespace: String,
    server_monitor_origin: String,
    server_monitor_token_file: String,
}
fn load_photo(ctx: &Context, key: &str, raw: &[u8]) -> Option<TextureHandle> {
    let input = image::load_from_memory(raw).ok()?.to_rgba8();
    let (w, h) = input.dimensions();
    let picture = egui::ColorImage::from_rgba_unmultiplied(
        [w as usize, h as usize], input.as_raw()
    );
    Some(ctx.load_texture(key, picture, egui::TextureOptions::LINEAR))
}
fn default_output() -> String {
    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .unwrap_or_else(|_| ".".into());
    Path::new(&home).join("Multi-Backups").display().to_string()
}
/// Match the legacy Python settings_path()/secure_vault.vault_path()
/// on each supported platform. A vault is not stored in the backup output.
fn default_vault_path() -> PathBuf {
    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .unwrap_or_else(|_| ".".into());
    #[cfg(target_os = "macos")]
    let base = Path::new(&home).join("Library/Application Support");
    #[cfg(target_os = "windows")]
    let base = PathBuf::from(std::env::var("APPDATA")
        .unwrap_or_else(|_|Path::new(&home).join("AppData/Roaming")
            .display().to_string()));
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let base = PathBuf::from(std::env::var("XDG_CONFIG_HOME")
        .unwrap_or_else(|_|Path::new(&home).join(".config")
            .display().to_string()));
    base.join("multi-backup/keys/default.agevault")
}
/// Read-only migration of the old app's non-secret user preferences.
/// No settings file is modified by merely opening the Rust preview.
fn read_legacy_settings() -> Result<serde_json::Value, String> {
    let path = default_vault_path().parent()
        .and_then(|dir| dir.parent())
        .ok_or("Invalid protected settings location")?
        .join("settings.json");
    let meta = match std::fs::symlink_metadata(&path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound =>
            return Ok(serde_json::Value::Null),
        Err(error) => return Err(format!("Cannot read legacy settings: {error}")),
    };
    if !meta.file_type().is_file() || meta.len() > 128 * 1024 {
        return Err("Unsafe or oversized legacy settings file".into());
    }
    let input = std::fs::File::open(path).map_err(|e|e.to_string())?;
    let data: serde_json::Value =
        serde_json::from_reader(input).map_err(|e|e.to_string())?;
    if !data.is_object() { return Err("Invalid legacy settings JSON object".into()); }
    Ok(strip_legacy_consent(data))
}

fn strip_legacy_consent(mut data: serde_json::Value) -> serde_json::Value {
    if let Some(obj) = data.as_object_mut() {
        obj.remove("automatic_updates");
    }
    data
}

fn automatic_updates(prefs: &serde_json::Value) -> bool {
    prefs["automatic_updates"].as_bool() == Some(true)
}

/// Native app preferences are always a non-secret allowlist. In particular
/// neither the decrypted vault identity nor tokens/passwords are serialized.
fn native_settings_path()->PathBuf{
    default_vault_path().parent().and_then(Path::parent)
        .unwrap_or_else(||Path::new(".")).join("native-settings.json")
}
fn build_native_prefs(fields:&Fields,provider:&str,channel:&str)
    ->Result<serde_json::Value,String>{
    if !matches!(provider,"github"|"dropbox") ||
       !matches!(channel,"stable"|"early-release"|"rc") ||
       fields.output.len()>4096 || fields.dropbox_path.len()>4096 ||
       !(fields.recipient.is_empty() || multi_backup_core::age_format::recipient_with_legacy(&fields.recipient, fields.recipient.len()<=256)){
        return Err("Invalid native setting".into());
    }
    let runs=fields.max_runs.parse::<u64>()
        .map_err(|_|"GitHub CI limit must be an integer")?;
    if runs>1000{return Err("GitHub CI limit out of range".into());}
    Ok(serde_json::json!({
        "version":1,
        "output_directory":fields.output,
        "default_recipient":fields.recipient,
        "enabled_backends":[provider],
        "backup_ci_runs":runs,
        "dropbox_path":fields.dropbox_path,
        "automatic_updates":fields.automatic_updates,
        "update_channel":channel
    }))
}
fn native_read()->Result<serde_json::Value,String>{
    let path=native_settings_path();
    let meta=match std::fs::symlink_metadata(&path){
        Ok(md)=>md,
        Err(e) if e.kind()==std::io::ErrorKind::NotFound=>return read_legacy_settings(),
        Err(e)=>return Err(e.to_string()),
    };
    if !meta.file_type().is_file()||meta.len()>128*1024{
        return Err("Unsafe native settings file".into());
    }
    #[cfg(unix)]{
        use std::os::unix::fs::PermissionsExt;
        if meta.permissions().mode()&0o077!=0{
            return Err("Native settings must have 0600 permissions".into());
        }
    }
    let value:serde_json::Value=serde_json::from_reader(
        std::fs::File::open(path).map_err(|e|e.to_string())?)
        .map_err(|e|e.to_string())?;
    if value["version"]!=1 || !value.is_object(){
        return Err("Unknown native settings version".into());
    }
    Ok(value)
}
fn native_save_at(path:&Path,value:&serde_json::Value)->Result<(),String>{
    let directory=path.parent().ok_or("No native settings directory")?;
    std::fs::create_dir_all(directory).map_err(|e|e.to_string())?;
    let dir=std::fs::symlink_metadata(directory).map_err(|e|e.to_string())?;
    if !dir.is_dir()||dir.file_type().is_symlink(){
        return Err("Refusing symlinked settings directory".into());
    }
    #[cfg(unix)]{
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(directory,
            std::fs::Permissions::from_mode(0o700)).map_err(|e|e.to_string())?;
    }
    if let Ok(existing)=std::fs::symlink_metadata(path){
        if !existing.file_type().is_file()||existing.file_type().is_symlink(){
            return Err("Refusing unsafe existing settings path".into());
        }
    }
    let body=serde_json::to_vec_pretty(value).map_err(|e|e.to_string())?;
    if body.len()>128*1024{return Err("Oversized settings".into());}
    let tick=std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH).map_err(|e|e.to_string())?
        .as_nanos();
    let temporary=directory.join(format!(".multi-backup-prefs-{}-{tick}.tmp",
                                        std::process::id()));
    let outcome=(||->Result<(),String>{
        let mut open=std::fs::OpenOptions::new();
        open.create_new(true).write(true);
        #[cfg(unix)]{
            use std::os::unix::fs::OpenOptionsExt;
            open.mode(0o600);
        }
        let mut f=open.open(&temporary).map_err(|e|e.to_string())?;
        f.write_all(&body).map_err(|e|e.to_string())?;
        f.sync_all().map_err(|e|e.to_string())?;
        drop(f);
        std::fs::rename(&temporary,path).map_err(|e|e.to_string())?;
        Ok(())
    })();
    if outcome.is_err(){let _=std::fs::remove_file(temporary);}
    outcome
}

fn imported_provider(preferences: &serde_json::Value) -> String {
    if let Some(list) = preferences["enabled_backends"].as_array() {
        for item in list {
            if item == "github" { return "github".into(); }
            if item == "dropbox" { return "dropbox".into(); }
        }
    }
    "github".into()
}
fn archive_catalog(root: &Path) -> Vec<PathBuf> {
    if !root.is_dir() { return Vec::new(); }
    let mut result = Vec::new();
    for entry in walkdir::WalkDir::new(root).follow_links(false)
        .max_depth(9).into_iter().filter_map(Result::ok) {
        if !entry.file_type().is_file() { continue; }
        if entry.path().to_string_lossy().ends_with(".tar.gz.age") {
            result.push(entry.into_path());
        }
    }
    result.sort_by(|a, b| b.cmp(a));
    result
}
struct NativeApp {
    fields: Fields,
    page: Page,
    sidebar: bool,
    about: bool,
    provider: String,
    status: String,
    active: bool,
    started: Instant,
    last_activity: Instant,
    progress: Option<f32>,
    receiver: Option<Receiver<Event>>,
    hero: Option<TextureHandle>,
    logo: Option<TextureHandle>,
    entries: Vec<PathBuf>,
    count: usize,
    vault_verified: bool,
    must_unlock_on_start: bool,
    session_identity: Option<Arc<Zeroizing<Vec<u8>>>>,
    smoke_frames: Option<usize>,
    remote_confirm: Option<String>,
    update_channel: String,
    update_info: Option<updater::ReleaseInfo>,
    update_receiver: Option<Receiver<Result<updater::ReleaseInfo,String>>>,
    startup_check_pending: bool,
    chunk_backups: Vec<chunk_store::LogicalBackup>,
    chunk_selected: String,
    /// (action, immutable backup id) captured when confirmation opens.
    chunk_confirmation: Option<(String,String)>,
    provider_inventory_result: String,
    #[cfg(target_os="linux")]
    catalog_result: Option<multi_backup_core::plugin_catalog::Report>,
    server_monitor_result: String,
    #[cfg(target_os="linux")]
    cloud_view: cloud_view::Panel,
}
impl NativeApp {
    fn new(ctx: &egui::Context, smoke: bool) -> Self {
        ctx.set_visuals(egui::Visuals::dark());
        ctx.global_style_mut(|style| {
            style.visuals.panel_fill = NAVY;
            style.visuals.window_fill = PANEL;
            style.visuals.widgets.inactive.bg_fill = PANEL;
            style.visuals.widgets.hovered.bg_fill = VIOLET;
            style.visuals.widgets.active.bg_fill = VIOLET;
            style.visuals.widgets.noninteractive.fg_stroke.color = INK;
            style.spacing.item_spacing = Vec2::new(10.0, 10.0);
            style.spacing.button_padding = Vec2::new(15.0, 9.0);
        });
        let vault_path = default_vault_path();
        let must_unlock_on_start = std::fs::symlink_metadata(&vault_path).is_ok();
        let migrated = native_read();
        let empty_prefs = serde_json::Value::Null;
        let prefs = migrated.as_ref().unwrap_or(&empty_prefs);
        let output = prefs["output_directory"].as_str()
            .filter(|s| !s.is_empty() && s.len() < 4096)
            .unwrap_or_else(|| "").to_owned();
        let default_output_path = if output.is_empty() { default_output() } else { output };
        let age_recipient = prefs["default_recipient"].as_str()
            .filter(|v|multi_backup_core::age_format::recipient_with_legacy(v,v.starts_with("age1") && v.len() >= 24 && v.len() < 256))
            .unwrap_or("").to_owned();
        let max_runs = prefs["backup_ci_runs"].as_u64()
            .filter(|v| (1..=1000).contains(v)).unwrap_or(5);
        let update_channel = match prefs["update_channel"].as_str() {
            Some("stable") => "stable", Some("early-release") => "early-release", Some("rc") => "rc",
            _ => updater::default_channel(option_env!("GITHUB_REF")),
        };
        let provider = imported_provider(prefs);
        let startup_check_pending = automatic_updates(prefs);
        let fields = Fields {
            output: default_output_path.clone(),
            recipient: age_recipient,
            vault_path: vault_path.display().to_string(),
            immutable_vault_root: String::new(),
            immutable_vault_source: String::new(),
            immutable_vault_snapshot: String::new(),
            max_runs: max_runs.to_string(),
            automatic_updates: startup_check_pending,
            chunk_root: default_output_path.clone(),
            chunk_label: "Backup completo".into(),
            chunk_mode: "full".into(),
            chunk_verify_full_chain: true,
            chunk_gc_grace: "48".into(),
            chunk_volume_mib: "2048".into(),
            chunk_size_mib: "4".into(),
            chunk_compressor: "zstd".into(),
            plugin_input: "posix".into(),
            plugin_namespace: "files".into(),
            plugin_gpfs_access: "ces-nfs".into(),
            plugin_timeout_seconds: "300".into(),
            ..Fields::default()
        };
        let entries = archive_catalog(Path::new(&fields.output));
        Self {
            fields, page: Page::Dashboard, sidebar: true, about: false,
            provider,
            status: match migrated {
                Ok(serde_json::Value::Null) => "Nessun backup attivo".into(),
                Ok(_) => "Preferenze caricate dal formato nativo o legacy".into(),
                Err(error) => format!("Impostazioni legacy non importate: {error}"),
            },
            active: false, started: Instant::now(),
            last_activity: Instant::now(), progress: None, receiver: None,
            hero: None,
            logo: load_photo(ctx, "multi-backup-logo", include_bytes!("../../assets/icon-256.png")),
            count: entries.len(), entries, vault_verified: false,
            must_unlock_on_start,
            session_identity: None,
            smoke_frames: if smoke { Some(0) } else { None },
            remote_confirm: None,
            update_channel: update_channel.into(),
            update_info: None,
            update_receiver: None,
            startup_check_pending,
            chunk_backups: Vec::new(),
            chunk_selected: String::new(),
            chunk_confirmation: None,
            provider_inventory_result: String::new(),
            #[cfg(target_os="linux")]
            catalog_result: None,
            server_monitor_result: String::new(),
            #[cfg(target_os="linux")]
            cloud_view: cloud_view::Panel::default(),
        }
    }
    fn rescan(&mut self) {
        self.entries = archive_catalog(Path::new(&self.fields.output));
        self.count = self.entries.len();
    }
    fn run_backup(&mut self, resume: bool) {
        if self.active { return; }
        if !self.vault_verified || self.session_identity.is_none() {
            self.page = Page::Vault;
            self.status = "Crea o sblocca il vault cifrato prima di avviare un backup".into();
            return;
        }
        if self.fields.recipient.trim().is_empty() {
            self.status = "Serve la chiave pubblica age del vault".into();
            return;
        }
        let (tx, rx) = mpsc::channel();
        let output = PathBuf::from(self.fields.output.trim());
        let recipient = self.fields.recipient.trim().to_owned();
        let provider = self.provider.clone();
        let remote = self.fields.dropbox_path.clone();
        let max_runs = self.fields.max_runs.parse::<usize>().unwrap_or(5).min(100_000);
        self.active = true;
        self.started = Instant::now();
        self.last_activity = Instant::now();
        self.progress = None;
        self.status = format!("{}: {} in corso", provider, if resume {"Resume"} else {"Start"});
        self.receiver = Some(rx);
        thread::spawn(move || {
            let _ = tx.send(Event::Status("Preparazione e verifica dei checkpoint…".into()));
            let result = if provider == "github" {
                github_client::backup_with_progress(
                    &output, &recipient, resume, max_runs,
                    |done, total, message| {
                        let fraction = if total == 0 {0.0}
                            else {(done as f32 / total as f32) * 0.96};
                        let _ = tx.send(Event::Progress(fraction, message.into()));
                    }).map_err(|e|e.to_string())
            } else {
                let tracker=std::sync::Arc::new(std::sync::Mutex::new(multi_backup_core::task_progress::Tracker::default()));
                let (stop,stopped)=mpsc::channel::<()>();
                let progress=tracker.clone();let events=tx.clone();
                let monitor=thread::spawn(move||{
                    while matches!(stopped.recv_timeout(std::time::Duration::from_millis(250)),Err(mpsc::RecvTimeoutError::Timeout)){
                        let view=progress.lock().ok().and_then(|t|t.view(Instant::now()));
                        if let Some(v)=view{
                            if v.total>0{
                                let eta=v.eta_seconds.map(|s|format!(" - ETA fase {s}s")).unwrap_or_default();
                                let _=events.send(Event::Progress((v.done as f32/v.total as f32)*0.95,
                                    format!("Dropbox: {} / {} B{}",v.done,v.total,eta)));
                            }else{let _=events.send(Event::Status("Dropbox: finalizzazione e verifica".into()));}
                        }
                    }
                });
                let result=multi_backup_core::task_progress::scope(tracker,||
                    multi_backup_core::dropbox_tree_broker::backup(&output,&remote,&recipient,resume)).map_err(|e|e.to_string());
                let _=stop.send(());let _=monitor.join();
                result
            };
            match result {
                Ok(info) => {
                    let _ = tx.send(Event::Progress(1.0, "Backup verificato".into()));
                    let _ = tx.send(Event::Success(format!(
                        "Completato: {}",
                        info.get("backend").and_then(|v|v.as_str()).unwrap_or("backup")
                    )));
                }
                Err(reason) => { let _ = tx.send(Event::Failure(reason)); }
            }
        });
    }
    fn run_remote_restore(&mut self, provider: String) {
        if self.active { return; }
        let source = self.fields.selected_archive.clone();
        let identity = self.fields.identity.clone();
        let secret = self.session_identity.clone();
        if source.trim().is_empty() || (identity.trim().is_empty() && secret.is_none()) {
            self.status = "Per il ripristino remoto seleziona l'archivio e sblocca il vault".into();
            return;
        }
        let repo = self.fields.remote_repo.clone();
        let path = self.fields.remote_file.clone();
        let (tx, rx) = mpsc::channel();
        self.receiver = Some(rx);
        self.active = true;
        self.progress = None;
        self.started = Instant::now();
        self.last_activity = Instant::now();
        thread::spawn(move || {
            let _ = tx.send(Event::Status(format!("Ripristino remoto {} richiesto…", provider)));
            let done = if provider == "github" {
                (if let Some(secret) = &secret {
                    remote_restore::github_new_repository_from_memory(
                        Path::new(&source), secret, &repo, true)
                } else {
                    remote_restore::github_new_repository(Path::new(&source),
                        Path::new(&identity), &repo, true)
                }).map_err(|e|e.to_string())
            } else {
                (if let Some(secret) = &secret {
                    remote_restore::dropbox_new_file_from_memory(
                        Path::new(&source), secret, &path)
                } else {
                    remote_restore::dropbox_new_file(Path::new(&source),
                        Path::new(&identity), &path)
                }).map(|r|r["path_display"].as_str().unwrap_or(&path).to_owned())
                    .map_err(|e|e.to_string())
            };
            match done {
                Ok(s) => { let _ = tx.send(Event::Success(format!("Ripristino remoto: {s}"))); },
                Err(e) => { let _ = tx.send(Event::Failure(e)); },
            }
        });
    }
    fn run_restore(&mut self, verify_only: bool) {
        if self.active { return; }
        let path = self.fields.selected_archive.clone();
        let identity = self.fields.identity.clone();
        let secret = self.session_identity.clone();
        if path.trim().is_empty() || (identity.trim().is_empty() && secret.is_none()) {
            self.status = "Seleziona un archivio e sblocca il vault oppure scegli la chiave age".into();
            return;
        }
        let dest = self.fields.destination.clone();
        if !verify_only && dest.trim().is_empty() {
            self.status = "Serve una destinazione di ripristino NUOVA".into();
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.receiver = Some(rx);
        self.active = true;
        self.progress = None;
        self.started = Instant::now();
        self.last_activity = Instant::now();
        thread::spawn(move || {
            let _ = tx.send(Event::Status("Autenticazione age e verifica archivio…".into()));
            let outcome = if verify_only {
                (if let Some(secret) = &secret {
                    archive::verify_from_memory(Path::new(&path), secret)
                } else {
                    archive::verify(Path::new(&path), Path::new(&identity))
                }).map(|size| format!("Archivio verificato: {size} elementi"))
            } else {
                (if let Some(secret) = &secret {
                    archive::extract_from_memory(Path::new(&path), secret, Path::new(&dest))
                } else {
                    archive::extract(Path::new(&path), Path::new(&identity), Path::new(&dest))
                }).map(|members| format!(
                    "Ripristinati {} elementi in {}", members.len(), dest
                ))
            };
            match outcome {
                Ok(message) => {let _ = tx.send(Event::Success(message));}
                Err(error) => {let _ = tx.send(Event::Failure(error.to_string()));}
            }
        });
    }
    fn check_native_updates(&mut self) {
        if self.update_receiver.is_some(){return;}
        self.startup_check_pending=false;
        let channel=self.update_channel.clone();
        let (tx,rx)=mpsc::channel();
        self.update_receiver=Some(rx);
        thread::spawn(move||{
            let result=updater::get_release(&channel).map_err(|_|"Controllo release non disponibile".to_owned());
            let _=tx.send(result);
        });
    }
    fn poll_native_updates(&mut self,ctx:&Context){
        let Some(receiver)=&self.update_receiver else{return;};
        match receiver.try_recv(){
            Ok(Ok(info))=>{self.update_info=Some(info);self.update_receiver=None;},
            Ok(Err(_))|Err(mpsc::TryRecvError::Disconnected)=>{self.update_receiver=None;},
            Err(mpsc::TryRecvError::Empty)=>ctx.request_repaint_after(Duration::from_millis(250)),
        }
    }
    fn stage_native_update(&mut self) {
        if self.active { return; }
        let Some(info) = self.update_info.clone() else { return; };
        let folder = Path::new(&self.fields.output).join(".updates");
        let (tx,rx) = mpsc::channel();
        self.receiver = Some(rx);
        self.active = true;
        self.progress = None;
        self.last_activity = Instant::now();
        thread::spawn(move || {
            let _ = tx.send(Event::Status("Download HTTPS e verifica SHA-256…".into()));
            match updater::stage(&info, &folder) {
                Ok(path) => { let _ = tx.send(Event::Success(format!(
                    "Pacchetto verificato e salvato (non installato): {}",
                    path.display()))); },
                Err(error) => { let _ = tx.send(Event::Failure(
                    format!("Verifica aggiornamento fallita: {error}"))); }
            }
        });
    }

    fn poll(&mut self) {
        let mut completed = false;
        if let Some(receiver) = &self.receiver {
            while let Ok(event) = receiver.try_recv() {
                self.last_activity = Instant::now();
                match event {
                    Event::Status(s) => self.status = s,
                    Event::Progress(p, s) => {
                        self.progress = Some(p.clamp(0.0, 1.0)); self.status = s;
                    }
                    Event::Success(s) => {
                        self.status = s; self.progress = Some(1.0);
                        self.active = false; completed = true;
                    }
                    Event::Failure(s) => {
                        self.status = format!("Errore: {}", s.chars().take(320).collect::<String>());
                        self.active = false; completed = true;
                    }
                    Event::ProviderInventory(text) => self.provider_inventory_result = text,
                    #[cfg(target_os="linux")]
                    Event::Catalog(report) => self.catalog_result=Some(report),
                    Event::ServerMonitor(text) => self.server_monitor_result = text,
                    Event::ChunkCatalog(backups) => {
                        if !backups.iter().any(|b| b.id == self.chunk_selected) {
                            self.chunk_selected = backups.first()
                                .map(|b|b.id.clone()).unwrap_or_default();
                        }
                        self.chunk_backups = backups;
                    }
                    Event::UpdateInfo(info) => {
                        self.status = if let Some(asset) = &info.asset {
                            format!("Disponibile asset nativo verificabile: {}", asset.name)
                        } else {
                            "Nessun installer Rust disponibile per questa piattaforma/canale".into()
                        };
                        self.update_info = Some(info);
                        self.active = false; completed = true;
                    }
                }
            }
        }
        if completed { self.receiver = None; self.rescan(); }
    }
    fn draw_progress(&self, ui: &mut egui::Ui) {
        let width = ui.available_width().max(180.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 24.0), egui::Sense::hover());
        ui.painter().rect_filled(rect, 11.0, Color32::from_rgb(16, 36, 77));
        let fraction = self.progress.unwrap_or(0.0).clamp(0.0, 1.0);
        let pixels = (width * fraction).ceil().max(0.0) as usize;
        for x in 0..pixels {
            let t = x as f64 / width as f64 * 100.0;
            let (r,g,b) = progress_rgb(t);
            let left = rect.left() + x as f32;
            ui.painter().rect_filled(
                egui::Rect::from_min_size(egui::pos2(left, rect.top() + 3.0),
                    Vec2::new(1.15, 18.0)), 0.0, Color32::from_rgb(r,g,b));
        }
        // An independent small pulse moves only when the native job is active
        // and has emitted an actual recent event. No guessed percentage.
        if self.active && self.last_activity.elapsed() < Duration::from_secs(8) {
            let phase = (self.started.elapsed().as_secs_f32() / 2.4).fract();
            let bounce = 1.0 - (2.0 * phase - 1.0).abs();
            let x = rect.left() + 15.0 + bounce * (width - 30.0);
            ui.painter().circle_filled(egui::pos2(x, rect.center().y), 6.0,
                Color32::from_rgb(218, 245, 255));
        }
        if let Some(p) = self.progress {
            ui.label(RichText::new(format!("{}%", (p * 100.0).round() as i32))
                .color(INK).strong());
        } else {
            ui.label(RichText::new("Avanzamento non quantificato: nessuna percentuale simulata")
                .color(MUTED).small());
        }
    }
    fn card(ui: &mut egui::Ui, title: &str, content: impl FnOnce(&mut egui::Ui)) {
        egui::Frame::group(ui.style()).fill(PANEL).stroke(egui::Stroke::new(1.0, BORDER))
            .show(ui, |ui| {
                ui.set_min_width(130.0);
                ui.label(RichText::new(title).color(MUTED).strong());
                content(ui);
            });
    }
    /// Original vector hero, independent of stock imagery, URLs and watermarks.
    fn draw_original_hero(ui: &mut egui::Ui) {
        let width = ui.available_width();
        let height = (width / 3.4).clamp(130.0, 270.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::hover());
        let pen = ui.painter_at(rect);
        pen.rect_filled(rect, 17.0, Color32::from_rgb(16, 32, 76));
        let step = (width / 16.0).max(8.0);
        for i in 0..5 {
            let x = rect.left() + i as f32 * step;
            let right = rect.right() - i as f32 * step;
            for dx in [x, right - step * 0.75] {
                let rack = egui::Rect::from_min_size(
                    egui::pos2(dx, rect.top() + 6.0), Vec2::new(step * 0.74, height - 12.0));
                pen.rect_filled(rack, 5.0, Color32::from_rgb(12, 26, 60));
                pen.rect_stroke(rack, 5.0, egui::Stroke::new(1.0, Color32::from_rgb(57, 96, 168)), egui::StrokeKind::Middle);
                for j in 0..9 {
                    let led = egui::pos2(rack.left() + 8.0,
                        rack.top() + 10.0 + j as f32 * (height - 30.0) / 10.0);
                    pen.circle_filled(led, 1.7, if j%3==0 {VIOLET}
                        else {Color32::from_rgb(66, 205, 241)});
                }
            }
        }
        let card = rect.shrink2(Vec2::new(width * 0.16, height * 0.23));
        pen.rect_filled(card, 18.0, Color32::from_rgb(23, 38, 97));
        pen.rect_stroke(card, 18.0, egui::Stroke::new(2.0, Color32::from_rgb(85, 205, 247)), egui::StrokeKind::Middle);
        pen.text(card.center() - Vec2::new(0.0, height * 0.06),
            egui::Align2::CENTER_CENTER, "Multi Backup",
            egui::FontId::proportional((width * 0.044).clamp(18.0, 39.0)),INK);
        let bar = egui::Rect::from_min_size(
            egui::pos2(card.left()+card.width()*0.18,card.bottom()-height*0.15),
            Vec2::new(card.width()*0.64,8.0));
        pen.rect_filled(bar, 4.0, Color32::from_rgb(31, 52, 110));
        pen.rect_filled(egui::Rect::from_min_size(bar.min,
           Vec2::new(bar.width()*0.67,bar.height())),4.0,Color32::from_rgb(58, 207, 231));
    }

    fn dashboard(&mut self, ui: &mut egui::Ui) {
        if let Some(hero) = &self.hero {
            let size = hero.size_vec2();
            let width = ui.available_width();
            let height = (width * size.y / size.x).min(290.0);
            ui.image((hero.id(), Vec2::new((height * size.x/size.y).min(width), height)));
        } else { Self::draw_original_hero(ui); }
        ui.heading(RichText::new("Multi Backup").size(33.0).color(INK));
        ui.label(RichText::new("I tuoi dati, sempre al sicuro — backup cifrati e ripristino")
            .color(MUTED));
        ui.horizontal_wrapped(|ui| {
            Self::card(ui, "ARCHIVI LOCALI", |ui| {
                ui.label(RichText::new(self.count.to_string()).size(25.0).color(INK));
            });
            Self::card(ui, "CIFRATURA", |ui| {
                ui.label(RichText::new("age / AES-256-GCM").size(18.0).color(INK));
            });
            Self::card(ui, "PROVIDER", |ui| {
                ui.label(RichText::new(self.provider.as_str()).size(21.0).color(INK));
            });
            Self::card(ui, "BUILD", |ui| {
                ui.label(RichText::new(VERSION).color(INK));
            });
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.add_enabled(!self.active,
                egui::Button::new(RichText::new("▶ Start backup").color(INK))
                    .fill(VIOLET)).clicked() { self.run_backup(false); }
            if ui.add_enabled(!self.active,
                egui::Button::new(RichText::new("↻ Resume backup").color(INK))
                    .fill(Color32::from_rgb(28, 125, 83))).clicked() {
                self.run_backup(true);
            }
            if ui.button("Configura…").clicked() { self.page = Page::Settings; }
        });
        ui.separator();
        Self::card(ui, "ATTIVITÀ BACKUP", |ui| {
            ui.label(RichText::new(&self.status).color(INK));
            self.draw_progress(ui);
        });
        ui.add_space(8.0);
        Self::card(ui, "ULTIMI ARCHIVI CIFRATI", |ui| {
            for entry in self.entries.iter().take(6) {
                let name = entry.file_name().unwrap_or_default().to_string_lossy();
                if ui.selectable_label(self.fields.selected_archive == entry.to_string_lossy(),
                    name).clicked() {
                    self.fields.selected_archive = entry.display().to_string();
                    self.page = Page::Restore;
                }
            }
        });
    }
    fn backup(&mut self, ui: &mut egui::Ui) {
        ui.heading("Backup nativo");
        ui.label("I dati vengono compressi e cifrati direttamente dal motore Rust.");
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.provider, "github".to_owned(), "GitHub");
            ui.selectable_value(&mut self.provider, "dropbox".to_owned(), "Dropbox");
        });
        ui.label("Directory privata di destinazione");
        ui.text_edit_singleline(&mut self.fields.output);
        ui.label("Destinatario pubblico age (age1… / age1pq1…) ");
        ui.text_edit_singleline(&mut self.fields.recipient);
        if self.provider == "dropbox" {
            ui.label("Percorso Dropbox, vuoto per l'intero account");
            ui.text_edit_singleline(&mut self.fields.dropbox_path);
            ui.label("Token letto solo da MULTI_BACKUP_DROPBOX_TOKEN, mai salvato");
        } else {
            ui.horizontal(|ui| {
                ui.label("Numero di run CI completi / repo (0=tutti)");
                ui.text_edit_singleline(&mut self.fields.max_runs);
            });
            ui.label("Autenticazione tramite gh auth; nessuna credenziale salvata nella GUI.");
        }
        ui.horizontal(|ui| {
            if ui.add_enabled(!self.active, egui::Button::new("Start nuovo backup")
                .fill(VIOLET)).clicked() { self.run_backup(false); }
            if ui.add_enabled(!self.active, egui::Button::new("Resume senza rinominare")
                .fill(Color32::from_rgb(23, 117, 83))).clicked() {
                self.run_backup(true);
            }
        });
        ui.label(RichText::new(&self.status).color(INK));
        self.draw_progress(ui);
    }
    fn archives(&mut self, ui: &mut egui::Ui) {
        ui.heading("I tuoi backup protetti");
        ui.horizontal(|ui| {
            if ui.button("Aggiorna elenco").clicked() { self.rescan(); }
            ui.label(format!("{} archivi cifrati", self.count));
        });
        egui::ScrollArea::vertical().max_height(520.).show(ui, |ui| {
            for item in &self.entries {
                let path = item.display().to_string();
                ui.horizontal(|ui| {
                    if ui.selectable_label(self.fields.selected_archive == path,
                        item.file_name().unwrap_or_default().to_string_lossy()).clicked() {
                        self.fields.selected_archive = path.clone();
                    }
                    let bytes = item.metadata().map(|v| v.len()).unwrap_or(0);
                    ui.label(format!("{:0.1} MiB", bytes as f64 / (1024.0*1024.0)));
                });
            }
        });
        if ui.button("Verifica / Ripristina archivio selezionato").clicked() {
            self.page = Page::Restore;
        }
        ui.separator();
        ui.label("Per cancellare un archivio locale digita il filename esatto:");
        ui.text_edit_singleline(&mut self.fields.delete_confirm);
        if ui.add_enabled(!self.active, egui::Button::new("Cancella backup selezionato"))
            .clicked() {
            let target = PathBuf::from(&self.fields.selected_archive);
            match archive_management::delete(
                Path::new(&self.fields.output), &target,
                &self.fields.delete_confirm, self.active) {
                Ok(removed) => {
                    self.status = format!("Eliminati {} file locali; audit registrato", removed.len());
                    self.fields.delete_confirm.clear();
                    self.fields.selected_archive.clear();
                    self.rescan();
                }
                Err(error) => self.status = format!("Cancellazione rifiutata: {error}"),
            }
        }
        ui.label(RichText::new(&self.status).color(INK));
    }
    fn restore(&mut self, ui: &mut egui::Ui) {
        ui.heading("Ripristino cifrato");
        ui.label("Il motore Rust richiede una directory NUOVA e autentica tutto lo stream age.");
        ui.label("Archivio .tar.gz.age");
        ui.text_edit_singleline(&mut self.fields.selected_archive);
        ui.label("Il vault sbloccato è usato in memoria. Chiave age esterna opzionale:");
        ui.text_edit_singleline(&mut self.fields.identity);
        ui.label("Nuova directory di destinazione (non può esistere)");
        ui.text_edit_singleline(&mut self.fields.destination);
        ui.horizontal(|ui| {
            if ui.add_enabled(!self.active, egui::Button::new("Verifica integrità"))
                .clicked() { self.run_restore(true); }
            if ui.add_enabled(!self.active, egui::Button::new("Ripristina")
                .fill(VIOLET)).clicked() { self.run_restore(false); }
        });
        ui.separator();
        ui.label("Creazione REMOTA esplicita (non sovrascrive repository o file esistenti)");
        ui.label("Nuovo repository GitHub owner/name (privato)");
        ui.text_edit_singleline(&mut self.fields.remote_repo);
        if ui.add_enabled(!self.active, egui::Button::new("Crea repository da archivio"))
            .clicked() { self.remote_confirm = Some("github".into()); }
        ui.label("Nuovo file Dropbox /cartella/file.ext");
        ui.text_edit_singleline(&mut self.fields.remote_file);
        if ui.add_enabled(!self.active, egui::Button::new("Carica nuovo file su Dropbox"))
            .clicked() { self.remote_confirm = Some("dropbox".into()); }
        ui.label(RichText::new(&self.status).color(INK));
        self.draw_progress(ui);
    }
    /// Provider account/API credentials are never entered in the GUI or saved
    /// to native settings: the independently owner-only JSON config file is
    /// loaded through the core Rust adapter in a bounded read-only worker.
    fn run_server_monitor(&mut self){
        if self.active{return;}
        let origin=self.fields.server_monitor_origin.trim().to_owned();
        let token_file=self.fields.server_monitor_token_file.trim().to_owned();
        if origin.is_empty()||token_file.is_empty(){
            self.status="Indicare endpoint HTTPS e percorso token monitor.read".into();
            return;
        }
        let (tx,rx)=mpsc::channel();
        self.receiver=Some(rx);
        self.active=true;
        self.progress=None;
        self.server_monitor_result.clear();
        self.started=Instant::now();
        self.last_activity=Instant::now();
        thread::spawn(move||match monitor_server(&origin,&token_file){
            Ok(result)=>{
                let _=tx.send(Event::ServerMonitor(result));
                let _=tx.send(Event::Success("Stato server e agenti aggiornato".into()));
            },
            Err(reason)=>{let _=tx.send(Event::Failure(reason));}
        });
    }
    fn server_page(&mut self,ui:&mut egui::Ui){
        ui.heading("Server e agenti");
        ui.label("Monitoraggio remoto Rust read-only tramite HTTPS e token monitor.read.");
        ui.label("Origine HTTPS server (es. https://backup.example.org:8443)");
        ui.text_edit_singleline(&mut self.fields.server_monitor_origin);
        ui.label("File del token monitor.read privato (0600, non salvato nelle preferenze)");
        ui.text_edit_singleline(&mut self.fields.server_monitor_token_file);
        if ui.add_enabled(!self.active,egui::Button::new("Aggiorna stato cluster, DB e agenti"))
            .clicked(){self.run_server_monitor();}
        ui.separator();
        if !self.server_monitor_result.is_empty(){
            ui.label(RichText::new(&self.server_monitor_result).monospace().color(INK));
        }
        ui.label(RichText::new(&self.status).color(MUTED));
        self.draw_progress(ui);
        ui.label("Solo lettura: nessun segreto agenti viene restituito dalla API di monitoraggio.");
    }
    fn run_provider_inventory(&mut self,action:&str){
        if self.active{return;}
        if !matches!(action,"pve-inventory"|"pve-backup-media"|
                          "pbs-snapshots"|"hypervisor-inventory"){
            self.status="Azione provider sconosciuta; sola lettura consentita".into();
            return;
        }
        let config=self.fields.plugin_api_config.trim().to_owned();
        if config.is_empty(){
            self.status="Seleziona un file JSON privato 0600 per l'API del provider".into();
            return;
        }
        let node=self.fields.plugin_pve_node.trim().to_owned();
        let store=self.fields.plugin_pve_storage.trim().to_owned();
        let guest=self.fields.plugin_pve_guest_id.trim().to_owned();
        let namespace=self.fields.plugin_pbs_namespace.trim().to_owned();
        let action=action.to_owned();
        let (tx,rx)=mpsc::channel();
        self.receiver=Some(rx);
        self.active=true;
        self.provider_inventory_result.clear();
        self.started=Instant::now();
        self.last_activity=Instant::now();
        self.status=format!("Inventario {}: interrogazione HTTPS read-only",action);
        thread::spawn(move||{
            let result:Result<String,String>=(||{
                let value=match action.as_str(){
                    "hypervisor-inventory"=>{
                        let cfg=hypervisor_inventory::Config::load(Path::new(&config))
                            .map_err(|e|e.to_string())?;
                        let result=hypervisor_inventory::inventory(&cfg)
                            .map_err(|e|e.to_string())?;
                        serde_json::to_value(&result).map_err(|e|e.to_string())?
                    },
                    "pve-inventory"=>{
                        let cfg=virtualization_inventory::Config::load(Path::new(&config))
                            .map_err(|e|e.to_string())?;
                        let result=virtualization_inventory::inventory(&cfg)
                            .map_err(|e|e.to_string())?;
                        serde_json::to_value(&result).map_err(|e|e.to_string())?
                    },
                    "pve-backup-media"=>{
                        let vmid=guest.parse::<u32>().map_err(|_|
                            "Inserire un ID VM/CT numerico valido")?;
                        let cfg=virtualization_inventory::Config::load(Path::new(&config))
                            .map_err(|e|e.to_string())?;
                        let result=virtualization_inventory::pve_backup_media(
                            &cfg,&node,&store,vmid).map_err(|e|e.to_string())?;
                        serde_json::to_value(&result).map_err(|e|e.to_string())?
                    },
                    "pbs-snapshots"=>{
                        let cfg=virtualization_inventory::Config::load(Path::new(&config))
                            .map_err(|e|e.to_string())?;
                        let result=virtualization_inventory::pbs_snapshots(
                            &cfg,&store,&namespace).map_err(|e|e.to_string())?;
                        serde_json::to_value(&result).map_err(|e|e.to_string())?
                    },
                    _=>return Err("Azione provider non consentita".into())
                };
                let body=serde_json::to_string_pretty(&value)
                    .map_err(|e|e.to_string())?;
                let mut visible: String=body.chars().take(12_000).collect();
                if body.chars().count()>12_000{
                    visible.push_str("\n[Anteprima troncata: usare il CLI Rust JSON per l'inventario completo]");
                }
                Ok(visible)
            })();
            match result{
                Ok(body)=>{
                    let _=tx.send(Event::ProviderInventory(body));
                    let _=tx.send(Event::Success(
                        "Inventario HTTPS completato in sola lettura. Nessun backup o restore certificato.".into()));
                },
                Err(reason)=>{let _=tx.send(Event::Failure(
                    format!("Inventario read-only rifiutato: {reason}")));}
            }
        });
    }
    #[cfg(target_os="linux")]
    fn catalog_panel(&mut self, ui:&mut egui::Ui) {
        use multi_backup_core::plugin_catalog::{self,Mode};
        ui.label("Confronta il catalogo firmato con i plugin locali. La verifica non installa né autorizza moduli.");
        ui.label("Richiesta JSON privata (percorso assoluto)");
        if ui.add_enabled(!self.active,egui::TextEdit::singleline(&mut self.fields.catalog_request)).changed(){
            self.catalog_result=None;
        }
        ui.label("Cartella dello stato già registrato (facoltativa)");
        if ui.add_enabled(!self.active,egui::TextEdit::singleline(&mut self.fields.catalog_state)).changed(){
            self.catalog_result=None;
        }
        let tracked=!self.fields.catalog_state.is_empty();
        if !tracked {
            ui.label("Anteprima senza controllo della sequenza storica.");
        }
        let button=if tracked{"Verifica sequenza e pacchetti"}else{"Mostra anteprima"};
        if ui.add_enabled(!self.active,egui::Button::new(button)).clicked(){
            self.catalog_result=None;
            let file=PathBuf::from(&self.fields.catalog_request);
            let dir=PathBuf::from(&self.fields.catalog_state);
            if !file.is_absolute() || (tracked && !dir.is_absolute()){
                self.status="Inserire percorsi assoluti per il catalogo e lo stato.".into();
                return;
            }
            let (tx,rx)=mpsc::channel();
            self.receiver=Some(rx);
            self.active=true;
            self.started=Instant::now();
            self.last_activity=Instant::now();
            self.progress=None;
            self.status="Verifica del catalogo firmato in corso…".into();
            thread::spawn(move||{
                let result=if tracked {plugin_catalog::tracked(&file,&dir,Mode::Check)}
                           else {plugin_catalog::preview(&file)};
                match result{
                    Ok(report)=>{
                        let _=tx.send(Event::Catalog(report));
                        let _=tx.send(Event::Success("Verifica completata in sola lettura.".into()));
                    }
                    Err(_)=>{
                        let _=tx.send(Event::Failure("Catalogo rifiutato. Verificare stato, firme e autorizzazioni locali.".into()));
                    }
                }
            });
        }
        if let Some(report)=&self.catalog_result {
            ui.label(format!("Sequenza {} · {} offerte · {} pacchetti verificati",
                             report.sequence,report.offers.len(),report.packages_checked));
            if report.packages_checked==0 {ui.label("Nessun pacchetto binario verificato.");}
            egui::ScrollArea::vertical().max_height(240.0).show(ui,|ui|{
                for offer in &report.offers {
                    let release=&offer.release;
                    ui.label(RichText::new(format!("{} · {}",release.id,catalog_label(offer.status))).strong());
                    ui.label(format!("Installata {} · Proposta {} ({})",
                        offer.installed_version.as_deref().unwrap_or("—"),release.version,release.channel));
                    ui.monospace(format!("SHA-256 {}",release.sha256));
                    ui.separator();
                }
            });
        }
    }

    fn plugins(&mut self, ui: &mut egui::Ui) {
        ui.heading("Catalogo plugin Rust");
        ui.label("Input = origine del backup; Output = destinazione dell'archivio. "
            .to_owned() + "Le operazioni di restore hanno uno stato separato.");
        ui.horizontal(|ui| {
            ui.label("Cerca provider:");
            ui.add(egui::TextEdit::singleline(&mut self.fields.plugin_search)
                .hint_text("Nome, ID o funzionalità…").desired_width(280.0));
            if ui.button("Pulisci").clicked() {self.fields.plugin_search.clear();}
        });
        let visible=matching_providers(&self.fields.plugin_search);
        ui.label(RichText::new(format!("{} di {} provider — contratto dal motore Rust",
            visible.len(),plugins::CATALOG.len())).color(MUTED));
        ui.label(RichText::new("Preview NON significa collaudo produttivo. "
            .to_owned() + "Nessun comando di backup viene avviato soltanto selezionando un provider.")
            .small().color(MUTED));
        ui.separator();
        #[cfg(target_os="linux")]
        egui::CollapsingHeader::new("Aggiornamenti plugin firmati (Linux)")
            .default_open(false).show(ui,|ui|self.catalog_panel(ui));
        #[cfg(target_os="linux")]
        egui::CollapsingHeader::new("Mount cloud locale firmato (Linux)")
            .default_open(true).show(ui,|ui|{
                self.cloud_view.ui(ui,self.vault_verified,self.active);
            });
        #[cfg(not(target_os="linux"))]
        ui.label("Mount cloud FUSE: disponibile soltanto su Linux con il pacchetto nativo.");
        egui::CollapsingHeader::new("Inventari remoti sicuri (PVE/PBS/VMware/oVirt)")
            .default_open(false).show(ui,|ui|{
                ui.label("Solo lettura; nessuna operazione distruttiva. File di configurazione API JSON privato (0600), senza password memorizzate nella GUI.");
                ui.label("Configurazione provider (percorso assoluto JSON):");
                ui.text_edit_singleline(&mut self.fields.plugin_api_config);
                ui.label("PVE: nodo (es. pve1). PBS/PVE: storage o datastore:");
                ui.horizontal(|ui|{
                    ui.text_edit_singleline(&mut self.fields.plugin_pve_node);
                    ui.text_edit_singleline(&mut self.fields.plugin_pve_storage);
                });
                ui.horizontal(|ui|{
                    ui.label("VMID PVE:");ui.text_edit_singleline(&mut self.fields.plugin_pve_guest_id);
                    ui.label("Namespace PBS:");ui.text_edit_singleline(&mut self.fields.plugin_pbs_namespace);
                });
                ui.horizontal_wrapped(|ui|{
                    for (action,label) in [
                        ("pve-inventory","Inventario PVE/PBS"),
                        ("pve-backup-media","Archivi di backup PVE"),
                        ("pbs-snapshots","Snapshot PBS"),
                        ("hypervisor-inventory","VMware/oVirt VM")
                    ]{
                        if ui.add_enabled(!self.active,egui::Button::new(label)).clicked(){
                            self.run_provider_inventory(action);
                        }
                    }
                });
                ui.label(RichText::new("Un UPID riuscito e una verifica dichiarata dal provider non dimostrano che Multi Backup abbia cifrato l'archivio o verificato il restore.")
                    .color(MUTED).small());
                if !self.provider_inventory_result.is_empty(){
                    egui::ScrollArea::vertical().max_height(250.0).show(ui,|ui|{
                        ui.label(RichText::new(&self.provider_inventory_result)
                            .monospace().small().color(INK));
                    });
                }
            });
        egui::ScrollArea::vertical().max_height(700.0).show(ui,|ui|{
            for descriptor in visible {
                egui::CollapsingHeader::new(format!("{} — {}",descriptor.id,descriptor.title))
                    .default_open(matches!(descriptor.id,"github"|"dropbox"))
                    .show(ui,|ui|{
                        let access = match descriptor.access_scope {
                            plugins::AccessScope::Personal => "Personale",
                            plugins::AccessScope::Hybrid => "Misto",
                            plugins::AccessScope::Administrative => "Amministrativo (utilizzo delegabile)",
                        };
                        ui.label(RichText::new(format!("Accesso predefinito: {access}")).color(MUTED));
                        ui.label(RichText::new("Backup e restore dipendono dai ruoli autorizzati sulla risorsa; la categoria non concede accesso.").small().color(MUTED));
                        ui.horizontal_wrapped(|ui|{
                            ui.label(format!("Backup input: {:?}",descriptor.backup_input));
                            ui.label(format!("Backup output: {:?}",descriptor.backup_output));
                        });
                        ui.horizontal_wrapped(|ui|{
                            ui.label(format!("Restore input: {:?}",descriptor.restore_input));
                            ui.label(format!("Restore output: {:?}",descriptor.restore_output));
                        });
                        ui.label(RichText::new(descriptor.notes).color(MUTED).small());
                        if let Some(scope)=descriptor.ready_scope {
                            ui.label(RichText::new(format!("READY LIMITATO A: {scope}"))
                                .color(Color32::from_rgb(34,125,75)).small().strong());
                        } else {
                            ui.label(RichText::new("NON READY: Preview/Planned nel perimetro indicato")
                                .color(MUTED).small());
                        }
                        ui.label(RichText::new(format!("Coerenza: {}",descriptor.consistency))
                            .color(MUTED).small());
                        if matches!(descriptor.id,"github"|"dropbox"){
                            if ui.add_enabled(!self.active,
                                egui::Button::new("Apri backup nativo")).clicked(){
                                self.provider=descriptor.id.into();
                                self.page=Page::Backup;
                            }
                        }else if matches!(descriptor.id,"posix"|"nfs"|"smb"|"sshfs"|"gpfs"){
                            if ui.add_enabled(!self.active,
                                egui::Button::new("Configura sorgente montata")).clicked(){
                                self.fields.plugin_input=descriptor.id.into();
                                self.page=Page::Storage;
                            }
                        }else{
                            ui.label(RichText::new(
                                "Nessun comando generico abilitato dalla GUI per questo provider.")
                                .color(MUTED).small());
                        }
                    });
            }
        });
    }
    fn run_immutable_vault(&mut self, action: &str) {
        if self.active{return;}
        let root=PathBuf::from(self.fields.immutable_vault_root.trim());
        let source=PathBuf::from(self.fields.immutable_vault_source.trim());
        let target=PathBuf::from(self.fields.destination.trim());
        let id=self.fields.immutable_vault_snapshot.trim().to_owned();
        let recipient=self.fields.recipient.trim().to_owned();
        let identity=PathBuf::from(self.fields.identity.trim());
        let action=action.to_owned();
        let (tx,rx)=mpsc::channel();
        self.receiver=Some(rx);self.active=true;self.started=Instant::now();self.last_activity=Instant::now();
        self.status="Vault locale: autorizzazione del modulo firmato...".into();
        thread::spawn(move||{
            let result=(||->Result<String,String>{
                let vault=LocalVault::require(&root).map_err(|e|e.to_string())?;
                let value=match action.as_str(){
                    "init"=>vault.init(&recipient),
                    "backup"=>vault.backup(&source),
                    "list"=>vault.list(),
                    "restore"=>vault.restore(&id,&identity,&target),
                    _=>return Err("Operazione vault non supportata".into()),
                }.map_err(|e|e.to_string())?;
                Ok(match action.as_str(){
                    "init"=>"Deposito append-only creato; WORM esterno non verificato".into(),
                    "list"=>format!("Vault locale: {} snapshot",value.as_array().map(|a|a.len()).unwrap_or(0)),
                    "backup"=>format!("Backup vault cifrato {} - {} B",value["id"],value["encrypted_bytes"]),
                    _=>format!("Ripristino vault {} in {}",value["id"],target.display()),
                })
            })();
            match result{Ok(done)=>{let _=tx.send(Event::Success(done));},Err(error)=>{let _=tx.send(Event::Failure(error));}}
        });
    }
    fn run_s3_vault(&mut self, action:&str) {
        if self.active {return;}
        #[cfg(not(target_os="linux"))]{
            let _=action;
            self.status="WORM remoto: il broker dei plugin firmati richiede Linux; nessun fallback statico.".into();
        }
        #[cfg(target_os="linux")]{
            let request_path=PathBuf::from(self.fields.s3_vault_request.trim());
            let receipt_path=PathBuf::from(self.fields.s3_vault_receipt.trim());
            let digest=self.fields.s3_vault_digest.trim().to_owned();
            let timeout=self.fields.plugin_timeout_seconds.trim().to_owned();
            let action=action.to_owned();
            let (tx,rx)=mpsc::channel();
            self.receiver=Some(rx);
            self.active=true;
            self.started=Instant::now();
            self.last_activity=Instant::now();
            self.status="WORM: autorizzazione del modulo firmato...".into();
            thread::spawn(move|| {
                use multi_backup_core::{dynamic_plugins,dynamic_task::{Role,MAX_REQUEST},protected_config};
                use std::os::unix::fs::{OpenOptionsExt,PermissionsExt};
                let result=(||->Result<String,String>{
                    let provision=|name:&str|->Result<PathBuf,String>{
                        let p=PathBuf::from(std::env::var_os(name).ok_or("Runtime firmato non configurato")?);
                        if !p.is_absolute(){return Err("Runtime firmato: percorso assoluto richiesto".into());}
                        Ok(p)
                    };
                    let root=provision("MULTI_BACKUP_PLUGIN_DIR")?;
                    let policy=provision("MULTI_BACKUP_PLUGIN_POLICY")?;
                    let host=provision("MULTI_BACKUP_PLUGIN_HOST")?;
                    let seconds=timeout.parse::<u64>().map_err(|_|"Timeout non valido")?;
                    if !(1..=1800).contains(&seconds)||digest.len()!=64||
                        !digest.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))||
                        !request_path.is_absolute(){return Err("Richiesta assoluta, digest SHA256 e timeout 1–1800 s richiesti".into());}
                    let request=Zeroizing::new(protected_config::read_owner_only(&request_path,MAX_REQUEST as u64).map_err(|e|e.to_string())?);
                    let body:serde_json::Value=serde_json::from_slice(&request).map_err(|_|"Richiesta WORM JSON non valida")?;
                    let role=worm_desktop_role(&action,&body)?;
                    // Reserve an exclusive private receipt BEFORE remote mutation.
                    // Never put this receipt inside the source being archived.
                    let mut output=if matches!(action.as_str(),"backup"|"adopt"){
                        let parent=receipt_path.parent().ok_or("Directory ricevuta obbligatoria")?;
                        if !receipt_path.is_absolute()||receipt_path==request_path||
                            std::fs::canonicalize(parent).map_err(|e|e.to_string())?!=parent||
                            std::fs::metadata(parent).map_err(|e|e.to_string())?.permissions().mode()&0o077!=0{
                            return Err("Ricevuta: nuova destinazione assoluta in directory privata canonica".into());
                        }
                        if action=="backup"{
                            let source=body["source"].as_str().ok_or("Sorgente WORM mancante")?;
                            let source=std::fs::canonicalize(source).map_err(|e|e.to_string())?;
                            if receipt_path.starts_with(&source){return Err("Ricevuta esterna alla sorgente obbligatoria".into());}
                        }
                        let file=std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600)
                            .open(&receipt_path).map_err(|e|e.to_string())?;
                        Some(file)
                    }else{None};
                    let receipt=dynamic_plugins::execute_local_pinned(&root,&policy,"anti-ransomware-vault",role,
                        &host,&request,Duration::from_secs(seconds),&digest).map_err(|e|e.to_string())?;
                    if let Some(file)=output.as_mut(){
                        let record=receipt.get("record").filter(|r|r.is_object()).ok_or("Ricevuta WORM assente: verificare il backend")?;
                        if record["manifest_version"].as_str().is_none_or(|v|v.is_empty()||v=="null")||
                            record["archive_version"].as_str().is_none_or(|v|v.is_empty()||v=="null"){
                            return Err("Ricevuta non pinnata: verificare il backend".into());
                        }
                        let bytes=serde_json::to_vec_pretty(record).map_err(|e|e.to_string())?;
                        file.write_all(&bytes).and_then(|_|file.sync_all()).map_err(|_|"Scrittura ricevuta fallita: verificare il backend prima di riprovare")?;
                        std::fs::File::open(receipt_path.parent().ok_or("Directory ricevuta mancante")?).and_then(|p|p.sync_all()).map_err(|_|"Sincronizzazione directory ricevuta fallita")?;
                        return Ok(format!("WORM firmato: ricevuta pinnata salvata in {}. Conservarla indipendentemente.",receipt_path.display()));
                    }
                    Ok("WORM: operazione firmata completata.".into())
                })();
                match result{
                    Ok(done)=>{let _=tx.send(Event::Success(done));},
                    Err(error)=>{let _=tx.send(Event::Failure(error));},
                }
            });
        }
    }
    fn vault(&mut self, ui: &mut egui::Ui) {
        ui.heading("Vault protetto");
        ui.label("Vault AES-256-GCM / scrypt, compatibile con le identità Python v1.");
        ui.label("Percorso vault .agevault");
        if ui.text_edit_singleline(&mut self.fields.vault_path).changed() {
            self.session_identity = None;
            self.vault_verified = false;
        }
        ui.label("Password");
        ui.add(egui::TextEdit::singleline(&mut self.fields.password).password(true));
        ui.horizontal(|ui| {
            if ui.button("Sblocca").clicked() {
                self.vault_action("verify");
            }
            if ui.button("Crea nuovo vault").clicked() {
                self.vault_action("create");
            }
        });
        ui.label("Percorso nuovo vault o copia di recupero");
        ui.text_edit_singleline(&mut self.fields.recovery_path);
        ui.label("Seconda password (backup oppure nuova)");
        ui.add(egui::TextEdit::singleline(&mut self.fields.password_confirm).password(true));
        ui.horizontal_wrapped(|ui| {
            if ui.button("Esporta recupero").clicked() { self.vault_action("export"); }
            if ui.button("Importa recupero").clicked() { self.vault_action("import"); }
            if ui.button("Cambia password").clicked() { self.vault_action("change"); }
        });
        #[cfg(target_os = "macos")]
        {
            ui.separator();
            ui.label("Touch ID — disponibile sui Mac con impronta registrata");
            ui.horizontal_wrapped(|ui| {
                if ui.button("Sblocca con Touch ID").clicked() {
                    self.macos_biometric("unlock");
                }
                if ui.add_enabled(self.vault_verified,
                    egui::Button::new("Abilita Touch ID (reinserisci password)")).clicked() {
                    self.macos_biometric("enroll");
                }
                if ui.button("Disabilita Touch ID").clicked() {
                    self.macos_biometric("disable");
                }
            });
        }
        ui.label(RichText::new(if self.vault_verified {
            "Vault sbloccato in RAM fino alla chiusura dell'app" }
            else { "Vault non sbloccato" }).color(MUTED));
        ui.separator();
        ui.heading("Deposito locale append-only (plugin firmato)");
        ui.label("Richiede Linux e MULTI_BACKUP_LOCAL_VAULT_SIGNED_CONFIG approvato. Restore con file identity privato esplicito, non con esportazione della chiave in RAM.");
        ui.label("Archivi age append-only, identificativi univoci, verifica SHA256, recupero in cartella NUOVA.");
        ui.label("La resistenza al ransomware richiede WORM/append-only su uno storage fisicamente indipendente. La sola directory locale NON è WORM.");
        ui.label("Directory deposito (deve esistere, separata dalla sorgente)");
        ui.text_edit_singleline(&mut self.fields.immutable_vault_root);
        ui.label("Directory di origine da cifrare");
        ui.text_edit_singleline(&mut self.fields.immutable_vault_source);
        ui.horizontal_wrapped(|ui|{
            if ui.add_enabled(!self.active&&cfg!(target_os="linux"),egui::Button::new("Inizializza deposito")).clicked(){
                self.run_immutable_vault("init");
            }
            if ui.add_enabled(!self.active&&cfg!(target_os="linux"),egui::Button::new("Backup nel vault")).clicked(){
                self.run_immutable_vault("backup");
            }
            if ui.add_enabled(!self.active&&cfg!(target_os="linux"),egui::Button::new("Elenca snapshot")).clicked(){
                self.run_immutable_vault("list");
            }
        });
        ui.label("ID snapshot da ripristinare (32 caratteri esadecimali)");
        ui.text_edit_singleline(&mut self.fields.immutable_vault_snapshot);
        ui.label("Directory NUOVA di restore (usata anche nella pagina Ripristina)");
        ui.text_edit_singleline(&mut self.fields.destination);
        if ui.add_enabled(!self.active&&cfg!(target_os="linux"),egui::Button::new("Ripristina dallo snapshot vault")).clicked(){
            self.run_immutable_vault("restore");
        }
        ui.separator();
        ui.heading("Vault S3 WORM: plugin firmato");
        ui.label("Linux: policy e host approvati dall'amministratore. Nessun fallback statico o credenziale ambientale.");
        ui.label("Richiesta JSON privata (0600, percorso assoluto, profilo esplicito e conferma)");
        ui.text_edit_singleline(&mut self.fields.s3_vault_request);
        ui.label("Digest SHA256 approvato del modulo anti-ransomware-vault");
        ui.text_edit_singleline(&mut self.fields.s3_vault_digest);
        ui.label("Nuovo file ricevuta indipendente (backup e adozione)");
        ui.text_edit_singleline(&mut self.fields.s3_vault_receipt);
        ui.label("Timeout del task (secondi, 1–1800)");
        ui.text_edit_singleline(&mut self.fields.plugin_timeout_seconds);
        ui.label("Ripristino: richiesta con ricevuta pinnata e file identity privato; nessun export automatico della chiave in RAM. Conservare le ricevute anche in caso di esito incerto.");
        ui.horizontal_wrapped(|ui|{
            for (label,action) in [("Preflight writer","preflight-writer"),("Preflight recovery","preflight-recovery"),
                ("Backup WORM","backup"),("Adotta ricevuta storica","adopt"),("Verifica ricevuta","verify"),("Restore nuovo","restore")]{
                if ui.add_enabled(!self.active&&cfg!(target_os="linux"),egui::Button::new(label)).clicked(){
                    self.run_s3_vault(action);
                }
            }
        });
        ui.label(RichText::new(&self.status).color(INK));
    }
    /// Existing native Swift LocalAuthentication + device-bound Keychain
    /// helper. Only the vault password crosses a local pipe, never argv/logs.
    /// Touch ID cannot bypass the Rust vault's AES-GCM authentication.
    #[cfg(target_os = "macos")]
    fn macos_biometric(&mut self, action: &str) {
        let response = (|| -> Result<Option<Zeroizing<String>>, String> {
            let exe = std::env::current_exe().map_err(|e|e.to_string())?;
            let bin = exe.parent().and_then(|p|p.parent())
                .ok_or_else(||"Native Mac app path not found".to_string())?
                .join("Resources/bin/multi-backup-biometric");
            if !std::fs::symlink_metadata(&bin)
                .is_ok_and(|m|m.file_type().is_file()) {
                return Err("Verified native Touch ID helper is missing".into());
            }
            match action {
                "enroll" => {
                    if !self.vault_verified {
                        return Err("First unlock the protected vault with its password".into());
                    }
                    let password = &self.fields.password;
                    vault::verify(Path::new(&self.fields.vault_path), password)
                        .map_err(|_|"Incorrect vault password for enrollment".to_owned())?;
                    let mut child = Command::new(&bin).arg("enroll")
                        .stdin(Stdio::piped()).stdout(Stdio::null())
                        .stderr(Stdio::null()).spawn().map_err(|e|e.to_string())?;
                    {
                        let mut stdin = child.stdin.take().ok_or("No biometric input pipe")?;
                        stdin.write_all(password.as_bytes()).map_err(|e|e.to_string())?;
                    }
                    if !child.wait().map_err(|e|e.to_string())?.success() {
                        return Err("Touch ID enrollment refused (may already be enabled)".into());
                    }
                    Ok(None)
                }
                "unlock" => {
                    let result = Command::new(&bin).arg("unlock")
                        .stderr(Stdio::null()).output().map_err(|e|e.to_string())?;
                    if !result.status.success() {
                        return Err("Touch ID unavailable, not enrolled or denied".into());
                    }
                    let secret = Zeroizing::new(result.stdout);
                    if secret.len() < 12 || secret.len() > 1024 {
                        return Err("Biometric credential size rejected".into());
                    }
                    let password = Zeroizing::new(
                        String::from_utf8(secret.to_vec()).map_err(|e|e.to_string())?);
                    Ok(Some(password))
                }
                "disable" => {
                    let status = Command::new(&bin).arg("disable")
                        .stdout(Stdio::null()).stderr(Stdio::null())
                        .status().map_err(|e|e.to_string())?;
                    if !status.success() {
                        return Err("Could not disable Touch ID credential".into());
                    }
                    Ok(None)
                }
                _ => Err("Unsupported biometric action".into()),
            }
        })();
        match response {
            Ok(password) => {
                if let Some(password) = password {
                    match vault::unlock_identity(
                        Path::new(&self.fields.vault_path), &password) {
                        Ok(secret) => {
                            self.session_identity = Some(Arc::new(secret));
                            self.vault_verified = true;
                            if let Ok(recipient) = vault::verify(
                                Path::new(&self.fields.vault_path), &password) {
                                self.fields.recipient = recipient;
                            }
                            self.status = "Vault sbloccato con Touch ID per questa sessione".into();
                        }
                        Err(_) => {
                            self.status = "Touch ID non ha sbloccato il vault selezionato".into();
                        }
                    }
                } else {
                    self.status = format!("Touch ID: {action} eseguito");
                }
            }
            Err(error) => self.status = error,
        }
        self.fields.password.zeroize();
    }

    fn vault_action(&mut self, action: &str) {
        let original = Path::new(&self.fields.vault_path);
        let extra = Path::new(&self.fields.recovery_path);
        let first = &self.fields.password;
        let second = &self.fields.password_confirm;
        let outcome = match action {
            "verify" => vault::verify(original, first),
            "create" => vault::create(original, first),
            "export" => vault::export_recovery(original, extra, first, second),
            "import" => vault::import_recovery(original, extra, first, second),
            "change" => vault::change_password(original, first, second),
            _ => return,
        };
        match outcome {
            Ok(public) => {
                if action == "verify" || action == "create" {
                    match vault::unlock_identity(original, first) {
                        Ok(secret) => {
                            self.session_identity = Some(Arc::new(secret));
                            self.vault_verified = true;
                        },
                        Err(error) => {
                            self.session_identity = None;
                            self.vault_verified = false;
                            self.status = format!("Sblocco chiave non riuscito: {error}");
                            self.fields.password.zeroize();
                            self.fields.password_confirm.zeroize();
                            return;
                        }
                    }
                }
                self.status = format!("Operazione {action} riuscita per {public}");
                self.fields.recipient = public;
            }
            Err(error) => {
                self.status = format!("Operazione rifiutata: {error}");
            }
        }
        self.fields.password.zeroize();
        self.fields.password_confirm.zeroize();
    }
    fn updates(&mut self, ui: &mut egui::Ui) {
        ui.heading("Aggiornamenti nativi Rust");
        ui.label(format!("Build installata: {VERSION}"));
        ui.label("Origine GitHub ufficiale con SHA-256 verificato.");
        ui.horizontal(|ui| {
            if ui.selectable_value(&mut self.update_channel,
                "early-release".to_string(), "Early release").changed() {
                self.update_info = None;
                self.update_receiver = None;
                self.startup_check_pending = false;
            }
            if ui.selectable_value(&mut self.update_channel,
                "rc".to_string(), "RC").changed() {
                self.update_info = None;
                self.update_receiver = None;
                self.startup_check_pending = false;
            }
            if ui.selectable_value(&mut self.update_channel,
                "stable".to_string(), "Stable").changed() {
                self.update_info = None;
                self.update_receiver = None;
                self.startup_check_pending = false;
            }
        });
        if ui.add_enabled(self.update_receiver.is_none(), egui::Button::new("Controlla aggiornamenti"))
            .clicked() { self.check_native_updates(); }
        if let Some(info) = &self.update_info {
            ui.label(format!("Release: {} — {}", info.channel, info.tag));
            if let Some(asset) = &info.asset {
                ui.label(format!("Asset Rust: {} ({} bytes)", asset.name, asset.bytes));
                if ui.add_enabled(!self.active,
                    egui::Button::new("Scarica e verifica SHA-256 (NON installa)"))
                    .clicked() { self.stage_native_update(); }
            } else {
                ui.label("Nessun pacchetto Rust con SHA-256 disponibile");
            }
        }
        ui.hyperlink_to("Release ufficiali", format!("{REPO}/releases"));
        ui.label(RichText::new(
            "L'aggiornamento scaricato viene verificato ma non eseguito automaticamente. Il rollback atomico è disponibile per installazioni portabili gestite, ad applicazione chiusa."
        ).color(MUTED));
        ui.label(RichText::new(&self.status).color(INK));
        self.draw_progress(ui);
    }

    fn run_chunk_action(&mut self, action:&str) {
        if self.active {return;}
        let root=self.fields.chunk_root.trim().to_string();
        if root.is_empty(){self.status="Specificare il percorso storage".into();return;}
        let key=self.fields.chunk_identity.trim().to_string();
        if action!="init" && key.is_empty() {
            self.status="Richiesta identità age esterna: il vault in RAM non viene esportato".into();
            return;
        }
        let recipient=self.fields.recipient.trim().to_string();
        let destination=self.fields.chunk_destination.trim().to_string();
        let label=self.fields.chunk_label.trim().to_string();
        let top_namespace=self.fields.chunk_top_namespace.trim().to_string();
        let mode=self.fields.chunk_mode.clone();
        let check_chain=self.fields.chunk_verify_full_chain;
        let gc_grace=self.fields.chunk_gc_grace.clone();
        let selection=self.fields.chunk_selection.clone();
        let legacy=self.fields.chunk_legacy_json.clone();
        let volume=self.fields.chunk_volume_mib.clone();
        let chunk_size=self.fields.chunk_size_mib.clone();
        let compressor_name=self.fields.chunk_compressor.clone();
        let plugin_source=self.fields.plugin_source.clone();
        let plugin_input=self.fields.plugin_input.clone();
        let plugin_namespace=self.fields.plugin_namespace.clone();
        let plugin_gpfs_access=self.fields.plugin_gpfs_access.clone();
        let plugin_snapshot_attested=self.fields.plugin_snapshot_attested;
        let plugin_mount_profile=self.fields.plugin_mount_profile.clone();
        let plugin_profile_digest=self.fields.plugin_profile_digest.clone();
        let plugin_module_digest=self.fields.plugin_module_digest.clone();
        let plugin_timeout_seconds=self.fields.plugin_timeout_seconds.clone();
        let id=self.chunk_selected.clone();
        let sources=[
            ("github",self.fields.chunk_git.clone()),
            ("ci",self.fields.chunk_ci.clone()),
            ("metadata",self.fields.chunk_metadata.clone()),
            ("dropbox",self.fields.chunk_dropbox.clone())
        ];
        let action=action.to_string();
        let (tx,rx)=mpsc::channel();
        self.receiver=Some(rx);
        self.active=true;
        self.progress=None;
        self.started=Instant::now();
        self.last_activity=Instant::now();
        self.status=format!("Storage: {} in esecuzione",action);
        thread::spawn(move ||{
            let _=tx.send(Event::Status(format!("{}: verifica oggetti cifrati...",action)));
            let result=(|| -> Result<String,String> {
                let root=Path::new(&root);
                let key=Path::new(&key);
                if action=="init" {
                    let size=chunk_size.parse::<usize>()
                        .map_err(|_|"Dimensione chunk non valida")?;
                    let bytes=size.checked_mul(1024*1024).ok_or("Chunk size overflow")?;
                    let compressor=chunk_store::Compressor::parse(&compressor_name)?;
                    chunk_store::Store::init_compressed(root,&recipient,bytes,compressor)
                        .map_err(|e|e.to_string())?;
                    return Ok(format!("Storage v1 creato con compressione {} (backup precedenti invariati)",compressor_name));
                }
                if action=="import-zip" {
                    let id=portable::import(Path::new(&destination),key,root)
                        .map_err(|e|e.to_string())?;
                    return Ok(format!("Backup logico {} importato e verificato",id));
                }
                let store=chunk_store::Store::open(root,key).map_err(|e|e.to_string())?;
                let message=match action.as_str(){
                    "list"=>format!("{} backup logici accessibili",store.list(key)
                        .map_err(|e|e.to_string())?.len()),
                    "backup"=>{
                        let input:Vec<chunk_store::Source>=sources.iter()
                            .filter(|(_,path)|!path.trim().is_empty())
                            .map(|(namespace,path)|chunk_store::Source{
                                namespace:(*namespace).to_owned(),
                                directory:PathBuf::from(path.trim())
                            }).collect();
                        if input.is_empty(){return Err("Nessuna directory fonte selezionata".into());}
                        let kind=chunk_store::BackupKind::parse(&mode)?;
                        let parent=if kind==chunk_store::BackupKind::Incremental {
                            if id.is_empty(){return Err("Selezionare il backup precedente per l'incrementale".into());}
                            Some(id.as_str())
                        }else{None};
                        let b=store.backup_local_sources(key,&label,&top_namespace,&input,
                            kind,parent).map_err(|e|e.to_string())?;
                        format!("Creato un solo backup logico {} con {} file",
                            b.id,b.entries.len())
                    },
                    "plugin-backup"=>{
                        #[cfg(not(target_os="linux"))]{
                            let _=(&plugin_source,&plugin_input,&plugin_namespace,&plugin_gpfs_access,
                                plugin_snapshot_attested,&plugin_mount_profile,&plugin_profile_digest,
                                &plugin_module_digest,&plugin_timeout_seconds);
                            return Err("Il runtime dei plugin firmati è attualmente disponibile su Linux. Le operazioni locali dello storage rimangono disponibili.".into());
                        }
                        #[cfg(target_os="linux")]{
                            if !plugin_snapshot_attested{return Err("Attestare esplicitamente la coerenza della sorgente prima dell'esecuzione firmata".into());}
                            let provision=|name:&str|->Result<PathBuf,String>{
                                let p=PathBuf::from(std::env::var_os(name).ok_or("Runtime firmato non configurato dall'amministratore")?);
                                if !p.is_absolute(){return Err("Runtime firmato: percorso assoluto richiesto".into());}
                                Ok(p)
                            };
                            let access=if plugin_input=="gpfs"{
                                Some(plugins::GpfsAccess::parse(&plugin_gpfs_access).map_err(|e|e.to_string())?)
                            }else{None};
                            let kind=chunk_store::BackupKind::parse(&mode)?;
                            let parent=if kind==chunk_store::BackupKind::Incremental{
                                if id.is_empty(){return Err("Selezionare il backup precedente per l'incrementale".into());}
                                Some(id.as_str())
                            }else{None};
                            let timeout=plugin_timeout_seconds.trim().parse::<u64>().map_err(|_|"Timeout plugin non valido")?;
                            let b=multi_backup_core::dynamic_plugins::execute_pinned_tree_backup(
                                &provision("MULTI_BACKUP_PLUGIN_DIR")?,&provision("MULTI_BACKUP_PLUGIN_POLICY")?,
                                &provision("MULTI_BACKUP_PLUGIN_HOST")?,&plugin_input,&plugin_module_digest,
                                Path::new(&plugin_mount_profile),&plugin_profile_digest,Path::new(&plugin_source),
                                root,key,&label,&plugin_namespace,&top_namespace,parent,Duration::from_secs(timeout),access
                            ).map_err(|e|e.to_string())?;
                            format!("Plugin firmato {}: backup logico {} con {} file verificati",
                                plugin_input,b["id"].as_str().unwrap_or(""),b["entries"].as_u64().unwrap_or(0))
                        }
                    },
                    "migrate-legacy"=>{
                        let json=std::fs::read_to_string(&legacy)
                            .map_err(|e|format!("JSON archivi legacy: {e}"))?;
                        let pairs:Vec<serde_json::Value>=serde_json::from_str(&json)
                            .map_err(|e|e.to_string())?;
                        let mut items=Vec::new();
                        for pair in pairs {
                            items.push(chunk_store::LegacySource{
                                namespace:pair["namespace"].as_str()
                                    .ok_or("Namespace legacy mancante")?.into(),
                                archive:pair["archive"].as_str()
                                    .ok_or("Percorso archivio legacy mancante")?.into()
                            });
                        }
                        let b=store.import_legacy(key,&label,&items)
                            .map_err(|e|e.to_string())?;
                        format!("Migrati {} file in UN backup logico {}",
                            b.entries.len(),b.id)
                    },
                    "protect-backup"=>{
                        let changed=store.protect_backup(key,&id)
                            .map_err(|e|e.to_string())?;
                        format!("Backup {}: {}",&id,
                            if changed {"PROTETTO dalla cancellazione"}else{"già protetto"})
                    },
                    "unprotect-backup"=>{
                        let changed=store.unprotect_backup(key,&id,&id)
                            .map_err(|e|e.to_string())?;
                        format!("Backup {}: {}",&id,
                            if changed {"protezione rimossa"}else{"già non protetto"})
                    },
                    "delete-backup"=>{
                        let moved=store.delete_backup_rebase(key,&id,&id)
                            .map_err(|e|e.to_string())?;
                        format!("Backup {} rimosso e {} successori riconciliati. Chunk condivisi conservati fino alla garbage collection.",&id,moved)
                    },
                    "gc-preview" | "gc-collect"=>{
                        let grace=gc_grace.parse::<u64>()
                            .map_err(|_|"Ore di conservazione GC non valide")?;
                        let report=store.garbage_collect(key,grace,action=="gc-collect")
                            .map_err(|e|e.to_string())?;
                        format!("GC {}: {} chunk candidati, {} stripe obsolete, {} chunk vincolati da parità condivisa; {} B recuperabili; eliminati {} chunk e {} stripe ({} B).",
                            if action=="gc-preview"{"ANTEPRIMA"}else{"ESEGUITA"},
                            report.orphan_chunk_candidates,report.obsolete_stripe_candidates,
                            report.blocked_chunks_by_shared_parity,
                            report.reclaimable_bytes,report.deleted_chunks,
                            report.deleted_stripes,report.reclaimed_bytes)
                    },
                    "info"=>{
                        let info=backup_chain::details(&store,key,&id)
                            .map_err(|e|e.to_string())?;
                        let s=&info.snapshot;
                        format!("Backup {:?} | file {} | non compressi {} B | compressi {} B | deduplicati e compressi {} B | nuove parti incrementali {} B | catena {} snapshot | totale {}",
                            info.kind,s.file_count,s.uncompressed_bytes,
                            s.compressed_bytes,s.deduplicated_compressed_bytes,
                            s.incremental_new_compressed_bytes,info.chain.len(),
                            info.full_reference_id)
                    },
                    "verify"=>{
                        let r=backup_chain::verify_chain(&store,key,&id,check_chain)
                            .map_err(|e|e.to_string())?;
                        if !r.healthy{return Err(format!("Integrità compromessa: {}",
                            r.issues.join("; ")))}
                        format!("Integrità verificata: {} backup (catena {}), totale di riferimento {}",
                            r.verified_ids.len(),
                            if check_chain {"completa"}else{"singolo"},
                            r.full_reference_id)
                    },
                    "repair"=>{
                        let n=store.repair(key,&id).map_err(|e|e.to_string())?;
                        format!("Riparazione completata: {} chunk ricostruiti",n)
                    },
                    "restore"=>{
                        let choices:Vec<String>=selection.split(['\n',';'])
                            .map(str::trim).filter(|s|!s.is_empty())
                            .map(str::to_owned).collect();
                        let n=store.restore_local(key,&id,&choices,Path::new(&destination))
                            .map_err(|e|e.to_string())?;
                        format!("{} file ricostruiti nella nuova directory {}",n,destination)
                    },
                    "export-legacy"=>{
                        let n=store.export_legacy(key,&id,Path::new(&destination))
                            .map_err(|e|e.to_string())?;
                        format!("{} file esportati in archivio legacy age autenticato",n)
                    },
                    "export-zip"=>{
                        let mib=volume.parse::<u64>()
                            .map_err(|_|"Dimensione volumi ZIP non valida")?;
                        let files=portable::export(&store,key,&id,Path::new(&destination),mib)
                            .map_err(|e|e.to_string())?;
                        format!("Esportati {} volumi ZIP64 cifrati",files.len())
                    },
                    "relocate"=>{
                        let r=store.relocate(key,Path::new(&destination),false)
                            .map_err(|e|e.to_string())?;
                        format!("Storage copiato e verificato: {} backup logici, {} oggetti; origine preservata",
                            r.logical_backups,r.encrypted_objects)
                    },
                    _=>return Err("Operazione storage sconosciuta".into())
                };
                if let Ok(catalog)=store.list(key){
                    let _=tx.send(Event::ChunkCatalog(catalog));
                }
                Ok(message)
            })();
            match result {
                Ok(message)=>{let _=tx.send(Event::Success(message));}
                Err(error)=>{let _=tx.send(Event::Failure(error));}
            }
        });
    }
    fn storage(&mut self,ui:&mut egui::Ui){
        ui.heading("Storage a chunk · un backup logico");
        ui.label("I chunk, le parità e i manifest sono oggetti interni. Il browser mostra un solo backup per ciclo.");
        ui.label("Directory del nuovo storage v1 (gli archivi .tar.gz.age esistenti non vengono modificati)");
        ui.text_edit_singleline(&mut self.fields.chunk_root);
        ui.label("File identity age esterno (temporaneo requisito del motore v1)");
        ui.text_edit_singleline(&mut self.fields.chunk_identity);
        ui.label("Recipient pubblico age");
        ui.text_edit_singleline(&mut self.fields.recipient);
        egui::ComboBox::from_label("Compressione del NUOVO storage")
            .selected_text(match self.fields.chunk_compressor.as_str(){
                "xz"=>"XZ / LZMA2 (livello 6)","gzip"=>"Gzip",
                "none"=>"Nessuna","zstd"=>"Zstandard",
                _=>"Zstandard"
            })
            .show_ui(ui,|ui|{
                ui.selectable_value(&mut self.fields.chunk_compressor,"zstd".into(),
                                    "Zstandard (default, livello 3)");
                ui.selectable_value(&mut self.fields.chunk_compressor,"xz".into(),
                                    "XZ / LZMA2 (livello 6)");
                ui.selectable_value(&mut self.fields.chunk_compressor,"gzip".into(),
                                    "Gzip");
                ui.selectable_value(&mut self.fields.chunk_compressor,"none".into(),
                                    "Nessuna compressione");
            });
        ui.label("Il compressore è fissato nello storage cifrato; i backup esistenti restano invariati.");
        ui.horizontal_wrapped(|ui|{
            ui.label("Chunk MiB");ui.text_edit_singleline(&mut self.fields.chunk_size_mib);
            if ui.add_enabled(!self.active,egui::Button::new("Crea storage v1"))
                .clicked(){self.run_chunk_action("init");}
            if ui.add_enabled(!self.active,egui::Button::new("Aggiorna backup logici"))
                .clicked(){self.run_chunk_action("list");}
        });
        ui.separator();
        ui.label("Etichetta del backup logico");
        ui.text_edit_singleline(&mut self.fields.chunk_label);
        egui::ComboBox::from_label("Modalità")
            .selected_text(if self.fields.chunk_mode=="incremental"{"Incrementale"}else{"Totale"})
            .show_ui(ui,|ui|{
                ui.selectable_value(&mut self.fields.chunk_mode,"full".into(),"Totale");
                ui.selectable_value(&mut self.fields.chunk_mode,"incremental".into(),"Incrementale");
            });
        if self.fields.chunk_mode=="incremental" {
            ui.label("Incrementale: seleziona nel browser il backup precedente. I chunk invariati saranno deduplicati.");
        }
        ui.label("Namespace superiore (opzionale; può contenere cartelle annidate: Roma1/Cluster/VM)");
        ui.text_edit_singleline(&mut self.fields.chunk_top_namespace);
        ui.separator();
        ui.heading("Plugin firmato → Storage cifrato");
        ui.label("Runtime Linux approvato dall'amministratore: MULTI_BACKUP_PLUGIN_DIR, MULTI_BACKUP_PLUGIN_POLICY e MULTI_BACKUP_PLUGIN_HOST.");
        if !cfg!(target_os="linux"){
            ui.label("Su questo sistema usare le operazioni locali dello storage; il runtime firmato richiede Linux.");
        }
        egui::ComboBox::from_label("Plugin sorgente")
            .selected_text(self.fields.plugin_input.clone())
            .show_ui(ui,|ui|{
                for id in ["posix","nfs","smb","sshfs","gpfs","cephfs","glusterfs","lustre","webdav"] {
                    ui.selectable_value(&mut self.fields.plugin_input,id.to_string(),id);
                }
            });
        ui.label("Directory sorgente (mountpoint esatto per i filesystem remoti)");
        ui.text_edit_singleline(&mut self.fields.plugin_source);
        ui.label("Namespace del plugin nel backup logico");
        ui.text_edit_singleline(&mut self.fields.plugin_namespace);
        ui.label("Profilo mount JSON privato (percorso assoluto)");
        ui.text_edit_singleline(&mut self.fields.plugin_mount_profile);
        ui.label("SHA-256 del profilo approvato");
        ui.text_edit_singleline(&mut self.fields.plugin_profile_digest);
        ui.label("SHA-256 del modulo approvato");
        ui.text_edit_singleline(&mut self.fields.plugin_module_digest);
        ui.label("Timeout operazione (1–1800 secondi)");
        ui.text_edit_singleline(&mut self.fields.plugin_timeout_seconds);
        ui.checkbox(&mut self.fields.plugin_snapshot_attested,
            "Attesto sorgente coerente/quiescente; per i mount remoti è richiesto read-only");
        if self.fields.plugin_input!="posix" {
            if self.fields.plugin_input=="gpfs" {
                egui::ComboBox::from_label("Protocollo GPFS CES")
                    .selected_text(self.fields.plugin_gpfs_access.clone())
                    .show_ui(ui,|ui|{
                        for mode in ["ces-nfs","ces-smb"] {
                            ui.selectable_value(&mut self.fields.plugin_gpfs_access,
                                mode.to_string(),mode);
                        }
                    });
            }
            ui.label("La dichiarazione NON verifica indipendentemente lo snapshot remoto né ACL/xattr.");
        }
        if ui.add_enabled(!self.active && cfg!(target_os="linux") && self.fields.plugin_snapshot_attested &&
            !self.fields.plugin_mount_profile.is_empty() && self.fields.plugin_profile_digest.len()==64 &&
            self.fields.plugin_module_digest.len()==64,
            egui::Button::new("Crea backup tramite plugin firmato").fill(VIOLET))
            .clicked(){self.run_chunk_action("plugin-backup");}
        ui.separator();
        ui.label("Directory Git (opzionale; preparata dal motore/provider)");
        ui.text_edit_singleline(&mut self.fields.chunk_git);
        ui.label("Directory CI / Actions (opzionale)");
        ui.text_edit_singleline(&mut self.fields.chunk_ci);
        ui.label("Directory metadati (opzionale)");
        ui.text_edit_singleline(&mut self.fields.chunk_metadata);
        ui.label("Directory Dropbox (opzionale)");
        ui.text_edit_singleline(&mut self.fields.chunk_dropbox);
        if ui.add_enabled(!self.active,egui::Button::new("Crea UN backup logico cifrato")
             .fill(VIOLET)).clicked(){self.run_chunk_action("backup");}
        ui.separator();
        ui.heading("Browser backup logici");
        let backup_list=self.chunk_backups.clone();
        egui::ScrollArea::vertical().max_height(300.0).show(ui,|ui|{
            for backup in backup_list {
                let selected=self.chunk_selected==backup.id;
                let name=format!("{} {:?} {} [{}] ({} file) · {}",
                    if backup.protected {"🔒 PROTETTO"} else {"◯"},
                    backup.kind,backup.label,
                    if backup.top_namespace.is_empty() {"/"}else{&backup.top_namespace},
                    backup.entries.len(),&backup.id[..12]);
                if ui.selectable_label(selected,name).clicked() {
                    self.chunk_selected=backup.id.clone();
                }
                if selected {
                    for file in &backup.entries {
                        ui.horizontal(|ui|{
                            if ui.small_button("+").on_hover_text("Aggiungi alla selezione")
                                .clicked(){
                                if !self.fields.chunk_selection.is_empty(){
                                    self.fields.chunk_selection.push('\n');
                                }
                                self.fields.chunk_selection.push_str(&file.path);
                            }
                            ui.label(format!("📄 {}  ({} B)",file.path,file.bytes));
                        });
                    }
                }
            }
        });
        ui.separator();
        ui.heading("Protezione del backup selezionato");
        let selected=self.chunk_backups.iter()
            .find(|b|b.id==self.chunk_selected).cloned();
        if let Some(backup)=selected {
            ui.label(if backup.protected {
                "🔒 Questo backup è PROTETTO: retention, eliminazione manuale e GC non devono rimuoverlo."
            } else {
                "Questo backup non è protetto. Puoi attivare la protezione in qualsiasi momento."
            });
            ui.label(format!("Tipo: {:?} · precedente: {}",
                backup.kind,backup.parent_id.as_deref().unwrap_or("nessuno")));
            if ui.add_enabled(!self.active,egui::Button::new("Informazioni e dimensioni della catena"))
                .clicked(){self.run_chunk_action("info");}
            ui.horizontal_wrapped(|ui|{
                if !backup.protected {
                    if ui.add_enabled(!self.active,egui::Button::new("🔒 Proteggi backup"))
                        .clicked(){self.run_chunk_action("protect-backup");}
                } else if ui.add_enabled(!self.active,
                    egui::Button::new("Rimuovi protezione...")).clicked(){
                    self.chunk_confirmation=Some(("unprotect-backup".into(),backup.id.clone()));
                }
                if ui.add_enabled(!self.active && !backup.protected,
                    egui::Button::new("Elimina backup...")).clicked(){
                    self.chunk_confirmation=Some(("delete-backup".into(),backup.id.clone()));
                }
            });
        } else {
            ui.label("Seleziona un backup logico per gestire la protezione.");
        }
        ui.label("La protezione applicativa è diversa dalla parità 8+2 e non sostituisce la retention WORM.");
        ui.label("File/cartelle da ripristinare (una selezione per riga; vuoto = backup completo)");
        ui.add(egui::TextEdit::multiline(&mut self.fields.chunk_selection).desired_rows(3));
        ui.label("Nuova directory destinazione (restore, ZIP, import o copia storage)");
        ui.text_edit_singleline(&mut self.fields.chunk_destination);
        ui.checkbox(&mut self.fields.chunk_verify_full_chain,
            "Verifica completa catena (default, dal full fino a questo incremento)");
        ui.horizontal_wrapped(|ui|{
            if ui.add_enabled(!self.active,egui::Button::new("Verifica integrità"))
                .clicked(){self.run_chunk_action("verify");}
            if ui.add_enabled(!self.active,egui::Button::new("Ripara con parità"))
                .clicked(){self.run_chunk_action("repair");}
            if ui.add_enabled(!self.active,egui::Button::new("Restore selezione"))
                .clicked(){self.run_chunk_action("restore");}
        });
        ui.horizontal_wrapped(|ui|{
            ui.label("ZIP64 MiB");ui.text_edit_singleline(&mut self.fields.chunk_volume_mib);
            if ui.add_enabled(!self.active,egui::Button::new("Esporta ZIP64"))
                .clicked(){self.run_chunk_action("export-zip");}
            if ui.add_enabled(!self.active,egui::Button::new("Importa ZIP64"))
                .clicked(){self.run_chunk_action("import-zip");}
            if ui.add_enabled(!self.active,egui::Button::new("Esporta archivio legacy age"))
                .clicked(){self.run_chunk_action("export-legacy");}
            if ui.add_enabled(!self.active,egui::Button::new("Copia storage verificato"))
                .clicked(){self.run_chunk_action("relocate");}
        });
        ui.separator();
        ui.heading("Garbage collection: libera spazio solo dopo il purge");
        ui.label("Un purge elimina o riconcilia i manifest, ma NON cancella i chunk. La GC usa un periodo di sicurezza e rispetta i riferimenti di tutti i backup.");
        ui.horizontal_wrapped(|ui|{
            ui.label("Grace period (ore, minimo 24):");
            ui.text_edit_singleline(&mut self.fields.chunk_gc_grace);
            if ui.add_enabled(!self.active,egui::Button::new("Anteprima spazio liberabile"))
                .clicked(){self.run_chunk_action("gc-preview");}
            if ui.add_enabled(!self.active,egui::Button::new("Esegui GC..."))
                .clicked(){self.chunk_confirmation=Some(("gc-collect".into(),"GC".into()));}
        });
        ui.label("Le stripe di parità miste (chunk ancora utilizzati e orfani) restano integre finché il repack non è certificato.");
        ui.label("File JSON con gli archivi tar.gz.age legacy da riunire nello stesso backup");
        ui.text_edit_singleline(&mut self.fields.chunk_legacy_json);
        if ui.add_enabled(!self.active,egui::Button::new("Migra archivi legacy nel manifest unico"))
            .clicked(){self.run_chunk_action("migrate-legacy");}
        ui.label(RichText::new("La copia dello storage non elimina l'origine; usare una destinazione nuova. Nessun mount live ancora abilitato.").color(MUTED));
        ui.label(RichText::new(&self.status).color(INK));
        self.draw_progress(ui);
    }

    fn settings(&mut self, ui: &mut egui::Ui) {
        ui.heading("Impostazioni");
        ui.label("Directory privata per gli archivi");
        ui.text_edit_singleline(&mut self.fields.output);
        ui.label("Destinatario pubblico age");
        ui.text_edit_singleline(&mut self.fields.recipient);
        ui.label("Numero di CI GitHub conservate per repository");
        ui.text_edit_singleline(&mut self.fields.max_runs);
        ui.label("Cartella Dropbox di origine");
        ui.text_edit_singleline(&mut self.fields.dropbox_path);
        ui.checkbox(&mut self.fields.automatic_updates,
            "Controlla gli aggiornamenti su GitHub all’avvio");
        ui.label("Salva per applicare dal prossimo avvio. Il controllo manuale resta disponibile.");
        ui.label("Le impostazioni salvate contengono soltanto preferenze NON segrete.");
        if ui.add_enabled(!self.active,egui::Button::new("Salva impostazioni")).clicked(){
            match build_native_prefs(&self.fields,&self.provider,&self.update_channel)
                .and_then(|prefs|native_save_at(&native_settings_path(),&prefs)){
                Ok(())=>self.status="Impostazioni native salvate in file privato".into(),
                Err(error)=>self.status=format!("Impostazioni rifiutate: {error}"),
            }
        }
        ui.label(RichText::new(&self.status).color(MUTED));
        if ui.button("Aggiorna archivi").clicked() {
            self.rescan();
            self.status = "Inventario aggiornato".into();
        }
    }
    fn unlock_screen(&mut self, root_ui: &mut egui::Ui) {
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(NAVY))
            .show(root_ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(55.0);
                    if let Some(logo) = &self.logo {
                        ui.image((logo.id(), Vec2::new(100.0,100.0)));
                    }
                    ui.heading(RichText::new("Multi Backup — Vault protetto")
                        .size(27.0).color(INK));
                    ui.label("Per proteggere i backup esistenti, sblocca la chiave prima di usare l'app.");
                    ui.add_space(14.0);
                    ui.label("Vault cifrato esistente (percorso legacy compatibile):");
                    ui.add(egui::TextEdit::singleline(&mut self.fields.vault_path)
                        .desired_width(460.0));
                    ui.add_space(6.0);
                    ui.label("Password del vault");
                    let response = ui.add(egui::TextEdit::singleline(&mut self.fields.password)
                        .password(true).desired_width(280.0));
                    let proceed = ui.add(egui::Button::new("Sblocca vault")
                        .fill(VIOLET)).clicked()
                        || (response.lost_focus() && ui.input(|input|
                            input.key_pressed(egui::Key::Enter)));
                    if proceed {
                        match vault::unlock_identity(
                            Path::new(&self.fields.vault_path),
                            &self.fields.password) {
                            Ok(secret) => {
                                self.session_identity = Some(Arc::new(secret));
                                self.vault_verified = true;
                                if let Ok(public) = vault::verify(
                                    Path::new(&self.fields.vault_path), &self.fields.password) {
                                    self.fields.recipient = public;
                                }
                                self.status = "Vault autenticato per questa sessione".into();
                            },
                            Err(_) => {
                                self.status = "Password errata o vault non valido; accesso negato".into();
                            }
                        }
                        self.fields.password.zeroize();
                    }
                    #[cfg(target_os = "macos")]
                    if ui.button("Sblocca con Touch ID, se già configurato").clicked() {
                        self.macos_biometric("unlock");
                    }
                    ui.add_space(18.0);
                    ui.label(RichText::new(&self.status).color(MUTED));
                    ui.label(RichText::new(
                        "La chiave privata non viene mai salvata in un file in chiaro.")
                        .color(MUTED).small());
                });
            });
    }

    fn about(&mut self, ctx: &Context) {
        let mut open = self.about;
        egui::Window::new("About Multi Backup")
            .collapsible(false).resizable(true)
            .open(&mut open).default_width(430.)
            .show(ctx, |ui| {
                if let Some(logo) = &self.logo {
                    ui.image((logo.id(), Vec2::new(72.,72.)));
                }
                ui.heading(RichText::new("Multi Backup").size(26.).color(INK));
                ui.label("Native Rust desktop");
                ui.separator();
                ui.label(format!("Versione: {VERSION}"));
                ui.label(format!("Build: {BUILD_SHA}"));
                ui.label(format!("Autore: {AUTHOR}"));
                ui.label("Licenza: EUPL-1.2");
                ui.label("Sicurezza: age / scrypt / AES-256-GCM");
                ui.hyperlink_to("Repository del progetto", REPO);
                ui.label(RichText::new(
                    "Anteprima nativa: compatibilità con gli archivi r018, \
                     provider e restore ancora in qualificazione."
                ).color(MUTED));
            });
        self.about = open;
    }
}
impl eframe::App for NativeApp {
    fn ui(&mut self, root_ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let context = root_ui.ctx().clone();
        let ctx = &context;
        if let Some(frames) = &mut self.smoke_frames {
            *frames += 1;
            // A single native GUI process visits every sidebar page instead
            // of re-running the entire UI test ten times.
            let index=(*frames-1)/3;
            if index<Page::ALL.len(){
                self.page=Page::ALL[index];
                if (*frames-1)%3==0{
                    println!("RUST_GUI_PAGE_SMOKE={}",self.page.label());
                }
            }else if *frames==Page::ALL.len()*3+1{
                self.about=true;
                println!("RUST_GUI_PAGE_SMOKE=About");
            }
            if *frames>=Page::ALL.len()*3+4{
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            ctx.request_repaint_after(Duration::from_millis(90));
        }
        self.poll();
        #[cfg(target_os="linux")]
        self.cloud_view.tick(ctx,self.vault_verified);
        if self.must_unlock_on_start && !self.vault_verified {
            self.unlock_screen(root_ui);
            if self.about { self.about(ctx); }
            return;
        }
        if self.smoke_frames.is_none() && self.startup_check_pending {
            self.check_native_updates();
        }
        self.poll_native_updates(ctx);
        if let Some(info)=&self.update_info{
            if BUILD_SHA.len()==40&&info.source_commit!=BUILD_SHA&&info.asset.is_some(){
                let message=format!("Release {} disponibile sul canale {}. Verificare prima di aggiornare.",info.tag,info.channel);
                egui::Panel::bottom("native-release-notice").show(root_ui,|ui|{
                    ui.horizontal_wrapped(|ui|{
                        ui.label(message);
                        if ui.button("Aggiornamenti").clicked(){self.page=Page::Updates;}
                    });
                });
            }
        }
        if self.active { ctx.request_repaint_after(Duration::from_millis(100)); }
        #[cfg(target_os="linux")]
        if self.cloud_view.running(){
            egui::Panel::bottom("cloud-view-active").show(root_ui,|ui|{
                ui.horizontal_wrapped(|ui|{
                    let discovery=self.cloud_view.discovering();let preparing=self.cloud_view.preparing_tree();let local=self.cloud_view.local_operation();
                    ui.label(if local{"Operazione cache/profilo locale in corso"}else if preparing{"Preparazione albero cloud in corso"}else if discovery{"Discovery cloud firmata in corso"}else{"Sessione mount cloud locale in corso"});
                    if ui.button(if local{"Vai alla cache"}else if preparing{"Vai alla preparazione"}else if discovery{"Vai alla discovery"}else{"Vai al mount"}).clicked(){self.page=Page::Plugins;}
                    if ui.button(if local{"Annulla operazione locale"}else if preparing{"Annulla preparazione"}else if discovery{"Annulla discovery"}else{"Smonta"}).clicked(){self.cloud_view.stop();}
                });
            });
        }
        egui::Panel::top("app-toolbar").frame(egui::Frame::NONE.fill(NAVY))
            .show(root_ui, |ui| {
                ui.horizontal(|ui| {
                    if ui.button("☰").clicked() {self.sidebar = !self.sidebar;}
                    ui.label(RichText::new("Multi Backup").color(INK).size(22.).strong());
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("ⓘ About").clicked() { self.about = true; }
                        ui.label(RichText::new("SPAZIO BACKUP PROTETTO").color(MUTED));
                    });
                });
            });
        if self.sidebar {
            egui::Panel::left("sidebar").resizable(false)
                .default_size(242.).min_size(242.)
                .frame(egui::Frame::NONE.fill(Color32::from_rgb(8,29,67)))
                .show(root_ui, |ui| {
                    ui.add_space(12.0);
                    if let Some(logo) = &self.logo {
                        ui.vertical_centered(|ui| {
                            ui.image((logo.id(), Vec2::new(88.,88.)));
                            ui.label(RichText::new("Multi Backup").size(23.)
                                .strong().color(INK));
                            ui.label(RichText::new("Backup sicuri e affidabili").color(MUTED));
                        });
                    }
                    ui.add_space(18.0);
                    ui.label(RichText::new("IL TUO SPAZIO").color(MUTED).strong());
                    for page in Page::ALL {
                        if page == Page::Vault {
                            ui.separator();
                            ui.label(RichText::new("PREFERENZE").color(MUTED).strong());
                        }
                        let selected = self.page == page;
                        if ui.add(egui::Button::new(RichText::new(page.label()).size(16.)
                                .color(INK))
                                .fill(if selected {VIOLET} else {PANEL})
                                .min_size(Vec2::new(212., 35.))).clicked() {
                            self.page = page;
                        }
                    }
                    ui.separator();
                    ui.label(RichText::new("Licenza: EUPL-1.2").small().color(MUTED));
                    ui.label(RichText::new(format!("Autore: {AUTHOR}")).small().color(MUTED));
                    ui.label(RichText::new(VERSION).small().color(MUTED));
                });
        }
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(NAVY))
            .show(root_ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.set_min_width(420.0);
                    ui.add_space(18.);
                    match self.page {
                        Page::Dashboard => self.dashboard(ui),
                        Page::Backup => self.backup(ui),
                        Page::Archives => self.archives(ui),
                        Page::Restore => self.restore(ui),
                        Page::Storage => self.storage(ui),
                        Page::Plugins => self.plugins(ui),
                        Page::Server => self.server_page(ui),
                        Page::Vault => self.vault(ui),
                        Page::Updates => self.updates(ui),
                        Page::Settings => self.settings(ui),
                    }
                });
            });
        if self.about { self.about(ctx); }
        if let Some((operation,backup_id))=self.chunk_confirmation.clone() {
            let mut open=true;
            egui::Window::new(if operation=="unprotect-backup" {
                    "Conferma rimozione protezione"
                } else if operation=="gc-collect" {
                    "Conferma garbage collection fisica"
                } else { "Conferma eliminazione backup" })
                .collapsible(false).resizable(false)
                .open(&mut open).show(ctx,|ui|{
                    ui.label(if operation=="unprotect-backup" {
                        "Il backup tornerà eliminabile manualmente o tramite retention, se scaduto."
                    } else if operation=="gc-collect" {
                        "La garbage collection ELIMINERÀ FISICAMENTE solo ciphertext orfani oltre il grace period. I chunk delle stripe condivise restano preservati."
                    } else {
                        "I successori verranno ricondotti al backup precedente, o promossi a full. Solo il manifest sarà rimosso; i chunk resteranno fino alla GC."
                    });
                    ui.monospace(&backup_id);
                    ui.horizontal(|ui|{
                        if ui.button("Annulla").clicked(){self.chunk_confirmation=None;}
                        if ui.button("Conferma operazione").clicked(){
                            self.chunk_confirmation=None;
                            if operation!="gc-collect" {
                                self.chunk_selected=backup_id.clone();
                            }
                            self.run_chunk_action(&operation);
                        }
                    });
                });
            if !open {self.chunk_confirmation=None;}
        }
        if let Some(provider) = self.remote_confirm.clone() {
            let mut open = true;
            egui::Window::new("Conferma ripristino remoto")
                .collapsible(false).resizable(false)
                .open(&mut open).show(ctx, |ui| {
                    ui.label(RichText::new(
                        "Verrà creato un NUOVO repository/file remoto.                          L'operazione non sovrascrive dati esistenti."
                    ).color(INK));
                    ui.horizontal(|ui| {
                        if ui.button("Annulla").clicked() { self.remote_confirm = None; }
                        if ui.button("Conferma CREATE-NEW").clicked() {
                            self.remote_confirm = None;
                            self.run_remote_restore(provider.clone());
                        }
                    });
                });
            if !open { self.remote_confirm = None; }
        }
    }
}

/// Bundled native helpers must be discoverable even when the app is launched
/// from Finder or Windows Explorer, where the usual shell PATH is absent.
/// Only our installed application directories are prepended.
fn configure_bundled_helpers() {
    let Ok(executable) = std::env::current_exe() else { return };
    let Some(parent) = executable.parent() else { return };
    #[cfg(target_os = "macos")]
    let candidate = parent.parent().map(|contents| contents.join("Resources/bin"));
    #[cfg(target_os = "windows")]
    let candidate = Some(parent.join("bin"));
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let candidate = Some(parent.join("bin"));
    let Some(candidate) = candidate else { return };
    if !candidate.is_dir() { return; }
    // A signed application owns this folder; reject a symlink placed over it.
    if std::fs::symlink_metadata(&candidate)
        .is_ok_and(|meta| meta.file_type().is_symlink()) { return; }
    let current = std::env::var_os("PATH").unwrap_or_default();
    let mut paths = vec![candidate];
    paths.extend(std::env::split_paths(&current));
    if let Ok(joined) = std::env::join_paths(paths) {
        std::env::set_var("PATH", joined);
    }
}

/// On virtual Windows hosts (including GitHub's Windows 2025 runner) a D3D12
/// device may be present only as Microsoft WARP. The default setup may ask
/// wgpu for force_fallback_adapter=false, so the default window cannot start.
/// Create the real D3D12 WARP device instead and give eframe its real adapter,
/// device and queue. This is actual egui rendering, not a placeholder window.
#[cfg(windows)]
fn windows_warp_wgpu() -> Result<eframe::egui_wgpu::WgpuConfiguration,String> {
    use eframe::{egui_wgpu::{WgpuSetup, WgpuSetupExisting}, wgpu};
    let instance=wgpu::Instance::new(wgpu::InstanceDescriptor{
        backends:wgpu::Backends::DX12, ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    let adapter=pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions{
        power_preference:wgpu::PowerPreference::LowPower,
        compatible_surface:None,
        force_fallback_adapter:true,
        apply_limit_buckets:false,
    })).map_err(|e|format!("No genuine Microsoft WARP / CPU D3D12 adapter is available: {e}"))?;
    let info=adapter.get_info();
    if !matches!(info.device_type,wgpu::DeviceType::Cpu|wgpu::DeviceType::Other){
        return Err(format!("Software renderer unexpectedly selected non-CPU device: {}",info.name));
    }
    let limits=wgpu::Limits{max_texture_dimension_2d:8192.min(adapter.limits().max_texture_dimension_2d),
        ..wgpu::Limits::downlevel_defaults()};
    let (device,queue)=pollster::block_on(adapter.request_device(
        &wgpu::DeviceDescriptor{
            label:Some("Multi Backup Windows CPU renderer"),
            required_features:wgpu::Features::empty(),
            required_limits:limits,
            memory_hints:wgpu::MemoryHints::default(),
            experimental_features:wgpu::ExperimentalFeatures::disabled(),
            trace:wgpu::Trace::Off,
        })).map_err(|e|format!("Cannot initialize genuine software device: {e}"))?;
    let mut config=eframe::egui_wgpu::WgpuConfiguration::default();
    config.wgpu_setup=WgpuSetup::Existing(WgpuSetupExisting{
        instance,
        adapter,
        device,
        queue,
    });
    println!("MULTI_BACKUP_GUI_RENDERER=Windows_D3D12_WARP name={}",info.name);
    Ok(config)
}

#[cfg(windows)]
fn windows_requires_software_renderer()->bool{
    use eframe::wgpu;
    // Explicit opt-in is useful for verifying WARP on actual GPU hosts.
    if std::env::var_os("MULTI_BACKUP_FORCE_WARP").is_some(){return true;}
    let instance=wgpu::Instance::new(wgpu::InstanceDescriptor{
        backends:wgpu::Backends::DX12,..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    !pollster::block_on(instance.enumerate_adapters(wgpu::Backends::DX12))
        .iter().any(|a|matches!(a.get_info().device_type,
            wgpu::DeviceType::DiscreteGpu|wgpu::DeviceType::IntegratedGpu|wgpu::DeviceType::VirtualGpu))
}

fn main() -> eframe::Result {
    configure_bundled_helpers();
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() == 1 && args[0] == "--version" {
        println!("{VERSION}"); return Ok(());
    }
    if args.len() == 1 && args[0] == "--self-test" {
        // Artwork is built from in-process vector geometry; no external photo asset.
        assert!(std::mem::size_of::<NativeApp>() > 0);
        assert!(image::load_from_memory(include_bytes!("../../assets/icon-256.png")).is_ok());
        assert_eq!(progress_rgb(0.), (232,32,32));
        assert_eq!(progress_rgb(100.), (32,232,32));
        assert_eq!(matching_providers("").len(),plugins::CATALOG.len());
        assert!(matching_providers("gpfs").iter().any(|p|p.id=="gpfs"));
        println!("Native Rust GUI self-test OK"); return Ok(());
    }
    let smoke = args.len() == 1 && args[0] == "--smoke";
    // Documentation screenshots MUST come from the real running Rust app.
    // Explicit opt-in refuses accidental captures from a normal user session.
    let docs_page=if args.len()==2 && args[0]=="--docs-page" {
        if std::env::var("MULTI_BACKUP_DOCUMENTATION_CAPTURE").ok().as_deref()!=Some("1"){
            eprintln!("Documentation capture needs a disposable profile and explicit opt-in");
            std::process::exit(2);
        }
        let match_page=Page::ALL.into_iter().find(|p|p.label()==args[1]);
        if match_page.is_none(){
            eprintln!("Unknown Rust GUI documentation capture page");
            std::process::exit(2);
        }
        match_page
    }else{None};
    #[cfg(windows)]
    let software_rendering=windows_requires_software_renderer();
    #[cfg(windows)]
    let mesa_software_rendering=std::env::var_os("MULTI_BACKUP_FORCE_LLVMPIPE").is_some() ||
        (software_rendering && std::env::var_os("MULTI_BACKUP_FORCE_WARP").is_none());
    let mut options = eframe::NativeOptions {
        #[cfg(windows)]
        renderer: if mesa_software_rendering { eframe::Renderer::Glow } else { eframe::Renderer::Wgpu },
        viewport: egui::ViewportBuilder::default()
            .with_title(format!("Multi Backup · {VERSION}"))
            .with_inner_size([1320.0, 890.0])
            .with_min_inner_size([860.0, 620.0]),
        ..Default::default()
    };
    #[cfg(windows)]
    if software_rendering && !mesa_software_rendering {
        // Request a real WARP D3D12 device; fail closed if no such adapter can
        // create a real surface. No synthetic PASS in software-only CI.
        options.wgpu_options=match windows_warp_wgpu(){
            Ok(config)=>config,
            Err(error)=>{
                eprintln!("No actual Windows software GUI renderer: {error}");
                return Err(eframe::Error::Wgpu(
                    eframe::egui_wgpu::WgpuError::CustomNativeAdapterSelectionError(error)));
            }
        };
    }
    // Do not turn graphical-runner failure into a fake green smoke.
    // Real backend errors are reported and returned to the caller.
    let result=eframe::run_native("Multi Backup", options,
        Box::new(move |cc| {
            #[cfg(windows)]
            if mesa_software_rendering {
                use eframe::glow::HasContext;
                // Verify the REAL native GL renderer, not only an environment
                // variable, before counting the Windows GPU-less GUI as PASS.
                let gl=cc.gl.as_ref().ok_or_else(||std::io::Error::other(
                    "Cannot create a native Windows OpenGL context"))?;
                let renderer=unsafe {gl.get_parameter_string(eframe::glow::RENDERER)};
                if !renderer.to_ascii_lowercase().contains("llvmpipe") {
                    return Err(std::io::Error::other(
                        format!("Mesa software renderer required; actual OpenGL adapter={renderer}")).into());
                }
                println!("MULTI_BACKUP_GUI_RENDERER=Windows_Mesa_LLVMpipe actual={renderer}");
            }
            let mut app=NativeApp::new(&cc.egui_ctx,smoke);
            if let Some(page)=docs_page{app.page=page;}
            Ok(Box::new(app))
        }));
    if let Err(ref failure)=result {
        eprintln!("Native GUI startup failed: {failure}");
    }
    result
}

#[cfg(test)]
mod provider_gui_tests{
    use super::*;
    #[test]
    fn monitor_v1_readonly_payload_is_validated_and_rendered_multiline(){
        let status=serde_json::json!({
            "schema":1,"read_only":true,
            "cluster":{"replicas":[{"id":"worker-a","healthy":true},
                                   {"id":"worker-b","healthy":false}],
                       "jobs":[{"status":"queued"},{"status":"failed"}]},
            "database":{"database":{"role":"primary"}}
        });
        let agents=serde_json::json!({
            "schema":1,"read_only":true,
            "agents":{"total":3,"online":2,"approved":1,"revoked":1}
        });
        let text=summarize_monitor_status(&status,&agents).unwrap();
        assert!(text.contains("Cluster: 2 repliche, 1 attive\nJob:"));
        assert!(text.contains("PostgreSQL: primary\nAgenti: 3 totali"));
        assert!(!text.contains("worker-"));
        let mut v2=serde_json::json!({"schema":2,"read_only":true,
            "cluster":{"nodes_total":2,"nodes_healthy":1,"jobs_queued":1,"jobs_running":0,"jobs_failed":1},
            "database":{"primary":1}});
        assert_eq!(summarize_monitor_status(&v2,&agents).unwrap(),text);
        for bad in [serde_json::json!(3),serde_json::json!("1"),serde_json::Value::Null] {
            v2["cluster"]["nodes_healthy"]=bad;
            assert!(summarize_monitor_status(&v2,&agents).is_err());
        }
        assert!(!text.contains("\\n"),"GUI must show real line breaks");
        let mut malformed=agents.clone();
        malformed["agents"]["online"]=serde_json::Value::Null;
        assert!(summarize_monitor_status(&status,&malformed).is_err());
        let mut unsafe_status=status.clone();
        unsafe_status["read_only"]=serde_json::json!(false);
        assert!(summarize_monitor_status(&unsafe_status,&agents).is_err());
    }
    #[test]
    fn every_catalog_plugin_is_discoverable_and_missing_plugins_are_not_invented(){
        assert_eq!(matching_providers("").len(),plugins::CATALOG.len());
        assert_eq!(matching_providers("   ").len(),plugins::CATALOG.len());
        assert_eq!(matching_providers("GPFS").len(),1);
        assert_eq!(matching_providers("missing-provider-not-registered").len(),0);
        for id in ["github","dropbox","pbs","proxmox","vmware","ovirt",
                   "gpfs","nfs","smb","postgresql","anti-ransomware-vault"]{
            assert!(matching_providers(id).iter().any(|d|d.id==id));
        }
    }
    #[test]
    fn update_check_requires_explicit_native_consent() {
        for invalid in [serde_json::Value::Null, serde_json::json!({}),
                        serde_json::json!({"automatic_updates":"true"}),
                        serde_json::json!({"automatic_updates":1})] {
            assert!(!automatic_updates(&invalid));
        }
        let mut fields = Fields::default();
        fields.max_runs = "5".into();
        for enabled in [false, true, false] {
            fields.automatic_updates = enabled;
            let prefs = build_native_prefs(&fields, "github", "stable").unwrap();
            assert_eq!(automatic_updates(&prefs), enabled);
            assert!(!automatic_updates(&strip_legacy_consent(prefs)));
        }
    }

    #[test]
    fn native_settings_include_no_secret_and_are_privately_written(){
        let mut fields=Fields::default();
        fields.output="/tmp/backup".into();
        fields.max_runs="5".into();
        fields.password="SECRET_PASSWORD_NEVER_SAVE".into();
        fields.identity="SECRET_AGE_IDENTITY_NEVER_SAVE".into();
        let prefs=build_native_prefs(&fields,"github","stable").unwrap();
        assert!(!prefs.to_string().contains("SECRET_PASSWORD"));
        assert!(!prefs.to_string().contains("SECRET_AGE_IDENTITY"));
        let d=std::env::temp_dir().join(format!("mb-desktop-prefs-{}-{}",
            std::process::id(),std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let path=d.join("prefs.json");
        native_save_at(&path,&prefs).unwrap();
        let saved:serde_json::Value=serde_json::from_reader(
            std::fs::File::open(&path).unwrap()).unwrap();
        assert_eq!(saved["backup_ci_runs"],5);
        #[cfg(unix)]{
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode()&0o777,0o600);
        }
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn private_api_config_is_not_written_to_native_preferences(){
        let mut fields=Fields::default();
        fields.max_runs="5".into();
        fields.plugin_api_config="/private/not-to-be-saved/pve.json".into();
        fields.plugin_pve_guest_id="101".into();
        let prefs=build_native_prefs(&fields,"github","stable").unwrap();
        assert!(!prefs.to_string().contains("not-to-be-saved"));
        assert!(!prefs.to_string().contains("plugin_pve_guest_id"));
    }
    #[test]
    fn bad_provider_or_limits_cannot_be_persisted(){
        let mut fields=Fields::default();
        fields.max_runs="5000".into();
        assert!(build_native_prefs(&fields,"github","stable").is_err());
        fields.max_runs="5".into();
        assert!(build_native_prefs(&fields,"unregistered","stable").is_err());
        assert!(build_native_prefs(&fields,"github","beta").is_err());
        assert!(build_native_prefs(&fields,"github","rc").is_ok());
    }
    #[test]
    fn server_monitor_only_allows_bare_https_without_embedded_secrets(){
        assert!(validated_monitor_origin("https://example.test:8443").is_ok());
        for uri in ["http://example.test:8443",
                    "https://user:password@example.test",
                    "https://example.test/v1/status",
                    "https://example.test/?token=secret",
                    "https://example.test/#secret",
                    "not an endpoint"]{
            assert!(validated_monitor_origin(uri).is_err(),"{uri}");
        }
    }
    #[test]
    fn native_settings_never_persist_monitor_token_or_server_origin(){
        let mut f=Fields::default();
        f.max_runs="5".into();
        f.server_monitor_origin="https://private.example.test:8443".into();
        f.server_monitor_token_file="/private/monitor-secret".into();
        let prefs=build_native_prefs(&f,"github","stable").unwrap();
        assert!(!prefs.to_string().contains("private.example.test"));
        assert!(!prefs.to_string().contains("monitor-secret"));
    }
    #[test]
    fn no_catalog_source_is_implicitly_production_ready(){
        assert!(!plugins::CATALOG.is_empty());
        let ready=plugins::CATALOG.iter().filter(|p|
            matches!(p.backup_input,plugins::Stage::Ready) ||
            matches!(p.backup_output,plugins::Stage::Ready)).collect::<Vec<_>>();
        assert_eq!(ready.iter().map(|p|p.id).collect::<Vec<_>>(),
            vec!["github","posix","s3","webdav","nfs","smb","cephfs","glusterfs","lustre","hdfs","alfresco","owncloud","nextcloud","rbd",
                 "iscsi","lvm","nvmeof","pbs","kubernetes","vmware","mysql","postgresql","oracle","ssh","sshfs","mail-server","tape-library","anti-ransomware-vault"]);
        assert!(ready.iter().all(|p|p.ready_scope.is_some()),
            "Every visible Ready label must reveal the exact supported scope");
        assert!(plugins::CATALOG.iter().filter(|p|p.ready_scope.is_none())
            .all(|p|p.backup_input!=plugins::Stage::Ready &&
                     p.backup_output!=plugins::Stage::Ready));
        let afs=plugins::find("afs").unwrap();
        assert!(afs.ready_scope.is_none());
        assert!([afs.backup_input,afs.backup_output,afs.restore_input,afs.restore_output].iter().all(|role|*role==plugins::Stage::Preview));
        // READY is identified by stable plugin ID, never display/catalog index.
        assert!(plugins::find("posix").unwrap().ready_scope.unwrap().contains("content_only"));
        assert!(plugins::find("postgresql").unwrap().ready_scope.unwrap().contains("single_database"));
        assert!(plugins::find("s3").unwrap().ready_scope.unwrap().contains("version_pinned"));
        assert!(plugins::find("anti-ransomware-vault").unwrap().ready_scope.unwrap()
            .contains("object_lock_compliance"));
    }
}
