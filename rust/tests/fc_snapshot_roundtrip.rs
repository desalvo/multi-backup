//! Terminal legacy API regression; positive signed FC archive recovery runs
//! in the FC module and SAN laboratory, not through this retired path.
#![cfg(target_os="linux")]
use multi_backup_core::{chunk_store::{Store,BackupKind},fc_snapshot};
use std::{fs,process::Command};

#[test]
fn fc_legacy_api_rejects_valid_authenticated_image_without_side_effects(){
    let d=tempfile::tempdir().unwrap();
    let key=d.path().join("key");
    assert!(Command::new("age-keygen").arg("-o").arg(&key).output().unwrap().status.success());
    let text=fs::read_to_string(&key).unwrap();
    let recipient=text.lines().find_map(|s|s.strip_prefix("# public key: ")).unwrap();
    let root=d.path().join("store");Store::init(&root,recipient,1024*1024).unwrap();
    let store=Store::open(&root,&key).unwrap();
    let data:Vec<u8>=(0..4096).map(|i|(i%251) as u8).collect();
    let backup=store.backup_stream(&key,"fixture","","fc/0x2000000000000002/lun_7.raw",&mut &data[..],BackupKind::Full,None,||Ok(())).unwrap();
    let dst=d.path().join("restored");
    let err=fc_snapshot::restore_new_local(&root,&key,&backup.id,&dst).err().unwrap();
    assert!(err.to_string().contains("Static FC execution retired"));
    assert!(!dst.exists());assert!(store.verify(&key,&backup.id).unwrap().healthy);
}
