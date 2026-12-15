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
struct CatalogRow{folder:usize,kind:String,name:String,id:String,version:Option<String>,bytes:Option<u64>}
struct DiscoverySummary{
    folders:usize,items:usize,excluded:u64,rows:Vec<CatalogRow>,folder_ids:Vec<String>,
    raw:Zeroizing<Vec<u8>>,sha:String,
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
    TreeReviewed(Result<TreeReview>),TreeFinished(Result<TreeOutput>),Mounted,Stopping,Finished(Result<String>)}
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
        .env_clear().env("PATH","/usr/bin:/bin").env("LC_ALL","C")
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
    let mut receipt=None;let mut buf=[0u8;1024];
    let start=Instant::now();
    loop{
        match output.read(&mut buf){
            Ok(n)=>{
                total=total.saturating_add(n);
                if total>16384{invalid=true;}
                if !invalid{
                    for &c in &buf[..n]{
                        if c==b'\n'{
                            if line==b"Cloud lazy view mounted read-only"&&!mounted{
                                mounted=true;let _=events.send(Event::Mounted);
                            }else if let Ok(v)=serde_json::from_slice::<serde_json::Value>(&line){
                                if v["operation"]=="cloud-lazy-view-v1"&&v["remote_modified"]==false&&v["whole_object_verified"]==false{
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
            if output.take(16385).read_to_end(&mut tail).is_ok()&&tail.len()<=16384{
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
    tree_plan:String,tree_plan_sha:String,tree_pin:bool,tree_reviewed:Option<TreeReview>,tree_confirmed:bool,
    tree_running:bool,tree_output:Option<TreeOutput>,tree_destination:String,tree_export_confirmed:bool,tree_saved:Option<(String,String)>,
}
impl Panel{
    pub fn running(&self)->bool{self.stop.is_some()}
    pub fn discovering(&self)->bool{self.discovery_running}
    pub fn preparing_tree(&self)->bool{self.tree_running}
    fn clear_tree_output(&mut self){self.tree_output=None;self.tree_destination.clear();self.tree_export_confirmed=false;self.tree_saved=None;}
    fn clear_catalog(&mut self){self.discovery_result=None;self.catalog_destination.clear();self.catalog_confirmed=false;
        self.catalog_folder=None;self.catalog_query.clear();self.catalog_page=0;}
    pub fn stop(&mut self){
        if !self.stop_requested{if let Some(tx)=&self.stop{let _=tx.send(());self.stop_requested=true;self.status=if self.tree_running{"Annullamento preparazione albero richiesto…"}else if self.discovery_running{"Annullamento discovery richiesto…"}else{"Smontaggio richiesto; attesa del coordinatore…"}.into();}}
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
                Ok(Event::Mounted)=>self.status="Mount locale attivo in sola lettura".into(),
                Ok(Event::Stopping)=>self.status="Smontaggio in corso…".into(),
                Ok(Event::Finished(result))=>{self.status=result.unwrap_or_else(|e|e);finished=true;break;},
                Err(mpsc::TryRecvError::Empty)=>break,
                Err(mpsc::TryRecvError::Disconnected)=>{self.status="Coordinatore non raggiungibile: verificare il mount locale".into();finished=true;break;}
            }}
            if finished{self.rx=None;self.stop=None;self.discovery_running=false;self.tree_running=false;self.started=None;self.stop_requested=false;self.confirmed=false;if !reviewed{self.reviewed=None;}}
        }
        if !unlocked{self.reviewed=None;self.confirmed=false;self.discovery_reviewed=None;self.discovery_confirmed=false;self.clear_catalog();self.discovery_path.clear();self.discovery_sha.clear();
            self.tree_reviewed=None;self.tree_confirmed=false;self.tree_plan.clear();self.tree_plan_sha.clear();self.clear_tree_output();}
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
                    self.status="Avvio del coordinatore locale…".into();self.confirmed=false;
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
        });
        if let Some(r)=&self.discovery_result{
            ui.label(format!("{} cartelle · {} elementi · {} esclusi",r.folders,r.items,r.excluded));
            ui.small("Catalogo locale dei metadata già verificati. La navigazione non esegue richieste remote.");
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
            let matches:Vec<_>=r.rows.iter().filter(|row|self.catalog_folder.is_none_or(|i|row.folder==i)&&
                (query.is_empty()||row.name.to_lowercase().contains(&query)||row.id.to_lowercase().contains(&query))).collect();
            let pages=matches.len().div_ceil(100).max(1);
            self.catalog_page=self.catalog_page.min(pages-1);
            ui.horizontal(|ui|{
                if ui.add_enabled(self.catalog_page>0,egui::Button::new("Precedente")).clicked(){self.catalog_page-=1;}
                ui.label(format!("{} risultati · pagina {}/{}",matches.len(),self.catalog_page+1,pages));
                if ui.add_enabled(self.catalog_page+1<pages,egui::Button::new("Successiva")).clicked(){self.catalog_page+=1;}
            });
            egui::ScrollArea::vertical().id_salt("cloud-discovery-preview").max_height(220.0).show(ui,|ui|{
                for row in matches.into_iter().skip(self.catalog_page*100).take(100){
                    ui.label(format!("[{}] {}: {}",row.folder+1,row.kind,row.name));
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
                        Ok(())=>format!("Catalogo esportato e verificato. SHA-256: {}",r.sha),
                        Err(e)=>e,
                    };
                }
            });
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
        if self.running(){
            if ui.add_enabled(!self.stop_requested,egui::Button::new(if self.tree_running{"Annulla preparazione"}else if self.discovery_running{"Annulla discovery"}else{"Smonta"})).clicked(){self.stop();}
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
