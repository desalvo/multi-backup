//! Read-only, bounded reconciliation of explicitly registered local entities.
use crate::chunk_store::Store;
use rand::RngCore;
use serde::{Deserialize,Serialize};
use std::{collections::{BTreeMap,BTreeSet},fs::{self,OpenOptions},io::Write,path::{Path,PathBuf,Component}};
type Res<T>=Result<T,Box<dyn std::error::Error+Send+Sync>>;
const MARKER:&str=".multi-backup-local-id";
const STORE:&str=".multi-backup-v1/config.json.age";
const MAX_DIRS:usize=4096;
#[derive(Clone,Copy,Debug,Serialize,Deserialize,PartialEq,Eq,PartialOrd,Ord)]
#[serde(rename_all="snake_case")]
pub enum Kind{Store,Directory}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entity{pub id:String,pub kind:Kind,pub previous_path:PathBuf,#[serde(default)]pub primary:bool}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Registry{pub schema:u8,pub entities:Vec<Entity>,pub search_roots:Vec<PathBuf>,#[serde(default="default_mount_scan")]pub scan_local_mounts:bool}
fn default_mount_scan()->bool{true}
#[derive(Clone,Debug,Serialize)]
pub struct Match{pub id:String,pub kind:Kind,pub primary:bool,pub previous_path:PathBuf,pub candidates:Vec<PathBuf>,pub status:String}
#[derive(Clone,Debug,Serialize)]
pub struct Report{pub entities:Vec<Match>,pub problems:Vec<String>}
fn valid_path(p:&Path)->bool{
    p.is_absolute()&&p.parent().is_some()&&p.components().all(|c|matches!(c,Component::RootDir|Component::Normal(_)|Component::Prefix(_)))
}
fn real_dir(p:&Path)->bool{
    valid_path(p)&&fs::symlink_metadata(p).is_ok_and(|m|m.is_dir()&&!m.file_type().is_symlink())&&
    fs::canonicalize(p).is_ok_and(|q|q==p)
}
fn id(s:&str)->bool{crate::chunk_store::safe_hash(s)}
#[cfg(target_os="linux")]
fn local_mount_roots(raw:&str)->Vec<PathBuf>{
    let mut roots=BTreeSet::new();
    for line in raw.lines(){
        let Some((lhs,rhs))=line.split_once(" - ") else{continue};
        let Some(fs_type)=rhs.split_whitespace().next() else{continue};
        if !matches!(fs_type,"ext2"|"ext3"|"ext4"|"xfs"|"btrfs"|"zfs"|"f2fs"|"jfs"|"bcachefs"|"reiserfs"|"fuse.zfs"){continue;}
        let Some(field)=lhs.split_whitespace().nth(4) else{continue};
        let path=field.replace("\\040"," ").replace("\\011","\t").replace("\\012","\n").replace("\\134","\\");
        let p=PathBuf::from(path);
        if !valid_path(&p)||["/proc","/sys","/dev","/run","/etc","/boot","/usr"].iter().any(|base|p.starts_with(base)){continue;}
        roots.insert(p);
    }
    roots.into_iter().collect()
}
fn read_marker(root:&Path)->Res<String>{
    let p=root.join(MARKER);
    let bytes=crate::protected_config::read_owner_only(&p,128)?;
    let v=std::str::from_utf8(&bytes)?.trim();
    if !id(v){return Err("Invalid local entity marker".into());}
    Ok(v.into())
}
pub fn mark_directory(root:&Path)->Res<String>{
    if !real_dir(root){return Err("Directory must be canonical, absolute and not a symlink".into());}
    let mut raw=[0u8;32];rand::rngs::OsRng.fill_bytes(&mut raw);
    let v=hex::encode(raw);
    let mut opts=OpenOptions::new();opts.write(true).create_new(true);
    #[cfg(unix)]{use std::os::unix::fs::OpenOptionsExt;opts.mode(0o600);}
    let mut f=opts.open(root.join(MARKER))?;
    writeln!(f,"{v}")?;f.sync_all()?;Ok(v)
}
impl Registry{
    pub fn load(path:&Path)->Res<Self>{
        let bytes=crate::protected_config::read_owner_only(path,128*1024)?;
        let r:Self=serde_json::from_slice(&bytes)?;r.validate()?;Ok(r)
    }
    fn validate(&self)->Res<()>{
        if self.schema!=1||self.entities.is_empty()||self.entities.len()>64||self.search_roots.len()>32||
          self.entities.iter().filter(|e|e.primary).count()!=1||
          self.entities.iter().any(|e|!id(&e.id)||!valid_path(&e.previous_path)||(e.primary&&e.kind!=Kind::Store))||
          self.search_roots.iter().any(|p|!valid_path(p)){
            return Err("Invalid recovery registry schema, entity ID or bounded search path".into());
        }
        let mut ids=BTreeSet::new();let mut paths=BTreeSet::new();
        for e in &self.entities{
            if !ids.insert(&e.id)||!paths.insert(&e.previous_path){return Err("Duplicate registry identity or previous path".into());}
        }
        Ok(())
    }
    pub fn create_primary(root:&Path,identity:&Path,output:&Path)->Res<()>{
        let root=fs::canonicalize(root)?;
        if !real_dir(&root){return Err("Invalid store root".into());}
        let storage_id=Store::open(&root,identity)?.storage_id();
        let mut search_roots=vec![root.clone()];
        #[cfg(target_os="linux")]{search_roots.extend(["/mnt","/media","/srv"].into_iter().map(PathBuf::from));}
        let r=Self{schema:1,entities:vec![Entity{id:storage_id,kind:Kind::Store,previous_path:root,primary:true}],search_roots,scan_local_mounts:true};
        r.validate()?;
        let mut opts=OpenOptions::new();opts.write(true).create_new(true);
        #[cfg(unix)]{use std::os::unix::fs::OpenOptionsExt;opts.mode(0o600);}
        let mut file=opts.open(output)?;
        serde_json::to_writer_pretty(&mut file,&r)?;file.write_all(b"\n")?;file.sync_all()?;Ok(())
    }
    pub fn discover(&self,identity:&Path)->Res<Report>{
        self.validate()?;
        let mut found:BTreeMap<(Kind,String),Vec<PathBuf>>=BTreeMap::new();
        let mut problems=Vec::new();
        let mut seen:BTreeMap<PathBuf,usize>=BTreeMap::new();
        let mut dirs=0usize;
        let mut roots=self.entities.iter().map(|e|e.previous_path.clone()).collect::<Vec<_>>();
        roots.extend(self.search_roots.iter().cloned());
        #[cfg(all(target_os="linux",not(test)))]
        if self.scan_local_mounts{
            match fs::read_to_string("/proc/self/mountinfo"){
                Ok(raw)=>roots.extend(local_mount_roots(&raw)),
                Err(_)=>problems.push("Cannot inspect Linux mountinfo".into())
            }
        }
        for root in roots{
            match fs::symlink_metadata(&root){
                Err(e) if e.kind()==std::io::ErrorKind::NotFound=>continue,
                Err(_)=>{problems.push(format!("Inaccessible search root: {}",root.display()));continue;}
                Ok(_)=>{}
            }
            if !real_dir(&root){problems.push(format!("Unsafe or inaccessible search root: {}",root.display()));continue;}
            let mut walk=walkdir::WalkDir::new(&root).max_depth(3).follow_links(false).into_iter();
            while let Some(entry)=walk.next(){
                let entry=match entry{Ok(v)=>v,Err(e)=>{problems.push(format!("Search error: {e}"));continue;}};
                if !entry.file_type().is_dir(){continue;}
                let p=entry.path();
                // An explicit root nested in a broader search can have more\n                // remaining depth. Do not lose that deeper search budget.\n                let remaining=3usize.saturating_sub(entry.depth());\n                if seen.get(p).is_some_and(|depth|*depth>=remaining){walk.skip_current_dir();continue;}\n                seen.insert(p.to_path_buf(),remaining);
                dirs+=1;
                if dirs>MAX_DIRS{return Err("Recovery search exceeded 4096 directories; narrow search roots".into());}
                if entry.depth()>0&&entry.file_name().to_string_lossy().starts_with('.') {walk.skip_current_dir();continue;}
                if !real_dir(p){walk.skip_current_dir();continue;}
                // Stop at store/marked roots: do not enumerate private backup contents.
                let store=p.join(STORE);
                let marker=p.join(MARKER);
                let has_store=fs::symlink_metadata(&store).is_ok();
                let has_marker=fs::symlink_metadata(&marker).is_ok();
                if has_store{
                    let meta=fs::symlink_metadata(&store)?;
                    if !meta.is_file()||meta.len()>1024*1024{problems.push(format!("Unsafe store config: {}",p.display()));}
                    else{match Store::open(p,identity){
                        Ok(s)=>{found.entry((Kind::Store,s.storage_id())).or_default().push(p.to_path_buf());}
                        Err(_)=>problems.push(format!("Cannot authenticate store: {}",p.display()))
                    }}
                }
                if has_marker{
                    match read_marker(p){Ok(v)=>{found.entry((Kind::Directory,v)).or_default().push(p.to_path_buf());},Err(_)=>problems.push(format!("Invalid/inaccessible entity marker: {}",p.display()))}
                }
                if has_store||has_marker{walk.skip_current_dir();}
            }
        }
        let entities=self.entities.iter().map(|e|{
            let mut candidates=found.remove(&(e.kind,e.id.clone())).unwrap_or_default();
            candidates.sort();candidates.dedup();
            let status=match candidates.len(){0=>"missing",1 if candidates[0]==e.previous_path=>"matched",1=>"moved",_=>"ambiguous"};
            Match{id:e.id.clone(),kind:e.kind,primary:e.primary,previous_path:e.previous_path.clone(),candidates,status:status.into()}
        }).collect();
        Ok(Report{entities,problems})
    }
}
impl Report{
    fn complete(&self)->Res<()>{
        if !self.problems.is_empty()||self.entities.iter().any(|e|e.candidates.len()!=1){
            return Err("Local recovery reconciliation incomplete; inspect discovery report, restore access or disambiguate before starting".into());
        }Ok(())
    }
    pub fn primary_root(&self)->Res<&Path>{self.complete()?;Ok(self.entities.iter().find(|e|e.primary).ok_or("Missing primary")?.candidates[0].as_path())}
    pub fn primary_id(&self)->Res<&str>{self.complete()?;Ok(&self.entities.iter().find(|e|e.primary).ok_or("Missing primary")?.id)}
    /// Resolve a registered entity by kind, reauthenticating it before use.
    /// The stable original paths remain in job specifications; paths already
    /// resolved on the replacement host are also accepted, without guessing.
    pub fn resolve_checked(&self,old:&Path,kind:Kind,identity:&Path)->Res<(PathBuf,String)>{
        self.complete()?;
        if !valid_path(old){return Err("Job path is not a safe absolute path".into());}
        let mut matches=Vec::new();
        for e in self.entities.iter().filter(|e|e.kind==kind){
            for base in [&e.previous_path,&e.candidates[0]]{
                if let Ok(rel)=old.strip_prefix(base){
                    if kind==Kind::Store&&!rel.as_os_str().is_empty(){continue;}
                    let resolved=if rel.as_os_str().is_empty(){e.candidates[0].clone()}else{e.candidates[0].join(rel)};
                    matches.push((base.components().count(),e,resolved));
                }
            }
        }
        let max=matches.iter().map(|m|m.0).max().ok_or("Job path has no registered entity")?;
        let mut matches=matches.into_iter().filter(|m|m.0==max);
        let (_,e,path)=matches.next().ok_or("Missing entity mapping")?;
        if matches.any(|(_,other,p)|other.id!=e.id||p!=path){
            return Err("Ambiguous historical/current path mapping".into());
        }
        if !real_dir(&path)||!real_dir(&e.candidates[0]){return Err("Reattached path is missing or unsafe".into());}
        let actual=match kind{
            Kind::Store=>Store::open(&e.candidates[0],identity)?.storage_id(),
            Kind::Directory=>read_marker(&e.candidates[0])?
        };
        if actual!=e.id{return Err("Reattached entity identity changed".into());}
        Ok((path,e.id.clone()))
    }
    pub fn remap_registered(&self,old:&Path)->Res<PathBuf>{
        self.complete()?;
        let e=self.entities.iter().filter(|e|old.starts_with(&e.previous_path))
            .max_by_key(|e|e.previous_path.components().count()).ok_or("Path is not a registered local entity")?;
        let rel=old.strip_prefix(&e.previous_path)?;
        let path=if rel.as_os_str().is_empty(){e.candidates[0].clone()}else{e.candidates[0].join(rel)};
        if !real_dir(&path){return Err("Mapped directory does not exist or is unsafe".into());}
        Ok(path)
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[cfg(target_os="linux")]
    #[test]fn local_mount_selection(){
        let raw=r#"10 1 8:1 / / rw - ext4 /dev/sda1 rw
11 1 8:2 / /new\040disk rw - xfs /dev/sdb rw
12 1 0:42 / /mnt/net rw - nfs server:/ rw
13 1 0:43 / /etc/hosts rw - ext4 /dev/sda1 rw"#;
        assert_eq!(local_mount_roots(raw),vec![PathBuf::from("/new disk")]);
    }
    #[test]fn exact_root_resolution_has_no_trailing_separator(){
        let tmp=tempfile::tempdir().unwrap();
        let root=fs::canonicalize(tmp.path()).unwrap();
        let moved=root.join("moved");
        fs::create_dir(&moved).unwrap();
        let id=mark_directory(&moved).unwrap();
        let old=root.join("old");
        let report=Report{entities:vec![Match{id,kind:Kind::Directory,primary:false,
            previous_path:old.clone(),candidates:vec![moved.clone()],status:"moved".into()}],problems:vec![]};
        let (actual,_)=report.resolve_checked(&old,Kind::Directory,Path::new("/unused")).unwrap();
        assert_eq!(actual.as_os_str(),moved.as_os_str());
        assert_eq!(report.remap_registered(&old).unwrap().as_os_str(),moved.as_os_str());
    }
    #[test]fn nested_explicit_search_root_gets_full_depth_budget(){
        let tmp=tempfile::tempdir().unwrap();
        let root=fs::canonicalize(tmp.path()).unwrap();
        let nested=root.join("one/two");
        let moved=nested.join("three/four");
        fs::create_dir_all(&moved).unwrap();
        let marker=mark_directory(&moved).unwrap();
        let registry=Registry{schema:1,entities:vec![
            Entity{id:"a".repeat(64),kind:Kind::Store,previous_path:root.join("missing-store"),primary:true},
            Entity{id:marker,kind:Kind::Directory,previous_path:root.join("missing-source"),primary:false}
        ],search_roots:vec![root.clone(),nested],scan_local_mounts:false};
        let report=registry.discover(Path::new("/unused")).unwrap();
        assert_eq!(report.entities[1].candidates,vec![moved]);
        assert_eq!(report.entities[1].status,"moved");
    }
    #[test]fn marker_relocation_duplicate_and_missing(){
        let tmp=tempfile::tempdir().unwrap();let root=fs::canonicalize(tmp.path()).unwrap();
        let old=root.join("old");fs::create_dir(&old).unwrap();
        let v=mark_directory(&old).unwrap();
        assert!(mark_directory(&old).is_err());
        let registry=Registry{schema:1,entities:vec![Entity{id:"a".repeat(64),kind:Kind::Store,previous_path:root.join("primary"),primary:true},Entity{id:v,kind:Kind::Directory,previous_path:old.clone(),primary:false}],search_roots:vec![root.clone()],scan_local_mounts:false};
        let moved=root.join("new");fs::rename(&old,&moved).unwrap();
        let r=registry.discover(Path::new("/nonexistent")).unwrap();
        assert_eq!(r.entities[1].status,"moved");assert!(r.primary_root().is_err());
        fs::create_dir(&old).unwrap();fs::copy(moved.join(MARKER),old.join(MARKER)).unwrap();
        let r=registry.discover(Path::new("/nonexistent")).unwrap();
        assert_eq!(r.entities[1].status,"ambiguous");
        fs::remove_file(old.join(MARKER)).unwrap();fs::remove_file(moved.join(MARKER)).unwrap();
        assert_eq!(registry.discover(Path::new("/nonexistent")).unwrap().entities[1].status,"missing");
    }
}
