//! Local Linux desktop launcher for the packaged signed cloud view.
//! No provider code, credential persistence, arbitrary command or service grant.
use eframe::egui;
use std::{collections::BTreeMap,fs::{self,OpenOptions},io::{self,Read,Write},
    os::{fd::AsRawFd,unix::{fs::{MetadataExt,OpenOptionsExt},process::CommandExt}},
    path::{Path,PathBuf},process::{Command,Stdio},sync::mpsc::{self,Receiver,Sender},
    thread,time::{Duration,Instant}};
use zeroize::Zeroizing;
use sha2::{Digest,Sha256};
type Result<T>=std::result::Result<T,String>;
const NAMES:[&str;3]=["multi-backup-cloud-cache-view","multi-backup-cloud-lazy-fuse","multi-backup-plugin-host"];
fn digest(s:&str)->bool{s.len()==64&&s.bytes().all(|c|c.is_ascii_digit()||matches!(c,b'a'..=b'f'))}
fn safe_path(s:&str)->bool{
    s.starts_with('/')&&s.len()<=4096&&!s.chars().any(|c|c.is_control()||c.is_whitespace())&&
        s.split('/').skip(1).all(|c|!c.is_empty()&&c!="."&&c!="..")
}
fn trusted_file(path:&Path,max:u64)->Result<std::fs::File>{
    if path.canonicalize().map_err(|_|"Percorso pacchetto non disponibile")?!=path{
        return Err("Percorso pacchetto non canonico".into());
    }
    let file=OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK|libc::O_CLOEXEC)
        .open(path).map_err(|_|"Componente pacchetto non disponibile")?;
    let m=file.metadata().map_err(|_|"Metadati pacchetto non disponibili")?;
    if !m.is_file()||m.mode()&0o6022!=0||m.nlink()!=1||m.len()==0||m.len()>max||
        (m.uid()!=0&&m.uid()!=unsafe{libc::geteuid()}){
        return Err("Componente pacchetto non fidato o non regolare".into());
    }
    Ok(file)
}
#[derive(Clone)]
struct Bundle{bin:PathBuf,pins:BTreeMap<String,String>}
fn package()->Result<Bundle>{
    let exe=std::env::current_exe().and_then(|p|p.canonicalize()).map_err(|_|"Percorso desktop non disponibile")?;
    let root=exe.parent().ok_or("Directory desktop mancante")?;
    let (bin,inventory)=if root==Path::new("/usr/bin"){
        (root.to_owned(),PathBuf::from("/usr/share/multi-backup/cloud-view/SHA256SUMS"))
    }else{
        (root.join("bin"),root.join("share/multi-backup/cloud-view/SHA256SUMS"))
    };
    let mut list=String::new();
    trusted_file(&inventory,4096)?.take(4097).read_to_string(&mut list).map_err(|_|"Inventario pacchetto non valido")?;
    if list.len()>4096{return Err("Inventario pacchetto oltre il limite".into());}
    let mut pins=BTreeMap::new();
    for line in list.lines(){
        let mut fields=line.split_whitespace();
        let sha=fields.next().ok_or("Digest pacchetto mancante")?;
        let name=fields.next().ok_or("Nome pacchetto mancante")?;
        if !digest(sha)||!NAMES.contains(&name)||fields.next().is_some()||
            pins.insert(name.to_owned(),sha.to_owned()).is_some(){return Err("Inventario pacchetto non valido".into());}
    }
    if pins.len()!=NAMES.len(){return Err("Pacchetto cloud incompleto".into());}
    for name in NAMES{
        let file=trusted_file(&bin.join(name),128*1024*1024)?;
        let bytes=file.metadata().map_err(|_|"Metadati binario non disponibili")?.len();
        multi_backup_core::https_object::pinned_copy(file,io::sink(),bytes,&pins[name])
            .map_err(|_|"Digest del pacchetto cloud non corrispondente")?;
    }
    Ok(Bundle{bin,pins})
}
#[derive(Clone,Debug,PartialEq,Eq)]
struct Review{manifest:PathBuf,sha:String,tree:bool,target:String,files:usize,seconds:u64}
fn review_value(value:&serde_json::Value,bundle:&Bundle,manifest:PathBuf,sha:String,tree:bool)->Result<Review>{
    if value["schema"]!=1||value["frontend"].as_str()!=bundle.bin.join(NAMES[1]).to_str()||
        value["frontend_sha256"].as_str()!=bundle.pins.get(NAMES[1]).map(String::as_str){
        return Err("Il manifest deve vincolare il frontend del pacchetto corrente".into());
    }
    let scopes:Vec<&serde_json::Value>=if tree{
        value["files"].as_array().filter(|v|!v.is_empty()&&v.len()<=32)
            .ok_or("Albero di file non valido")?.iter().map(|v|&v["scope"]).collect()
    }else{vec![&value["scope"]]};
    let first=scopes[0];
    let target=first["output"].as_str().filter(|v|safe_path(v)).ok_or("Mountpoint non valido")?;
    let seconds=first["timeout_seconds"].as_u64().filter(|v|(1..=1800).contains(v)).ok_or("Durata non valida")?;
    for scope in &scopes{
        if scope["schema"]!=1||scope["output"]!=target||scope["timeout_seconds"].as_u64()!=Some(seconds)||
            scope["host"].as_str()!=bundle.bin.join(NAMES[2]).to_str()||
            !matches!(scope["provider"].as_str(),Some("google-drive"|"onedrive"|"dropbox"|"box"))||
            !scope["module_sha256"].as_str().is_some_and(digest)||
            !scope["profile_sha256"].as_str().is_some_and(digest)||
            !scope["windows"].as_array().is_some_and(Vec::is_empty){
            return Err("Scope o host firmato non coerente con il pacchetto".into());
        }
    }
    Ok(Review{manifest,sha,tree,target:target.into(),files:scopes.len(),seconds})
}
fn review(manifest:&str,sha:&str,tree:bool)->Result<Review>{
    if unsafe{libc::geteuid()}==0||unsafe{libc::getuid()}!=unsafe{libc::geteuid()}||
        !safe_path(manifest)||!digest(sha){return Err("Utente locale non-root, manifest assoluto e SHA-256 esatto richiesti".into());}
    let path=PathBuf::from(manifest);
    if path.canonicalize().map_err(|_|"Manifest non disponibile")?!=path{return Err("Manifest non canonico".into());}
    let raw=Zeroizing::new(multi_backup_core::protected_config::read_owner_only(&path,1024*1024)
        .map_err(|_|"Manifest privato non disponibile")?);
    multi_backup_core::https_object::pinned_copy(raw.as_slice(),io::sink(),raw.len() as u64,sha)
        .map_err(|_|"SHA-256 del manifest non corrispondente")?;
    let value=serde_json::from_slice(&raw).map_err(|_|"Manifest JSON non valido")?;
    review_value(&value,&package()?,path,sha.to_owned(),tree)
}
#[derive(Clone,Debug,PartialEq,Eq)]
struct DiscoveryReview{
    manifest:PathBuf,sha:String,provider:String,principal:serde_json::Value,
    drive:serde_json::Value,module:String,folders:Vec<String>,seconds:u64,
}
fn discovery_review(path:&str,sha:&str)->Result<DiscoveryReview>{
    if unsafe{libc::geteuid()}==0||unsafe{libc::getuid()}!=unsafe{libc::geteuid()}||
        !safe_path(path)||!digest(sha){return Err("Discovery: utente non-root, manifest privato assoluto e SHA-256 richiesti".into());}
    let manifest=PathBuf::from(path);
    if manifest.canonicalize().map_err(|_|"Manifest discovery non disponibile")?!=manifest{return Err("Manifest discovery non canonico".into());}
    let raw=Zeroizing::new(multi_backup_core::protected_config::read_owner_only(&manifest,1024*1024)
        .map_err(|_|"Manifest discovery privato non disponibile")?);
    multi_backup_core::https_object::pinned_copy(raw.as_slice(),io::sink(),raw.len() as u64,sha)
        .map_err(|_|"SHA-256 discovery non corrispondente")?;
    let v:serde_json::Value=serde_json::from_slice(&raw).map_err(|_|"JSON discovery non valido")?;
    discovery_review_value(&v,&package()?,manifest,sha.into())
}
fn discovery_review_value(v:&serde_json::Value,b:&Bundle,manifest:PathBuf,sha:String)->Result<DiscoveryReview>{
    let provider=v["provider"].as_str().filter(|x|matches!(*x,"google-drive"|"onedrive"|"dropbox"|"box")).ok_or("Provider discovery non ammesso")?;
    let seconds=v["timeout_seconds"].as_u64().filter(|x|(1..=1800).contains(x)).ok_or("Durata discovery non valida")?;
    let module=v["module_sha256"].as_str().filter(|x|digest(x)).ok_or("Digest modulo mancante")?;
    if v["schema"]!=1||v["host"].as_str()!=b.bin.join(NAMES[2]).to_str()||
        !v["principal_id"].as_str().is_some_and(|x|!x.is_empty()&&x.len()<=1024&&!x.chars().any(char::is_control))||
        (provider=="onedrive"&&!v["drive_id"].is_string())||(provider!="onedrive"&&!v["drive_id"].is_null())||
        !v["page_timeout_seconds"].as_u64().is_some_and(|x|x>=1&&x<=seconds){
        return Err("Scope discovery non coerente con il pacchetto".into());
    }
    let mut folders=Vec::<String>::new();
    for f in v["folders"].as_array().filter(|x|!x.is_empty()&&x.len()<=32).ok_or("Cartelle discovery non valide")?{
        let id=f["id"].as_str().filter(|x|!x.is_empty()&&x.len()<=1024&&!x.chars().any(char::is_control)).ok_or("ID cartella non valido")?;
        if folders.iter().any(|x|x.as_str()==id)||!f["profile_sha256"].as_str().is_some_and(digest)||
            !f["config_sha256"].as_str().is_some_and(digest){return Err("Pin cartella discovery non valido".into());}
        folders.push(id.to_owned());
    }
    Ok(DiscoveryReview{manifest,sha,provider:provider.into(),principal:v["principal_id"].clone(),
        drive:v["drive_id"].clone(),module:module.into(),folders,seconds})
}
#[derive(Clone)]
struct CatalogRow{folder:usize,kind:String,name:String,id:String,version:Option<String>,bytes:Option<u64>}
#[derive(Clone)]
struct DiscoverySummary{
    folders:usize,items:usize,excluded:u64,rows:Vec<CatalogRow>,folder_ids:Vec<String>,
    raw:Zeroizing<Vec<u8>>,sha:String,
}
#[derive(Clone,Default)]
struct BuilderEntry{path:String,profile:String,profile_sha:String,cache:String,reference:String,whole_sha:String,
    config:String,config_sha:String,cache_mib:u64,cache_files:u64,provision_confirmed:bool}
