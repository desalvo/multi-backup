//! Read-only cross-platform discovery of OS-mounted local filesystems.
//! Mount locations, labels and removable flags are hints, not authority to
//! write or format a disk. OS-specific identity binding is required for jobs.
use serde::Serialize;
use sysinfo::Disks;
use std::path::PathBuf;
#[derive(Clone,Debug,Serialize)]
pub struct MountedVolume{
    pub mountpoint:PathBuf,
    pub filesystem:String,
    pub label:String,
    pub removable_hint:bool,
    pub total_bytes:u64,
    pub available_bytes:u64,
}
fn supported_fs(fs:&str)->bool{
    matches!(fs.to_ascii_lowercase().as_str(),
        "ext2"|"ext3"|"ext4"|"xfs"|"btrfs"|"f2fs"|"vfat"|"msdos"|"fat"|"fat32"|"exfat"|
        "ntfs"|"ntfs3"|"refs"|"apfs"|"hfs"|"hfsplus")
}
pub fn inventory()->Vec<MountedVolume>{
    let disks=Disks::new_with_refreshed_list();
    let mut result:Vec<_>=disks.list().iter().filter_map(|d|{
        let filesystem=d.file_system().to_string_lossy().into_owned();
        if !supported_fs(&filesystem)||!d.mount_point().is_absolute(){return None;}
        Some(MountedVolume{mountpoint:d.mount_point().to_path_buf(),
            filesystem,label:d.name().to_string_lossy().into_owned(),
            removable_hint:d.is_removable(),total_bytes:d.total_space(),
            available_bytes:d.available_space()})
    }).collect();
    result.sort_by(|a,b|a.mountpoint.cmp(&b.mountpoint));
    result
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn inventory_never_advertises_known_network_or_pseudo_fs(){
        for name in ["nfs","cifs","smbfs","tmpfs","overlay","proc","fuse.sshfs"]{
            assert!(!supported_fs(name));
        }
        for name in ["APFS","NTFS","ext4","exFAT"]{assert!(supported_fs(name));}
        for disk in inventory(){
            assert!(disk.mountpoint.is_absolute());
            assert!(supported_fs(&disk.filesystem));
        }
    }
}
