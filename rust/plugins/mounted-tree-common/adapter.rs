//! Independent signed tree tasks for legacy mounted filesystem providers.
//! Uses the shared encrypted chunk store, not the static provider dispatcher.
//! Operator-attested stable read-only source; no mount orchestration, ACL,
//! ownership or full filesystem metadata fidelity claim. Linux only.
use serde_json::Value;
type Res<T>=Result<T,Box<dyn std::error::Error+Send+Sync>>;
pub fn dispatch(provider:&str,types:&[&str],role:u32,body:&[u8],
 exact:fn(&str,&[&str],u32,&[u8])->Res<Value>)->Res<Value>{
 let v:Value=serde_json::from_slice(body)?;
 match v.get("operation"){
  None=>exact(provider,types,role,body),
  Some(Value::String(s)) if s=="tree-backup-v1"||s=="tree-restore-v1"=>{
   #[cfg(target_os="linux")]{linux::run(provider,types,role,body)}
   #[cfg(not(target_os="linux"))]{let _=(provider,types,role,body);Err("Linux tree worker required".into())}
  }
  Some(Value::String(s)) if matches!(s.as_str(),"archive-backup-v1"|"archive-recover-v1"|"metadata-backup-v1"|"metadata-restore-v1")=>{
   #[cfg(target_os="linux")]{linux::extended(provider,types,role,s,body)}
   #[cfg(not(target_os="linux"))]{let _=(provider,types,role,body);Err("Linux mounted worker required".into())}
  }
  _=>Err("Unknown signed mounted operation".into()),
 }
}
#[cfg(target_os="linux")]
#[path="../database-snapshot-common/linux.rs"]mod common;
#[cfg(target_os="linux")]
mod linux{
 use super::{Res,Value,common as c};
 use multi_backup_core::{chunk_store::{Store,Source,BackupKind},protected_config,backup_policy,execution_policy::StreamBudget};
 use serde::Deserialize;
 use serde_json::json;
 use std::{ffi::{CString,OsStr},fs::{self,File,OpenOptions},io::{Read,Write},os::{fd::AsRawFd,unix::{ffi::OsStrExt,fs::{MetadataExt,OpenOptionsExt,PermissionsExt}}},path::{Path,PathBuf},process::Command};
 use sha2::{Digest,Sha256};
 use zeroize::Zeroizing;
 #[derive(Deserialize)]#[serde(deny_unknown_fields)]
 struct Profile{provider:String,mount:PathBuf,source:String,fs_type:String,mount_id:u64,access:String,snapshot_attested:bool,#[serde(default)]local_directory:bool,#[serde(default)]davfs_cache_not_on_remote:bool,#[serde(default="default_timeout")]operation_timeout_seconds:u64}
 fn default_timeout()->u64{multi_backup_core::operation_timeout::DEFAULT_SECONDS}
 #[derive(Deserialize)]#[serde(deny_unknown_fields)]
 struct Backup{operation:String,profile:PathBuf,root:PathBuf,identity:PathBuf,storage_id:String,label:String,namespace:String,
  #[serde(default)]top_namespace:String,#[serde(default)]parent_id:Option<String>,#[serde(default)]max_transfer_bps:Option<u64>,#[serde(default)]lease_guard_required:bool}
 #[derive(Deserialize)]#[serde(deny_unknown_fields)]
 struct Restore{operation:String,profile:PathBuf,root:PathBuf,identity:PathBuf,storage_id:String,backup_id:String,filename:String,confirm:String,
  #[serde(default)]selections:Vec<String>,
  #[serde(default="default_publication")]publication:String,
  #[serde(default)]exclusive_writer_attested:bool,#[serde(default)]max_transfer_bps:Option<u64>,#[serde(default)]repair_before_restore:bool}
 fn default_publication()->String{"atomic-rename".into()}
 const COMPLETE:&str=".multi-backup-complete";
 fn hash(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))}
 fn name(s:&str)->bool{!s.is_empty()&&s.len()<=150&&s.starts_with("restored-")&&!s.contains("..")&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b"._-".contains(&b))}
 fn descriptor_id(f:&File)->Res<u64>{
  let info=fs::read_to_string(format!("/proc/self/fdinfo/{}",f.as_raw_fd()))?;
  Ok(info.lines().find_map(|s|s.strip_prefix("mnt_id:")).ok_or("Missing mount descriptor ID")?.trim().parse()?)
 }
 fn directory(p:&Path)->Res<File>{Ok(OpenOptions::new().read(true).custom_flags(libc::O_DIRECTORY|libc::O_NOFOLLOW).open(p)?)}
 fn fd_path(dir:&File)->PathBuf{PathBuf::from(format!("/proc/self/fd/{}",dir.as_raw_fd()))}
 fn private_fd(dir:&File,id:u64)->Res<()>{
  let m=dir.metadata()?;
  if !m.is_dir()||m.uid()!=unsafe{libc::geteuid()}||m.mode()&0o077!=0||descriptor_id(dir)?!=id{
   return Err("Reserved directory publication requires a private owner-only mount and directories".into());
  }Ok(())
 }
 // A fresh temporary directory may inherit the caller's umask. Make
 // it private using its opened descriptor before writing any plaintext.
 // Never change permissions of a pre-existing requested target.
 fn private_new_stage(dir:&File,id:u64)->Res<()>{
  let m=dir.metadata()?;
  if !m.is_dir()||m.uid()!=unsafe{libc::geteuid()}||descriptor_id(dir)?!=id{
   return Err("Unexpected fresh staging directory identity".into());
  }
  if m.mode()&0o777!=0o700{dir.set_permissions(fs::Permissions::from_mode(0o700))?;}
  private_fd(dir,id)
 }
 fn same_object(a:&File,b:&File)->Res<bool>{
  let x=a.metadata()?;let y=b.metadata()?;
  Ok(x.dev()==y.dev()&&x.ino()==y.ino()&&descriptor_id(a)?==descriptor_id(b)?)
 }
 fn anchored_dir(parent:&File,name:&OsStr,expected:&File,id:u64)->Res<()>{
  let current=directory(&fd_path(parent).join(name))?;
  private_fd(&current,id)?;
  if !same_object(&current,expected)?{return Err("Reserved directory identity changed".into());}Ok(())
 }
 // mkdirat is the exclusive reservation primitive on NFS/GlusterFS.
 // Never open an existing directory on EEXIST or retry ambiguous errors.
 fn mkdir_exclusive(parent:&File,name:&OsStr,id:u64)->Res<File>{
  private_fd(parent,id)?;
  let raw=CString::new(name.as_bytes())?;
  if unsafe{libc::mkdirat(parent.as_raw_fd(),raw.as_ptr(),0o700)}!=0{
   return Err(std::io::Error::last_os_error().into());
  }
  let dir=directory(&fd_path(parent).join(name))?;
  private_fd(&dir,id)?;
  if fs::read_dir(fd_path(&dir))?.next().is_some(){return Err("Reserved directory was not empty".into());}
  anchored_dir(parent,name,&dir,id)?;
  Ok(dir)
 }
 fn file_digest(mut f:File,expected:u64)->Res<(u64,[u8;32])>{
  if f.metadata()?.len()!=expected{return Err("Tree member length changed before readback".into());}
  let mut h=Sha256::new();let mut bytes=0u64;let mut buf=Zeroizing::new([0u8;65536]);
  loop{let n=f.read(&mut buf[..])?;if n==0{break;}
   bytes=bytes.checked_add(n as u64).ok_or("Tree member size overflow")?;
   if bytes>expected{return Err("Tree member grew during readback".into());}
   h.update(&buf[..n]);}
  if bytes!=expected||f.metadata()?.len()!=expected{return Err("Tree member length changed during readback".into());}
  Ok((bytes,h.finalize().into()))
 }
 fn regular_read(path:&Path,id:u64)->Res<File>{
  let f=OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK).open(path)?;
  let m=f.metadata()?;
  if !m.is_file()||m.nlink()!=1||descriptor_id(&f)?!=id{return Err("Unsafe tree member".into());}Ok(f)
 }
 // Validate and durably sync the complete staged tree before either
 // publication protocol. After reserved publication, only this same
 // descriptor-bound, mount-checked traversal may remove our staging copy.
 // The namespace must remain under the private stage's exclusive owner.
 fn walk_stage(dir:&File,id:u64,depth:usize,entries:&mut usize,bytes:&mut u64,remove:bool)->Res<usize>{
  let m=dir.metadata()?;
  if depth>256||!m.is_dir()||m.uid()!=unsafe{libc::geteuid()}||descriptor_id(dir)?!=id{
   return Err("Unexpected staged directory identity or depth".into());
  }
  let mut files=0usize;
  for item in fs::read_dir(fd_path(dir))?{
   let entry=item?;let name=entry.file_name();let path=fd_path(dir).join(&name);
   *entries=entries.checked_add(1).ok_or("Staged entry count overflow")?;
   if *entries>1_000_000{return Err("Staged tree exceeds bounded entry count".into());}
   if depth==0&&name==OsStr::new(COMPLETE){return Err("Backup contains reserved completion name".into());}
   let meta=fs::symlink_metadata(&path)?;
   if meta.is_dir(){
    let child=directory(&path)?;
    let checked=child.metadata()?;
    if checked.dev()!=meta.dev()||checked.ino()!=meta.ino(){return Err("Staged directory replaced".into());}
    files=files.checked_add(walk_stage(&child,id,depth+1,entries,bytes,remove)?).ok_or("Staged file count overflow")?;
    if !same_object(&child,&directory(&path)?)?{return Err("Staged directory identity changed".into());}
    if remove{fs::remove_dir(&path)?;}
   }else if meta.is_file(){
    let file=regular_read(&path,id)?;
    let checked=file.metadata()?;
    if checked.uid()!=unsafe{libc::geteuid()}||checked.dev()!=meta.dev()||checked.ino()!=meta.ino(){
     return Err("Unexpected staged file identity".into());
    }
    file.sync_all()?;
    let again=regular_read(&path,id)?;
    if !same_object(&file,&again)?||again.metadata()?.len()!=checked.len(){return Err("Staged file changed".into());}
    *bytes=bytes.checked_add(checked.len()).ok_or("Staged byte count overflow")?;
    if remove{fs::remove_file(&path)?;}
    files=files.checked_add(1).ok_or("Staged file count overflow")?;
   }else{return Err("Nonregular staging member".into());}
  }
  dir.sync_all()?;Ok(files)
 }
 struct PublicationProgress{reporter:multi_backup_core::task_progress::Reporter,done:u64}
 impl PublicationProgress{
  fn new(total:u64)->Self{Self{reporter:multi_backup_core::task_progress::Reporter::new(multi_backup_core::task_progress::Phase::Publication,total),done:0}}
  fn update(&mut self,n:u64)->Res<()>{self.done=self.done.checked_add(n).ok_or("Publication byte count overflow")?;self.reporter.update(self.done);Ok(())}
 }
 fn copy_member(src:&File,dst:&File,name:&OsStr,id:u64,budget:&mut StreamBudget,progress:&mut PublicationProgress)->Res<()>{
  let source=fd_path(src).join(name);let target=fd_path(dst).join(name);
  let mut input=regular_read(&source,id)?;let expected=input.metadata()?.len();
  let mut output=OpenOptions::new().write(true).create_new(true).mode(0o600)
    .custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK).open(&target)?;
  let m=output.metadata()?;
  if !m.is_file()||m.nlink()!=1||m.uid()!=unsafe{libc::geteuid()}||m.mode()&0o077!=0||descriptor_id(&output)?!=id{
   return Err("Unsafe exclusive restored file".into());
  }
  let mut h=Sha256::new();let mut bytes=0u64;let mut buf=Zeroizing::new([0u8;65536]);
  loop{let n=input.read(&mut buf[..])?;if n==0{break;}
   bytes=bytes.checked_add(n as u64).ok_or("Tree member size overflow")?;
   if bytes>expected{return Err("Staged tree member grew".into());}
   h.update(&buf[..n]);budget.write_all(&mut output,&buf[..n])?;progress.update(n as u64)?;
  }
  if bytes!=expected{return Err("Staged tree member changed".into());}
  output.sync_all()?;
  let checked=regular_read(&target,id)?;
  let source_again=regular_read(&source,id)?;
  if !same_object(&output,&checked)?||!same_object(&input,&source_again)?{
   return Err("Staged or restored file identity changed".into());
  }
  let m=checked.metadata()?;
  if m.uid()!=unsafe{libc::geteuid()}||m.mode()&0o077!=0{return Err("Restored file permissions changed".into());}
  let digest:[u8;32]=h.finalize().into();
  if file_digest(checked,bytes)?!=(bytes,digest)||file_digest(source_again,bytes)? !=(bytes,digest){
   return Err("Independent tree member readback differs".into());
  }
  Ok(())
 }
 fn copy_tree(src:&File,dst:&File,id:u64,depth:usize,budget:&mut StreamBudget,progress:&mut PublicationProgress)->Res<usize>{
  if depth>256||descriptor_id(src)?!=id{return Err("Tree depth or staging mount changed".into());}
  private_fd(dst,id)?;
  let mut names=0usize;let mut files=0usize;
  for item in fs::read_dir(fd_path(src))?{
   let e=item?;let n=e.file_name();let ty=e.file_type()?;
   if depth==0&&n==OsStr::new(COMPLETE){return Err("Backup contains reserved completion name".into());}
   if ty.is_dir(){
    let child=directory(&fd_path(src).join(&n))?;
    let target=mkdir_exclusive(dst,&n,id)?;
    files=files.checked_add(copy_tree(&child,&target,id,depth+1,budget,progress)?).ok_or("Tree file count overflow")?;
    anchored_dir(dst,&n,&target,id)?;
   }else if ty.is_file(){
    copy_member(src,dst,&n,id,budget,progress)?;
    files=files.checked_add(1).ok_or("Tree file count overflow")?;
   }else{return Err("Staging contains nonregular member".into());}
   names=names.checked_add(1).ok_or("Tree entry count overflow")?;
  }
  let actual=fs::read_dir(fd_path(dst))?.try_fold(0usize,|n,entry|{
   entry?;n.checked_add(1).ok_or_else(||std::io::Error::other("Directory entry count overflow"))
  })?;
  if actual!=names{return Err("Unexpected restored directory entries".into());}
  dst.sync_all()?;Ok(files)
 }
 fn publish_reserved(mount:&Mount,staged:&File,name:&str,count:usize,bytes:u64,rate:Option<u64>)->Res<()>{
  let mut budget=StreamBudget::new(rate)?;
  let id=mount.p.mount_id;
  // Only for an explicitly attested exclusive writer, with private parent.
  // Shared writable namespaces or a hostile same-UID/server admin are
  // outside this protocol. A failed reservation is never reopened.
  private_fd(&mount.dir,id)?;private_fd(staged,id)?;
  c::absent(&fd_path(staged).join(COMPLETE))?;
  mount.recheck()?;
  let target=mkdir_exclusive(&mount.dir,OsStr::new(name),id)?;
  // Never delete or resume a partial destination: after a crash/error the
  // name remains reserved and a new explicit name is required. There is
  // no atomic whole-tree visibility in this mode.
  let result=(||->Res<()>{
   let mut progress=PublicationProgress::new(bytes);
   if copy_tree(staged,&target,id,0,&mut budget,&mut progress)?!=count||progress.done!=bytes{return Err("Restored file or byte count differs".into());}
   progress.reporter.finalizing();
   anchored_dir(&mount.dir,OsStr::new(name),&target,id)?;
   mount.recheck()?;target.sync_all()?;mount.dir.sync_all()?;
   // Empty directory marker is an atomic create; it is absent until
   // every restored file and directory has passed readback and sync.
   let marker=mkdir_exclusive(&target,OsStr::new(COMPLETE),id)?;
   marker.sync_all()?;target.sync_all()?;mount.dir.sync_all()?;
   anchored_dir(&target,OsStr::new(COMPLETE),&marker,id)?;
   anchored_dir(&mount.dir,OsStr::new(name),&target,id)?;
   mount.recheck()?;Ok(())
  })();
  if result.is_err(){return Err("Reserved tree publication incomplete or uncertain; inspect the retained target, never retry the same name".into());}
  Ok(())
 }
 fn profile(provider:&str,types:&[&str],path:&Path,write:bool)->Res<Profile>{
  profile_access(provider,types,path,if write{"restore-write"}else{"backup-read"},write)
 }
 fn profile_access(provider:&str,types:&[&str],path:&Path,access:&str,write:bool)->Res<Profile>{
  let p:Profile=c::profile(path)?;
  multi_backup_core::operation_timeout::validate(p.operation_timeout_seconds)?;
  if p.local_directory&&(provider!="posix"||!matches!(access,"backup-read"|"restore-write")||!p.snapshot_attested){
   return Err("Ordinary POSIX directory requires explicit stable/exclusive directory attestation".into());
  }
  if (provider!="webdav"&&p.davfs_cache_not_on_remote)||
     (provider=="webdav"&&(write||access!="backup-read"||!p.source.starts_with("https://")||p.source.contains('@')||p.source.contains('?')||p.source.contains('#'))){
   return Err("WebDAV requires pinned HTTPS RO mount; cache exclusion only with explicit attestation".into());
  }
  if p.provider!=provider||!types.contains(&p.fs_type.as_str())||p.mount_id==0||
   p.source.is_empty()||p.source.len()>1024||p.source.chars().any(char::is_control)||
   p.access!=access||
   (!write&&!p.snapshot_attested)||!c::safe_path(&p.mount)||p.mount.canonicalize()?!=p.mount||
   ["/dev","/proc","/sys","/etc","/boot","/usr","/run"].iter().any(|d|p.mount.starts_with(d)){
   return Err("Exact mounted tree profile required".into());
  }Ok(p)
 }
 struct Mount{p:Profile,dir:File,dev:u64,ino:u64,write:bool}
 impl Mount{
  fn open(p:Profile,write:bool)->Res<Self>{
   let dir=directory(&p.mount)?;let m=dir.metadata()?;
   let v=Self{p,dir,dev:m.dev(),ino:m.ino(),write};v.recheck()?;Ok(v)
  }
  fn recheck(&self)->Res<()>{
   let p=&self.p;let current=directory(&p.mount)?;let m=current.metadata()?;
   if descriptor_id(&self.dir)?!=p.mount_id||descriptor_id(&current)?!=p.mount_id||m.dev()!=self.dev||m.ino()!=self.ino{return Err("Pinned mount changed".into());}
   let mut cmd=Command::new("/usr/bin/findmnt");
   cmd.env_clear().env("PATH","/usr/bin:/bin").arg("--json").arg(if p.local_directory{"--target"}else{"--mountpoint"}).arg(&p.mount).args(["--output","ID,TARGET,SOURCE,FSTYPE,OPTIONS"]);
   let v:Value=serde_json::from_slice(&multi_backup_core::operation_timeout::capture(cmd,p.operation_timeout_seconds,65536)?)?;
   let rows=v["filesystems"].as_array().filter(|a|a.len()==1).ok_or("Ambiguous mount")?;let r=&rows[0];
   let id=r["id"].as_u64().or_else(||r["id"].as_str().and_then(|x|x.parse().ok()));
   let target_ok=if p.local_directory{r["target"].as_str().is_some_and(|v|Path::new(v).is_absolute()&&p.mount.starts_with(v))}else{r["target"].as_str()==p.mount.to_str()};
   let access_ok=r["options"].as_str().is_some_and(|o|o.split(',').any(|v|if self.write{v=="rw"}else if p.local_directory{matches!(v,"ro"|"rw")}else{v=="ro"}));
   if id!=Some(p.mount_id)||!target_ok||r["source"].as_str()!=Some(p.source.as_str())||
      r["fstype"].as_str()!=Some(p.fs_type.as_str())||!access_ok{
      return Err("Exact mount source/type/access differs".into());
   }
   // Reject nested mounts; tree traversal must not silently cross to a
   // different filesystem. Recheck before publication as well.
   let raw=fs::read_to_string("/proc/self/mountinfo")?;
   if raw.len()>16*1024*1024{return Err("Mount inventory too large".into());}
   let root=p.mount.to_str().ok_or("UTF-8 mount required")?;
   for line in raw.lines(){
    let Some((left,_))=line.split_once(" - ")else{return Err("Malformed mountinfo".into());};
    let mp=left.split_whitespace().nth(4).ok_or("Malformed mount path")?;
    let decoded=mp.replace("\\040"," ").replace("\\011","\t").replace("\\012","\n").replace("\\134","\\");
    if decoded!=root&&Path::new(&decoded).starts_with(&p.mount){return Err("Nested mount is not permitted in tree tasks".into());}
   }Ok(())
  }
  fn separate(&self,path:&Path,dir:bool)->Res<()>{
   let parent=if dir{c::private_dir(path)?;path}else{c::parent(path)?};
   if parent.starts_with(&self.p.mount)||self.p.mount.starts_with(parent){return Err("Store or credential overlaps mount".into());}
   let d=directory(parent)?;
   let id=descriptor_id(&d)?;let meta=d.metadata()?;
   // Local sibling directories on a single mount may share the same device.
   // A second mount ID on the same device could alias the protected tree.
   if self.p.local_directory{
    if meta.dev()==self.dev&&(id!=self.p.mount_id||meta.ino()==self.ino){return Err("Ordinary directory bind alias or identical inode denied".into());}
   }else if id==self.p.mount_id||meta.dev()==self.dev{return Err("Store or credential aliases source filesystem".into());}
   Ok(())
  }
  fn store(&self,profile:&Path,root:&Path,identity:&Path,id:&str)->Res<(Store,Zeroizing<Vec<u8>>)>{
   if !hash(id)||profile==identity||identity.starts_with(root)||profile.starts_with(root){return Err("Separate pinned store and credentials required".into());}
   self.separate(profile,false)?;self.separate(root,true)?;self.separate(identity,false)?;
   let key=Zeroizing::new(protected_config::read_owner_only(identity,65536)?);
   let store=Store::open(root,identity)?;
   if store.storage_id()!=id{return Err("Authenticated store identity differs".into());}
   Ok((store,key))
  }
 }
 // Full encrypted archive transport. Stage ciphertext locally (never
 // plaintext); the checksum marker is published only after remote readback.
 #[derive(Deserialize)]#[serde(deny_unknown_fields)]
 struct ArchiveWrite{operation:String,profile:PathBuf,source:PathBuf,identity:PathBuf,stage_root:PathBuf,
  filename:String,recipient:String,confirm:String,source_snapshot_attested:bool,exclusive_writer_attested:bool,
  #[serde(default)]max_transfer_bps:Option<u64>}
 #[derive(Deserialize)]#[serde(deny_unknown_fields)]
 struct ArchiveRead{operation:String,profile:PathBuf,identity:PathBuf,stage_root:PathBuf,destination:PathBuf,
  filename:String,confirm:String,expected_bytes:u64,expected_sha256:String,
  #[serde(default)]max_transfer_bps:Option<u64>}
 fn archive_name(s:&str)->bool{s.ends_with(".tar.gz.age")&&s.len()>11&&s.len()<=180&&!s.starts_with('.')&&!s.contains("..")&&
  s.bytes().all(|b|b.is_ascii_alphanumeric()||b"._-".contains(&b))}
 fn outside(m:&Mount,path:&Path,dir:bool)->Res<()>{m.separate(path,dir)}
 fn stage_root(m:&Mount,root:&Path,identity:&Path,profile:&Path)->Res<()>{
  outside(m,root,true)?;outside(m,identity,false)?;outside(m,profile,false)?;
  if profile==identity||identity.starts_with(root)||profile.starts_with(root){return Err("Separate private stage and credentials required".into());}
  let _key=Zeroizing::new(protected_config::read_owner_only(identity,65536)?);Ok(())
 }
 fn exact_copy<R:Read,W:Write>(input:&mut R,output:&mut W,expected:u64,budget:&mut StreamBudget,progress:&mut PublicationProgress)->Res<[u8;32]>{
  let mut h=Sha256::new();let mut count=0u64;let mut buf=Zeroizing::new([0u8;65536]);
  loop{let n=input.read(&mut buf[..])?;if n==0{break;}
   count=count.checked_add(n as u64).ok_or("Archive length overflow")?;
   if count>expected{return Err("Archive grew during transfer".into());}
   budget.write_all(output,&buf[..n])?;h.update(&buf[..n]);progress.update(n as u64)?;
  }
  if count!=expected{return Err("Archive length mismatch".into());}Ok(h.finalize().into())
 }
 fn remote_copy(m:&Mount,local:&Path,name:&str,budget:&mut StreamBudget,progress:&mut PublicationProgress)->Res<()>{
  let path=fd_path(&m.dir).join(name);c::absent(&path)?;
  let mut input=OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK).open(local)?;
  let info=input.metadata()?;if !info.is_file()||info.nlink()!=1{return Err("Unsafe local archive member".into());}
  let mut output=OpenOptions::new().write(true).create_new(true).mode(0o600)
   .custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK).open(&path)?;
  let meta=output.metadata()?;
  if !meta.is_file()||meta.nlink()!=1||descriptor_id(&output)?!=m.p.mount_id||meta.uid()!=unsafe{libc::geteuid()}||meta.mode()&0o077!=0{
   return Err("Unsafe exclusive remote archive member".into());
  }
  let sha=exact_copy(&mut input,&mut output,info.len(),budget,progress)?;
  output.sync_all()?;let checked=regular_read(&path,m.p.mount_id)?;
  if !same_object(&output,&checked)?||file_digest(checked,info.len())?!=(info.len(),sha){return Err("Independent remote archive readback differs".into());}
  m.recheck()?;Ok(())
 }
 fn archive_write(provider:&str,types:&[&str],body:&[u8])->Res<Value>{
  let r:ArchiveWrite=serde_json::from_slice(body)?;let mut budget=StreamBudget::new(r.max_transfer_bps)?;
  if r.operation!="archive-backup-v1"||!archive_name(&r.filename)||!r.exclusive_writer_attested||!r.source_snapshot_attested{
   return Err("Exact archive name and independent source/exclusive writer attestations required".into());
  }
  let m=Mount::open(profile_access(provider,types,&r.profile,"archive-write",true)?,true)?;
  if r.confirm!=format!("NEW-MOUNT-ARCHIVE:{}:{}:{}",provider,m.p.mount_id,r.filename){return Err("Exact archive confirmation required".into());}
  stage_root(&m,&r.stage_root,&r.identity,&r.profile)?;
  if !c::safe_path(&r.source)||r.source.canonicalize()?!=r.source||!fs::symlink_metadata(&r.source)?.is_dir()||
   r.stage_root.starts_with(&r.source)||r.source.starts_with(&r.stage_root)||r.identity.starts_with(&r.source)||r.profile.starts_with(&r.source)||
   r.source.starts_with(&m.p.mount)||m.p.mount.starts_with(&r.source){return Err("Disjoint stable archive source required".into());}
  let stage=tempfile::Builder::new().prefix("mb-cipher-").tempdir_in(&r.stage_root)?;
  let local=stage.path().join(&r.filename);let marker=format!("{}.sha256",r.filename);
  let checksum=stage.path().join(&marker);
  let root=fd_path(&m.dir);c::absent(&root.join(&r.filename))?;c::absent(&root.join(&marker))?;
  let members=multi_backup_core::archive::create(&r.source,&local,&r.recipient,"multi-backup/mounted-output")?;
  if multi_backup_core::archive::verify(&local,&r.identity)?!=members{return Err("Local ciphertext authentication failed".into());}
  let bytes=fs::metadata(&local)?.len();let total=bytes.checked_add(fs::metadata(&checksum)?.len()).ok_or("Archive length overflow")?;
  let mut progress=PublicationProgress::new(total);
  let ciphertext_sha=hex::encode(file_digest(File::open(&local)?,bytes)?.1);
  m.recheck()?;remote_copy(&m,&local,&r.filename,&mut budget,&mut progress)?;
  // Never publish the checksum if any ciphertext readback failed.
  remote_copy(&m,&checksum,&marker,&mut budget,&mut progress)?;
  m.dir.sync_all()?;m.recheck()?;progress.reporter.finalizing();
  Ok(json!({"plugin":provider,"direction":"b-out","operation":r.operation,"archive":r.filename,"bytes":bytes,
    "source_members":members,"verified_members":members,"sha256":ciphertext_sha,"encrypted":true,"create_only":true,"verified":true,"completion_marker":marker,
    "atomic_multi_object_visibility":false,"max_transfer_bps":r.max_transfer_bps}))
 }
 fn archive_read(provider:&str,types:&[&str],body:&[u8])->Res<Value>{
  let r:ArchiveRead=serde_json::from_slice(body)?;let mut budget=StreamBudget::new(r.max_transfer_bps)?;
  if r.operation!="archive-recover-v1"||!archive_name(&r.filename)||r.expected_bytes==0||!hash(&r.expected_sha256){return Err("Exact pinned archive identity required".into());}
  let m=Mount::open(profile_access(provider,types,&r.profile,"recovery-read",false)?,false)?;
  if r.confirm!=format!("NEW-MOUNT-RECOVERY:{}:{}:{}",provider,m.p.mount_id,r.destination.display()){return Err("Exact new recovery confirmation required".into());}
  stage_root(&m,&r.stage_root,&r.identity,&r.profile)?;outside(&m,&r.destination,false)?;c::absent(&r.destination)?;
  if r.destination.starts_with(&r.stage_root)||r.stage_root.starts_with(&r.destination)||
   r.destination==r.identity||r.destination==r.profile{return Err("Separate recovery destination required".into());}
  let stage=tempfile::Builder::new().prefix("mb-cipher-").tempdir_in(&r.stage_root)?;
  let root=fd_path(&m.dir);let source=root.join(&r.filename);let marker=root.join(format!("{}.sha256",r.filename));
  let marker_file=regular_read(&marker,m.p.mount_id)?;let mut text=String::new();
  marker_file.take(4097).read_to_string(&mut text)?;
  if text.len()>4096||text.split_whitespace().next()!=Some(r.expected_sha256.as_str()){return Err("Pinned checksum marker missing or changed".into());}
  let local=stage.path().join(&r.filename);
  let mut input=regular_read(&source,m.p.mount_id)?;if input.metadata()?.len()!=r.expected_bytes{return Err("Pinned ciphertext length differs".into());}
  let mut output=OpenOptions::new().write(true).create_new(true).mode(0o600).open(&local)?;
  let mut progress=PublicationProgress::new(r.expected_bytes);
  let sha=exact_copy(&mut input,&mut output,r.expected_bytes,&mut budget,&mut progress)?;
  output.sync_all()?;drop(output);
  if hex::encode(sha)!=r.expected_sha256||!same_object(&input,&regular_read(&source,m.p.mount_id)?)?{return Err("Pinned ciphertext identity differs".into());}
  m.recheck()?;progress.reporter.finalizing();
  let count=multi_backup_core::archive::verify(&local,&r.identity)?;
  // The provider-neutral archive extractor validates member paths and
  // publishes a fresh local tree; use pinned encrypted staging, not a second
  // untrusted remote pathname read.
  let parent=c::parent(&r.destination)?;let parent_fd=directory(parent)?;
  let mount_id=descriptor_id(&parent_fd)?;private_fd(&parent_fd,mount_id)?;
  let stage=tempfile::Builder::new().prefix(".mb-archive-restore-").tempdir_in(parent)?.keep();
  let stage_fd=directory(&stage)?;private_new_stage(&stage_fd,mount_id)?;
  let output=stage.join("tree");
  let recovered=multi_backup_core::archive::extract(&local,&r.identity,&output)?;
  if recovered.len()!=count{return Err("Recovered archive inventory differs; private stage retained".into());}
  let output_fd=directory(&output)?;private_new_stage(&output_fd,mount_id)?;
  let mut entries=0;let mut bytes=0;
  walk_stage(&output_fd,mount_id,0,&mut entries,&mut bytes,false)?;
  stage_fd.sync_all()?;m.recheck()?;
  if !same_object(&parent_fd,&directory(parent)?)?||!same_object(&stage_fd,&directory(&stage)?)?||
   !same_object(&output_fd,&directory(&output)?)?{return Err("Archive destination staging identity changed".into());}
  let from=CString::new("tree")?;
  let to=CString::new(r.destination.file_name().ok_or("Missing restore target name")?.as_bytes())?;
  if unsafe{libc::syscall(libc::SYS_renameat2,stage_fd.as_raw_fd(),from.as_ptr(),parent_fd.as_raw_fd(),to.as_ptr(),libc::RENAME_NOREPLACE)}!=0{
   return Err("Archive exclusive publication refused; private stage retained".into());
  }
  parent_fd.sync_all()?;stage_fd.sync_all()?;
  if !same_object(&parent_fd,&directory(parent)?)?||!same_object(&output_fd,&directory(&r.destination)?)?||
   !same_object(&stage_fd,&directory(&stage)?)?{return Err("Archive publication uncertain; inspect target before retry".into());}
  fs::remove_dir(&stage)?;parent_fd.sync_all()?;
  Ok(json!({"plugin":provider,"direction":"r-in","operation":r.operation,"bytes":r.expected_bytes,
   "restored_members":count,"verified":true,"create_only":true,"max_transfer_bps":r.max_transfer_bps}))
 }
 // PAX metadata operations preserve the historical typed archive path.
 // No automatic fallback to ordinary file-tree recovery, and no claim that
 // every remote filesystem implements every ACL/xattr/owner semantic.
 #[derive(Deserialize)]#[serde(deny_unknown_fields)]
 struct MetadataBackup{operation:String,profile:PathBuf,root:PathBuf,identity:PathBuf,storage_id:String,label:String,
  #[serde(default)]max_transfer_bps:Option<u64>}
 #[derive(Deserialize)]#[serde(deny_unknown_fields)]
 struct MetadataRestore{operation:String,profile:PathBuf,root:PathBuf,identity:PathBuf,storage_id:String,
  backup_id:String,filename:String,confirm:String,#[serde(default)]max_transfer_bps:Option<u64>,
  #[serde(default="default_publication")]publication:String,#[serde(default)]exclusive_writer_attested:bool}
 fn pax_provider(p:&str)->bool{matches!(p,"posix"|"nfs"|"smb"|"cephfs"|"glusterfs"|"lustre"|"sshfs")}
 fn pax_tree(dir:&File,id:u64,depth:usize,seen:&mut usize,sync:bool)->Res<()>{
  if depth>64||descriptor_id(dir)?!=id{return Err("Metadata tree crosses mount or depth limit".into());}
  for item in fs::read_dir(fd_path(dir))?{
   let e=item?;*seen=seen.checked_add(1).ok_or("Metadata inventory overflow")?;
   if *seen>100_000{return Err("Metadata item bound exceeded".into());}
   let path=fd_path(dir).join(e.file_name());let ty=e.file_type()?;
   if ty.is_dir(){let child=directory(&path)?;pax_tree(&child,id,depth+1,seen,sync)?;if !same_object(&child,&directory(&path)?)?{return Err("Metadata directory changed".into());}}
   else if ty.is_file(){let f=regular_read(&path,id)?;if sync{f.sync_all()?;}if !same_object(&f,&regular_read(&path,id)?)?{return Err("Metadata file changed".into());}}
   else{return Err("Metadata archive forbids symlink or special inode".into());}
  }
  if sync{dir.sync_all()?;}Ok(())
 }
 fn pax_command(seconds:u64)->Command{
  let mut cmd=Command::new("/usr/bin/timeout");
  cmd.env_clear().env("PATH","/usr/bin:/bin").env("LC_ALL","C").args(["--foreground","--kill-after=5s",&format!("{seconds}s"),"/usr/bin/bsdtar"]);
  cmd
 }
 fn metadata_backup(provider:&str,types:&[&str],body:&[u8])->Res<Value>{
  use std::process::Stdio;
  let r:MetadataBackup=serde_json::from_slice(body)?;let mut budget=StreamBudget::new(r.max_transfer_bps)?;
  if r.operation!="metadata-backup-v1"||!pax_provider(provider)||r.label.trim().is_empty()||r.label.len()>256{return Err("Unsupported metadata backup scope".into());}
  let m=Mount::open(profile(provider,types,&r.profile,false)?,false)?;
  let (store,_key)=m.store(&r.profile,&r.root,&r.identity,&r.storage_id)?;
  pax_tree(&m.dir,m.p.mount_id,0,&mut 0,false)?;m.recheck()?;
  let mut cmd=pax_command(m.p.operation_timeout_seconds);
  cmd.args(["--acls","--xattrs","--fflags","--numeric-owner","--one-file-system","-cf","-","-C"]).arg(&m.p.mount).arg(".")
   .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
  let mut child=cmd.spawn()?;let mut pipe=child.stdout.take().ok_or("Missing PAX archive stream")?;
  struct Reader<'a,R>{source:R,budget:&'a mut StreamBudget}
  impl<R:Read> Read for Reader<'_,R>{fn read(&mut self,buf:&mut[u8])->std::io::Result<usize>{self.budget.read(&mut self.source,buf)}}
  let path=format!("filesystem-metadata/{provider}/snapshot.tar");
  let result=store.backup_stream(&r.identity,&r.label,"",&path,&mut Reader{source:&mut pipe,budget:&mut budget},BackupKind::Full,None,||{
   if !child.wait().map_err(|_|"PAX archiver wait failed")?.success(){return Err("PAX archiver failed".into());}
   m.recheck().map_err(|_|"Pinned metadata mount changed before commit".to_owned())
  });
  if result.is_err(){let _=child.kill();} // outer worker owns process-tree deadline
  let snapshot=result?;
  if !store.verify(&r.identity,&snapshot.id)?.healthy{return Err("PAX encrypted store verification failed".into());}
  m.recheck()?;
  Ok(json!({"plugin":provider,"direction":"b-in","operation":r.operation,"provider":provider,"backup_id":snapshot.id,
   "archive_bytes":snapshot.entries[0].bytes,"encrypted":true,"verified":true,"restores_acl_xattr":true,
   "snapshot_consistency_attested":true}))
 }
 // Reserved metadata publication is explicitly non-atomic. The new
 // owner-private root is never reopened on collision. A separate sibling
 // completion marker avoids altering the restored root's metadata.
 type Attributes=std::collections::BTreeMap<Vec<u8>,Zeroizing<Vec<u8>>>;
 fn root_attributes(dir:&File)->Res<Attributes>{
  let fd=dir.as_raw_fd();let n=unsafe{libc::flistxattr(fd,std::ptr::null_mut(),0)};
  if n<0||n>1_048_576{return Err("Root ACL/xattr inventory unavailable or oversized".into());}
  let mut names=vec![0u8;n as usize];
  if n>0&&unsafe{libc::flistxattr(fd,names.as_mut_ptr().cast(),names.len())}!=n{return Err("Root ACL/xattr inventory changed".into());}
  let mut values=Attributes::new();let mut total=0usize;
  for key in names.split(|v|*v==0).filter(|v|!v.is_empty()){
   let k=CString::new(key)?;let n=unsafe{libc::fgetxattr(fd,k.as_ptr(),std::ptr::null_mut(),0)};
   if n<0||n>16_777_216{return Err("Root xattr value unavailable or oversized".into());}
   total=total.checked_add(n as usize).ok_or("Root xattr size overflow")?;
   if total>16_777_216||values.len()>=1024{return Err("Root xattr aggregate bound exceeded".into());}
   let mut v=Zeroizing::new(vec![0u8;n as usize]);
   if unsafe{libc::fgetxattr(fd,k.as_ptr(),v.as_mut_ptr().cast(),v.len())}!=n{return Err("Root xattr changed".into());}
   if values.insert(key.to_vec(),v).is_some(){return Err("Duplicate root xattr".into());}
  }
  Ok(values)
 }
 fn apply_root_metadata(dir:&File,meta:&fs::Metadata,attrs:&Attributes)->Res<()>{
  let fd=dir.as_raw_fd();let current=dir.metadata()?;
  if (current.uid(),current.gid())!=(meta.uid(),meta.gid())&&unsafe{libc::fchown(fd,meta.uid(),meta.gid())}!=0{
   return Err("Reserved metadata ownership restoration failed".into());
  }
  dir.set_permissions(fs::Permissions::from_mode(meta.mode()&0o7777))?;
  for key in root_attributes(dir)?.keys().filter(|k|!attrs.contains_key(*k)){
   let k=CString::new(key.as_slice())?;
   if unsafe{libc::fremovexattr(fd,k.as_ptr())}!=0{return Err("Inherited root xattr removal refused".into());}
  }
  for (key,value) in attrs{
   let k=CString::new(key.as_slice())?;
   if unsafe{libc::fsetxattr(fd,k.as_ptr(),value.as_ptr().cast(),value.len(),0)}!=0{return Err("Root ACL/xattr restoration refused".into());}
  }
  let times=[libc::timespec{tv_sec:meta.atime() as libc::time_t,tv_nsec:meta.atime_nsec() as libc::c_long},
   libc::timespec{tv_sec:meta.mtime() as libc::time_t,tv_nsec:meta.mtime_nsec() as libc::c_long}];
  if unsafe{libc::futimens(fd,times.as_ptr())}!=0{return Err("Root metadata timestamp restoration failed".into());}
  dir.sync_all()?;
  let current=dir.metadata()?;
  let actual=root_attributes(dir)?;
  if (current.uid(),current.gid(),current.mode()&0o7777,current.mtime(),current.mtime_nsec())!=
     (meta.uid(),meta.gid(),meta.mode()&0o7777,meta.mtime(),meta.mtime_nsec())||
     actual.len()!=attrs.len()||attrs.iter().any(|(k,v)|actual.get(k).is_none_or(|a|a.as_slice()!=v.as_slice())){
   return Err("Reserved root metadata readback differs".into());
  }
  Ok(())
 }
 fn publish_metadata_reserved(mount:&Mount,src:&File,name:&str)->Res<File>{
  let id=mount.p.mount_id;private_fd(&mount.dir,id)?;
  let marker_name=format!("{name}.multi-backup-complete");
  c::absent(&fd_path(&mount.dir).join(&marker_name))?;
  let meta=src.metadata()?;let attrs=root_attributes(src)?;
  mount.recheck()?;
  let target=mkdir_exclusive(&mount.dir,OsStr::new(name),id)?;
  let result=(||->Res<()>{
   // Enumerate before moving: mutating a live readdir cursor could skip
   // members. Names are bounded by the validated staged PAX inventory.
   let names=fs::read_dir(fd_path(src))?.map(|e|e.map(|v|v.file_name())).collect::<std::io::Result<Vec<_>>>()?;
   if names.len()>100_000{return Err("Reserved metadata root inventory bound exceeded".into());}
   for n in names{
    anchored_dir(&mount.dir,OsStr::new(name),&target,id)?;
    let source=fd_path(src).join(&n);let dest=fd_path(&target).join(&n);
    let meta=fs::symlink_metadata(&source)?;
    let member=if meta.is_dir(){directory(&source)?}else if meta.is_file(){regular_read(&source,id)?}else{return Err("Unsafe reserved metadata member".into());};
    if descriptor_id(&member)?!=id{return Err("Reserved metadata member mount changed".into());}
    c::absent(&dest)?;
    let raw=CString::new(n.as_bytes())?;
    let rc=unsafe{libc::syscall(libc::SYS_renameat2,src.as_raw_fd(),raw.as_ptr(),target.as_raw_fd(),raw.as_ptr(),libc::RENAME_NOREPLACE)};
    if rc!=0{
     let e=std::io::Error::last_os_error();
     if !matches!(e.raw_os_error(),Some(libc::EINVAL)|Some(libc::EOPNOTSUPP)|Some(libc::ENOSYS)){return Err(e.into());}
     // Only inside an exclusively created, operator-attested private
     // reservation, never an arbitrary or previously existing target.
     anchored_dir(&mount.dir,OsStr::new(name),&target,id)?;c::absent(&dest)?;
     if unsafe{libc::renameat(src.as_raw_fd(),raw.as_ptr(),target.as_raw_fd(),raw.as_ptr())}!=0{return Err(std::io::Error::last_os_error().into());}
    }
    let now=if meta.is_dir(){directory(&dest)?}else{regular_read(&dest,id)?};
    if !same_object(&member,&now)?{return Err("Reserved metadata member identity changed".into());}
   }
   if fs::read_dir(fd_path(src))?.next().is_some(){return Err("Reserved metadata source not empty".into());}
   let mut seen=0;pax_tree(&target,id,0,&mut seen,true)?;
   mount.recheck()?;anchored_dir(&mount.dir,OsStr::new(name),&target,id)?;
   apply_root_metadata(&target,&meta,&attrs)?;
   if !same_object(&target,&directory(&fd_path(&mount.dir).join(name))?)?{return Err("Reserved metadata target identity changed".into());}
   mount.dir.sync_all()?;mount.recheck()?;
   let marker=mkdir_exclusive(&mount.dir,OsStr::new(&marker_name),id)?;
   marker.sync_all()?;mount.dir.sync_all()?;
   anchored_dir(&mount.dir,OsStr::new(&marker_name),&marker,id)?;
   mount.recheck()?;Ok(())
  })();
  if result.is_err(){return Err("Reserved metadata publication incomplete or uncertain; retain target and stage, no retry".into());}
  Ok(target)
 }
 fn metadata_restore(provider:&str,types:&[&str],body:&[u8])->Res<Value>{
  use std::process::Stdio;
  let r:MetadataRestore=serde_json::from_slice(body)?;let mut budget=StreamBudget::new(r.max_transfer_bps)?;
  if r.operation!="metadata-restore-v1"||!pax_provider(provider)||!name(&r.filename)||!hash(&r.backup_id)||
   !matches!(r.publication.as_str(),"atomic-rename"|"reserved-directory-v1"|"auto")||
   (r.publication!="atomic-rename"&&!r.exclusive_writer_attested){return Err("Unsupported metadata recovery scope or absent exclusive writer attestation".into());}
  let m=Mount::open(profile(provider,types,&r.profile,true)?,true)?;
  if r.confirm!=format!("NEW-METADATA:{}:{}:{}:{}",provider,m.p.mount_id,r.backup_id,r.filename){return Err("Exact new metadata target confirmation required".into());}
  let (store,_key)=m.store(&r.profile,&r.root,&r.identity,&r.storage_id)?;
  if !store.verify(&r.identity,&r.backup_id)?.healthy{return Err("PAX store integrity failed".into());}
  let root=fd_path(&m.dir);let dest=root.join(&r.filename);c::absent(&dest)?;
  if r.publication!="atomic-rename"{private_fd(&m.dir,m.p.mount_id)?;c::absent(&root.join(format!("{}.multi-backup-complete",r.filename)))?;}
  let stage=tempfile::Builder::new().prefix(".mb-pax-").tempdir_in(&root)?.keep();
  let stage_fd=directory(&stage)?;private_new_stage(&stage_fd,m.p.mount_id)?;
  let tree=fd_path(&stage_fd).join("tree");fs::create_dir(&tree)?;
  let tree_fd=directory(&tree)?;
  // Use the canonical mount path to the exclusive stage for the external
  // tool, whose /proc/self/fd namespace differs from the parent.
  let stage_name=stage.file_name().ok_or("Missing PAX staging name")?;
  let external=m.p.mount.join(stage_name).join("tree");
  if !same_object(&tree_fd,&directory(&external)?)?{return Err("PAX stage identity differs".into());}
  let bytes=multi_backup_core::plugin_storage::with_read_lease(&store,|s|{
   let snap=s.load(&r.identity,&r.backup_id)?;
   if snap.kind!=BackupKind::Full||snap.parent_id.is_some()||!snap.top_namespace.is_empty()||snap.entries.len()!=1||
    snap.entries[0].path!=format!("filesystem-metadata/{provider}/snapshot.tar"){return Err("Wrong authenticated PAX snapshot type".into());}
   let e=&snap.entries[0];
   let mut reporter=multi_backup_core::task_progress::Reporter::new(multi_backup_core::task_progress::Phase::RestoreTransfer,e.bytes);
   let mut cmd=pax_command(m.p.operation_timeout_seconds);
   cmd.args(["--safe-writes","--acls","--xattrs","--fflags","--numeric-owner","--same-owner","-xpf","-","-C"]).arg(&external)
    .stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null());
   let mut process=cmd.spawn()?;let mut pipe=process.stdin.take().ok_or("Missing PAX extraction stream")?;
   let transfer=(||->Res<u64>{
    let mut count=0u64;
    for chunk in &e.chunks{let data=Zeroizing::new(s.read_chunk_ref(&r.identity,chunk)?);
     budget.write_all(&mut pipe,&data)?;count=count.checked_add(data.len() as u64).ok_or("PAX length overflow")?;reporter.update(count);}
    pipe.flush()?;drop(pipe);if count!=e.bytes{return Err("PAX length mismatch".into());}
    if !process.wait()?.success(){return Err("PAX extraction failed; private stage retained".into());}
    reporter.finalizing();Ok(count)
   })();
   if transfer.is_err(){let _=process.kill();}transfer
  })?;
  pax_tree(&tree_fd,m.p.mount_id,0,&mut 0,true)?;
  stage_fd.sync_all()?;m.recheck()?;
  if !same_object(&tree_fd,&directory(&tree)?)?||!same_object(&stage_fd,&directory(&stage)?)?{return Err("PAX staging identity changed".into());}
  let from=CString::new("tree")?;let to=CString::new(r.filename.as_str())?;
  let reserved=if r.publication=="reserved-directory-v1"{true}else{
   let rc=unsafe{libc::syscall(libc::SYS_renameat2,stage_fd.as_raw_fd(),from.as_ptr(),m.dir.as_raw_fd(),to.as_ptr(),libc::RENAME_NOREPLACE)};
   if rc==0{false}else{
    let e=std::io::Error::last_os_error();
    if r.publication!="auto"||!matches!(e.raw_os_error(),Some(libc::EINVAL)|Some(libc::EOPNOTSUPP)|Some(libc::ENOSYS)){
     return Err("Metadata atomic no-replace refused; private stage retained".into());
    }true
   }
  };
  if reserved{
   let published=publish_metadata_reserved(&m,&tree_fd,&r.filename)?;
   if !same_object(&published,&directory(&dest)?)?||!same_object(&tree_fd,&directory(&tree)?)?{
    return Err("Reserved PAX identity changed; inspect target and stage".into());
   }
   // Source metadata can have restored restrictive permissions. Do not
   // recursively delete it; remove only the independently proved empty root.
   if fs::read_dir(fd_path(&tree_fd))?.next().is_some(){return Err("PAX stage not empty".into());}
   fs::remove_dir(&tree)?;
  }else if !same_object(&tree_fd,&directory(&dest)?)?{return Err("Published PAX tree identity changed".into());}
  m.dir.sync_all()?;stage_fd.sync_all()?;m.recheck()?;
  if !same_object(&stage_fd,&directory(&stage)?)?{return Err("PAX staging changed after publication".into());}
  fs::remove_dir(&stage)?;m.dir.sync_all()?;
  Ok(json!({"plugin":provider,"direction":"r-out","operation":r.operation,"provider":provider,"backup_id":r.backup_id,
   "archive_bytes":bytes,"encrypted":true,"verified":true,"create_only":true,"restores_acl_xattr":true,"snapshot_consistency_attested":true,
   "publication":if reserved{"reserved-directory-v1"}else{"atomic-rename"},"atomic_directory_visibility":!reserved,
   "completion_marker":if reserved{Some(format!("{}.multi-backup-complete",r.filename))}else{None},
   "root_file_flags_certified":false}))
 }
 pub fn extended(provider:&str,types:&[&str],role:u32,op:&str,body:&[u8])->Res<Value>{
  match (role,op){
   (2,"archive-backup-v1")=>archive_write(provider,types,body),
   (3,"archive-recover-v1")=>archive_read(provider,types,body),
   (1,"metadata-backup-v1")=>metadata_backup(provider,types,body),
   (4,"metadata-restore-v1")=>metadata_restore(provider,types,body),
   _=>Err("Wrong signed filesystem operation or role".into())
  }
 }
 pub fn run(provider:&str,types:&[&str],role:u32,body:&[u8])->Res<Value>{
  match role{
   1=>{
    let r:Backup=serde_json::from_slice(body)?;
    StreamBudget::new(r.max_transfer_bps)?;
    if r.operation!="tree-backup-v1"||r.label.trim().is_empty()||r.label.len()>256||!backup_policy::safe_namespace(&r.namespace)||
     (!r.top_namespace.is_empty()&&!backup_policy::safe_namespace(&r.top_namespace))||r.parent_id.as_ref().is_some_and(|s|!hash(s)){
     return Err("Invalid signed tree backup request".into());
    }
    let checkpoint=multi_backup_core::lease_checkpoint::Checkpoint::new(r.lease_guard_required)?;
    checkpoint.check(true)?;
    let mount=Mount::open(profile(provider,types,&r.profile,false)?,false)?;
    let (store,_key)=mount.store(&r.profile,&r.root,&r.identity,&r.storage_id)?;
    let kind=if r.parent_id.is_some(){BackupKind::Incremental}else{BackupKind::Full};
    let snapshot=store.backup_in_namespace_mode_guard_filtered_limited(&r.identity,&r.label,&r.top_namespace,
       &[Source{namespace:r.namespace,directory:mount.p.mount.clone()}],kind,r.parent_id.as_deref(),mount.p.davfs_cache_not_on_remote,
       &|force|{checkpoint.check(force)?;mount.recheck().map_err(|_|"Pinned mounted tree changed".to_owned())},r.max_transfer_bps)?;
    if !store.verify(&r.identity,&snapshot.id)?.healthy{return Err("Encrypted tree verification failed".into());}
    mount.recheck()?;checkpoint.check(true)?;
    Ok(json!({"plugin":provider,"direction":"b-in","operation":"tree-backup-v1","id":snapshot.id,"storage_id":r.storage_id,"max_transfer_bps":r.max_transfer_bps,"verified":true,"ordinary_posix_directory":mount.p.local_directory,"snapshot_consistency_attested":mount.p.snapshot_attested,"lease_checkpoints":r.lease_guard_required,"entries":snapshot.entries.len()}))
   }
   4=>{
    let r:Restore=serde_json::from_slice(body)?;
    StreamBudget::new(r.max_transfer_bps)?;
    if r.operation!="tree-restore-v1"||!hash(&r.backup_id)||!name(&r.filename)||r.selections.len()>1000||
       !matches!(r.publication.as_str(),"atomic-rename"|"auto"|"reserved-directory-v1")||
       (r.publication!="atomic-rename"&&!r.exclusive_writer_attested){return Err("Invalid exact tree restore or missing exclusive writer attestation".into());}
    let mount=Mount::open(profile(provider,types,&r.profile,true)?,true)?;
    if r.confirm!=format!("NEW-TREE:{}:{}:{}:{}",provider,mount.p.mount_id,r.backup_id,r.filename){return Err("Exact new tree target confirmation required".into());}
    let (store,_key)=mount.store(&r.profile,&r.root,&r.identity,&r.storage_id)?;
    if !store.verify(&r.identity,&r.backup_id)?.healthy{
     if !r.repair_before_restore{return Err("Encrypted tree integrity failed; explicit repair option required".into());}
     mount.recheck()?;store.repair(&r.identity,&r.backup_id)?;
     if !store.verify(&r.identity,&r.backup_id)?.healthy{return Err("Encrypted tree integrity failed after parity repair".into());}
    }
    let root=PathBuf::from(format!("/proc/self/fd/{}",mount.dir.as_raw_fd()));
    let final_path=root.join(&r.filename);c::absent(&final_path)?;
    // Restore into a private directory on the pinned mount. Prefer
    // native RENAME_NOREPLACE; opt-in to a distinct reserved-directory
    // protocol only for unsupported clients or explicit selection.
    if r.publication!="atomic-rename"{private_fd(&mount.dir,mount.p.mount_id)?;}
    let stage=tempfile::Builder::new().prefix(".mb-tree-").tempdir_in(&root)?;
    // Never let TempDir recursively clean a suspicious or partial mounted
    // tree. Failures retain the private stage for explicit reconciliation.
    let stage_path=stage.keep();
    let stage_fd=directory(&stage_path)?;
    private_new_stage(&stage_fd,mount.p.mount_id)?;
    let staged=fd_path(&stage_fd).join("tree");
    let count=store.restore_many_limited(&r.identity,&r.backup_id,&r.selections,&staged,r.max_transfer_bps)?;
    let staged_fd=directory(&staged)?;
    private_new_stage(&staged_fd,mount.p.mount_id)?;
    if descriptor_id(&stage_fd)?!=mount.p.mount_id||descriptor_id(&staged_fd)?!=mount.p.mount_id{return Err("Restore staging mount changed".into());}
    let mut entries=0;let mut staged_bytes=0;
    if walk_stage(&staged_fd,mount.p.mount_id,0,&mut entries,&mut staged_bytes,false)?!=count{
     return Err("Staged file count differs from authenticated restore".into());
    }
    let mut stage_members=fs::read_dir(fd_path(&stage_fd))?;
    if !stage_members.next().transpose()?.is_some_and(|e|e.file_name()=="tree")||
       stage_members.next().transpose()?.is_some(){return Err("Unexpected staging members".into());}
    stage_fd.sync_all()?;
    if !same_object(&stage_fd,&directory(&stage_path)?)?||!same_object(&staged_fd,&directory(&staged)?)?{
     return Err("Staging identity changed before publication".into());
    }
    mount.recheck()?;
    let publication=(||->Res<bool>{
    let mut reserved=r.publication=="reserved-directory-v1";
    if !reserved{
     let from=CString::new("tree")?;let to=CString::new(r.filename.as_str())?;
     let rc=unsafe{libc::syscall(libc::SYS_renameat2,stage_fd.as_raw_fd(),from.as_ptr(),mount.dir.as_raw_fd(),to.as_ptr(),libc::RENAME_NOREPLACE)};
     if rc!=0{
      let error=std::io::Error::last_os_error();
      // Never downgrade on collision, access error, I/O error or an
      // ambiguous reply. Confirm original stage and absent final name.
      if r.publication!="auto"||!matches!(error.raw_os_error(),Some(libc::EINVAL|libc::EOPNOTSUPP|libc::ENOSYS)){
       return Err("Exclusive tree publish failed; no overwrite fallback".into());
      }
      let still=directory(&staged)?;
      if !same_object(&still,&staged_fd)?{return Err("Rename result uncertain".into());}
      c::absent(&final_path)?;mount.recheck()?;reserved=true;
     }
    }
    if reserved{
     publish_reserved(&mount,&staged_fd,&r.filename,count,staged_bytes,r.max_transfer_bps)?;
    }else{
     stage_fd.sync_all()?;mount.dir.sync_all()?;mount.recheck()?;
     let current=directory(&final_path)?;
     if !same_object(&current,&staged_fd)?{return Err("Published tree identity changed".into());}
    }
    Ok(reserved)
    })();
    // Even a rejected rename or lost exclusive reservation can leave a
    // fully validated private staging copy. Reclaim only that copy, not
    // the destination, after independently rechecking mount and identity.
    // Unknown or changed trees remain private for operator reconciliation.
    let cleanup=(||->Res<()>{
     mount.recheck()?;
     private_fd(&stage_fd,mount.p.mount_id)?;
     if !same_object(&stage_fd,&directory(&stage_path)?)?{return Err("Staging root changed".into());}
     match fs::symlink_metadata(&staged){
      Ok(_)=>{
       private_fd(&staged_fd,mount.p.mount_id)?;
       if !same_object(&staged_fd,&directory(&staged)?)?{return Err("Staged copy changed".into());}
       // A complete read-only validation must precede any deletion.
       let mut entries=0;
       if walk_stage(&staged_fd,mount.p.mount_id,0,&mut entries,&mut 0,false)?!=count{
        return Err("Staging cleanup validation count changed".into());
       }
       let mut entries=0;
       if walk_stage(&staged_fd,mount.p.mount_id,0,&mut entries,&mut 0,true)?!=count{
        return Err("Staging cleanup count changed".into());
       }
       if !same_object(&staged_fd,&directory(&staged)?)?{return Err("Staged copy replaced".into());}
       fs::remove_dir(&staged)?;
      }
      Err(e) if e.kind()==std::io::ErrorKind::NotFound=>{
       // The staged tree was moved, or is no longer visible. Never
       // traverse the destination; remove only an empty stage below.
      }
      Err(e)=>return Err(e.into()),
     }
     stage_fd.sync_all()?;
     if !same_object(&stage_fd,&directory(&stage_path)?)?{return Err("Staging root replaced".into());}
     fs::remove_dir(&stage_path)?;mount.dir.sync_all()?;mount.recheck()?;Ok(())
    })();
    let reserved=match (publication,cleanup){
     (Ok(mode),Ok(()))=>mode,
     (Err(e),Ok(()))=>return Err(e),
     (Ok(_),Err(_))=>return Err("Tree published; private staging cleanup uncertain, inspect target and do not retry".into()),
     (Err(_),Err(_))=>return Err("Tree publication rejected or uncertain; private stage retained, inspect target and do not retry".into()),
    };
    Ok(json!({"plugin":provider,"direction":"r-out","operation":"tree-restore-v1","id":r.backup_id,"restored_members":count,"max_transfer_bps":r.max_transfer_bps,"create_only":true,"verified":true,"ordinary_posix_directory":mount.p.local_directory,"repair_before_restore":r.repair_before_restore,
       "publication":if reserved{"reserved-directory-v1"}else{"atomic-rename"},"atomic_directory_visibility":!reserved,
       "completion_marker":if reserved{Some(COMPLETE)}else{None}}))
   }
   _=>Err("Tree operation supports B-In or R-Out only".into())
  }
 }
 #[cfg(test)]
 mod reservation_tests{
  use super::*;
  use std::{os::unix::fs::symlink,sync::{Arc,Barrier}};
  fn private_temp()->tempfile::TempDir{
   let temp=tempfile::tempdir().unwrap();
   // Explicitly exercise the production fresh-stage privacy helper with
   // a non-private initial mode; do not alter global process umask.
   fs::set_permissions(temp.path(),fs::Permissions::from_mode(0o755)).unwrap();
   let dir=directory(temp.path()).unwrap();let id=descriptor_id(&dir).unwrap();
   private_new_stage(&dir,id).unwrap();
   assert_eq!(dir.metadata().unwrap().mode()&0o777,0o700);
   temp
  }
  #[test]
  fn archive_and_metadata_role_scope_and_names(){
   assert!(archive_name("backup-a.tar.gz.age"));
   for bad in ["../backup.tar.gz.age","a/b.tar.gz.age",".hidden.tar.gz.age","a..b.tar.gz.age","backup.age"]{assert!(!archive_name(bad));}
   assert!(pax_provider("cephfs"));assert!(!pax_provider("gpfs"));assert!(pax_provider("posix"));
   for (role,op) in [(1,"archive-backup-v1"),(2,"archive-recover-v1"),(3,"metadata-restore-v1"),(4,"metadata-backup-v1")]{
    assert!(extended("nfs",&["nfs"],role,op,b"{}").unwrap_err().to_string().contains("Wrong signed filesystem"));
   }
  }
  #[test]
  fn bounded_archive_copy_counts_actual_bytes_and_rejects_growth(){
   let mut budget=StreamBudget::new(None).unwrap();let mut output=Vec::new();let mut p=PublicationProgress::new(4);
   let sha=exact_copy(&mut &b"data"[..],&mut output,4,&mut budget,&mut p).unwrap();
   assert_eq!(output,b"data");assert_eq!(p.done,4);assert_eq!(sha.as_slice(),Sha256::digest(b"data").as_slice());
   let mut p=PublicationProgress::new(4);
   assert!(exact_copy(&mut &b"extra"[..],&mut Vec::new(),4,&mut budget,&mut p).is_err());
  }
  #[test]
  fn guarded_tree_rejects_missing_coordinator_before_mount_access(){
   let body=json!({"operation":"tree-backup-v1","profile":"/missing/profile","root":"/missing/store","identity":"/missing/key",
     "storage_id":"a".repeat(64),"label":"test","namespace":"files","lease_guard_required":true});
   assert!(run("posix",&["ext4"],1,&serde_json::to_vec(&body).unwrap()).unwrap_err().to_string().contains("checkpoint channel"));
  }
  #[test]
  fn invalid_rate_denied_before_mount_or_store_access(){
   for rate in [0,1,1023] {
    let b=json!({"operation":"tree-backup-v1","profile":"/missing/profile","root":"/missing/store","identity":"/missing/key",
      "storage_id":"a".repeat(64),"label":"test","namespace":"files","max_transfer_bps":rate});
    let r=json!({"operation":"tree-restore-v1","profile":"/missing/profile","root":"/missing/store","identity":"/missing/key",
      "storage_id":"a".repeat(64),"backup_id":"b".repeat(64),"filename":"restored-new","confirm":"unused","max_transfer_bps":rate});
    for (role,body) in [(1,b),(4,r)] {
     let error=run("posix",&["ext4"],role,&serde_json::to_vec(&body).unwrap()).unwrap_err();
     assert!(error.to_string().contains("Transfer cap must be >=1024 bytes/s"));
    }
   }
  }
  #[test]
  fn exclusive_reservation_never_reopens_existing_or_symlink(){
   let temp=private_temp();
   let parent=directory(temp.path()).unwrap();let id=descriptor_id(&parent).unwrap();
   let target=mkdir_exclusive(&parent,OsStr::new("new"),id).unwrap();
   let original=target.metadata().unwrap().ino();
   assert!(mkdir_exclusive(&parent,OsStr::new("new"),id).is_err());
   assert_eq!(fs::metadata(temp.path().join("new")).unwrap().ino(),original);
   symlink(temp.path().join("new"),temp.path().join("link")).unwrap();
   assert!(mkdir_exclusive(&parent,OsStr::new("link"),id).is_err());
   fs::set_permissions(temp.path(),fs::Permissions::from_mode(0o755)).unwrap();
   assert!(mkdir_exclusive(&parent,OsStr::new("shared"),id).is_err());
   assert!(!temp.path().join("shared").exists());
   fs::set_permissions(temp.path(),fs::Permissions::from_mode(0o700)).unwrap();
  }
  #[test]
  fn concurrent_mkdir_has_exactly_one_winner(){
   let temp=private_temp();
   let parent=Arc::new(directory(temp.path()).unwrap());let id=descriptor_id(&parent).unwrap();
   let barrier=Arc::new(Barrier::new(2));
   let run=|p:Arc<File>,b:Arc<Barrier>|std::thread::spawn(move||{
    b.wait();mkdir_exclusive(&p,OsStr::new("one"),id).is_ok()
   });
   let a=run(parent.clone(),barrier.clone());let b=run(parent,barrier);
   assert_ne!(a.join().unwrap(),b.join().unwrap());
   assert_eq!(fs::read_dir(temp.path()).unwrap().count(),1);
  }
  #[test]
  fn durable_stage_checks_count_and_refuses_links_before_publication(){
   let temp=private_temp();
   let parent=directory(temp.path()).unwrap();let id=descriptor_id(&parent).unwrap();
   let src=mkdir_exclusive(&parent,OsStr::new("src"),id).unwrap();
   let child=mkdir_exclusive(&src,OsStr::new("nested"),id).unwrap();
   fs::write(fd_path(&child).join("proof"),b"verified").unwrap();
   fs::write(fd_path(&src).join("empty"),b"").unwrap();
   assert_eq!(walk_stage(&src,id,0,&mut 0,&mut 0,false).unwrap(),2);
   let outside=temp.path().join("outside");fs::write(&outside,b"untouched").unwrap();
   let link=fd_path(&src).join("link");
   symlink(&outside,&link).unwrap();
   assert!(walk_stage(&src,id,0,&mut 0,&mut 0,false).is_err());
   fs::remove_file(&link).unwrap();
   fs::hard_link(&outside,&link).unwrap();
   assert!(walk_stage(&src,id,0,&mut 0,&mut 0,false).is_err());
   fs::remove_file(&link).unwrap();
   mkdir_exclusive(&src,OsStr::new(COMPLETE),id).unwrap();
   assert!(walk_stage(&src,id,0,&mut 0,&mut 0,false).is_err());
   fs::remove_dir(fd_path(&src).join(COMPLETE)).unwrap();
   assert_eq!(walk_stage(&src,id,0,&mut 0,&mut 0,true).unwrap(),2);
   assert_eq!(fs::read_dir(fd_path(&src)).unwrap().count(),0);
   assert_eq!(fs::read(&outside).unwrap(),b"untouched");
  }
  #[test]
  fn copy_readback_and_collision_leave_no_completion_marker(){
   let temp=private_temp();
   let parent=directory(temp.path()).unwrap();let id=descriptor_id(&parent).unwrap();
   let src=mkdir_exclusive(&parent,OsStr::new("src"),id).unwrap();
   let dst=mkdir_exclusive(&parent,OsStr::new("dst"),id).unwrap();
   let nested=mkdir_exclusive(&src,OsStr::new("nested"),id).unwrap();
   fs::write(fd_path(&nested).join("proof"),b"verified tree bytes").unwrap();
   fs::write(fd_path(&src).join("empty"),b"").unwrap();
   assert_eq!(copy_tree(&src,&dst,id,0,&mut StreamBudget::new(Some(1024*1024)).unwrap(),&mut PublicationProgress::new(0)).unwrap(),2);
   assert_eq!(fs::read(fd_path(&dst).join("nested/proof")).unwrap(),b"verified tree bytes");
   assert!(copy_tree(&src,&dst,id,0,&mut StreamBudget::new(Some(1024*1024)).unwrap(),&mut PublicationProgress::new(0)).is_err());
   assert!(!fd_path(&dst).join(COMPLETE).exists());
   assert_eq!(fs::read(fd_path(&dst).join("nested/proof")).unwrap(),b"verified tree bytes");
   let rejected=mkdir_exclusive(&parent,OsStr::new("rejected"),id).unwrap();
   symlink(fd_path(&nested).join("proof"),fd_path(&src).join("hostile")).unwrap();
   assert!(copy_tree(&src,&rejected,id,0,&mut StreamBudget::new(None).unwrap(),&mut PublicationProgress::new(0)).is_err());
   assert!(!fd_path(&rejected).join(COMPLETE).exists());
   assert!(rejected.metadata().unwrap().is_dir());
   fs::remove_file(fd_path(&src).join("hostile")).unwrap();
   mkdir_exclusive(&src,OsStr::new(COMPLETE),id).unwrap();
   let collision=mkdir_exclusive(&parent,OsStr::new("collision"),id).unwrap();
   assert!(copy_tree(&src,&collision,id,0,&mut StreamBudget::new(None).unwrap(),&mut PublicationProgress::new(0)).is_err());
   assert!(!fd_path(&collision).join(COMPLETE).exists());
  }
 }
}
#[cfg(test)]mod tests{
 use super::*;
 fn deny(_: &str,_:&[&str],_:u32,_:&[u8])->Res<Value>{Err("exact fallback".into())}
 #[test]fn unknown_and_wrong_role_never_fall_back(){
  assert!(dispatch("posix",&["ext4"],2,br#"{"operation":"tree-backup-v1"}"#,deny).is_err());
  assert!(dispatch("posix",&["ext4"],1,br#"{"operation":"unknown"}"#,deny).is_err());
  assert!(dispatch("posix",&["ext4"],1,b"{}",deny).is_err());
 }
}