#[derive(Clone,Copy)]
enum ProvisionAction{Cache,Profile}
enum BuilderAction{Exported(String,String),Provision(usize,ProvisionAction),Mountpoint(bool)}
fn cancellation(stop:&Receiver<()>)->Result<()>{
    if matches!(stop.try_recv(),Err(mpsc::TryRecvError::Empty)){Ok(())}else{Err("Operazione locale annullata prima della pubblicazione".into())}
}
fn cache_proof(path:&Path)->Result<()>{
    let swaps=fs::read_to_string("/proc/swaps").map_err(|_|"Impossibile verificare swap")?;
    let mut lines=swaps.lines();
    if !lines.next().is_some_and(|s|s.starts_with("Filename"))||lines.any(|s|!s.trim().is_empty()){
        return Err("Cache RAM: swap attivo o stato non verificabile".into());
    }
    let mut cmd=Command::new("/usr/bin/findmnt");
    cmd.env_clear().env("PATH","/usr/bin:/bin").env("LC_ALL","C").args(["-n","-T"]).arg(path).args(["-o","FSTYPE,OPTIONS"]);
    let raw=multi_backup_core::operation_timeout::capture(cmd,5,8192).map_err(|_|"Filesystem RAM non verificabile")?;
    let mut fields=std::str::from_utf8(&raw).map_err(|_|"Risposta findmnt non valida")?.split_whitespace();
    let kind=fields.next().ok_or("Filesystem RAM mancante")?;
    let opts=fields.next().ok_or("Opzioni filesystem RAM mancanti")?;
    if fields.next().is_some()||!(kind=="ramfs"||kind=="tmpfs"&&opts.split(',').any(|s|s=="noswap")){
        return Err("Serve un ramfs o tmpfs noswap già predisposto dall'amministratore".into());
    }
    Ok(())
}
fn private_directory(path:&Path)->Result<fs::File>{
    if path.canonicalize().map_err(|_|"Directory privata non disponibile")?!=path{return Err("Directory non canonica".into());}
    let f=OpenOptions::new().read(true).custom_flags(libc::O_DIRECTORY|libc::O_NOFOLLOW|libc::O_CLOEXEC)
        .open(path).map_err(|_|"Directory privata non apribile")?;
    let m=f.metadata().map_err(|_|"Metadati directory mancanti")?;
    if !m.is_dir()||m.uid()!=unsafe{libc::geteuid()}||m.mode()&0o077!=0{
        return Err("Directory di proprietà dell'utente, senza permessi di gruppo/altri, richiesta".into());
    }
    Ok(f)
}
fn verify_empty_cache(path:&Path,proof:impl Fn(&Path)->Result<()>)->Result<()>{
    let dir=private_directory(path)?;
    let parent=path.parent().ok_or("Directory padre cache mancante")?;
    let _parent=private_directory(parent)?;
    let m=dir.metadata().map_err(|_|"Identità cache non disponibile")?;
    proof(path)?;
    let anchor=PathBuf::from(format!("/proc/self/fd/{}",dir.as_raw_fd()));
    if fs::read_dir(&anchor).map_err(|_|"Cache non leggibile")?.next().is_some(){
        return Err("Cache non vuota: ispezionare e svuotare manualmente secondo policy".into());
    }
    if !fs::symlink_metadata(path).is_ok_and(|v|same_dir(&m,&v)&&v.uid()==m.uid()&&v.mode()&0o077==0)||
        path.canonicalize().ok().as_deref()!=Some(path){return Err("Identità cache cambiata".into());}
    Ok(())
}
fn create_cache_checked(path:&str,proof:impl Fn(&Path)->Result<()>,before_create:impl FnOnce()->Result<()>)->Result<()>{
    if !plan_path(path){return Err("Percorso assoluto cache non valido".into());}
    let path=Path::new(path);let parent=path.parent().ok_or("Directory padre cache mancante")?;
    let name=path.file_name().ok_or("Nome cache mancante")?;
    let dir=private_directory(parent)?;
    let meta=dir.metadata().map_err(|_|"Identità directory padre non disponibile")?;
    proof(parent)?;
    let unchanged=||fs::symlink_metadata(parent).is_ok_and(|m|same_dir(&meta,&m)&&m.uid()==meta.uid()&&m.mode()&0o077==0)
        &&parent.canonicalize().ok().as_deref()==Some(parent);
    if !unchanged(){return Err("Directory padre cache cambiata".into());}
    use std::os::unix::ffi::OsStrExt;
    let name=std::ffi::CString::new(name.as_bytes()).map_err(|_|"Nome cache non valido")?;
    before_create()?;
    if unsafe{libc::mkdirat(dir.as_raw_fd(),name.as_ptr(),0o700)}!=0{
        return Err("Creazione rifiutata: cache esistente o directory non scrivibile".into());
    }
    if !unchanged()||verify_empty_cache(path,&proof).is_err(){
        return Err("Directory creata, ma verifica finale non confermata: ispezionare localmente".into());
    }
    Ok(())
}
#[cfg(test)]
fn create_cache(path:&str,proof:impl Fn(&Path)->Result<()>)->Result<()>{create_cache_checked(path,proof,||Ok(()))}
struct CacheUsage{files:u64,bytes:u64,allocated:u64}
fn inspect_cache(path:&str,proof:impl Fn(&Path)->Result<()>)->Result<CacheUsage>{
    if !plan_path(path){return Err("Percorso cache assoluto non valido".into());}
    let path=Path::new(path);
    let _parent=private_directory(path.parent().ok_or("Directory padre cache mancante")?)?;
    let dir=private_directory(path)?;
    let meta=dir.metadata().map_err(|_|"Identità cache mancante")?;
    proof(path)?;
    if unsafe{libc::flock(dir.as_raw_fd(),libc::LOCK_SH|libc::LOCK_NB)}!=0{
        return Err("Cache occupata: riprovare dopo la sessione locale".into());
    }
    let anchor=PathBuf::from(format!("/proc/self/fd/{}",dir.as_raw_fd()));
    let mut usage=CacheUsage{files:0,bytes:0,allocated:0};
    for entry in fs::read_dir(&anchor).map_err(|_|"Cache non leggibile")?{
        let entry=entry.map_err(|_|"Elemento cache non leggibile")?;
        let name=entry.file_name();
        if !name.to_str().is_some_and(plan_component){return Err("Elemento cache inatteso: ispezionare manualmente".into());}
        let m=fs::symlink_metadata(entry.path()).map_err(|_|"Metadati cache mancanti")?;
        if !m.is_file()||m.uid()!=meta.uid()||m.mode()&0o777!=0o400||m.nlink()!=1||m.dev()!=meta.dev()||
            m.len()==0||m.len()>8*1024*1024{
            return Err("Elemento non conforme alla cache segmentata; nessuna modifica effettuata".into());
        }
        usage.files+=1;if usage.files>4096{return Err("Numero elementi cache oltre il limite".into());}
        usage.bytes=usage.bytes.checked_add(m.len()).ok_or("Dimensione cache oltre il limite")?;
        usage.allocated=usage.allocated.checked_add(m.blocks().checked_mul(512).ok_or("Blocchi cache oltre il limite")?)
            .ok_or("Blocchi cache oltre il limite")?;
    }
    if !fs::symlink_metadata(path).is_ok_and(|v|same_dir(&meta,&v)&&v.uid()==meta.uid()&&v.mode()&0o077==0)||
        path.canonicalize().ok().as_deref()!=Some(path){return Err("Identità cache cambiata".into());}
    Ok(usage)
}
fn mountinfo_clear(raw:&str,path:&Path)->Result<()>{
    let mut count=0usize;
    for line in raw.lines(){
        let mut f=line.split_whitespace();
        let target=f.nth(4).ok_or("Mountinfo non valido")?;
        if !target.starts_with('/')||!line.contains(" - "){return Err("Mountinfo non valido".into());}
        // Plan paths contain no whitespace, backslash or non-ASCII components.
        // Kernel escapes cannot alias any accepted plan path.
        if Path::new(target).starts_with(path){return Err("Mountpoint o sottodirectory già montati".into());}
        count+=1;
    }
    if count==0{return Err("Mountinfo vuoto".into());}Ok(())
}
fn unmounted_target(path:&Path)->Result<()>{
    let file=fs::File::open("/proc/self/mountinfo").map_err(|_|"Mountinfo non disponibile")?;
    let mut raw=String::new();
    file.take(4*1024*1024+1).read_to_string(&mut raw).map_err(|_|"Mountinfo non leggibile")?;
    if raw.len()>4*1024*1024{return Err("Mountinfo oltre il limite".into());}
    mountinfo_clear(&raw,path)
}
fn verify_mountpoint(path:&Path,probe:impl Fn(&Path)->Result<()>)->Result<()>{
    probe(path)?;
    let _parent=private_directory(path.parent().ok_or("Directory padre mountpoint mancante")?)?;
    let dir=private_directory(path)?;
    let m=dir.metadata().map_err(|_|"Identità mountpoint mancante")?;
    let anchor=PathBuf::from(format!("/proc/self/fd/{}",dir.as_raw_fd()));
    if fs::read_dir(&anchor).map_err(|_|"Mountpoint non leggibile")?.next().is_some(){
        return Err("Mountpoint non vuoto: nessuna modifica effettuata".into());
    }
    probe(path)?;
    if !fs::symlink_metadata(path).is_ok_and(|v|same_dir(&m,&v)&&v.uid()==m.uid()&&v.mode()&0o077==0)||
        path.canonicalize().ok().as_deref()!=Some(path){return Err("Identità mountpoint cambiata".into());}
    Ok(())
}
fn prepare_mountpoint(path:&str,create:bool,probe:impl Fn(&Path)->Result<()>,before:impl FnOnce()->Result<()>)->Result<()>{
    if !plan_path(path){return Err("Percorso assoluto mountpoint non valido".into());}
    let path=Path::new(path);
    probe(path)?;
    if !create{before()?;return verify_mountpoint(path,&probe);}
    let parent=path.parent().ok_or("Directory padre mountpoint mancante")?;
    let dir=private_directory(parent)?;
    let meta=dir.metadata().map_err(|_|"Identità directory padre mancante")?;
    let unchanged=||fs::symlink_metadata(parent).is_ok_and(|m|same_dir(&meta,&m)&&m.uid()==meta.uid()&&m.mode()&0o077==0)
        &&parent.canonicalize().ok().as_deref()==Some(parent);
    use std::os::unix::ffi::OsStrExt;
    let name=std::ffi::CString::new(path.file_name().ok_or("Nome mountpoint mancante")?.as_bytes())
        .map_err(|_|"Nome mountpoint non valido")?;
    if !unchanged(){return Err("Directory padre mountpoint cambiata".into());}
    before()?;
    if unsafe{libc::mkdirat(dir.as_raw_fd(),name.as_ptr(),0o700)}!=0{
        return Err("Creazione rifiutata: mountpoint esistente o directory non scrivibile".into());
    }
    if !unchanged()||verify_mountpoint(path,&probe).is_err(){
        return Err("Directory creata, verifica finale non confermata: ispezionare localmente".into());
    }
    Ok(())
}
fn provision_mountpoint(b:&PlanBuilder,create:bool,stop:&Receiver<()>)->Result<()>{
    cancellation(stop)?;
    if unsafe{libc::geteuid()}==0||unsafe{libc::getuid()}!=unsafe{libc::geteuid()}{return Err("Utente locale non-root richiesto".into());}
    if ![&b.mount,&b.catalog,&b.policy,&b.module_root].iter().all(|p|plan_path(p)){
        return Err("Percorsi mountpoint, catalogo e autorità richiesti".into());
    }
    let bundle=package()?;
    if [&b.catalog,&b.policy,&b.module_root].iter().any(|p|!plan_disjoint(p,&b.mount))||
        NAMES.iter().any(|n|bundle.bin.join(n).to_str().is_none_or(|p|!plan_disjoint(p,&b.mount))){
        return Err("Mountpoint sovrapposto a catalogo o autorità".into());
    }
    for e in b.selected.values(){
        for p in [&e.cache,&e.profile,&e.config,&e.reference]{
            if !p.is_empty()&&(!plan_path(p)||!plan_disjoint(p,&b.mount)){
                return Err("Mountpoint sovrapposto a cache, profilo, config o reference".into());
            }
        }
        // If a pinned config is supplied, check its token path without reading token bytes.
        if !e.config.is_empty(){
            let cfg=private_json(&e.config,&e.config_sha,16384)?;
            let token=cfg["token_file"].as_str().filter(|p|plan_path(p)).ok_or("Percorso token non valido")?;
            if !plan_disjoint(token,&b.mount){return Err("Mountpoint sovrapposto al token".into());}
        }
    }
    prepare_mountpoint(&b.mount,create,unmounted_target,||cancellation(stop))
}
fn config_scope(cfg:&serde_json::Value,cat:&serde_json::Value,parent:&str)->Result<String>{
    if !cfg.as_object().is_some_and(|v|v.keys().all(|k|matches!(k.as_str(),"provider"|"principal_id"|"parent_id"|"drive_id"|"token_file")))||
        cfg["provider"]!=cat["provider"]||cfg["principal_id"]!=cat["principal_id"]||
        cfg["drive_id"]!=cat["drive_id"]||cfg["parent_id"].as_str()!=Some(parent){
        return Err("Configurazione RAM non corrispondente a provider/account/drive/cartella del catalogo".into());
    }
    cfg["token_file"].as_str().filter(|s|plan_path(s)).map(str::to_owned).ok_or("Percorso token privato non valido".into())
}
fn check_token_path(token:&str)->Result<()>{
    let p=Path::new(token);
    if p.canonicalize().ok().as_deref()!=Some(p){return Err("Percorso token non canonico".into());}
    let m=fs::symlink_metadata(p).map_err(|_|"File token privato non disponibile")?;
    if !m.is_file()||m.uid()!=unsafe{libc::geteuid()}||m.mode()&0o077!=0||m.nlink()!=1||m.len()==0||m.len()>16384{
        return Err("Token deve essere un file privato regolare e limitato".into());
    }
    // Metadata only. The desktop never reads the token or calls a provider.
    Ok(())
}
fn profile_value(e:&BuilderEntry,cat:&serde_json::Value,config:&serde_json::Value,parent:&str,chunk:u64)->Result<serde_json::Value>{
    if ![&e.profile,&e.cache,&e.config].iter().all(|p|plan_path(p))||
        Path::new(&e.profile).extension().and_then(|s|s.to_str())!=Some("json")||
        !digest(&e.config_sha)||!(1..=512).contains(&e.cache_mib)||!(1..=4096).contains(&e.cache_files)||
        e.cache_mib*1024*1024<chunk||e.profile==e.config{
        return Err("Profilo RAM: percorso, digest config e budget validi richiesti".into());
    }
    let token=config_scope(config,cat,parent)?;
    if token==e.profile||token==e.config||[e.profile.as_str(),e.config.as_str(),token.as_str()].iter().any(|p|!plan_disjoint(p,&e.cache)){
        return Err("Profilo, configurazione e token devono essere distinti e fuori dalla cache".into());
    }
    Ok(serde_json::json!({"provider":cat["provider"],"access":"ram-read","config":e.config,
        "config_sha256":e.config_sha,"ram_stage":e.cache,"max_cache_bytes":e.cache_mib*1024*1024,
        "max_cache_files":e.cache_files}))
}
fn provision_entry(b:&PlanBuilder,r:&DiscoverySummary,index:usize,action:ProvisionAction,stop:&Receiver<()>)->Result<Option<String>>{
    cancellation(stop)?;
    if unsafe{libc::geteuid()}==0||unsafe{libc::getuid()}!=unsafe{libc::geteuid()}{return Err("Utente locale non-root richiesto".into());}
    let e=b.selected.get(&index).ok_or("File non selezionato")?;
    let row=r.rows.get(index).ok_or("File non presente")?;
    let parent=r.folder_ids.get(row.folder).ok_or("Cartella non presente")?;
    if row.kind!="file"||!plan_path(&e.cache)||!plan_path(&b.mount)||
        !plan_disjoint(&e.cache,&b.mount)||!plan_disjoint(&e.cache,&b.catalog)||
        !plan_disjoint(&e.cache,&b.policy)||!plan_disjoint(&e.cache,&b.module_root){
        return Err("Cache distinta da mount, catalogo e autorità richiesta".into());
    }
    // Protect all currently selected authority and reference paths, not only this row.
    for (&i,other) in &b.selected{
        if i!=index&&!other.cache.is_empty()&&!plan_disjoint(&other.cache,&e.cache){
            return Err("Cache sovrapposta a un altro file selezionato".into());
        }
        for p in [&other.profile,&other.config,&other.reference]{
            if !p.is_empty()&&!plan_disjoint(p,&e.cache){return Err("Cache sovrapposta a profilo, configurazione o reference".into());}
        }
    }
    match action{
        ProvisionAction::Cache=>{create_cache_checked(&e.cache,cache_proof,||cancellation(stop))?;Ok(None)},
        ProvisionAction::Profile=>{
            if !plan_path(&e.profile)||!plan_path(&e.config){return Err("Percorsi profilo e configurazione richiesti".into());}
            let cat:serde_json::Value=serde_json::from_slice(&r.raw).map_err(|_|"Catalogo non valido")?;
            private_json(&b.catalog,&r.sha,1024*1024+1)?;
            let cfg=private_json(&e.config,&e.config_sha,16384)?;
            let v=profile_value(e,&cat,&cfg,parent,b.segment_mib*1024*1024)?;
            let token=config_scope(&cfg,&cat,parent)?;
            check_token_path(&token)?;
            for area in b.selected.values().map(|x|x.cache.as_str()).filter(|x|!x.is_empty()).chain(std::iter::once(b.mount.as_str())){
                if [e.profile.as_str(),e.config.as_str(),token.as_str()].iter().any(|p|!plan_disjoint(p,area)){
                    return Err("Autorità RAM sovrapposta a una cache o mount".into());
                }
            }
            verify_empty_cache(Path::new(&e.cache),cache_proof)?;
            let raw=Zeroizing::new(serde_json::to_vec(&v).map_err(|_|"Serializzazione profilo fallita")?);
            let sha=catalog_sha(&raw);cancellation(stop)?;export_catalog(&e.profile,&raw,&sha)?;
            Ok(Some(sha))
        }
    }
}
#[derive(Clone)]
struct PlanPreview{raw:Zeroizing<Vec<u8>>,sha:String,count:usize,segments:u64}
#[derive(Clone)]
struct PlanBuilder{
    selected:BTreeMap<usize,BuilderEntry>,catalog:String,module_root:String,policy:String,mount:String,
    mount_seconds:u64,segment_seconds:u64,hash_seconds:u64,segment_mib:u64,
    destination:String,confirmed:bool,preview:Option<PlanPreview>,mount_confirmed:bool,
}
impl Default for PlanBuilder{
    fn default()->Self{Self{selected:BTreeMap::new(),catalog:String::new(),module_root:String::new(),policy:String::new(),mount:String::new(),
        mount_seconds:300,segment_seconds:30,hash_seconds:300,segment_mib:8,
        destination:String::new(),confirmed:false,preview:None,mount_confirmed:false}}
}
fn plan_component(v:&str)->bool{
    !v.is_empty()&&v.len()<=160&&v!="."&&v!=".."&&!v.starts_with(".mb-cloud-read-")&&
        v.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'_'|b'-'|b'.'))
}
fn plan_path(v:&str)->bool{v.len()<=1024&&v.strip_prefix('/').is_some_and(|s|s.split('/').all(plan_component))}
fn relative_name(v:&str)->bool{v.len()<=512&&v.split('/').count()<=8&&v.split('/').all(plan_component)}
fn plan_disjoint(a:&str,b:&str)->bool{!Path::new(a).starts_with(b)&&!Path::new(b).starts_with(a)}
fn plan_token(v:&str)->bool{!v.is_empty()&&v.len()<=256&&!v.chars().any(|c|c.is_whitespace()||c.is_control())}
fn plan_value(b:&PlanBuilder,r:&DiscoverySummary,bundle:&Bundle)->Result<(serde_json::Value,u64)>{
    if b.selected.is_empty()||b.selected.len()>32||
        ![&b.catalog,&b.module_root,&b.policy,&b.mount].iter().all(|s|plan_path(s))||
        !(1..=1800).contains(&b.mount_seconds)||!(1..=b.mount_seconds).contains(&b.segment_seconds)||
        !(1..=1800).contains(&b.hash_seconds)||!(1..=8).contains(&b.segment_mib){
        return Err("Selezionare 1–32 file e parametri assoluti, durate e segmenti validi".into());
    }
    let cat:serde_json::Value=serde_json::from_slice(&r.raw).map_err(|_|"Catalogo non valido")?;
    let provider=cat["provider"].as_str().filter(|p|matches!(*p,"google-drive"|"onedrive"|"dropbox"|"box")).ok_or("Provider non valido")?;
    if cat["schema"]!=1||cat["operation"]!="cloud-discovery-v1"||cat["mount_authorized"]!=false||
        cat["remote_modified"]!=false||cat["content_hashes_verified"]!=false||
        !cat["principal_id"].as_str().is_some_and(plan_token)||!cat["module_sha256"].as_str().is_some_and(digest)||
        (provider=="onedrive"&&!cat["drive_id"].as_str().is_some_and(plan_token))||
        (provider!="onedrive"&&!cat["drive_id"].is_null())||catalog_sha(&r.raw)!=r.sha{
        return Err("Scope catalogo non valido".into());
    }
    let frontend=bundle.bin.join(NAMES[1]);let host=bundle.bin.join(NAMES[2]);
    let frontend=frontend.to_str().filter(|s|plan_path(s)).ok_or("Frontend non valido")?;
    let host=host.to_str().filter(|s|plan_path(s)).ok_or("Host non valido")?;
    let frontend_sha=bundle.pins.get(NAMES[1]).filter(|s|digest(s)).ok_or("Pin frontend mancante")?;
    let mut files=Vec::new();let mut references=Vec::new();let mut segments=0u64;
    let mut names=Vec::<String>::new();let mut caches=Vec::<String>::new();
    let mut refs=std::collections::BTreeSet::new();let mut objects=std::collections::BTreeSet::new();
    let chunk=b.segment_mib*1024*1024;
    for (&index,e) in &b.selected{
        let row=r.rows.get(index).ok_or("Selezione non presente nel catalogo")?;
        let parent=r.folder_ids.get(row.folder).filter(|s|plan_token(s)).ok_or("Cartella non valida")?;
        let version=row.version.as_deref().filter(|s|plan_token(s)).ok_or("Versione oggetto mancante")?;
        let bytes=row.bytes.filter(|n|*n>0).ok_or("File vuoti non supportati")?;
        if row.kind!="file"||!plan_token(&row.id)||!objects.insert((parent.as_str(),row.id.as_str()))||
            !relative_name(&e.path)||![&e.profile,&e.cache,&e.reference].iter().all(|s|plan_path(s))||
            !digest(&e.profile_sha)||!digest(&e.whole_sha)||!refs.insert(e.reference.as_str())||
            names.iter().any(|n|!plan_disjoint(n,&e.path))||caches.iter().any(|p|!plan_disjoint(p,&e.cache)){
            return Err("File, percorso, reference, cache o digest non validi oppure duplicati".into());
        }
        names.push(e.path.clone());caches.push(e.cache.clone());
        segments=segments.checked_add(bytes.div_ceil(chunk)).filter(|n|*n<=4096).ok_or("Massimo 4096 segmenti aggregati")?;
        files.push(serde_json::json!({"path":e.path,"scope":{"schema":1,"provider":provider,
            "module_root":b.module_root,"policy":b.policy,"host":host,"module_sha256":cat["module_sha256"],
            "profile":e.profile,"profile_sha256":e.profile_sha,"principal_id":cat["principal_id"],"drive_id":cat["drive_id"],
            "parent_id":parent,"id":row.id,"version":version,"timeout_seconds":b.mount_seconds,
            "segment_timeout_seconds":b.segment_seconds,"source":e.cache,"output":b.mount,"object_bytes":bytes,
            "segments":[],"windows":[]}}));
        references.push(serde_json::json!({"path":e.path,"reference":e.reference,"whole_sha256":e.whole_sha}));
    }
    for e in b.selected.values(){
        for area in caches.iter().map(String::as_str).chain(std::iter::once(b.mount.as_str())){
            if [b.catalog.as_str(),b.module_root.as_str(),b.policy.as_str(),host,frontend,e.profile.as_str(),e.reference.as_str()]
                .iter().any(|p|!plan_disjoint(p,area)){
                return Err("Catalogo, autorità e reference devono essere fuori dal mount e da ogni cache".into());
            }
        }
    }
    if caches.iter().any(|p|!plan_disjoint(p,&b.mount)){return Err("Cache e mount devono essere distinti".into());}
    Ok((serde_json::json!({"schema":1,"catalog":b.catalog,"catalog_sha256":r.sha,"segment_bytes":chunk,
        "timeout_seconds":b.hash_seconds,"references":references,
        "tree":{"schema":1,"frontend":frontend,"frontend_sha256":frontend_sha,"files":files}}),segments))
}
fn build_preview(b:&PlanBuilder,r:&DiscoverySummary)->Result<PlanPreview>{
    if unsafe{libc::geteuid()}==0||unsafe{libc::getuid()}!=unsafe{libc::geteuid()}{return Err("Utente locale non-root richiesto".into());}
    let bundle=package()?;
    let (v,segments)=plan_value(b,r,&bundle)?;
    private_json(&b.catalog,&r.sha,1024*1024+1)?;
    for (&row_index,e) in &b.selected{
        let profile=private_json(&e.profile,&e.profile_sha,65536)?;
        if profile["provider"]!=v["tree"]["files"][0]["scope"]["provider"]||profile["access"]!="ram-read"||
            profile["ram_stage"]!=e.cache{
            return Err("Profilo RAM non coerente con provider, ruolo o cache".into());
        }
        let reference=Path::new(&e.reference);
        if reference.canonicalize().map_err(|_|"Reference non disponibile")?!=reference{
            return Err("Reference non canonica".into());
        }
        let m=fs::symlink_metadata(reference).map_err(|_|"Reference non disponibile")?;
        if !m.is_file()||m.uid()!=unsafe{libc::geteuid()}||m.mode()&0o077!=0||m.nlink()!=1||
            r.rows[row_index].bytes!=Some(m.len()){return Err("Reference privata regolare di dimensione esatta richiesta".into());}
    }
    let raw=Zeroizing::new(serde_json::to_vec(&v).map_err(|_|"Serializzazione piano fallita")?);
    if raw.len()>1024*1024{return Err("Piano oltre il limite di 1 MiB".into());}
    let sha=catalog_sha(&raw);
    Ok(PlanPreview{raw,sha,count:b.selected.len(),segments})
}
impl PlanBuilder{
    fn invalidate(&mut self){self.preview=None;self.confirmed=false;self.mount_confirmed=false;}
    fn toggle(&mut self,i:usize,row:&CatalogRow){
        if self.selected.remove(&i).is_none()&&self.selected.len()<32&&row.kind=="file"&&row.bytes.is_some_and(|n|n>0){
            let path=if relative_name(&row.name)&&plan_component(&row.name){row.name.clone()}else{format!("file-{i:04}")};
            self.selected.insert(i,BuilderEntry{path,cache_mib:64,cache_files:128,..Default::default()});
        }
        self.invalidate();
    }
    fn ui(&mut self,ui:&mut egui::Ui,r:&DiscoverySummary,status:&mut String)->Option<BuilderAction>{
        ui.separator();ui.label(format!("Crea piano pin-tree guidato · {} / 32 file",self.selected.len()));
        if self.selected.is_empty(){ui.small("Selezionare i file non vuoti dal catalogo.");return None;}
        let mut changed=false;
        ui.label("Catalogo JSON già esportato (digest vincolato al catalogo corrente):");
        changed|=ui.text_edit_singleline(&mut self.catalog).changed();
        for (label,value) in [("Directory moduli firmati",&mut self.module_root),("Policy locale",&mut self.policy),("Mountpoint privato",&mut self.mount)]{
            ui.label(label);changed|=ui.text_edit_singleline(value).changed();
        }
        let mut mount_action=None;
        ui.horizontal_wrapped(|ui|{
            ui.checkbox(&mut self.mount_confirmed,"Confermo solo predisposizione locale del mountpoint");
            if ui.add_enabled(self.mount_confirmed&&plan_path(&self.mount),egui::Button::new("Crea mountpoint privato")).clicked(){mount_action=Some(true);}
            if ui.add_enabled(plan_path(&self.mount),egui::Button::new("Verifica mountpoint esistente")).clicked(){mount_action=Some(false);}
        });
        ui.horizontal_wrapped(|ui|{
            ui.label("Mount (s)");changed|=ui.add(egui::DragValue::new(&mut self.mount_seconds).range(1..=1800)).changed();
            ui.label("Segmento (s)");changed|=ui.add(egui::DragValue::new(&mut self.segment_seconds).range(1..=1800)).changed();
            ui.label("Hashing (s)");changed|=ui.add(egui::DragValue::new(&mut self.hash_seconds).range(1..=1800)).changed();
            ui.label("Segmento (MiB)");changed|=ui.add(egui::DragValue::new(&mut self.segment_mib).range(1..=8)).changed();
        });
        let mut remove=None;let mut provision=None;
        for (&i,e) in &mut self.selected{
            let Some(row)=r.rows.get(i) else{continue};
            ui.push_id(("pin-builder-entry",i),|ui|{
                ui.collapsing(format!("{} · {} byte · ID {}",row.name,row.bytes.unwrap_or(0),row.id),|ui|{
                    for (label,value) in [("Nome relativo nel mount",&mut e.path),("Profilo RAM privato",&mut e.profile),
                        ("SHA-256 indipendente profilo",&mut e.profile_sha),("Directory cache RAM privata",&mut e.cache),
                        ("File reference indipendente",&mut e.reference),("SHA-256 completo indipendente",&mut e.whole_sha)]{
                        ui.label(label);changed|=ui.text_edit_singleline(value).changed();
                    }
                    ui.collapsing("Predisponi cache e profilo RAM (locale)",|ui|{
                        ui.small("Usa una configurazione privata di lettura già approvata per questa cartella. Non inserire credenziali nella GUI.");
                        ui.label("Configurazione provider privata (JSON assoluto):");
                        changed|=ui.text_edit_singleline(&mut e.config).changed();
                        ui.label("SHA-256 indipendente configurazione:");
                        changed|=ui.text_edit_singleline(&mut e.config_sha).changed();
                        ui.horizontal_wrapped(|ui|{
                            ui.label("Cache MiB");changed|=ui.add(egui::DragValue::new(&mut e.cache_mib).range(1..=512)).changed();
                            ui.label("File cache");changed|=ui.add(egui::DragValue::new(&mut e.cache_files).range(1..=4096)).changed();
                        });
                        ui.checkbox(&mut e.provision_confirmed,"Confermo la sola creazione locale, senza nuove autorizzazioni o sovrascrittura");
                        if ui.add_enabled(e.provision_confirmed,egui::Button::new("Crea nuova cache RAM privata")).clicked(){
                            provision=Some((i,ProvisionAction::Cache));
                        }
                        if ui.add_enabled(e.provision_confirmed,egui::Button::new("Crea nuovo profilo RAM privato")).clicked(){
                            provision=Some((i,ProvisionAction::Profile));
                        }
                    });
                    if ui.button("Rimuovi file").clicked(){remove=Some(i);}
                });
            });
        }
        if let Some(i)=remove{self.selected.remove(&i);changed=true;}
        if changed{self.invalidate();for e in self.selected.values_mut(){e.provision_confirmed=false;}}
        if let Some(create)=mount_action{
            if !changed&&(!create||self.mount_confirmed){
                self.invalidate();return Some(BuilderAction::Mountpoint(create));
            }
            self.mount_confirmed=false;
        }
        if let Some((i,action))=provision{
            let confirmed=self.selected.get(&i).is_some_and(|e|e.provision_confirmed);
            if let Some(e)=self.selected.get_mut(&i){e.provision_confirmed=false;}
            if confirmed&&!changed{
                self.invalidate();
                return Some(BuilderAction::Provision(i,action));
            }
        }
        ui.small("Le reference e i digest completi devono essere forniti indipendentemente dal provider. Nessun contenuto remoto viene scaricato.");
        if ui.button("Verifica e genera anteprima piano").clicked(){
            self.invalidate();
            match build_preview(self,r){Ok(p)=>{self.preview=Some(p);*status="Piano generato in memoria; esportazione separata richiesta.".into();},Err(e)=>*status=e}
        }
        if let Some(p)=&self.preview{
            ui.label(format!("{} file · {} segmenti previsti",p.count,p.segments));ui.monospace(&p.sha);
            ui.label("Nuovo percorso assoluto .json privato per il piano:");
            if ui.text_edit_singleline(&mut self.destination).changed(){self.confirmed=false;}
            ui.checkbox(&mut self.confirmed,"Confermo esportazione del piano privato; nessun mount o hashing automatico");
            if ui.add_enabled(self.confirmed&&plan_path(&self.destination),egui::Button::new("Esporta piano e compila pin-tree")).clicked(){
                self.confirmed=false;
                if p.raw.len()>1024*1024{*status="Piano oltre il limite".into();return None;}
                match export_catalog(&self.destination,&p.raw,&p.sha){
                    Ok(())=>{*status="Piano esportato: verificare e confermare pin-tree separatamente.".into();return Some(BuilderAction::Exported(self.destination.clone(),p.sha.clone()));},
                    Err(e)=>*status=e,
                }
            }
        }
        None
    }
}
fn selection_indices(v:&serde_json::Value,r:&DiscoverySummary)->Result<Vec<usize>>{
    if !v.as_object().is_some_and(|o|o.len()==5&&o.keys().all(|k|matches!(k.as_str(),"schema"|"operation"|"catalog_sha256"|"mount_authorized"|"items")))||
        v["schema"]!=1||v["operation"]!="cloud-catalog-selection-v1"||v["catalog_sha256"]!=r.sha||v["mount_authorized"]!=false{
        return Err("Selezione non vincolata al catalogo corrente, oppure formato non ammesso".into());
    }
    let items=v["items"].as_array().filter(|a|!a.is_empty()&&a.len()<=32).ok_or("Selezionare da 1 a 32 file")?;
    let mut indices=std::collections::BTreeSet::new();
    for item in items{
        if !item.as_object().is_some_and(|o|o.len()==4&&o.keys().all(|k|matches!(k.as_str(),"parent_id"|"id"|"version"|"bytes"))){
            return Err("Campi di selezione non ammessi".into());
        }
        let parent=item["parent_id"].as_str().filter(|s|plan_token(s)).ok_or("Cartella non valida")?;
        let id=item["id"].as_str().filter(|s|plan_token(s)).ok_or("ID non valido")?;
        let version=item["version"].as_str().filter(|s|plan_token(s)).ok_or("Versione non valida")?;
        let bytes=item["bytes"].as_u64().filter(|n|*n>0).ok_or("Dimensione non valida")?;
        let mut matches=r.rows.iter().enumerate().filter(|(_,row)|row.kind=="file"&&
            r.folder_ids.get(row.folder).is_some_and(|s|s==parent)&&row.id==id&&row.version.as_deref()==Some(version)&&row.bytes==Some(bytes));
        let (i,_)=matches.next().ok_or("File non presente nel catalogo corrente")?;
        if matches.next().is_some()||!indices.insert(i){return Err("Selezione duplicata o ambigua".into());}
    }
    Ok(indices.into_iter().collect())
}
fn import_selection(path:&str,sha:&str,r:&DiscoverySummary)->Result<Vec<usize>>{
    let value=private_json(path,sha,128*1024)?;
    selection_indices(&value,r)
}
fn catalog_sha(raw:&[u8])->String{format!("{:x}",Sha256::digest(raw))}
fn same_dir(a:&fs::Metadata,b:&fs::Metadata)->bool{a.dev()==b.dev()&&a.ino()==b.ino()&&b.is_dir()}
fn export_catalog(destination:&str,raw:&[u8],sha:&str)->Result<()>{
    if !safe_path(destination)||raw.is_empty()||raw.len()>1024*1024+1||!digest(sha)||catalog_sha(raw)!=sha{
        return Err("Percorso assoluto e catalogo esatto richiesti".into());
    }
    let path=Path::new(destination);
    if path.extension().and_then(|x|x.to_str())!=Some("json"){return Err("Destinazione .json richiesta".into());}
    let parent=path.parent().ok_or("Directory catalogo mancante")?;
    let name=path.file_name().ok_or("Nome catalogo mancante")?;
    if parent.canonicalize().map_err(|_|"Directory catalogo non disponibile")?!=parent{
        return Err("Directory catalogo non canonica".into());
    }
    let dir=OpenOptions::new().read(true).custom_flags(libc::O_DIRECTORY|libc::O_NOFOLLOW|libc::O_CLOEXEC)
        .open(parent).map_err(|_|"Directory catalogo non disponibile")?;
    let meta=dir.metadata().map_err(|_|"Metadati directory mancanti")?;
    if !meta.is_dir()||meta.uid()!=unsafe{libc::geteuid()}||meta.mode()&0o077!=0{
        return Err("La directory del catalogo deve appartenere all'utente ed essere privata (0700)".into());
    }
    // Hold the original directory descriptor through the whole publication.
    let anchor=PathBuf::from(format!("/proc/self/fd/{}",dir.as_raw_fd()));
    let target=anchor.join(name);
    let unchanged=||fs::symlink_metadata(parent).is_ok_and(|m|same_dir(&meta,&m)&&m.uid()==meta.uid()&&m.mode()&0o077==0)
        &&parent.canonicalize().is_ok_and(|p|p==parent);
    if !unchanged(){return Err("Directory catalogo cambiata".into());}
    let mut tmp=tempfile::Builder::new().prefix(".mb-catalog-").tempfile_in(&anchor)
        .map_err(|_|"Creazione catalogo temporaneo fallita")?;
    use std::os::unix::fs::PermissionsExt;
    tmp.as_file().set_permissions(fs::Permissions::from_mode(0o600)).map_err(|_|"Permessi catalogo non impostabili")?;
    tmp.write_all(raw).and_then(|_|tmp.as_file().sync_all()).map_err(|_|"Scrittura catalogo fallita")?;
    if !unchanged(){return Err("Directory catalogo cambiata prima della pubblicazione".into());}
    // No overwrite, including symlinks or an existing file created concurrently.
    let published=tmp.persist_noclobber(&target).map_err(|_|"Pubblicazione rifiutata: destinazione esistente o non disponibile")?;
    let verified=(||->Result<()>{
        dir.sync_all().map_err(|_|"Sincronizzazione directory fallita")?;
        let f=OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK|libc::O_CLOEXEC)
            .open(&target).map_err(|_|"Catalogo pubblicato non rileggibile")?;
        let m=f.metadata().map_err(|_|"Metadati catalogo non disponibili")?;
        let p=published.metadata().map_err(|_|"Identità catalogo non disponibile")?;
        if !unchanged()||!m.is_file()||m.uid()!=meta.uid()||m.mode()&0o777!=0o600||
            m.nlink()!=1||m.dev()!=p.dev()||m.ino()!=p.ino()||m.len()!=raw.len() as u64{
            return Err("Identità catalogo pubblicato non valida".into());
        }
        multi_backup_core::https_object::pinned_copy(f,io::sink(),raw.len() as u64,sha)
            .map_err(|_|"Rilettura catalogo non corrispondente")?;
        Ok(())
    })();
    verified.map_err(|_|"Pubblicazione avvenuta ma verifica finale non confermata: controllare il file localmente".into())
}

