//! Explicit, operator-fenced Linux SCSI medium-changer operations.
//! No erase, format, raw write, automatic retries or forced unload.
//! A local advisory lock cannot fence other hosts or external tools.
use serde::Serialize;
use std::{collections::{BTreeMap,BTreeSet},fs::{self,File,OpenOptions},
    os::{fd::AsRawFd,unix::fs::{FileTypeExt,MetadataExt,OpenOptionsExt}},
    path::{Path,PathBuf},process::Command};

type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
fn safe_id(s:&str)->bool{
    !s.is_empty()&&s.len()<=128&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b"._-".contains(&b))
}
#[derive(Debug,Clone,PartialEq,Eq,Serialize)]
pub struct Element{pub full:bool,pub barcode:Option<String>}
#[derive(Debug,Clone,PartialEq,Eq,Serialize)]
pub struct Inventory{
    pub drives:BTreeMap<u32,Element>,
    pub slots:BTreeMap<u32,Element>,
    pub import_export:BTreeMap<u32,Element>,
}
impl Inventory{
    fn parse(text:&str)->Result<Self>{
        let mut v=Self{drives:BTreeMap::new(),slots:BTreeMap::new(),import_export:BTreeMap::new()};
        let mut header=None;
        let mut barcodes=BTreeSet::new();
        for line in text.lines().map(str::trim).filter(|s|!s.is_empty()){
            if line.starts_with("Storage Changer "){
                if header.is_some(){return Err("Duplicate mtx inventory header".into());}
                let (_,tail)=line.rsplit_once(':').ok_or("Malformed mtx header")?;
                let words=tail.split_whitespace().collect::<Vec<_>>();
                if words.len()<4||words[1]!="Drives,"||words[3]!="Slots"{return Err("Malformed mtx counts".into());}
                let drives=words[0].parse::<usize>()?;let slots=words[2].parse::<usize>()?;
                if drives==0||drives>1024||slots==0||slots>65535{return Err("Unsupported changer size".into());}
                header=Some((drives,slots));continue;
            }
            let (drive,rest)=if let Some(rest)=line.strip_prefix("Data Transfer Element "){(true,rest)}
                else if let Some(rest)=line.strip_prefix("Storage Element "){(false,rest)}
                else{return Err("Unrecognized mtx inventory line".into());};
            let (address,state)=rest.split_once(':').ok_or("Malformed changer element")?;
            let mut fields=address.split_whitespace();
            let index=fields.next().ok_or("Missing changer address")?.parse::<u32>()?;
            let suffix=fields.collect::<Vec<_>>();
            let export=!drive&&suffix==["IMPORT/EXPORT"];
            if !suffix.is_empty()&&!export{return Err("Unexpected changer address suffix".into());}
            let state=state.trim();
            let full=if state.starts_with("Full")&&state.as_bytes().get(4).is_none_or(|b|b.is_ascii_whitespace()||*b==b':'){true}
                else if state=="Empty"{false}else{return Err("Unknown element state".into());};
            let barcode=if let Some((_,tail))=state.split_once("VolumeTag"){
                let value=tail.trim_start().strip_prefix('=').ok_or("Malformed barcode")?.trim();
                if value.is_empty(){None}else{
                    if !safe_id(value)||!full||!barcodes.insert(value.to_owned()){return Err("Invalid or duplicate barcode".into());}
                    Some(value.to_owned())
                }
            }else{None};
            let map=if drive{&mut v.drives}else if export{&mut v.import_export}else{&mut v.slots};
            if map.insert(index,Element{full,barcode}).is_some(){return Err("Duplicate changer address".into());}
        }
        let (drives,slots)=header.ok_or("Missing mtx inventory header")?;
        if v.drives.len()!=drives || v.slots.len()+v.import_export.len()!=slots
            ||v.drives.keys().copied().ne(0..drives as u32)
            ||v.slots.keys().any(|k|v.import_export.contains_key(k)){
            return Err("Incomplete or inconsistent changer inventory".into());
        }
        Ok(v)
    }
    fn check(&self,load:bool,slot:u32,drive:u32,barcode:&str)->Result<()>{
        if !safe_id(barcode){return Err("Invalid barcode".into());}
        if self.drives.values().chain(self.slots.values()).chain(self.import_export.values())
            .any(|e|e.full&&e.barcode.is_none()){return Err("Inventory includes unlabelled occupied media; refusing movement".into());}
        let slot=self.slots.get(&slot).ok_or("Unknown regular storage slot")?;
        let drive=self.drives.get(&drive).ok_or("Unknown drive index")?;
        let (from,to)=if load{(slot,drive)}else{(drive,slot)};
        if !from.full||from.barcode.as_deref()!=Some(barcode)||to.full{
            return Err("Exact source barcode or empty destination precondition failed".into());
        }
        Ok(())
    }
}
struct Changer{path:PathBuf,sysfs:PathBuf,serial:String,_lock:File}
impl Changer{
    fn open(path:&Path,serial:&str)->Result<Self>{
        let name=path.file_name().and_then(|v|v.to_str()).ok_or("Missing SCSI generic device")?;
        if path.parent()!=Some(Path::new("/dev")) || !name.strip_prefix("sg").is_some_and(|s|!s.is_empty()&&s.bytes().all(|b|b.is_ascii_digit()))||!safe_id(serial){
            return Err("Use exact /dev/sgN and independently known changer serial".into());
        }
        let file=OpenOptions::new().read(true).write(true)
            .custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK).open(path)?;
        let meta=file.metadata()?;
        if !meta.file_type().is_char_device(){return Err("Not a SCSI generic character device".into());}
        let sysfs=Path::new("/sys/class/scsi_generic").join(name);
        let dev=fs::read_to_string(sysfs.join("dev"))?;
        let rdev=meta.rdev() as libc::dev_t;
        if dev.trim()!=format!("{}:{}",libc::major(rdev),libc::minor(rdev)){
            return Err("Device number mismatch".into());
        }
        // Serialise cooperating Multi Backup commands across local processes.
        if unsafe{libc::flock(file.as_raw_fd(),libc::LOCK_EX|libc::LOCK_NB)}!=0{
            return Err("Changer already locked or locking unavailable".into());
        }
        let result=Self{path:path.to_owned(),sysfs,serial:serial.to_owned(),_lock:file};
        result.attest()?;Ok(result)
    }
    fn attest(&self)->Result<()>{
        if fs::read_to_string(self.sysfs.join("device/type"))?.trim()!="8"{
            return Err("SCSI device is not a medium changer".into());
        }
        let current=fs::metadata(&self.path)?;
        if !current.file_type().is_char_device()||current.rdev()!=self._lock.metadata()?.rdev(){
            return Err("Changer device changed".into());
        }
        let page=fs::read(self.sysfs.join("device/vpd_pg80"))?;
        if page.len()<4||page[1]!=0x80||page.len()!=4+usize::from(u16::from_be_bytes([page[2],page[3]])){
            return Err("Invalid SCSI unit serial VPD".into());
        }
        let serial=std::str::from_utf8(&page[4..])?.trim_matches(|c:char|c.is_ascii_whitespace()||c=='\0');
        if serial!=self.serial{return Err("Changer serial mismatch".into());}
        Ok(())
    }
    fn command(&self,args:&[&str])->Result<String>{
        self.attest()?;
        let mtx=["/usr/sbin/mtx","/usr/bin/mtx"].into_iter().find(|p|Path::new(p).is_file()).ok_or("Install mtx")?;
        let output=Command::new("/usr/bin/timeout").args(["--kill-after=5s","60s",mtx,"-f"])
            .arg(&self.path).args(args).env("LC_ALL","C").output()?;
        if !output.status.success(){return Err("Changer command failed or timed out; reconcile inventory before retry".into());}
        if output.stdout.len()>8*1024*1024{return Err("Oversized changer response".into());}
        self.attest()?;
        Ok(String::from_utf8(output.stdout)?)
    }
    fn inventory(&self)->Result<Inventory>{Inventory::parse(&self.command(&["status"])?)}
}
pub fn inventory(path:&Path,serial:&str)->Result<Inventory>{Changer::open(path,serial)?.inventory()}
/// Operator must independently fence all other initiators, backup jobs and
/// external tools. A host-local mount check is not a distributed fence.
pub fn movement(path:&Path,serial:&str,load:bool,slot:u32,drive:u32,barcode:&str,confirmation:&str)->Result<Inventory>{
    let verb=if load{"load"}else{"unload"};
    if confirmation!=format!("EXCLUSIVE:{serial}:{barcode}:{slot}:{drive}:{verb}"){
        return Err("Explicit exclusive changer ownership and exact movement confirmation required".into());
    }
    let changer=Changer::open(path,serial)?;
    let mounted=fs::read_to_string("/proc/self/mountinfo")?;
    if mounted.lines().any(|line|line.split_once(" - ").is_some_and(|(_,tail)|tail.split_whitespace().next()==Some("fuse.ltfs"))){
        return Err("LTFS mounted in current namespace; unmount before moving media".into());
    }
    let before=changer.inventory()?;
    before.check(load,slot,drive,barcode)?;
    changer.command(&[verb,&slot.to_string(),&drive.to_string()])?;
    let after=changer.inventory()?;
    after.check(!load,slot,drive,barcode).map_err(|_|"Uncertain movement result: reconcile before retry")?;
    Ok(after)
}
#[cfg(test)]
mod tests{
    use super::*;
    const SAMPLE:&str="Storage Changer /dev/sg8:2 Drives, 4 Slots ( 1 Import/Export )\nData Transfer Element 0:Empty\nData Transfer Element 1:Full (Storage Element 2 Loaded):VolumeTag = MB0002L8\nStorage Element 1:Full :VolumeTag=MB0001L8\nStorage Element 2:Empty\nStorage Element 3:Empty\nStorage Element 4 IMPORT/EXPORT:Empty\n";
    #[test]fn inventory_moves_only_exact_known_barcode(){
        let v=Inventory::parse(SAMPLE).unwrap();
        assert_eq!(v.drives.len(),2);assert_eq!(v.import_export.len(),1);
        assert!(v.check(true,1,0,"MB0001L8").is_ok());
        assert!(v.check(false,2,1,"MB0002L8").is_ok());
        assert!(v.check(true,1,1,"MB0001L8").is_err());
        assert!(v.check(true,1,0,"WRONG").is_err());
        assert!(v.check(false,4,1,"MB0002L8").is_err());
    }
    #[test]fn malformed_or_duplicate_inventory_rejected(){
        assert!(Inventory::parse(&SAMPLE.replace("MB0002L8","MB0001L8")).is_err());
        assert!(Inventory::parse(&SAMPLE.replace("Storage Element 3:Empty\n","")).is_err());
        assert!(Inventory::parse(&SAMPLE.replace("2 Drives","3 Drives")).is_err());
        assert!(Inventory::parse(&SAMPLE.replace("Storage Element 3:Empty","Storage Element 2:Empty")).is_err());
        assert!(Inventory::parse(&SAMPLE.replace("MB0001L8","A;B")).is_err());
        let v=Inventory::parse(&SAMPLE.replace(":VolumeTag=MB0001L8","")).unwrap();
        assert!(v.check(false,2,1,"MB0002L8").is_err());
    }
    #[test]fn non_device_and_missing_confirmation_rejected(){
        assert!(inventory(Path::new("/tmp/sg1"),"SERIAL").is_err());
        assert!(movement(Path::new("/dev/sg0"),"SERIAL",true,1,0,"MB0001L8","").is_err());
    }
}
