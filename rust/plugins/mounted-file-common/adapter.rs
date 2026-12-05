//! Exact pre-mounted file transport. No mount orchestration, whole-tree claim,
//! credential discovery, overwrite, remote deletion or automatic fallback.
use serde::Deserialize;
use serde_json::{json,Value};
use std::path::PathBuf;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct Profile{provider:String,mount:PathBuf,source:String,fs_type:String,snapshot_attested:bool,
    #[serde(default)]access:Option<String>,#[serde(default)]expected_mount_id:Option<u64>}
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct Request{profile:PathBuf,filename:String,bytes:u64,sha256:String,
    destination:Option<PathBuf>,archive:Option<PathBuf>,identity:Option<PathBuf>,
    recipient:Option<String>,confirm:Option<String>}
fn valid_name(s:&str)->bool{
    !s.is_empty()&&s.len()<=150&&!s.starts_with('.')&&!s.contains("..")&&
        s.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'.'|b'-'|b'_'))
}
fn role_access(role:u32)->Option<&'static str>{match role{1=>Some("backup-read"),2=>Some("archive-write"),3=>Some("recovery-read"),4=>Some("restore-write"),_=>None}}
fn dcache_mount_options(options:&str)->bool{
    let mut fields=options.split(',');
    // Require explicit authenticated privacy, pinned v4.1 and hard mount.
    // Kernel mount metadata is evidence of transport, NOT dCache identity.
    let flags:Vec<_>=fields.by_ref().collect();
    flags.iter().filter(|x|x.starts_with("vers=")).copied().eq(["vers=4.1"])&&
        flags.iter().filter(|x|x.starts_with("sec=")).copied().eq(["sec=krb5p"])&&
        flags.contains(&"hard")&&!flags.iter().any(|x|matches!(*x,"soft"|"softerr"|"softreval"))
}
fn provider_scope(provider:&str,p:&Profile,role:u32)->Result<()>{
    if p.access.as_deref().is_some_and(|a|Some(a)!=role_access(role))||p.expected_mount_id==Some(0){
        return Err("Mounted profile role or mount ID mismatch".into());
    }
    if provider=="dcache"{
        if p.access.as_deref()!=role_access(role)||p.expected_mount_id.is_none()||p.fs_type!="nfs4"||
            !p.source.split_once(":/").is_some_and(|(host,namespace)|
                host.contains('.')&&host.len()<=253&&host.split('.').all(|label|
                    !label.is_empty()&&label.len()<=63&&label.as_bytes()[0].is_ascii_alphanumeric()&&
                    label.as_bytes()[label.len()-1].is_ascii_alphanumeric()&&
                    label.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'-'))&&
                host.bytes().any(|b|b.is_ascii_alphabetic())&&
                !namespace.is_empty()&&namespace.split('/').all(|c|!c.is_empty()&&c!="."&&c!=".."&&
                    c.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'-'|b'_'|b'.')))){
            return Err("dCache requires explicit NFSv4.1 door FQDN/export, role and mount ID".into());
        }
    }
    if matches!(provider,"daos"|"xrootd"){
        if p.access.as_deref()!=role_access(role)||p.expected_mount_id.is_none(){
            return Err("New HPC provider requires role and explicit mount ID".into());
        }
        let source_ok=if provider=="daos"{p.source=="dfuse"&&p.fs_type=="fuse.daos"}else{
            p.source.split_once(":/eos/").is_some_and(|(host,namespace)|
                !host.is_empty()&&host.len()<=253&&host.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'.'|b'-'))&&
                namespace.split('/').all(|c|c!="."&&c!="..")&&
                namespace.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'/'|b'-'|b'_'|b'.')))&&
                matches!(p.fs_type.as_str(),"fuse.eos"|"fuse.eosx"|"fuse.eosxd")
        };
        if !source_ok{return Err("Explicit provider-specific FUSE source and subtype required".into());}
    }
    Ok(())
}
fn check_role(role:u32,r:&Request)->Result<()>{
    if !valid_name(&r.filename)||r.bytes==0||r.bytes>(if matches!(role,1|4){8*1024*1024}else{16*1024*1024}){
        return Err("Exact bounded flat file required".into());
    }
    let valid=match role{
        1=>r.destination.is_some()&&r.recipient.is_some()&&r.identity.is_none()&&r.archive.is_none()&&r.confirm.is_none(),
        3=>r.destination.is_some()&&r.identity.is_some()&&r.recipient.is_none()&&r.archive.is_none()&&r.confirm.is_none()&&r.filename.ends_with(".age"),
        2|4=>r.destination.is_none()&&r.identity.is_some()&&r.archive.is_some()&&r.recipient.is_none()&&r.confirm.is_some()&&
            (if role==2{r.filename.starts_with("archive-")&&r.filename.ends_with(".age")}else{r.filename.starts_with("restored-")}),
        _=>false
    };
    if !valid{return Err("Invalid mounted file role or credentials".into());}
    let paths=[Some(&r.profile),r.destination.as_ref(),r.archive.as_ref(),r.identity.as_ref()];
    for (i,p) in paths.iter().enumerate(){if let Some(p)=p{
        if paths[..i].iter().flatten().any(|q|q==p){return Err("Profile, archive, identity and destination must be distinct".into());}
    }}
    Ok(())
}
#[cfg(target_os="linux")]
#[path="../database-snapshot-common/linux.rs"]mod common;
#[cfg(target_os="linux")]
mod linux{
    use super::*;
    use std::{fs::{self,File,OpenOptions},io::{Cursor,Write},os::{fd::AsRawFd,unix::fs::{MetadataExt,OpenOptionsExt}},path::Path,process::Command};
    use zeroize::Zeroizing;
    use multi_backup_core::{cloud_drive,https_object,protected_config,plugin_diagnostics::{self as diag,Phase}};
    use crate::adapter::common as c;
    fn mount_id(file:&File)->Result<u64>{
        let info=fs::read_to_string(format!("/proc/self/fdinfo/{}",file.as_raw_fd()))?;
        Ok(info.lines().find_map(|l|l.strip_prefix("mnt_id:")).ok_or("Missing descriptor mount ID")?.trim().parse()?)
    }
    fn evidence(p:&Profile,write:bool)->Result<u64>{
        if !c::safe_path(&p.mount)||p.mount.canonicalize()?!=p.mount||
            ["/dev","/proc","/sys","/etc","/boot","/usr","/run"].iter().any(|d|p.mount.starts_with(d))||
            !fs::symlink_metadata(&p.mount)?.is_dir(){
            return Err("Canonical non-system mount required".into());
        }
        let mut cmd=Command::new("/usr/bin/findmnt");
        cmd.env_clear().env("PATH","/usr/bin:/bin").args(["--json","--mountpoint"]).arg(&p.mount)
            .args(["--output","ID,TARGET,SOURCE,FSTYPE,OPTIONS"]);
        let raw=c::run(cmd)?;
        let v:Value=serde_json::from_slice(&raw)?;
        let rows=v["filesystems"].as_array().filter(|a|a.len()==1).ok_or("Ambiguous exact mount")?;
        let row=&rows[0];
        let opts=row["options"].as_str().ok_or("Missing mount flags")?;
        if p.provider=="dcache"&&!dcache_mount_options(opts){
            return Err("dCache requires hard NFSv4.1 with Kerberos privacy (sec=krb5p)".into());
        }
        if row["target"].as_str()!=p.mount.to_str()||row["source"].as_str()!=Some(p.source.as_str())||
           row["fstype"].as_str()!=Some(p.fs_type.as_str())||
           !opts.split(',').any(|v|v==(if write{"rw"}else{"ro"})){
            return Err("Mount source, type or read/write evidence differs".into());
        }
        let id=row["id"].as_u64().or_else(||row["id"].as_str().and_then(|s|s.parse().ok())).ok_or("Missing mount ID")?;
        if id==0||p.expected_mount_id.is_some_and(|expected|expected!=id){return Err("Pinned mount ID differs".into());}
        Ok(id)
    }
    struct Mounted{p:Profile,dir:File,root:PathBuf,id:u64,dev:u64,ino:u64}
    impl Mounted{
        fn open(p:Profile,write:bool)->Result<Self>{
            let id=evidence(&p,write)?;
            let dir=OpenOptions::new().read(true).custom_flags(libc::O_DIRECTORY|libc::O_NOFOLLOW).open(&p.mount)?;
            let m=dir.metadata()?;
            if mount_id(&dir)?!=id||evidence(&p,write)?!=id{return Err("Mount changed during open".into());}
            let root=PathBuf::from(format!("/proc/self/fd/{}",dir.as_raw_fd()));
            let v=Self{p,dir,root,id,dev:m.dev(),ino:m.ino()};
            v.recheck(write)?;Ok(v)
        }
        fn recheck(&self,write:bool)->Result<()>{
            let m=fs::metadata(&self.p.mount)?;
            if mount_id(&self.dir)?!=self.id||evidence(&self.p,write)?!=self.id||
                m.dev()!=self.dev||m.ino()!=self.ino{return Err("Mount identity changed".into());}
            Ok(())
        }
        fn separate(&self,path:&Path)->Result<()>{
            let parent=c::parent(path)?;
            if parent.starts_with(&self.p.mount)||self.p.mount.starts_with(path){
                return Err("Private local path must be separate from mounted endpoint".into());
            }
            // Deny aliases on the same filesystem/subtree by checking the
            // actual descriptor mount ID for the local parent.
            let d=OpenOptions::new().read(true).custom_flags(libc::O_DIRECTORY|libc::O_NOFOLLOW).open(parent)?;
            if mount_id(&d)?==self.id||d.metadata()?.dev()==self.dev{return Err("Private local path is on selected filesystem".into());}
            Ok(())
        }
        fn read(&self,name:&str)->Result<File>{
            if !valid_name(name){return Err("Invalid flat name".into());}
            let f=OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK).open(self.root.join(name))?;
            if !f.metadata()?.is_file()||mount_id(&f)?!=self.id{return Err("Expected ordinary file on pinned mount".into());}
            Ok(f)
        }
        fn publish(&self,name:&str,data:&[u8],sha:&str)->Result<()>{
            self.recheck(true)?;
            // No fallback to overwrite or path-based operations after a lost
            // mount. Failed writes leave an unresolved new object for manual
            // reconciliation. Never automatically delete remote files.
            let mut out=OpenOptions::new().write(true).create_new(true).mode(0o600).custom_flags(libc::O_NOFOLLOW)
                .open(self.root.join(name))?;
            if mount_id(&out)?!=self.id||!out.metadata()?.is_file(){return Err("Wrong destination mount".into());}
            https_object::pinned_copy(Cursor::new(data),&mut out,data.len() as u64,sha)?;
            out.sync_all()?;drop(out);self.dir.sync_all()?;
            https_object::pinned_copy(self.read(name)?,std::io::sink(),data.len() as u64,sha)?;
            self.recheck(true)?;Ok(())
        }
    }
    fn key(m:&Mounted,path:&Path)->Result<()>{
        m.separate(path)?;
        let _guard=Zeroizing::new(protected_config::read_owner_only(path,65536)?);Ok(())
    }
    pub fn run(provider:&str,types:&[&str],role:u32,r:Request)->Result<Value>{
        let p:Profile=c::profile(&r.profile)?;
        provider_scope(provider,&p,role)?;
        let write=matches!(role,2|4);
        if p.provider!=provider||!types.contains(&p.fs_type.as_str())||p.source.is_empty()||p.source.len()>1024||
            p.source.chars().any(|x|x.is_control())||(!write&&!p.snapshot_attested){
            return Err("Signed provider, exact filesystem and explicit read-only consistency attestation required".into());
        }
        let sha=cloud_drive::backup_digest(&r.sha256)?;
        let m=Mounted::open(p,write)?;m.separate(&r.profile)?;
        if let Some(i)=r.identity.as_deref(){key(&m,i)?;}
        diag::observe(Phase::Transfer,Some(provider),||{
            if !write{
                let dest=r.destination.as_deref().ok_or("Missing destination")?;
                m.separate(dest)?;let parent=cloud_drive::private_new_target(dest)?;c::absent(dest)?;
                let stage=tempfile::tempdir_in(parent)?;let sealed=stage.path().join("sealed.age");
                let f=m.read(&r.filename)?;
                if f.metadata()?.len()!=r.bytes{return Err("Pinned source length differs".into());}
                let receipt=if role==1{
                    let (n,d)=https_object::encrypt_reader(f,r.bytes,&sha,r.recipient.as_deref().ok_or("Missing recipient")?,&sealed)?;
                    json!({"ciphertext_bytes":n,"ciphertext_sha256":d,"encrypted":true})
                }else{
                    https_object::recover_reader(f,r.bytes,&sha,r.identity.as_deref().ok_or("Missing identity")?,&sealed)?;
                    json!({"ciphertext_bytes":r.bytes,"ciphertext_sha256":sha,"age_authenticated":true})
                };
                // Independent re-read detects a changed source, then verify
                // the original mount before local create-only publication.
                https_object::pinned_copy(m.read(&r.filename)?,std::io::sink(),r.bytes,&sha)?;
                m.recheck(false)?;
                File::open(&sealed)?.sync_all()?;fs::hard_link(&sealed,dest)?;File::open(parent)?.sync_all()?;
                let mut receipt=receipt;receipt["plugin"]=json!(provider);receipt["direction"]=json!(if role==1{"b-in"}else{"r-in"});receipt["read_only"]=json!(true);
                Ok(receipt)
            }else{
                let archive=r.archive.as_deref().ok_or("Missing archive")?;let id=r.identity.as_deref().ok_or("Missing identity")?;
                m.separate(archive)?;
                // Check owner, single link and size on the opened ciphertext
                // descriptor before passing it to shared age primitives.
                let input=cloud_drive::private_cipher(archive)?;
                let meta=input.metadata()?;
                if meta.uid()!=unsafe{libc::geteuid()}||meta.nlink()!=1||meta.mode()&0o077!=0||
                    meta.len()==0||meta.len()>16*1024*1024{
                    return Err("Expected bounded owner-private single-link ciphertext".into());
                }
                if archive.extension().and_then(|s|s.to_str())!=Some("age")||r.confirm.as_deref()!=Some(format!("NEW-MOUNT:{}:{}:{}",provider,m.id,r.filename).as_str()){
                    return Err("Exact new target and mount ID confirmation required".into());
                }
                let data=if role==4{cloud_drive::decrypt_pinned_raw(archive,id,r.bytes,&sha)?}else{
                    let mut data=Zeroizing::new(Vec::with_capacity(r.bytes as usize));
                    https_object::pinned_copy(cloud_drive::private_cipher(archive)?,&mut *data,r.bytes,&sha)?;
                    let stage=tempfile::tempdir_in(c::parent(archive)?)?;
                    let verified=stage.path().join("verified.age");
                    let mut f=cloud_drive::create_private_cipher(&verified)?;f.write_all(&data)?;f.sync_all()?;drop(f);
                    cloud_drive::auth_age(&verified,id)?;data
                };
                m.publish(&r.filename,&data,&sha)?;
                Ok(json!({"plugin":provider,"direction":if role==2{"b-out"}else{"r-out"},"bytes":r.bytes,
                    "sha256":sha,"encrypted":role==2,"create_only":true,"readback_verified":true}))
            }
        })
    }
}
pub fn execute(provider:&str,types:&[&str],role:u32,body:&[u8])->Result<Value>{
    let r:Request=serde_json::from_slice(body)?;check_role(role,&r)?;
    #[cfg(target_os="linux")]{linux::run(provider,types,role,r)}
    #[cfg(not(target_os="linux"))]{let _=(provider,types,r);Err("Mounted file task requires Linux".into())}
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn names_are_flat(){for n in ["","../a","a/b","a\\b",".hidden","a..b","a\n"]{assert!(!valid_name(n));}assert!(valid_name("archive-test.age"));}
    #[test]fn hpc_roles_and_mount_id_are_pinned(){
        let mut p:Profile=serde_json::from_value(json!({"provider":"daos","mount":"/mnt/daos",
            "source":"dfuse","fs_type":"fuse.daos","snapshot_attested":true,
            "access":"backup-read","expected_mount_id":42})).unwrap();
        assert!(provider_scope("daos",&p,1).is_ok());
        assert!(provider_scope("daos",&p,2).is_err());
        p.expected_mount_id=None;assert!(provider_scope("daos",&p,1).is_err());
        p.expected_mount_id=Some(42);p.fs_type="ext4".into();assert!(provider_scope("daos",&p,1).is_err());
        p.provider="xrootd".into();p.fs_type="fuse.eosxd".into();p.source="eos.example.invalid:/eos/data".into();
        assert!(provider_scope("xrootd",&p,1).is_ok());
        p.fs_type="fuse".into();assert!(provider_scope("xrootd",&p,1).is_err());
        p.fs_type="fuse.eosxd".into();p.source="eos.example.invalid:/eos/../etc".into();
        assert!(provider_scope("xrootd",&p,1).is_err());
    }
    #[test]fn dcache_requires_explicit_private_nfs41_scope(){
        let mut p:Profile=serde_json::from_value(json!({"provider":"dcache","mount":"/mnt/dcache",
            "source":"door.example.invalid:/pnfs/example/data","fs_type":"nfs4","snapshot_attested":true,
            "access":"backup-read","expected_mount_id":42})).unwrap();
        assert!(provider_scope("dcache",&p,1).is_ok());
        assert!(provider_scope("dcache",&p,2).is_err());
        p.expected_mount_id=None;assert!(provider_scope("dcache",&p,1).is_err());
        p.expected_mount_id=Some(42);p.source="door.example.invalid:/pnfs/../data".into();
        assert!(provider_scope("dcache",&p,1).is_err());
        p.source="10.0.0.1:/pnfs/data".into();assert!(provider_scope("dcache",&p,1).is_err());
        p.source="door.example.invalid:/pnfs/data".into();p.fs_type="nfs".into();
        assert!(provider_scope("dcache",&p,1).is_err());
        assert!(dcache_mount_options("ro,vers=4.1,hard,sec=krb5p"));
        for options in ["ro,vers=4.1,hard,sec=sys","ro,vers=4.0,hard,sec=krb5p",
            "ro,vers=4.1,soft,sec=krb5p","rw,vers=4.1,hard,sec=krb5p,sec=sys",
            "ro,vers=4.1,hard,sec=krb5p,softreval"]{assert!(!dcache_mount_options(options));}
    }
    #[test]fn role_fields_are_exclusive(){
        let mut r:Request=serde_json::from_value(json!({"profile":"/x/p","filename":"x","bytes":3,"sha256":"a","destination":"/x/new.age","recipient":"age1key"})).unwrap();
        assert!(check_role(1,&r).is_ok());assert!(check_role(3,&r).is_err());
        r.destination=Some(r.profile.clone());assert!(check_role(1,&r).is_err());
        r.destination=Some("/x/new.age".into());r.identity=Some("/x/key".into());assert!(check_role(1,&r).is_err());
    }
}