fn discovery_receipt(r:&DiscoveryReview,raw:&[u8])->Result<DiscoverySummary>{
    if raw.is_empty()||raw.len()>1024*1024+1{return Err("Ricevuta discovery oltre il limite".into());}
    let v:serde_json::Value=serde_json::from_slice(raw).map_err(|_|"Ricevuta discovery non valida")?;
    if v["schema"]!=1||v["operation"]!="cloud-discovery-v1"||v["provider"]!=r.provider||
        v["principal_id"]!=r.principal||v["drive_id"]!=r.drive||v["module_sha256"]!=r.module||
        v["content_hashes_verified"]!=false||v["remote_modified"]!=false||v["mount_authorized"]!=false{
        return Err("Ricevuta discovery non coerente con lo scope approvato".into());
    }
    let fs=v["folders"].as_array().filter(|x|x.len()==r.folders.len()).ok_or("Cartelle ricevuta discovery non coerenti")?;
    let mut result=DiscoverySummary{folders:fs.len(),items:0,excluded:0,rows:Vec::new(),folder_ids:r.folders.clone(),
        raw:Zeroizing::new(raw.to_vec()),sha:catalog_sha(raw)};
    for (index,(f,id)) in fs.iter().zip(&r.folders).enumerate(){
        let mut ids=std::collections::BTreeSet::new();
        if f["id"].as_str()!=Some(id.as_str())||!f["snapshot_sha256"].as_str().is_some_and(digest){return Err("Snapshot discovery non valido".into());}
        result.excluded+=f["excluded_unsupported"].as_u64().filter(|x|*x<=4096).ok_or("Conteggio discovery non valido")?;
        for item in f["items"].as_array().ok_or("Elementi discovery mancanti")?{
            result.items+=1;
            if result.items>4096{return Err("Limite metadata discovery superato".into());}
            let name=item["name"].as_str().filter(|x|!x.is_empty()&&x.len()<=1024&&!x.chars().any(char::is_control)).ok_or("Nome discovery non valido")?;
            let kind=item["kind"].as_str().filter(|x|matches!(*x,"file"|"folder")).ok_or("Tipo discovery non valido")?;
            if !item["id"].as_str().is_some_and(|x|!x.is_empty()&&x.len()<=1024&&!x.chars().any(char::is_control))||
                (kind=="file"&&(!item["version"].as_str().is_some_and(|x|!x.is_empty()&&x.len()<=1024&&!x.chars().any(char::is_control))||
                    item["bytes"].as_u64().is_none())){
                return Err("Identità elemento discovery non valida".into());
            }
            let id=item["id"].as_str().ok_or("ID discovery mancante")?;
            if !ids.insert(id){return Err("ID discovery duplicato nella cartella".into());}
            result.rows.push(CatalogRow{folder:index,kind:kind.into(),name:name.into(),id:id.into(),
                version:item["version"].as_str().map(str::to_owned),bytes:item["bytes"].as_u64()});
        }
    }
    Ok(result)
}
fn reopen_catalog(plan:&str,plan_sha:&str,path:&str,sha:&str)->Result<DiscoverySummary>{
    let review=discovery_review(plan,plan_sha)?;
    if !plan_path(path)||!digest(sha)||Path::new(path)==review.manifest{
        return Err("Catalogo privato distinto dal piano e SHA-256 esatto richiesti".into());
    }
    let p=Path::new(path);
    if p.canonicalize().map_err(|_|"Catalogo non disponibile")?!=p{return Err("Catalogo non canonico".into());}
    let raw=Zeroizing::new(multi_backup_core::protected_config::read_owner_only(p,1024*1024+1)
        .map_err(|_|"Catalogo privato non disponibile")?);
    reopen_catalog_value(&review,&raw,sha)
}
fn reopen_catalog_value(review:&DiscoveryReview,raw:&[u8],sha:&str)->Result<DiscoverySummary>{
    if !digest(sha)||catalog_sha(raw)!=sha{return Err("SHA-256 del catalogo salvato non corrispondente".into());}
    // An operator-pinned local snapshot, not a fresh provider receipt.
    // The existing receipt parser rechecks scope and every bounded item.
    discovery_receipt(review,raw)
}
fn launch_discovery(r:DiscoveryReview,stop:Receiver<()>)->Result<DiscoverySummary>{
    if discovery_review(r.manifest.to_str().ok_or("Manifest discovery non valido")?,&r.sha)?!=r{
        return Err("Manifest discovery cambiato".into());
    }
    let raw=run_json(JsonCommand::Discover,&r.manifest,&r.sha,r.seconds,stop)?;
    discovery_receipt(&r,&raw)
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum JsonCommand{Discover,PrepareTree,PinTree}
impl JsonCommand{
    fn verb(self)->&'static str{match self{Self::Discover=>"discover",Self::PrepareTree=>"prepare-tree",Self::PinTree=>"pin-tree"}}
}
fn run_json(command:JsonCommand,manifest:&Path,sha:&str,seconds:u64,stop:Receiver<()>)->Result<Zeroizing<Vec<u8>>>{
    let b=package()?;
    if !matches!(stop.try_recv(),Err(mpsc::TryRecvError::Empty)){return Err("Operazione annullata".into());}
    let mut cmd=Command::new(b.bin.join(NAMES[0]));
    cmd.arg(command.verb()).arg(manifest).arg(sha).env_clear().env("PATH","/usr/bin:/bin").env("LC_ALL","C")
        .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    let parent=unsafe{libc::getpid()};
    unsafe{cmd.pre_exec(move||{
        if libc::prctl(libc::PR_SET_PDEATHSIG,libc::SIGTERM as libc::c_ulong,0 as libc::c_ulong,0 as libc::c_ulong,0 as libc::c_ulong)!=0{return Err(io::Error::last_os_error());}
        if libc::getppid()!=parent{return Err(io::Error::other("Desktop parent exited"));}
        Ok(())
    });}
    let mut lease=ChildLease(cmd.spawn().map_err(|_|"Avvio discovery fallito")?);
    let child=&mut lease.0;
    let mut output=child.stdout.take().ok_or("Canale discovery mancante")?;
    let fd=output.as_raw_fd();let flags=unsafe{libc::fcntl(fd,libc::F_GETFL)};
    if flags<0||unsafe{libc::fcntl(fd,libc::F_SETFL,flags|libc::O_NONBLOCK)}<0{return Err("Canale discovery non disponibile".into());}
    let deadline=Instant::now()+Duration::from_secs(seconds+10);
    let mut raw=Zeroizing::new(Vec::new());let mut buf=Zeroizing::new([0u8;8192]);
    let mut cancelled=false;
    loop{
        if !cancelled&&(!matches!(stop.try_recv(),Err(mpsc::TryRecvError::Empty))||Instant::now()>=deadline){
            cancelled=true;raw.clear();
            send_stop(child).map_err(|_|"Arresto discovery non confermato")?;
        }
        let mut eof=false;
        loop{
            match output.read(&mut buf[..]){
                Ok(0)=>{eof=true;break;},
                Ok(n)=>{if !cancelled{if raw.len()+n>1024*1024+1{return Err("Ricevuta discovery oltre il limite".into());}raw.extend_from_slice(&buf[..n]);}},
                Err(e) if e.kind()==io::ErrorKind::Interrupted=>continue,
                Err(e) if e.kind()==io::ErrorKind::WouldBlock=>break,
                Err(_)=>return Err("Lettura discovery fallita".into()),
            }
        }
        if eof{
            if let Some(status)=child.try_wait().map_err(|_|"Stato discovery non disponibile")?{
                if cancelled{return Err("Discovery annullata o scaduta".into());}
                if !status.success(){return Err("Discovery rifiutata dal coordinatore".into());}
                if !matches!(stop.try_recv(),Err(mpsc::TryRecvError::Empty)){return Err("Discovery annullata".into());}
                return Ok(raw);
            }
        }
        thread::sleep(Duration::from_millis(20));
    }
}
#[derive(Clone,Debug,PartialEq,Eq)]
struct TreeReview{
    plan:PathBuf,sha:String,command:JsonCommand,catalog:PathBuf,catalog_sha:String,
    tree:serde_json::Value,seconds:u64,segment_bytes:Option<u64>,target:String,count:usize,
}
struct TreeOutput{raw:Zeroizing<Vec<u8>>,sha:String,count:usize,target:String}
fn private_json(path:&str,sha:&str,max:u64)->Result<serde_json::Value>{
    if !safe_path(path)||!digest(sha){return Err("Percorso assoluto e SHA-256 esatto richiesti".into());}
    let p=Path::new(path);
    if p.canonicalize().map_err(|_|"File JSON non disponibile")?!=p{return Err("Percorso JSON non canonico".into());}
    let raw=Zeroizing::new(multi_backup_core::protected_config::read_owner_only(p,max)
        .map_err(|_|"File JSON privato non disponibile")?);
    if catalog_sha(&raw)!=sha{return Err("SHA-256 JSON non corrispondente".into());}
    serde_json::from_slice(&raw).map_err(|_|"File JSON non valido".into())
}
fn tree_review_value(v:&serde_json::Value,b:&Bundle,plan:PathBuf,sha:String,pin:bool)->Result<TreeReview>{
    if v["schema"]!=1{return Err("Schema piano albero non valido".into());}
    let catalog=v["catalog"].as_str().filter(|x|safe_path(x)).ok_or("Percorso catalogo non valido")?;
    let catalog_sha=v["catalog_sha256"].as_str().filter(|x|digest(x)).ok_or("Digest catalogo non valido")?;
    if Path::new(catalog)==plan{return Err("Catalogo e piano devono essere distinti".into());}
    let tree=&v["tree"];
    let review=review_value(tree,b,plan.clone(),sha.clone(),true)?;
    let files=tree["files"].as_array().ok_or("Albero mancante")?;
    let mut paths=std::collections::BTreeSet::new();
    for f in files{
        let path=f["path"].as_str().filter(|x|!x.is_empty()&&x.len()<=4096&&!x.starts_with('/')&&
            !x.chars().any(char::is_control)&&x.split('/').all(|c|!c.is_empty()&&c!="."&&c!="..")).ok_or("Percorso albero non valido")?;
        if !paths.insert(path){return Err("Percorso albero duplicato".into());}
        let segments=f["scope"]["segments"].as_array().ok_or("Segmenti mancanti")?;
        if pin!=segments.is_empty(){return Err("Segmenti: usare pin-tree per liste vuote, prepare-tree per pin già indipendenti".into());}
    }
    let (seconds,segment_bytes)=if pin{
        let seconds=v["timeout_seconds"].as_u64().filter(|x|(1..=1800).contains(x)).ok_or("Durata hashing non valida")?;
        let chunk=v["segment_bytes"].as_u64().filter(|x|(1..=8*1024*1024).contains(x)).ok_or("Dimensione segmento non valida")?;
        let refs=v["references"].as_array().filter(|x|x.len()==files.len()).ok_or("Una reference indipendente per ogni file richiesta")?;
        let mut seen=std::collections::BTreeSet::new();let mut sources=std::collections::BTreeSet::new();
        for r in refs{
            let path=r["path"].as_str().filter(|x|paths.contains(x)).ok_or("Reference non associata all'albero")?;
            let source=r["reference"].as_str().filter(|x|safe_path(x)).ok_or("Percorso reference non valido")?;
            if !seen.insert(path)||!sources.insert(source)||Path::new(source)==plan||source==catalog||
                !r["whole_sha256"].as_str().is_some_and(digest){return Err("Reference indipendente o digest non valido".into());}
        }
        (seconds,Some(chunk))
    }else{(60,None)};
    Ok(TreeReview{plan,sha,command:if pin{JsonCommand::PinTree}else{JsonCommand::PrepareTree},
        catalog:catalog.into(),catalog_sha:catalog_sha.into(),tree:tree.clone(),seconds,segment_bytes,
        target:review.target,count:review.files})
}
fn tree_review(path:&str,sha:&str,pin:bool)->Result<TreeReview>{
    if unsafe{libc::geteuid()}==0||unsafe{libc::getuid()}!=unsafe{libc::geteuid()}{return Err("Utente locale non-root richiesto".into());}
    let v=private_json(path,sha,1024*1024)?;
    let r=tree_review_value(&v,&package()?,path.into(),sha.into(),pin)?;
    let catalog=private_json(r.catalog.to_str().ok_or("Catalogo non valido")?,&r.catalog_sha,1024*1024+1)?;
    if catalog["schema"]!=1||catalog["operation"]!="cloud-discovery-v1"||
        catalog["content_hashes_verified"]!=false||catalog["remote_modified"]!=false||catalog["mount_authorized"]!=false{
        return Err("Catalogo metadata non valido".into());
    }
    Ok(r)
}
fn tree_output(r:&TreeReview,raw:Zeroizing<Vec<u8>>)->Result<TreeOutput>{
    // The exported manifest must fit the coordinator's exact input bound.
    if raw.is_empty()||raw.len()>1024*1024+1{return Err("Manifest prodotto oltre il limite".into());}
    let mut v:serde_json::Value=serde_json::from_slice(&raw).map_err(|_|"Manifest prodotto non valido")?;
    if let Some(chunk)=r.segment_bytes{
        let files=v["files"].as_array_mut().filter(|x|x.len()==r.count).ok_or("Albero prodotto non coerente")?;
        let mut total=0usize;
        for f in files{
            let bytes=f["scope"]["object_bytes"].as_u64().filter(|x|*x>0).ok_or("Dimensione oggetto non valida")?;
            let segments=f["scope"]["segments"].as_array().filter(|x|!x.is_empty()&&x.len()<=4096).ok_or("Segmenti prodotti mancanti")?;
            total+=segments.len();if total>4096{return Err("Limite segmenti superato".into());}
            let mut offset=0u64;
            for (i,seg) in segments.iter().enumerate(){
                let n=bytes.saturating_sub(offset).min(chunk);
                if n==0||seg["name"].as_str()!=Some(format!("segment-{i:04}").as_str())||
                    seg["offset"].as_u64()!=Some(offset)||seg["bytes"].as_u64()!=Some(n)||
                    !seg["sha256"].as_str().is_some_and(digest)||seg["sha256"]=="0".repeat(64){
                    return Err("Segmenti prodotti non coerenti con il piano".into());
                }
                offset=offset.checked_add(n).ok_or("Overflow segmenti")?;
            }
            if offset!=bytes{return Err("Copertura segmenti incompleta".into());}
            f["scope"]["segments"]=serde_json::json!([]);
        }
    }
    if v!=r.tree{return Err("Il coordinatore ha restituito un albero diverso dal piano approvato".into());}
    // CLI prints a newline; strip only that transport delimiter if required to fit the manifest bound.
    let mut raw=raw;
    if raw.len()>1024*1024&&raw.last()==Some(&b'\n'){raw.pop();}
    if raw.len()>1024*1024{return Err("Manifest oltre il limite di input".into());}
    let sha=catalog_sha(&raw);
    Ok(TreeOutput{raw,sha,count:r.count,target:r.target.clone()})
}
fn launch_tree(r:TreeReview,stop:Receiver<()>)->Result<TreeOutput>{
    if tree_review(r.plan.to_str().ok_or("Piano non valido")?,&r.sha,r.command==JsonCommand::PinTree)?!=r{
        return Err("Piano albero cambiato".into());
    }
    let raw=run_json(r.command,&r.plan,&r.sha,r.seconds,stop)?;
    tree_output(&r,raw)
}
enum Event{Reviewed(Result<Review>),DiscoveryReviewed(Result<DiscoveryReview>),DiscoveryFinished(Result<DiscoverySummary>),
    TreeReviewed(Result<TreeReview>),TreeFinished(Result<TreeOutput>),CatalogReopened(String,Result<DiscoverySummary>),
    Provisioned(usize,Result<Option<String>>),CacheInspected(Result<CacheUsage>),MountpointChecked(Result<()>),
    Mounted,Telemetry(MountTelemetry),Stopping,Finished(Result<String>)}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct MountTelemetry{requests:u64,hits:u64,misses:u64,evictions:u64,used:u64,cap:u64,files:u64,file_cap:u64}
fn mount_telemetry(v:&serde_json::Value,objects:usize,previous:Option<MountTelemetry>)->Option<MountTelemetry>{
    if v["operation"]!="cloud-lazy-view-progress-v1"||v["objects"].as_u64()!=Some(objects as u64)||
        v["remote_modified"]!=false||v["whole_object_verified"]!=false{return None;}
    let t=MountTelemetry{requests:v["requests"].as_u64()?,hits:v["cache_hits"].as_u64()?,
        misses:v["cache_misses"].as_u64()?,evictions:v["cache_evictions"].as_u64()?,
        used:v["cache_bytes"].as_u64()?,cap:v["cache_budget_bytes"].as_u64()?,
        files:v["cache_files"].as_u64()?,file_cap:v["cache_budget_files"].as_u64()?};
    if t.cap==0||t.cap>512*1024*1024||t.file_cap==0||t.file_cap>4096||t.used>t.cap||t.files>t.file_cap||
        previous.is_some_and(|p|t.requests<p.requests||t.hits<p.hits||t.misses<p.misses||t.evictions<p.evictions||
            t.cap!=p.cap||t.file_cap!=p.file_cap){return None;}
    Some(t)
}
fn send_stop(child:&mut std::process::Child)->io::Result<()>{
    if child.try_wait()?.is_some(){return Ok(());}
    if unsafe{libc::kill(child.id() as libc::pid_t,libc::SIGTERM)}!=0{return Err(io::Error::last_os_error());}
    Ok(())
}
struct ChildLease(std::process::Child);
impl Drop for ChildLease{
    fn drop(&mut self){
        if matches!(self.0.try_wait(),Ok(Some(_))){return;}
        let _=send_stop(&mut self.0);
        let deadline=Instant::now()+Duration::from_secs(2);
        while Instant::now()<deadline{
            if matches!(self.0.try_wait(),Ok(Some(_))){return;}
            thread::sleep(Duration::from_millis(20));
        }
        // Never force unmount or SIGKILL a coordinator with an uncertain mount.
        // Its parent-death signal and original bounded session remain in force.
    }
}
fn launch(r:Review,stop:Receiver<()>,events:&Sender<Event>)->Result<String>{
    // Re-read and verify both manifest and package after confirmation.
    if review(r.manifest.to_str().ok_or("Manifest non valido")?,&r.sha,r.tree)?!=r{
        return Err("Manifest o anteprima cambiati".into());
    }
    let bundle=package()?;
    if !matches!(stop.try_recv(),Err(mpsc::TryRecvError::Empty)){return Err("Avvio annullato".into());}
    let mut cmd=Command::new(bundle.bin.join(NAMES[0]));
    cmd.arg(if r.tree{"lazy-tree"}else{"lazy-mount"}).arg(&r.manifest).arg(&r.sha)
        .env_clear().env("PATH","/usr/bin:/bin").env("LC_ALL","C").env("MB_CLOUD_DESKTOP_TELEMETRY","1")
        .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    let parent=unsafe{libc::getpid()};
    // Parent death requests normal teardown; no forced unmount or new session.
    unsafe{cmd.pre_exec(move||{
        if libc::prctl(libc::PR_SET_PDEATHSIG,libc::SIGTERM as libc::c_ulong,0 as libc::c_ulong,0 as libc::c_ulong,0 as libc::c_ulong)!=0{return Err(io::Error::last_os_error());}
        if libc::getppid()!=parent{return Err(io::Error::other("Desktop parent exited"));}
        Ok(())
    });}
    let mut lease=ChildLease(cmd.spawn().map_err(|_|"Avvio del coordinatore fallito")?);
    let child=&mut lease.0;
    let mut output=child.stdout.take().ok_or("Canale stato mount mancante")?;
    let fd=output.as_raw_fd();let flags=unsafe{libc::fcntl(fd,libc::F_GETFL)};
    if flags<0||unsafe{libc::fcntl(fd,libc::F_SETFL,flags|libc::O_NONBLOCK)}<0{
        let _=send_stop(child);return Err("Canale stato mount non disponibile".into());
    }
    let mut line=Vec::new();let mut total=0usize;let mut mounted=false;let mut stopping=false;let mut invalid=false;
    let mut receipt=None;let mut last=None;let mut buf=[0u8;1024];
    let start=Instant::now();
    loop{
        match output.read(&mut buf){
            Ok(n)=>{
                total=total.saturating_add(n);
                if total>256*1024{invalid=true;}
                if !invalid{
                    for &c in &buf[..n]{
                        if c==b'\n'{
                            if line==b"Cloud lazy view mounted read-only"&&!mounted{
                                mounted=true;let _=events.send(Event::Mounted);
                            }else if let Ok(v)=serde_json::from_slice::<serde_json::Value>(&line){
                                if v["operation"]=="cloud-lazy-view-progress-v1"{
                                    if mounted&&!stopping{
                                        if let Some(t)=mount_telemetry(&v,r.files,last){last=Some(t);let _=events.send(Event::Telemetry(t));}
                                        else{invalid=true;break;}
                                    }
                                }else if v["operation"]=="cloud-lazy-view-v1"&&v["remote_modified"]==false&&v["whole_object_verified"]==false{
                                    if let (Some(requests),Some(hits),Some(misses),Some(evictions))=
                                        (v["requests"].as_u64(),v["cache_hits"].as_u64(),v["cache_misses"].as_u64(),v["cache_evictions"].as_u64()){
                                        receipt=Some(format!("Smontato. Letture: {requests} · cache hit: {hits} · miss: {misses} · eviction: {evictions}."));
                                    }
                                }
                            }
                            line.clear();
                        }else if line.len()<4096{line.push(c);}else{invalid=true;break;}
                    }
                }
            },
            Err(e) if matches!(e.kind(),io::ErrorKind::WouldBlock|io::ErrorKind::Interrupted)=>{},
            Err(_)=>invalid=true,
        }
        let cancel=match stop.try_recv(){Ok(())|Err(mpsc::TryRecvError::Disconnected)=>true,Err(mpsc::TryRecvError::Empty)=>false};
        if !stopping&&(cancel||invalid||(!mounted&&start.elapsed()>Duration::from_secs(30))||
            start.elapsed()>Duration::from_secs(r.seconds+40)){
            stopping=true;
            let _=send_stop(child);let _=events.send(Event::Stopping);
        }
        if let Some(status)=child.try_wait().map_err(|_|"Stato coordinatore non disponibile")?{
            // The marker is only printed after the coordinator verifies unmount.
            // A final line may still be in the pipe; drain bounded data to EOF.
            let mut tail=Vec::new();
            if output.take(262145).read_to_end(&mut tail).is_ok()&&total.saturating_add(tail.len())<=256*1024{
                line.extend_from_slice(&tail);
                for part in line.split(|c|*c==b'\n'){
                    if let Ok(v)=serde_json::from_slice::<serde_json::Value>(part){
                        if v["operation"]=="cloud-lazy-view-v1"&&v["remote_modified"]==false&&v["whole_object_verified"]==false{
                            if let (Some(n),Some(h),Some(m),Some(e))=(v["requests"].as_u64(),v["cache_hits"].as_u64(),v["cache_misses"].as_u64(),v["cache_evictions"].as_u64()){
                                receipt=Some(format!("Smontato. Letture: {n} · cache hit: {h} · miss: {m} · eviction: {e}."));
                            }
                        }
                    }
                }
            }
            return if status.success()&&!invalid&&mounted{
                receipt.ok_or_else(||"Ricevuta finale assente: verificare mount e cache localmente".into())
            }else{Err("Mount non confermato o interrotto: controllare mount e cache localmente prima di riprovare".into())};
        }
        thread::sleep(Duration::from_millis(50));
    }
}
#[derive(Default)]
pub struct Panel{
    manifest:String,sha:String,tree:bool,reviewed:Option<Review>,rx:Option<Receiver<Event>>,
    stop:Option<Sender<()>>,status:String,confirmed:bool,closing:bool,stop_requested:bool,started:Option<Instant>,
    discovery_path:String,discovery_sha:String,discovery_reviewed:Option<DiscoveryReview>,discovery_confirmed:bool,
    discovery_running:bool,discovery_result:Option<DiscoverySummary>,
    catalog_destination:String,catalog_confirmed:bool,catalog_folder:Option<usize>,catalog_query:String,catalog_page:usize,
    reopen_path:String,reopen_sha:String,reopen_confirmed:bool,catalog_reopened:bool,
    builder:PlanBuilder,selection_path:String,selection_sha:String,selection_confirmed:bool,local_running:bool,cache_inspect_path:String,cache_usage:Option<CacheUsage>,telemetry:Option<(MountTelemetry,Instant)>,
    tree_plan:String,tree_plan_sha:String,tree_pin:bool,tree_reviewed:Option<TreeReview>,tree_confirmed:bool,
    tree_running:bool,tree_output:Option<TreeOutput>,tree_destination:String,tree_export_confirmed:bool,tree_saved:Option<(String,String)>,
}
impl Panel{
    pub fn running(&self)->bool{self.stop.is_some()}
    pub fn discovering(&self)->bool{self.discovery_running}
    pub fn preparing_tree(&self)->bool{self.tree_running}
    pub fn local_operation(&self)->bool{self.local_running}
    fn clear_tree_output(&mut self){self.tree_output=None;self.tree_destination.clear();self.tree_export_confirmed=false;self.tree_saved=None;}
    fn clear_catalog(&mut self){self.discovery_result=None;self.catalog_destination.clear();self.catalog_confirmed=false;
        self.catalog_folder=None;self.catalog_query.clear();self.catalog_page=0;self.builder=PlanBuilder::default();
        self.selection_path.clear();self.selection_sha.clear();self.selection_confirmed=false;
        self.reopen_path.clear();self.reopen_sha.clear();self.reopen_confirmed=false;self.catalog_reopened=false;}
    pub fn stop(&mut self){
        if !self.stop_requested{if let Some(tx)=&self.stop{let _=tx.send(());self.stop_requested=true;self.status=if self.local_running{"Annullamento operazione locale richiesto; eventuale creazione già iniziata può restare…"}else if self.tree_running{"Annullamento preparazione albero richiesto…"}else if self.discovery_running{"Annullamento discovery richiesto…"}else{"Smontaggio richiesto; attesa del coordinatore…"}.into();}}
    }
    pub fn tick(&mut self,ctx:&egui::Context,unlocked:bool){
        // A lock invalidates pending previews even if the vault is unlocked again before the worker returns.
        if !unlocked&&!self.running(){self.rx=None;}
        if let Some(rx)=&self.rx{
            let mut finished=false;let mut reviewed=false;
            loop{match rx.try_recv(){
                Ok(Event::Reviewed(result))=>{self.reviewed=None;self.confirmed=false;match result{
                    Ok(r)=>{self.reviewed=Some(r);self.status="Anteprima verificata. La policy e i segmenti saranno verificati dal coordinatore.".into();},
                    Err(e)=>self.status=e,
                }reviewed=true;finished=true;break;},
                Ok(Event::DiscoveryReviewed(result))=>{
                    self.discovery_reviewed=None;self.discovery_confirmed=false;
                    match result{
                        Ok(r) if unlocked=>{self.discovery_reviewed=Some(r);self.status="Discovery pronta per conferma esplicita.".into();},
                        Ok(_)=>{},Err(e)=>self.status=e,
                    }
                    finished=true;break;
                },
                Ok(Event::DiscoveryFinished(result))=>{
                    self.discovery_reviewed=None;self.discovery_confirmed=false;self.clear_catalog();
                    match result{
                        Ok(r) if unlocked&&!self.stop_requested=>{self.discovery_result=Some(r);self.status="Discovery completata: solo metadata, nessun mount autorizzato.".into();},
                        Ok(_)=>self.status="Discovery annullata.".into(),Err(e)=>self.status=e,
                    }
                    finished=true;break;
                },
                Ok(Event::CatalogReopened(path,result))=>{
                    if unlocked&&!self.stop_requested{
                        match result{
                            Ok(r)=>{
                                self.clear_catalog();self.discovery_reviewed=None;self.discovery_confirmed=false;
                                self.tree_reviewed=None;self.tree_confirmed=false;self.tree_plan.clear();self.tree_plan_sha.clear();self.clear_tree_output();
                                self.reviewed=None;self.confirmed=false;self.manifest.clear();self.sha.clear();
                                self.builder.catalog=path;self.discovery_result=Some(r);self.catalog_reopened=true;
                                self.status="Catalogo storico riaperto offline: scope e digest verificati; freschezza non verificata, nessun mount autorizzato.".into();
                            },
                            Err(e)=>self.status=e,
                        }
                    }else{self.status="Riapertura catalogo annullata.".into();}
                    finished=true;break;
                },
                Ok(Event::TreeReviewed(result))=>{
                    self.tree_reviewed=None;self.tree_confirmed=false;
                    match result{
                        Ok(r) if unlocked=>{self.tree_reviewed=Some(r);self.status="Piano albero verificato; conferma esplicita richiesta.".into();},
                        Ok(_)=>{},Err(e)=>self.status=e,
                    }
                    finished=true;break;
                },
                Ok(Event::TreeFinished(result))=>{
                    self.tree_reviewed=None;self.tree_confirmed=false;self.clear_tree_output();
                    match result{
                        Ok(r) if unlocked&&!self.stop_requested=>{self.tree_output=Some(r);self.status="Manifest albero pronto per esportazione privata. Nessun mount autorizzato.".into();},
                        Ok(_)=>self.status="Preparazione albero annullata.".into(),Err(e)=>self.status=e,
                    }
                    finished=true;break;
                },
                Ok(Event::Provisioned(index,result))=>{
                    if unlocked&&!self.stop_requested{
                        match result{
                            Ok(Some(sha))=>{
                                if let Some(e)=self.builder.selected.get_mut(&index){e.profile_sha=sha;}
                                self.status="Profilo RAM privato creato e verificato; SHA-256 inserito.".into();
                            },
                            Ok(None)=>self.status="Cache RAM privata creata e verificata.".into(),
                            Err(e)=>self.status=e,
                        }
                    }else{self.status="Operazione locale conclusa dopo annullamento o blocco: verificare eventuali file/directory già creati.".into();}
                    finished=true;break;
                },
                Ok(Event::CacheInspected(result))=>{
                    self.cache_usage=None;
                    if unlocked&&!self.stop_requested{
                        match result{Ok(usage)=>{self.cache_usage=Some(usage);self.status="Snapshot locale della cache (sola lettura).".into();},Err(e)=>self.status=e}
                    }else{self.status="Ispezione cache annullata.".into();}
                    finished=true;break;
                },
                Ok(Event::MountpointChecked(result))=>{
                    self.status=if unlocked&&!self.stop_requested{result.map(|_|"Mountpoint privato, vuoto e non montato verificato; nessun mount avviato.".into()).unwrap_or_else(|e|e)}
                        else{"Operazione mountpoint annullata: verificare eventuale directory creata.".into()};
                    finished=true;break;
                },
                Ok(Event::Mounted)=>{self.telemetry=None;self.status="Mount locale attivo in sola lettura".into();},
                Ok(Event::Telemetry(t))=>{if unlocked&&!self.stop_requested{self.telemetry=Some((t,Instant::now()));}},
                Ok(Event::Stopping)=>self.status="Smontaggio in corso…".into(),
                Ok(Event::Finished(result))=>{self.status=result.unwrap_or_else(|e|e);finished=true;break;},
                Err(mpsc::TryRecvError::Empty)=>break,
                Err(mpsc::TryRecvError::Disconnected)=>{self.status="Coordinatore non raggiungibile: verificare il mount locale".into();finished=true;break;}
            }}
            if finished{self.rx=None;self.stop=None;self.discovery_running=false;self.tree_running=false;self.local_running=false;self.telemetry=None;self.started=None;self.stop_requested=false;self.confirmed=false;if !reviewed{self.reviewed=None;}}
        }
        if !unlocked{self.reviewed=None;self.confirmed=false;self.discovery_reviewed=None;self.discovery_confirmed=false;self.clear_catalog();self.discovery_path.clear();self.discovery_sha.clear();
            self.tree_reviewed=None;self.tree_confirmed=false;self.tree_plan.clear();self.tree_plan_sha.clear();self.clear_tree_output();self.cache_inspect_path.clear();self.cache_usage=None;self.telemetry=None;}
        if self.running(){
            if !unlocked{self.stop();}
            if ctx.input(|i|i.viewport().close_requested()){self.closing=true;self.stop();}
            if self.closing{ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);}
        }else if self.closing{self.closing=false;ctx.send_viewport_cmd(egui::ViewportCommand::Close);}
        if self.rx.is_some(){ctx.request_repaint_after(Duration::from_millis(100));}
    }
    pub fn ui(&mut self,ui:&mut egui::Ui,unlocked:bool,busy:bool){
        ui.label("Mount locale Linux in sola lettura. Usa il pacchetto nativo, manifest privato con SHA-256 indipendente e moduli firmati. Nessun accesso web o scheduler.");
        let enabled=self.rx.is_none()&&!busy&&unlocked;
        if !unlocked{ui.label("Sbloccare il vault prima di avviare un mount.");}
        let mut changed=false;
        ui.add_enabled_ui(enabled,|ui|{
            changed|=ui.checkbox(&mut self.tree,"Albero di file (lazy-tree)").changed();
            ui.label("Manifest assoluto (JSON privato):");changed|=ui.text_edit_singleline(&mut self.manifest).changed();
            ui.label("SHA-256 del manifest:");changed|=ui.text_edit_singleline(&mut self.sha).changed();
            if changed{self.reviewed=None;self.confirmed=false;}
            if ui.button("Verifica manifest e pacchetto").clicked(){
                self.reviewed=None;self.confirmed=false;
                let (tx,rx)=mpsc::channel();let path=self.manifest.clone();let sha=self.sha.clone();let tree=self.tree;
                self.rx=Some(rx);self.status="Verifica in corso…".into();
                thread::spawn(move||{let _=tx.send(Event::Reviewed(review(&path,&sha,tree)));});
            }
            if let Some(r)=self.reviewed.clone(){
                ui.label(format!("Destinazione: {} · {} file · massimo {} s",r.target,r.files,r.seconds));
                ui.monospace(&r.sha);
                ui.checkbox(&mut self.confirmed,"Autorizzo esclusivamente questo mount locale in sola lettura");
                if ui.add_enabled(self.confirmed&&self.rx.is_none(),egui::Button::new("Avvia mount")).clicked(){
                    let (tx,rx)=mpsc::channel();let (stop,signal)=mpsc::channel();
                    self.rx=Some(rx);self.stop=Some(stop);self.started=Some(Instant::now());
                    self.status="Avvio del coordinatore locale…".into();self.confirmed=false;self.telemetry=None;
                    thread::spawn(move||{let result=launch(r,signal,&tx);let _=tx.send(Event::Finished(result));});
                }
            }
        });
        ui.separator();
        ui.label("Discovery cloud firmata (solo metadata, anteprima locale)");
        ui.add_enabled_ui(self.rx.is_none()&&!busy&&unlocked,|ui|{
            ui.label("Manifest discovery assoluto (JSON privato):");
            let changed=ui.text_edit_singleline(&mut self.discovery_path).on_hover_text("Manifest discovery assoluto e privato").changed();
            ui.label("SHA-256 del manifest discovery:");
            let changed=ui.text_edit_singleline(&mut self.discovery_sha).on_hover_text("SHA-256 indipendente del manifest discovery").changed()||changed;
            if changed{self.discovery_reviewed=None;self.discovery_confirmed=false;self.clear_catalog();}
            if ui.button("Verifica piano discovery").clicked()&&self.rx.is_none(){
                self.discovery_reviewed=None;self.discovery_confirmed=false;self.clear_catalog();
                let (tx,rx)=mpsc::channel();let path=self.discovery_path.clone();let sha=self.discovery_sha.clone();
                self.rx=Some(rx);self.status="Verifica piano discovery…".into();
                thread::spawn(move||{let _=tx.send(Event::DiscoveryReviewed(discovery_review(&path,&sha)));});
            }
            if let Some(r)=self.discovery_reviewed.clone(){
                ui.label(format!("Provider: {} · {} cartelle preautorizzate · massimo {} s",r.provider,r.folders.len(),r.seconds));
                if let Some(principal)=r.principal.as_str(){ui.label(format!("Account: {principal}"));}
                if let Some(drive)=r.drive.as_str(){ui.label(format!("Drive: {drive}"));}
                ui.monospace(&r.sha);
                ui.checkbox(&mut self.discovery_confirmed,"Autorizzo esclusivamente questa lettura di metadata");
                if ui.add_enabled(self.discovery_confirmed&&self.rx.is_none(),egui::Button::new("Avvia discovery")).clicked(){
                    let (tx,rx)=mpsc::channel();let (stop,signal)=mpsc::channel();
                    self.rx=Some(rx);self.stop=Some(stop);self.discovery_running=true;self.started=Some(Instant::now());
                    self.discovery_confirmed=false;self.status="Discovery firmata in corso…".into();
                    thread::spawn(move||{let result=launch_discovery(r,signal);let _=tx.send(Event::DiscoveryFinished(result));});
                }
            }
            ui.separator();ui.label("Riapri catalogo storico esportato (offline)");
            ui.small("Richiede il piano discovery originale con digest esatto e il digest del catalogo registrato indipendentemente. Nessuna verifica della freschezza remota; non riapre un mount.");
            ui.label("Percorso assoluto catalogo JSON privato:");
            let mut changed=ui.text_edit_singleline(&mut self.reopen_path).changed();
            ui.label("SHA-256 esatto del catalogo salvato:");
            changed|=ui.text_edit_singleline(&mut self.reopen_sha).changed();
            if changed{self.reopen_confirmed=false;}
            ui.checkbox(&mut self.reopen_confirmed,"Confermo sostituzione del catalogo e delle selezioni; accetto metadati storici non aggiornati");
            if ui.add_enabled(self.reopen_confirmed&&self.rx.is_none()&&plan_path(&self.reopen_path)&&digest(&self.reopen_sha)&&
                safe_path(&self.discovery_path)&&digest(&self.discovery_sha),egui::Button::new("Riapri catalogo offline")).clicked(){
                self.reopen_confirmed=false;self.discovery_confirmed=false;
                let plan=self.discovery_path.clone();let plan_sha=self.discovery_sha.clone();
                let path=self.reopen_path.clone();let sha=self.reopen_sha.clone();
                let (tx,rx)=mpsc::channel();let (stop,signal)=mpsc::channel();
                self.rx=Some(rx);self.stop=Some(stop);self.local_running=true;self.started=Some(Instant::now());
                self.status="Verifica catalogo storico in corso…".into();
                thread::spawn(move||{let result=cancellation(&signal).and_then(|_|reopen_catalog(&plan,&plan_sha,&path,&sha));
                    let _=tx.send(Event::CatalogReopened(path,result));});
            }
        });
        if let Some(r)=&self.discovery_result{
            ui.label(format!("{} cartelle · {} elementi · {} esclusi",r.folders,r.items,r.excluded));
            if self.catalog_reopened{ui.small("Snapshot storico: identità e digest locale verificati, freschezza non verificata. La navigazione non esegue richieste remote.");}
            else{ui.small("Catalogo locale dei metadata già verificati. La navigazione non esegue richieste remote.");}
            let previous=self.catalog_folder;
            egui::ComboBox::from_id_salt("cloud-catalog-folder").selected_text(
                self.catalog_folder.map(|i|format!("Cartella {}: {}",i+1,r.folder_ids[i])).unwrap_or_else(||"Tutte le cartelle".into())
            ).show_ui(ui,|ui|{
                ui.selectable_value(&mut self.catalog_folder,None,"Tutte le cartelle");
                for (i,id) in r.folder_ids.iter().enumerate(){ui.selectable_value(&mut self.catalog_folder,Some(i),format!("{}: {id}",i+1));}
            });
            ui.horizontal(|ui|{
                ui.label("Filtra nome o ID:");
                if ui.text_edit_singleline(&mut self.catalog_query).changed(){self.catalog_page=0;}
            });
            if previous!=self.catalog_folder{self.catalog_page=0;}
            let query=self.catalog_query.to_lowercase();
            let matches:Vec<_>=r.rows.iter().enumerate().filter(|(_,row)|self.catalog_folder.is_none_or(|i|row.folder==i)&&
                (query.is_empty()||row.name.to_lowercase().contains(&query)||row.id.to_lowercase().contains(&query))).collect();
            let pages=matches.len().div_ceil(100).max(1);
            self.catalog_page=self.catalog_page.min(pages-1);
            ui.horizontal(|ui|{
                if ui.add_enabled(self.catalog_page>0,egui::Button::new("Precedente")).clicked(){self.catalog_page-=1;}
                ui.label(format!("{} risultati · pagina {}/{}",matches.len(),self.catalog_page+1,pages));
                if ui.add_enabled(self.catalog_page+1<pages,egui::Button::new("Successiva")).clicked(){self.catalog_page+=1;}
            });
            egui::ScrollArea::vertical().id_salt("cloud-discovery-preview").max_height(220.0).show(ui,|ui|{
                for (i,row) in matches.into_iter().skip(self.catalog_page*100).take(100){
                    let mut checked=self.builder.selected.contains_key(&i);
                    ui.horizontal_wrapped(|ui|{
                        if ui.add_enabled(unlocked&&!busy&&self.rx.is_none()&&row.kind=="file"&&row.bytes.is_some_and(|n|n>0)&&
                            (checked||self.builder.selected.len()<32),egui::Checkbox::new(&mut checked,"")).changed(){
                            self.builder.toggle(i,row);
                        }
                        ui.label(format!("[{}] {}: {}",row.folder+1,row.kind,row.name));
                    });
                    ui.small(format!("ID: {} · versione: {} · byte: {}",row.id,row.version.as_deref().unwrap_or("-"),
                        row.bytes.map(|n|n.to_string()).unwrap_or_else(||"-".into())));
                    ui.separator();
                }
            });
            ui.separator();
            ui.label("Esporta catalogo JSON privato (metadata in chiaro; nessuna credenziale o contenuto).");
            ui.monospace(&r.sha);
            ui.add_enabled_ui(unlocked&&!busy&&self.rx.is_none(),|ui|{
                ui.label("Nuovo percorso assoluto .json in una directory privata (0700):");
                if ui.text_edit_singleline(&mut self.catalog_destination).changed(){self.catalog_confirmed=false;}
                ui.checkbox(&mut self.catalog_confirmed,"Confermo il salvataggio locale dei metadata in chiaro, senza sovrascrittura");
                if ui.add_enabled(self.catalog_confirmed&&safe_path(&self.catalog_destination),egui::Button::new("Esporta catalogo esatto")).clicked(){
                    self.catalog_confirmed=false;
                    self.status=match export_catalog(&self.catalog_destination,&r.raw,&r.sha){
                        Ok(())=>{self.builder.catalog=self.catalog_destination.clone();self.builder.invalidate();format!("Catalogo esportato e verificato. SHA-256: {}",r.sha)},
                        Err(e)=>e,
                    };
                }
            });
            ui.separator();ui.label("Importa selezione dalla dashboard web (solo metadati)");
            ui.add_enabled_ui(unlocked&&!busy&&self.rx.is_none(),|ui|{
                ui.small("La selezione deve riferirsi al catalogo corrente. Copiare il JSON in un file privato (0600), verificare il digest e confermare la sostituzione delle selezioni e dei relativi parametri.");
                ui.label("Percorso assoluto JSON selezione:");
                let mut changed=ui.text_edit_singleline(&mut self.selection_path).changed();
                ui.label("SHA-256 esatto del JSON selezione:");
                changed|=ui.text_edit_singleline(&mut self.selection_sha).changed();
                if changed{self.selection_confirmed=false;}
                ui.checkbox(&mut self.selection_confirmed,"Confermo sostituzione della selezione, senza autorizzazione al mount");
                if ui.add_enabled(self.selection_confirmed&&plan_path(&self.selection_path)&&digest(&self.selection_sha),
                    egui::Button::new("Importa selezione verificata")).clicked(){
                    self.selection_confirmed=false;
                    match import_selection(&self.selection_path,&self.selection_sha,r){
                        Ok(indices)=>{
                            self.builder.selected.clear();self.builder.invalidate();
                            for i in indices{self.builder.toggle(i,&r.rows[i]);}
                            self.status=format!("{} file selezionati; profili, reference e autorizzazioni devono essere predisposti separatamente.",self.builder.selected.len());
                        },
                        Err(e)=>self.status=e,
                    }
                }
            });
            let built=ui.add_enabled_ui(unlocked&&!busy&&self.rx.is_none(),|ui|self.builder.ui(ui,r,&mut self.status)).inner;
            match built{
                Some(BuilderAction::Exported(path,sha))=>{
                    self.tree_pin=true;self.tree_plan=path;self.tree_plan_sha=sha;self.tree_reviewed=None;
                    self.tree_confirmed=false;self.clear_tree_output();
                },
                Some(BuilderAction::Mountpoint(create)) if self.rx.is_none()&&unlocked&&!busy=>{
                    let snapshot=self.builder.clone();
                    let (tx,rx)=mpsc::channel();let (stop,signal)=mpsc::channel();
                    self.rx=Some(rx);self.stop=Some(stop);self.local_running=true;self.started=Some(Instant::now());
                    self.status="Verifica/predisposizione mountpoint in corso…".into();
                    thread::spawn(move||{let result=provision_mountpoint(&snapshot,create,&signal);
                        let _=tx.send(Event::MountpointChecked(result));});
                },
                Some(BuilderAction::Provision(index,action)) if self.rx.is_none()&&unlocked&&!busy=>{
                    let snapshot=self.builder.clone();let catalog=r.clone();
                    let (tx,rx)=mpsc::channel();let (stop,signal)=mpsc::channel();
                    self.rx=Some(rx);self.stop=Some(stop);self.local_running=true;self.started=Some(Instant::now());
                    self.cache_usage=None;self.status="Predisposizione locale in corso…".into();
                    thread::spawn(move||{let result=provision_entry(&snapshot,&catalog,index,action,&signal);
                        let _=tx.send(Event::Provisioned(index,result));});
                },
                _=>{},
            }
        }
        ui.separator();
        ui.label("Preparazione albero da catalogo (locale, nessun mount)");
        ui.add_enabled_ui(unlocked&&!busy&&self.rx.is_none(),|ui|{
            let mut changed=ui.checkbox(&mut self.tree_pin,"Calcola segmenti da reference indipendenti (pin-tree)").changed();
            ui.small("Disattivato: prepare-tree verifica un albero con segmenti già vincolati. Attivato: reference private e digest completi indipendenti, senza swap.");
            ui.label("Piano albero JSON privato assoluto:");
            changed|=ui.text_edit_singleline(&mut self.tree_plan).changed();
            ui.label("SHA-256 indipendente del piano:");
            changed|=ui.text_edit_singleline(&mut self.tree_plan_sha).changed();
            if changed{self.tree_reviewed=None;self.tree_confirmed=false;self.clear_tree_output();}
            if ui.button("Verifica piano albero").clicked(){
                self.tree_reviewed=None;self.tree_confirmed=false;self.clear_tree_output();
                let (tx,rx)=mpsc::channel();let p=self.tree_plan.clone();let sha=self.tree_plan_sha.clone();let pin=self.tree_pin;
                self.rx=Some(rx);self.status="Verifica piano albero…".into();
                thread::spawn(move||{let _=tx.send(Event::TreeReviewed(tree_review(&p,&sha,pin)));});
            }
            if let Some(r)=self.tree_reviewed.clone(){
                ui.label(format!("{} · {} file · destinazione {} · massimo {} s",r.command.verb(),r.count,r.target,r.seconds));
                ui.label(format!("Catalogo: {}",r.catalog.display()));ui.monospace(&r.catalog_sha);ui.monospace(&r.sha);
                if let Some(n)=r.segment_bytes{ui.label(format!("Segmenti fino a {n} byte; i digest completi devono provenire da reference indipendenti."));}
                ui.checkbox(&mut self.tree_confirmed,"Confermo solo la preparazione locale e l'origine indipendente dei digest");
                if ui.add_enabled(self.tree_confirmed&&self.rx.is_none(),egui::Button::new("Prepara manifest albero")).clicked(){
                    let (tx,rx)=mpsc::channel();let (stop,signal)=mpsc::channel();
                    self.rx=Some(rx);self.stop=Some(stop);self.tree_running=true;self.started=Some(Instant::now());
                    self.tree_confirmed=false;self.status="Preparazione albero in corso…".into();
                    thread::spawn(move||{let result=launch_tree(r,signal);let _=tx.send(Event::TreeFinished(result));});
                }
            }
        });
        if let Some(r)=&self.tree_output{
            ui.label(format!("Manifest: {} file · destinazione {}",r.count,r.target));ui.monospace(&r.sha);
            ui.add_enabled_ui(unlocked&&!busy&&self.rx.is_none(),|ui|{
                ui.label("Nuovo percorso assoluto .json privato:");
                if ui.text_edit_singleline(&mut self.tree_destination).changed(){self.tree_export_confirmed=false;self.tree_saved=None;}
                ui.checkbox(&mut self.tree_export_confirmed,"Confermo esportazione privata senza sovrascrittura");
                if ui.add_enabled(self.tree_export_confirmed&&safe_path(&self.tree_destination),egui::Button::new("Esporta manifest albero")).clicked(){
                    self.tree_export_confirmed=false;self.tree_saved=None;
                    self.status=match export_catalog(&self.tree_destination,&r.raw,&r.sha){
                        Ok(())=>{self.tree_saved=Some((self.tree_destination.clone(),r.sha.clone()));"Manifest esportato e verificato.".into()},
                        Err(e)=>e,
                    };
                }
                if let Some((path,sha))=self.tree_saved.clone(){
                    if ui.button("Usa manifest nel pannello mount (senza avviare)").clicked(){
                        self.tree=true;self.manifest=path;self.sha=sha;self.reviewed=None;self.confirmed=false;
                        self.status="Manifest inserito: verificare nuovamente e autorizzare il mount separatamente.".into();
                    }
                }
            });
        }
        ui.separator();
        ui.label("Ispezione cache RAM residua (sola lettura)");
        ui.add_enabled_ui(unlocked&&!busy&&self.rx.is_none(),|ui|{
            ui.label("Directory cache assoluta privata:");
            if ui.text_edit_singleline(&mut self.cache_inspect_path).changed(){self.cache_usage=None;}
            if ui.add_enabled(plan_path(&self.cache_inspect_path),egui::Button::new("Misura occupazione cache")).clicked(){
                self.cache_usage=None;
                let path=self.cache_inspect_path.clone();
                let (tx,rx)=mpsc::channel();let (stop,signal)=mpsc::channel();
                self.rx=Some(rx);self.stop=Some(stop);self.local_running=true;self.started=Some(Instant::now());
                self.status="Ispezione cache in corso…".into();
                thread::spawn(move||{let result=cancellation(&signal).and_then(|_|inspect_cache(&path,cache_proof));
                    let _=tx.send(Event::CacheInspected(result));});
            }
        });
        if let Some(u)=&self.cache_usage{
            ui.label(format!("{} file · {} byte logici · {} byte allocati (st_blocks)",u.files,u.bytes,u.allocated));
            ui.small("Snapshot non live; non include overhead del filesystem e non certifica i contenuti. Nessuna cancellazione.");
        }
        if let Some((t,at))=&self.telemetry{
            ui.separator();ui.label("Telemetria sessione mount (ultimo campione del coordinatore)");
            ui.add(egui::ProgressBar::new(t.used as f32/t.cap as f32).text(format!("{} / {} byte cache",t.used,t.cap)));
            ui.label(format!("{} / {} segmenti · letture {} · hit {} · miss {} · eviction {}",t.files,t.file_cap,t.requests,t.hits,t.misses,t.evictions));
            ui.small(format!("Campione di {} s fa; aggiornato dopo letture riuscite, non durante attese o errori. Byte logici della cache, non RAM totale.",at.elapsed().as_secs()));
        }
        if self.running(){
            if ui.add_enabled(!self.stop_requested,egui::Button::new(if self.local_running{"Annulla operazione locale"}else if self.tree_running{"Annulla preparazione"}else if self.discovery_running{"Annulla discovery"}else{"Smonta"})).clicked(){self.stop();}
            if let Some(start)=self.started{ui.label(format!("Tempo trascorso: {} s",start.elapsed().as_secs()));}
        }
        if !self.status.is_empty(){ui.label(&self.status);}
        ui.small("La cache RAM può rimanere dopo lo smontaggio: ispezionarla prima di un nuovo mount. Nessuna certificazione dell'intero oggetto.");
    }
}
impl Drop for Panel{fn drop(&mut self){self.stop();}}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn review_state_retained_only_while_unlocked_and_stop_is_idempotent(){
        let ctx=egui::Context::default();
        let mut panel=Panel::default();
        let (tx,rx)=mpsc::channel();
        panel.rx=Some(rx);
        let review=Review{manifest:"/private/plan".into(),sha:"a".repeat(64),tree:false,
            target:"/private/mount".into(),files:1,seconds:60};
        tx.send(Event::Reviewed(Ok(review.clone()))).unwrap();
        panel.tick(&ctx,true);
        assert_eq!(panel.reviewed,Some(review));
        assert!(panel.rx.is_none());
        panel.confirmed=true;panel.tick(&ctx,false);
        assert!(panel.reviewed.is_none()&&!panel.confirmed);
        let (tx,rx)=mpsc::channel();panel.stop=Some(tx);
        panel.stop();panel.stop();assert!(rx.try_recv().is_ok());assert!(rx.try_recv().is_err());
    }
    #[test]fn supervisor_requests_sigterm_and_reaps_only_its_own_child(){
        let child=Command::new("/usr/bin/sleep").arg("30").spawn().unwrap();
        let mut lease=ChildLease(child);
        send_stop(&mut lease.0).unwrap();
        let deadline=Instant::now()+Duration::from_secs(3);
        loop{
            if let Some(status)=lease.0.try_wait().unwrap(){
                use std::os::unix::process::ExitStatusExt;
                assert_eq!(status.signal(),Some(libc::SIGTERM));break;
            }
            assert!(Instant::now()<deadline,"owned child failed graceful termination");
            thread::sleep(Duration::from_millis(10));
        }
    }
    #[test]fn ram_profile_is_bound_to_exact_config_and_cache(){
        let cat=serde_json::json!({"provider":"box","principal_id":"12","drive_id":null});
        let mut cfg=serde_json::json!({"provider":"box","principal_id":"12","drive_id":null,"parent_id":"34","token_file":"/private/token"});
        let mut e=BuilderEntry{profile:"/private/profile.json".into(),config:"/private/config.json".into(),
            config_sha:"a".repeat(64),cache:"/ram/one".into(),cache_mib:64,cache_files:128,..Default::default()};
        let p=profile_value(&e,&cat,&cfg,"34",8*1024*1024).unwrap();
        assert_eq!(p["access"],"ram-read");assert_eq!(p["config_sha256"],e.config_sha);
        assert_eq!(p["max_cache_bytes"],64*1024*1024);
        cfg["parent_id"]="other".into();assert!(profile_value(&e,&cat,&cfg,"34",1).is_err());
        cfg["parent_id"]="34".into();cfg["token_file"]="/ram/one/token".into();
        assert!(profile_value(&e,&cat,&cfg,"34",1).is_err());
        cfg["token_file"]="/private/token".into();e.cache_mib=1;
        assert!(profile_value(&e,&cat,&cfg,"34",8*1024*1024).is_err());
    }
    #[test]fn mountpoint_create_only_and_no_existing_mount(){
        use std::os::unix::fs::PermissionsExt;
        let d=tempfile::tempdir().unwrap();let root=d.path().canonicalize().unwrap();
        fs::set_permissions(&root,fs::Permissions::from_mode(0o700)).unwrap();
        let p=root.join("mount");
        let fake=format!("10 1 0:1 / {} rw - tmpfs tmpfs rw\n",p.display());
        assert!(mountinfo_clear(&fake,&p).is_err());
        let child=format!("10 1 0:1 / {}/child rw - tmpfs tmpfs rw\n",p.display());
        assert!(mountinfo_clear(&child,&p).is_err());
        assert!(mountinfo_clear("10 1 0:1 / /other rw - tmpfs tmpfs rw\n",&p).is_ok());
        assert!(prepare_mountpoint(p.to_str().unwrap(),true,|_|Err("mounted".into()),||Ok(())).is_err());
        assert!(!p.exists());
        assert!(prepare_mountpoint(p.to_str().unwrap(),true,|_|Ok(()),||Ok(())).is_ok());
        assert_eq!(fs::metadata(&p).unwrap().mode()&0o777,0o700);
        assert!(prepare_mountpoint(p.to_str().unwrap(),true,|_|Ok(()),||Ok(())).is_err());
        assert!(prepare_mountpoint(p.to_str().unwrap(),false,|_|Ok(()),||Ok(())).is_ok());
        fs::write(p.join("keep"),b"data").unwrap();
        assert!(prepare_mountpoint(p.to_str().unwrap(),false,|_|Ok(()),||Ok(())).is_err());
        assert!(p.join("keep").exists());
    }
    #[test]fn telemetry_rejects_wrong_scope_and_impossible_counts(){
        let mut v=serde_json::json!({"operation":"cloud-lazy-view-progress-v1","objects":1,"requests":2,
            "cache_hits":1,"cache_misses":2,"cache_evictions":0,"cache_bytes":7,"cache_budget_bytes":8,
            "cache_files":1,"cache_budget_files":2,"remote_modified":false,"whole_object_verified":false});
        let t=mount_telemetry(&v,1,None).unwrap();
        assert!(mount_telemetry(&v,2,None).is_none());
        v["requests"]=1.into();assert!(mount_telemetry(&v,1,Some(t)).is_none());
        v["requests"]=3.into();v["cache_bytes"]=9.into();assert!(mount_telemetry(&v,1,Some(t)).is_none());
        v["cache_bytes"]=3.into();assert!(mount_telemetry(&v,1,Some(t)).is_some());
    }
    #[test]fn cache_inspection_counts_only_valid_segment_metadata(){
        use std::os::unix::fs::PermissionsExt;
        let temp=tempfile::tempdir().unwrap();let root=temp.path().canonicalize().unwrap();
        fs::set_permissions(&root,fs::Permissions::from_mode(0o700)).unwrap();
        let path=root.join("cache");create_cache(path.to_str().unwrap(),|_|Ok(())).unwrap();
        let f=path.join("segment-0000");fs::write(&f,b"1234567").unwrap();
        fs::set_permissions(&f,fs::Permissions::from_mode(0o400)).unwrap();
        let u=inspect_cache(path.to_str().unwrap(),|_|Ok(())).unwrap();
        assert_eq!((u.files,u.bytes),(1,7));
        let held=private_directory(&path).unwrap();
        assert_eq!(unsafe{libc::flock(held.as_raw_fd(),libc::LOCK_EX|libc::LOCK_NB)},0);
        assert!(inspect_cache(path.to_str().unwrap(),|_|Ok(())).is_err());drop(held);
        let link=path.join("segment-0001");std::os::unix::fs::symlink(&f,&link).unwrap();
        assert!(inspect_cache(path.to_str().unwrap(),|_|Ok(())).is_err());
        assert!(f.exists()&&link.symlink_metadata().is_ok());
        let fresh=root.join("cancelled");let (tx,rx)=mpsc::channel();tx.send(()).unwrap();
        assert!(create_cache_checked(fresh.to_str().unwrap(),|_|Ok(()),||cancellation(&rx)).is_err());
        assert!(!fresh.exists());
    }
    #[test]fn locking_discards_late_provision_result(){
        let ctx=egui::Context::default();let mut p=Panel::default();
        let (tx,rx)=mpsc::channel();let (stop,signal)=mpsc::channel();
        p.rx=Some(rx);p.stop=Some(stop);p.local_running=true;
        p.builder.selected.insert(0,BuilderEntry::default());
        p.tick(&ctx,false);assert!(signal.try_recv().is_ok());assert!(p.builder.selected.is_empty());
        tx.send(Event::Provisioned(0,Ok(Some("a".repeat(64))))).unwrap();
        p.tick(&ctx,true);assert!(p.builder.selected.is_empty()&&!p.running());
    }
    #[test]fn cache_creation_is_private_create_only_and_proof_gated(){
        use std::os::unix::fs::PermissionsExt;
        let temp=tempfile::tempdir().unwrap();let root=temp.path().canonicalize().unwrap();
        fs::set_permissions(&root,fs::Permissions::from_mode(0o700)).unwrap();
        let path=root.join("cache");
        assert!(create_cache(path.to_str().unwrap(),|_|Err("no RAM proof".into())).is_err());
        assert!(!path.exists());
        assert!(create_cache(path.to_str().unwrap(),|_|Ok(())).is_ok());
        assert_eq!(fs::metadata(&path).unwrap().mode()&0o777,0o700);
        assert!(create_cache(path.to_str().unwrap(),|_|Ok(())).is_err());
        fs::write(path.join("existing"),b"do not delete").unwrap();
        assert!(verify_empty_cache(&path,|_|Ok(())).is_err());
        assert_eq!(fs::read(path.join("existing")).unwrap(),b"do not delete");
        let link=root.join("link");std::os::unix::fs::symlink(&path,&link).unwrap();
        assert!(create_cache(link.to_str().unwrap(),|_|Ok(())).is_err());
    }
    #[test]fn reopened_catalog_is_bound_to_original_review_and_exact_bytes(){
        let review=DiscoveryReview{manifest:"/private/discovery.json".into(),sha:"a".repeat(64),provider:"box".into(),
            principal:"12".into(),drive:serde_json::Value::Null,module:"b".repeat(64),folders:vec!["34".into()],seconds:60};
        let mut v=serde_json::json!({"schema":1,"operation":"cloud-discovery-v1","provider":"box","principal_id":"12",
            "drive_id":null,"module_sha256":"b".repeat(64),"content_hashes_verified":false,"remote_modified":false,
            "mount_authorized":false,"folders":[{"id":"34","snapshot_sha256":"c".repeat(64),"excluded_unsupported":0,
                "items":[{"kind":"file","id":"56","version":"v1","name":"report","bytes":7}]}]});
        let mut raw=serde_json::to_vec(&v).unwrap();raw.push(b'\n');
        let sha=catalog_sha(&raw);
        let r=reopen_catalog_value(&review,&raw,&sha).unwrap();
        assert_eq!(r.sha,sha);assert_eq!(r.raw.as_slice(),raw.as_slice());
        assert_eq!(r.rows[0].id,"56");
        raw.pop();assert!(reopen_catalog_value(&review,&raw,&sha).is_err());
        v["principal_id"]="other".into();let raw=serde_json::to_vec(&v).unwrap();
        assert!(reopen_catalog_value(&review,&raw,&catalog_sha(&raw)).is_err());
        v["principal_id"]="12".into();v["mount_authorized"]=true.into();
        let raw=serde_json::to_vec(&v).unwrap();
        assert!(reopen_catalog_value(&review,&raw,&catalog_sha(&raw)).is_err());
    }
    #[test]fn reopening_after_vault_lock_cannot_restore_catalog(){
        let ctx=egui::Context::default();let mut p=Panel::default();
        let (tx,rx)=mpsc::channel();let (stop,signal)=mpsc::channel();
        p.rx=Some(rx);p.stop=Some(stop);p.local_running=true;
        p.tick(&ctx,false);assert!(signal.try_recv().is_ok());
        let r=DiscoverySummary{folders:0,items:0,excluded:0,rows:vec![],folder_ids:vec![],raw:Zeroizing::new(vec![]),sha:"a".repeat(64)};
        tx.send(Event::CatalogReopened("/private/catalog.json".into(),Ok(r))).unwrap();
        p.tick(&ctx,true);assert!(p.discovery_result.is_none()&&!p.catalog_reopened&&!p.running());
    }
    #[test]fn web_selection_matches_current_catalog_and_never_grants_mount(){
        let r=DiscoverySummary{folders:1,items:1,excluded:0,folder_ids:vec!["parent".into()],
            rows:vec![CatalogRow{folder:0,kind:"file".into(),name:"file".into(),id:"object".into(),version:Some("v1".into()),bytes:Some(7)}],
            raw:Zeroizing::new(vec![]),sha:"a".repeat(64)};
        let mut v=serde_json::json!({"schema":1,"operation":"cloud-catalog-selection-v1","catalog_sha256":r.sha,
            "mount_authorized":false,"items":[{"parent_id":"parent","id":"object","version":"v1","bytes":7}]});
        assert_eq!(selection_indices(&v,&r).unwrap(),vec![0]);
        v["items"][0]["bytes"]=8.into();assert!(selection_indices(&v,&r).is_err());
        v["items"][0]["bytes"]=7.into();v["items"][0]["path"]="/private".into();assert!(selection_indices(&v,&r).is_err());
        v["items"][0].as_object_mut().unwrap().remove("path");
        v["mount_authorized"]=true.into();assert!(selection_indices(&v,&r).is_err());
        v["mount_authorized"]=false.into();v["catalog_sha256"]="b".repeat(64).into();assert!(selection_indices(&v,&r).is_err());
        v["catalog_sha256"]=r.sha.clone().into();
        let item=v["items"][0].clone();v["items"].as_array_mut().unwrap().push(item);
        assert!(selection_indices(&v,&r).is_err());
    }
    #[test]fn guided_plan_preserves_catalog_identity_and_rejects_aliases(){
        let b=Bundle{bin:"/usr/bin".into(),pins:BTreeMap::from([(NAMES[1].into(),"f".repeat(64))])};
        let raw=Zeroizing::new(serde_json::to_vec(&serde_json::json!({"schema":1,"operation":"cloud-discovery-v1",
            "provider":"box","principal_id":"acct","drive_id":null,"module_sha256":"a".repeat(64),
            "mount_authorized":false,"remote_modified":false,"content_hashes_verified":false})).unwrap());
        let sha=catalog_sha(&raw);
        let row=|id:&str|CatalogRow{folder:0,kind:"file".into(),name:"report".into(),id:id.into(),version:Some("v1".into()),bytes:Some(7)};
        let r=DiscoverySummary{folders:1,items:2,excluded:0,rows:vec![row("one"),row("two")],folder_ids:vec!["parent".into()],raw,sha};
        let mut p=PlanBuilder{catalog:"/private/catalog.json".into(),module_root:"/private/modules".into(),policy:"/private/policy".into(),
            mount:"/private/mount".into(),..Default::default()};
        let entry=|path:&str,cache:&str,reference:&str|BuilderEntry{path:path.into(),profile:"/private/profile".into(),
            profile_sha:"b".repeat(64),cache:cache.into(),reference:reference.into(),whole_sha:"c".repeat(64),..Default::default()};
        p.selected.insert(0,entry("report","/ram/one","/private/reference"));
        let (v,n)=plan_value(&p,&r,&b).unwrap();assert_eq!(n,1);
        assert_eq!(v["tree"]["files"][0]["scope"]["id"],"one");
        assert_eq!(v["tree"]["files"][0]["scope"]["parent_id"],"parent");
        assert_eq!(v["tree"]["files"][0]["scope"]["object_bytes"],7);
        assert_eq!(v["tree"]["files"][0]["scope"]["segments"],serde_json::json!([]));
        assert_eq!(v["catalog_sha256"],r.sha);
        assert!(tree_review_value(&v,&b,"/private/plan".into(),"d".repeat(64),true).is_ok());
        p.selected.insert(1,entry("report/child","/ram/two","/private/reference2"));
        assert!(plan_value(&p,&r,&b).is_err());
        p.selected.get_mut(&1).unwrap().path="other".into();
        p.selected.get_mut(&1).unwrap().cache="/ram/one/sub".into();
        assert!(plan_value(&p,&r,&b).is_err());
        p.selected.get_mut(&1).unwrap().cache="/ram/two".into();
        assert!(plan_value(&p,&r,&b).is_ok());
        p.selected.get_mut(&1).unwrap().reference="/ram/one/reference".into();
        assert!(plan_value(&p,&r,&b).is_err());
    }
    #[test]fn tree_output_accepts_only_reviewed_tree_and_exact_segment_layout(){
        let tree=serde_json::json!({"schema":1,"files":[{"path":"file","scope":{"object_bytes":3,"segments":[]}}]});
        let r=TreeReview{plan:"/private/p".into(),sha:"a".repeat(64),command:JsonCommand::PinTree,catalog:"/private/c".into(),
            catalog_sha:"b".repeat(64),tree:tree.clone(),seconds:10,segment_bytes:Some(2),target:"/private/mount".into(),count:1};
        let mut v=tree;
        v["files"][0]["scope"]["segments"]=serde_json::json!([
            {"name":"segment-0000","offset":0,"bytes":2,"sha256":"c".repeat(64)},
            {"name":"segment-0001","offset":2,"bytes":1,"sha256":"d".repeat(64)}]);
        let raw=|v:&serde_json::Value|Zeroizing::new(serde_json::to_vec(v).unwrap());
        assert!(tree_output(&r,raw(&v)).is_ok());
        v["files"][0]["scope"]["segments"][1]["offset"]=1.into();
        assert!(tree_output(&r,raw(&v)).is_err());
        v["files"][0]["scope"]["segments"][1]["offset"]=2.into();
        v["files"][0]["path"]="other".into();
        assert!(tree_output(&r,raw(&v)).is_err());
    }
    #[test]fn catalog_export_is_exact_private_and_create_only(){
        use std::os::unix::fs::PermissionsExt;
        let dir=tempfile::tempdir().unwrap();
        fs::set_permissions(dir.path(),fs::Permissions::from_mode(0o700)).unwrap();
        let root=dir.path().canonicalize().unwrap();
        let dest=root.join("catalog.json");
        let raw=b"{\"schema\":1}\n";let sha=catalog_sha(raw);
        assert!(export_catalog(dest.to_str().unwrap(),raw,&sha).is_ok());
        assert_eq!(fs::read(&dest).unwrap(),raw);
        assert_eq!(fs::metadata(&dest).unwrap().mode()&0o777,0o600);
        assert!(export_catalog(dest.to_str().unwrap(),raw,&sha).is_err());
        let link=root.join("link.json");std::os::unix::fs::symlink(&dest,&link).unwrap();
        assert!(export_catalog(link.to_str().unwrap(),raw,&sha).is_err());
        assert_eq!(fs::read(&dest).unwrap(),raw);
        let wrong=root.join("wrong.json");
        assert!(export_catalog(wrong.to_str().unwrap(),raw,&"0".repeat(64)).is_err());
        assert!(!wrong.exists());
        fs::set_permissions(&root,fs::Permissions::from_mode(0o755)).unwrap();
        assert!(export_catalog(wrong.to_str().unwrap(),raw,&sha).is_err());
        assert!(!wrong.exists());
    }
    #[test]fn locking_drops_pending_discovery_preview(){
        let ctx=egui::Context::default();
        let mut panel=Panel::default();
        let (tx,rx)=mpsc::channel();panel.rx=Some(rx);
        panel.discovery_path="/private/plan".into();panel.discovery_sha="a".repeat(64);
        panel.tick(&ctx,false);
        assert!(panel.rx.is_none()&&panel.discovery_reviewed.is_none()&&panel.discovery_result.is_none());
        assert!(panel.discovery_path.is_empty()&&panel.discovery_sha.is_empty());
        assert!(tx.send(Event::DiscoveryReviewed(Err("late".into()))).is_err());
    }
    #[test]fn discovery_preview_and_receipt_are_scope_bound(){
        let b=Bundle{bin:"/usr/bin".into(),pins:BTreeMap::new()};
        let mut plan=serde_json::json!({"schema":1,"provider":"box","principal_id":"acct","drive_id":null,
            "host":"/usr/bin/multi-backup-plugin-host","module_sha256":"a".repeat(64),"timeout_seconds":60,
            "page_timeout_seconds":5,"folders":[{"id":"folder","profile_sha256":"b".repeat(64),"config_sha256":"c".repeat(64)}]});
        let r=discovery_review_value(&plan,&b,"/private/discover".into(),"d".repeat(64)).unwrap();
        let mut receipt=serde_json::json!({"schema":1,"operation":"cloud-discovery-v1","provider":"box","principal_id":"acct",
            "drive_id":null,"module_sha256":"a".repeat(64),"content_hashes_verified":false,"remote_modified":false,
            "mount_authorized":false,"folders":[{"id":"folder","snapshot_sha256":"e".repeat(64),"excluded_unsupported":1,
            "items":[{"kind":"file","name":"report","id":"object","version":"v1","bytes":7}]}]});
        let summary=discovery_receipt(&r,&serde_json::to_vec(&receipt).unwrap()).unwrap();
        assert_eq!((summary.folders,summary.items,summary.excluded),(1,1,1));
        assert_eq!(summary.rows[0].id,"object");
        assert_eq!(summary.sha,catalog_sha(&summary.raw));
        receipt["mount_authorized"]=true.into();
        assert!(discovery_receipt(&r,&serde_json::to_vec(&receipt).unwrap()).is_err());
        receipt["mount_authorized"]=false.into();receipt["folders"][0]["id"]="other".into();
        assert!(discovery_receipt(&r,&serde_json::to_vec(&receipt).unwrap()).is_err());
        plan["host"]="/tmp/host".into();
        assert!(discovery_review_value(&plan,&b,"/private/discover".into(),"d".repeat(64)).is_err());
    }
    #[test]fn preview_binds_packaged_frontend_host_and_duration(){
        let bundle=Bundle{bin:"/usr/bin".into(),pins:BTreeMap::from([(NAMES[1].into(),"a".repeat(64))])};
        let mut v=serde_json::json!({"schema":1,"frontend":"/usr/bin/multi-backup-cloud-lazy-fuse",
            "frontend_sha256":"a".repeat(64),"scope":{"schema":1,"provider":"box","output":"/private/mount",
                "timeout_seconds":60,"host":"/usr/bin/multi-backup-plugin-host","module_sha256":"b".repeat(64),
                "profile_sha256":"c".repeat(64),"windows":[]}});
        assert!(review_value(&v,&bundle,"/private/plan".into(),"d".repeat(64),false).is_ok());
        v["scope"]["host"]=serde_json::json!("/tmp/host");
        assert!(review_value(&v,&bundle,"/private/plan".into(),"d".repeat(64),false).is_err());
        v["scope"]["host"]=serde_json::json!("/usr/bin/multi-backup-plugin-host");
        v["scope"]["timeout_seconds"]=serde_json::json!(1801);
        assert!(review_value(&v,&bundle,"/private/plan".into(),"d".repeat(64),false).is_err());
        assert!(!safe_path("/private/../mount"));assert!(!digest(&"A".repeat(64)));
    }
}
