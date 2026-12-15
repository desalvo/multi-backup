//! Local Linux desktop launcher for the packaged signed cloud view.
//! No provider code, credential persistence, arbitrary command or service grant.
use eframe::egui;
use std::{collections::BTreeMap,fs::{self,OpenOptions},io::{self,Read},
    os::{fd::AsRawFd,unix::{fs::{MetadataExt,OpenOptionsExt},process::CommandExt}},
    path::{Path,PathBuf},process::{Command,Stdio},sync::mpsc::{self,Receiver,Sender},
    thread,time::{Duration,Instant}};
use zeroize::Zeroizing;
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
enum Event{Reviewed(Result<Review>),Mounted,Stopping,Finished(Result<String>)}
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
}
impl Panel{
    pub fn running(&self)->bool{self.stop.is_some()}
    pub fn stop(&mut self){
        if !self.stop_requested{if let Some(tx)=&self.stop{let _=tx.send(());self.stop_requested=true;self.status="Smontaggio richiesto; attesa del coordinatore…".into();}}
    }
    pub fn tick(&mut self,ctx:&egui::Context,unlocked:bool){
        if let Some(rx)=&self.rx{
            let mut finished=false;let mut reviewed=false;
            loop{match rx.try_recv(){
                Ok(Event::Reviewed(result))=>{self.reviewed=None;self.confirmed=false;match result{
                    Ok(r)=>{self.reviewed=Some(r);self.status="Anteprima verificata. La policy e i segmenti saranno verificati dal coordinatore.".into();},
                    Err(e)=>self.status=e,
                }reviewed=true;finished=true;break;},
                Ok(Event::Mounted)=>self.status="Mount locale attivo in sola lettura".into(),
                Ok(Event::Stopping)=>self.status="Smontaggio in corso…".into(),
                Ok(Event::Finished(result))=>{self.status=result.unwrap_or_else(|e|e);finished=true;break;},
                Err(mpsc::TryRecvError::Empty)=>break,
                Err(mpsc::TryRecvError::Disconnected)=>{self.status="Coordinatore non raggiungibile: verificare il mount locale".into();finished=true;break;}
            }}
            if finished{self.rx=None;self.stop=None;self.started=None;self.stop_requested=false;self.confirmed=false;if !reviewed{self.reviewed=None;}}
        }
        if !unlocked{self.reviewed=None;self.confirmed=false;}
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
        if self.running(){
            if ui.add_enabled(!self.stop_requested,egui::Button::new("Smonta")).clicked(){self.stop();}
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
