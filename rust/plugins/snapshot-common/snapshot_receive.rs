//! Trusted full native snapshot recovery. Authenticated independent digest
//! and native stream type checked BEFORE invoking receive. No force, rollback,
//! destructive cleanup, automatic mount or incremental receive.
use crate::{cloud_drive::{backup_digest,private_cipher,create_private_cipher},
    https_object::pinned_copy,snapshot_send::{part,guid,uuid,output}};
use serde::Deserialize;
use serde_json::{json,Value};
use sha2::{Digest,Sha256};
use std::{fs,io::{Read,Write},path::{Path,PathBuf},process::{Child,Command,Stdio}};
use zeroize::Zeroizing;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
const MAX:u64=32*1024*1024*1024;
#[derive(Deserialize)]
#[serde(deny_unknown_fields,tag="provider",rename_all="lowercase")]
pub enum Target{
    Zfs{pool_guid:String,parent:String,parent_guid:String,dataset:String,source_snapshot:String,snapshot_guid:String},
    Btrfs{mount:PathBuf,filesystem_uuid:String,source_subvolume:String,source_uuid:String}
}
fn absent_zfs(name:&str)->Result<()>{
    let (parent,_)=name.rsplit_once('/').ok_or("Expected new child dataset")?;
    let children=output("zfs",&["list","-H","-o","name","-r","-d","1",parent])?;
    if children.lines().any(|l|l.trim()==name){return Err("ZFS destination already exists".into())}
    Ok(())
}
impl Target{
    pub fn load(path:&Path)->Result<Self>{
        let raw=Zeroizing::new(crate::protected_config::read_owner_only(path,16384)?);
        let p:Self=serde_json::from_slice(&raw)?;p.check()?;Ok(p)
    }
    fn check(&self)->Result<()>{
        if !cfg!(target_os="linux"){return Err("Native snapshot receive requires Linux".into())}
        match self{
            Self::Zfs{pool_guid,parent,parent_guid,dataset,source_snapshot,snapshot_guid}=>{
                let (s,t)=source_snapshot.split_once('@').ok_or("Exact source snapshot required")?;
                if !guid(pool_guid)||!guid(parent_guid)||!guid(snapshot_guid)||!parent.contains('/')||
                    !parent.split('/').all(part)||!dataset.strip_prefix(&format!("{parent}/")).is_some_and(|s|part(s)&&s.starts_with("restored-"))||
                    !s.contains('/')||!s.split('/').all(part)||!part(t)||source_snapshot.len()>255{
                    return Err("Exact source snapshot GUID and new child restored-* dataset under dedicated parent required".into())
                }
            },
            Self::Btrfs{mount,filesystem_uuid,source_subvolume,source_uuid}=>{
                if !mount.is_absolute()||mount==Path::new("/")||!uuid(filesystem_uuid)||!uuid(source_uuid)||!part(source_subvolume)||
                    mount.to_str().is_none(){return Err("Dedicated Btrfs mount and exact source subvolume UUID/name required".into())}
            }
        }
        Ok(())
    }
    fn confirmation(&self)->String{match self{
        Self::Zfs{pool_guid,parent_guid,dataset,snapshot_guid,..}=>format!("NEW-ZFS-RECEIVE:{pool_guid}:{parent_guid}:{dataset}:{snapshot_guid}"),
        Self::Btrfs{filesystem_uuid,source_subvolume,source_uuid,..}=>format!("NEW-BTRFS-RECEIVE:{filesystem_uuid}:{source_subvolume}:{source_uuid}")
    }}
    fn prove(&self,archive:&Path,identity:&Path)->Result<()>{
        self.check()?;
        match self{
            Self::Zfs{pool_guid,parent,parent_guid,dataset,..}=>{
                let pool=parent.split('/').next().ok_or("Missing pool")?;
                if output("zpool",&["get","-H","-o","value","guid",pool])?.trim()!=pool_guid||
                   output("zfs",&["get","-H","-p","-o","value","guid",parent])?.trim()!=parent_guid||
                   output("zfs",&["get","-H","-o","value","type",parent])?.trim()!="filesystem"||
                   output("zfs",&["get","-H","-o","value","mountpoint",parent])?.trim()!="none"||
                   output("zfs",&["get","-H","-o","value","canmount",parent])?.trim()!="off"{
                    return Err("Dedicated ZFS parent identity and nonmountable policy not proven".into())
                }
                absent_zfs(dataset)?;
            },
            Self::Btrfs{mount,filesystem_uuid,..}=>{
                if mount.canonicalize()?!=*mount||archive.canonicalize()?.starts_with(mount)||identity.canonicalize()?.starts_with(mount){
                    return Err("Btrfs receive root must be canonical and separate from key/archive".into())
                }
                #[cfg(unix)]{
                    use std::os::unix::fs::MetadataExt;
                    let m=fs::symlink_metadata(mount)?;
                    if !m.is_dir()||m.uid()!=0||m.mode()&0o077!=0{
                        return Err("Btrfs receive mount must be root-owned 0700".into())
                    }
                }
                let s=mount.to_str().ok_or("Invalid mount")?;
                let f=output("findmnt",&["-n","-M",s,"-o","FSTYPE,UUID,FSROOT,OPTIONS"])?;
                let v:Vec<_>=f.split_whitespace().collect();
                if v.len()!=4||v[0]!="btrfs"||v[1]!=filesystem_uuid||v[2]!="/"||
                   !["rw","nodev","nosuid","noexec"].iter().all(|n|v[3].split(',').any(|v|v==*n))||
                   !output("btrfs",&["subvolume","list","-a",s])?.trim().is_empty()||
                   fs::read_dir(mount)?.next().is_some(){
                    return Err("Btrfs requires an empty dedicated top-level filesystem mounted rw,nodev,nosuid,noexec".into())
                }
            }
        }Ok(())
    }
    fn command(&self)->Command{
        match self{
            Self::Zfs{dataset,..}=>{
                let mut c=Command::new("zfs");
                c.args(["receive","-u","-o","mountpoint=none","-o","canmount=off","-o","readonly=on","-o","exec=off","-o","setuid=off","-o","devices=off",dataset]);c
            },
            Self::Btrfs{mount,..}=>{let mut c=Command::new("btrfs");c.args(["receive","--chroot","-e"]).arg(mount);c}
        }
    }
    fn after(&self)->Result<Value>{
        match self{
            Self::Zfs{dataset,source_snapshot,snapshot_guid,..}=>{
                let (_,tag)=source_snapshot.split_once('@').ok_or("Missing source tag")?;
                if output("zfs",&["get","-H","-p","-o","value","guid",&format!("{dataset}@{tag}")])?.trim()!=snapshot_guid{
                    return Err("Received ZFS snapshot GUID differs".into())
                }
                for (prop,value) in [("readonly","on"),("canmount","off"),("mountpoint","none"),("mounted","no"),("exec","off"),("setuid","off"),("devices","off")]{
                    if output("zfs",&["get","-H","-o","value",prop,dataset])?.trim()!=value{return Err("Received ZFS isolation property differs".into())}
                }
                Ok(json!({"plugin":"zfs","direction":"r-out","dataset":dataset,"snapshot_guid":snapshot_guid,"mounted":false,
                    "create_only":true,"native_full_receive":true,"stage":"preview"}))
            },
            Self::Btrfs{mount,source_subvolume,source_uuid,..}=>{
                let dest=mount.join(source_subvolume);
                if !fs::symlink_metadata(&dest)?.is_dir()||dest.canonicalize()?!=dest{
                    return Err("New received subvolume missing".into())
                }
                let s=dest.to_str().ok_or("Invalid received path")?;
                let show=output("btrfs",&["subvolume","show",s])?;
                let ids:Vec<_>=show.lines().filter_map(|l|l.trim().strip_prefix("Received UUID:").map(str::trim)).collect();
                if ids.len()!=1||!ids[0].eq_ignore_ascii_case(source_uuid)||
                    output("btrfs",&["property","get","-ts",s,"ro"])?.trim()!="ro=true"{
                    return Err("Received Btrfs UUID or readonly property differs".into())
                }
                let entries=fs::read_dir(mount)?.collect::<std::io::Result<Vec<_>>>()?;
                if entries.len()!=1||entries[0].path()!=dest{return Err("Unexpected additional receive objects".into())}
                Ok(json!({"plugin":"btrfs","direction":"r-out","subvolume":dest,"received_uuid":source_uuid,"readonly":true,
                    "create_only":true,"native_full_receive":true,"stage":"preview"}))
            }
        }
    }
}
struct HashReader<R>{inner:R,hash:Sha256,n:u64,cap:u64}
impl<R:Read> Read for HashReader<R>{
    fn read(&mut self,buf:&mut[u8])->std::io::Result<usize>{
        let n=self.inner.read(buf)?;
        self.n=self.n.checked_add(n as u64).ok_or_else(||std::io::Error::other("stream length overflow"))?;
        if self.n>self.cap{return Err(std::io::Error::other("stream exceeds attested size"))}
        self.hash.update(&buf[..n]);Ok(n)
    }
}
fn check_zfs(r:&mut impl Read,source:&str,guid:&str)->Result<()>{
    let mut b=[0u8;312];r.read_exact(&mut b)?;
    let magic=u64::from_le_bytes(b[8..16].try_into()?);
    let little=if magic==0x2F5bacbac{true}else if u64::from_be_bytes(b[8..16].try_into()?)==0x2F5bacbac{false}else{return Err("Invalid ZFS stream magic".into())};
    let u32at=|i:usize|{let v:[u8;4]=b[i..i+4].try_into().unwrap();if little{u32::from_le_bytes(v)}else{u32::from_be_bytes(v)}};
    let u64at=|i:usize|{let v:[u8;8]=b[i..i+8].try_into().unwrap();if little{u64::from_le_bytes(v)}else{u64::from_be_bytes(v)}};
    let end=b[56..].iter().position(|v|*v==0).ok_or("Missing ZFS snapshot name terminator")?+56;
    if u32at(0)!=0||(u64at(16)&3)!=1||u64at(48)!=0||u64at(40)!=guid.parse::<u64>()?||
        std::str::from_utf8(&b[56..end])?!=source{
        return Err("Only exact full single ZFS snapshot stream is accepted".into())
    }
    std::io::copy(r,&mut std::io::sink())?;Ok(())
}
fn check_btrfs(r:&mut impl Read,name:&str,id:&str)->Result<()>{
    let mut hdr=[0u8;17];r.read_exact(&mut hdr)?;
    if &hdr[..13]!=b"btrfs-stream\0"||u32::from_le_bytes(hdr[13..].try_into()?)!=1{return Err("Only Btrfs protocol 1 accepted".into())}
    let expected=hex::decode(id.replace('-',""))?;
    let mut first=true;
    loop{
        let mut h=[0u8;10];r.read_exact(&mut h)?;
        let len=u32::from_le_bytes(h[..4].try_into()?) as usize;
        let cmd=u16::from_le_bytes(h[4..6].try_into()?);
        if len>1024*1024||cmd==0||cmd>21||(!first&&matches!(cmd,1|2))||
            matches!(cmd,5|6|7){return Err("Unsupported, multi-subvolume or special-file Btrfs command".into())}
        let mut data=Zeroizing::new(vec![0u8;len]);r.read_exact(&mut data)?;
        if first{
            if cmd!=1{return Err("Only full Btrfs SUBVOL stream accepted".into())}
            let mut off=0;let mut path_seen=false;let mut id_seen=false;
            while off<len{
                if len-off<4{return Err("Truncated Btrfs TLV".into())}
                let typ=u16::from_le_bytes(data[off..off+2].try_into()?);
                let n=u16::from_le_bytes(data[off+2..off+4].try_into()?) as usize;off+=4;
                if n>len-off{return Err("Invalid Btrfs TLV length".into())}
                let value=&data[off..off+n];off+=n;
                match typ{
                    1=>{if id_seen||value!=expected.as_slice(){return Err("Btrfs source UUID mismatch".into())}id_seen=true;},
                    15=>{if path_seen||value!=name.as_bytes(){return Err("Btrfs source name mismatch".into())}path_seen=true;},
                    2=>{if n!=8{return Err("Invalid Btrfs transaction".into())}},
                    _=>return Err("Unexpected Btrfs SUBVOL attribute".into())
                }
            }
            if !id_seen||!path_seen{return Err("Missing Btrfs SUBVOL identity".into())}
            first=false;
        }else if cmd==21{
            let mut extra=[0u8;1];
            if len!=0||r.read(&mut extra)?!=0{return Err("Trailing Btrfs stream data".into())}
            return Ok(())
        }
        // Native receive additionally checks CRC and path semantics. The
        // attested source must be a trusted native B-In, not arbitrary uploads.
    }
}
fn decrypt(cipher:&Path,key:&Path)->Result<Child>{
    Ok(Command::new("age").args(["-d","-i"]).arg(key).arg(cipher).stdin(Stdio::null())
       .stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?)
}
pub fn restore(p:Target,archive:&Path,key:&Path,bytes:u64,sha:&str,cipher_bytes:u64,cipher_sha:&str,confirm:&str)->Result<Value>{
    if bytes==0||bytes>MAX||cipher_bytes==0||cipher_bytes>MAX+16*1024*1024||confirm!=p.confirmation(){
        return Err("Exact new snapshot destination confirmation and bounded source receipts required".into())
    }
    let sha=backup_digest(sha)?;let csha=backup_digest(cipher_sha)?;
    let _=private_cipher(key)?;p.prove(archive,key)?;
    let work=tempfile::tempdir()?;let stable=work.path().join("stable.age");
    let mut f=create_private_cipher(&stable)?;
    pinned_copy(private_cipher(archive)?,&mut f,cipher_bytes,&csha)?;f.sync_all()?;drop(f);
    let mut age=decrypt(&stable,key)?;
    let checked=(||->Result<()>{
        let mut r=HashReader{inner:age.stdout.take().ok_or("Missing age output")?,hash:Sha256::new(),n:0,cap:bytes};
        match &p{
            Target::Zfs{source_snapshot,snapshot_guid,..}=>check_zfs(&mut r,source_snapshot,snapshot_guid)?,
            Target::Btrfs{source_subvolume,source_uuid,..}=>check_btrfs(&mut r,source_subvolume,source_uuid)?
        }
        if r.n!=bytes||hex::encode(r.hash.finalize())!=sha{return Err("Trusted native stream SHA or size differs".into())}
        Ok(())
    })();
    if checked.is_err(){let _=age.kill();}
    let status=age.wait()?;checked?;
    if !status.success(){return Err("Age stream authentication failed before receive".into())}
    p.prove(archive,key)?;
    let mut native=p.command().env("LC_ALL","C").stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
    let mut age=match decrypt(&stable,key){Ok(v)=>v,Err(e)=>{let _=native.kill();let _=native.wait();return Err(e)}};
    let transferred=(||->Result<()>{
        pinned_copy(age.stdout.take().ok_or("Missing age output")?,native.stdin.take().ok_or("Missing native receive input")?,bytes,&sha)
    })();
    if transferred.is_err(){let _=age.kill();let _=native.kill();}
    let ae=age.wait()?;let ne=native.wait()?;transferred?;
    if !ae.success()||!ne.success(){return Err("Native receive unconfirmed; inspect newly created destination; no automatic deletion".into())}
    let mut r=p.after()?;r["source_sha256"]=json!(sha);r["age_authenticated_before_receive"]=json!(true);
    r["plaintext_spool"]=json!(false);Ok(r)
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn full_zfs_header_guards(){
        let mut b=[0u8;312];b[8..16].copy_from_slice(&0x2F5bacbacu64.to_le_bytes());b[16..24].copy_from_slice(&1u64.to_le_bytes());
        b[40..48].copy_from_slice(&123u64.to_le_bytes());b[56..64].copy_from_slice(b"pool/a@s");
        assert!(check_zfs(&mut &b[..],"pool/a@s","123").is_ok());
        b[48]=1;assert!(check_zfs(&mut &b[..],"pool/a@s","123").is_err());
    }
    #[test]fn btrfs_refuses_nonfull(){
        let mut b=b"btrfs-stream\0".to_vec();b.extend(1u32.to_le_bytes());b.extend(0u32.to_le_bytes());b.extend(2u16.to_le_bytes());b.extend(0u32.to_le_bytes());
        assert!(check_btrfs(&mut b.as_slice(),"snap","12345678-1234-1234-1234-123456789abc").is_err());
    }
}
