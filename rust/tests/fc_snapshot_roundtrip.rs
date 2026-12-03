//! Genuine age roundtrip of a typed FC offline image; no claim of FC hardware.
#![cfg(target_os="linux")]
use multi_backup_core::{chunk_store::{Store,BackupKind},fc_snapshot};
use std::{fs,process::Command};

#[test]
fn fc_offline_image_recovery_is_create_only_and_key_bound(){
    let d=tempfile::tempdir().unwrap();
    let key=d.path().join("key");
    let wrong=d.path().join("wrong");
    for p in [&key,&wrong] {
        assert!(Command::new("age-keygen").arg("-o").arg(p).output().unwrap().status.success());
    }
    let text=fs::read_to_string(&key).unwrap();
    let recipient=text.lines().find_map(|s|s.strip_prefix("# public key: ")).unwrap();
    let root=d.path().join("store");
    Store::init(&root,recipient,1024*1024).unwrap();
    let store=Store::open(&root,&key).unwrap();
    let data:Vec<u8>=(0..4096).map(|i|(i%251) as u8).collect();
    let path="fc/0x2000000000000002/lun_7.raw";
    let backup=store.backup_stream(&key,"fixture","",path,&mut &data[..],BackupKind::Full,None,||Ok(())).unwrap();
    let dst=d.path().join("restored");
    assert!(fc_snapshot::restore_new_local(&root,&wrong,&backup.id,&dst).is_err());
    assert!(!dst.exists());
    let receipt=fc_snapshot::restore_new_local(&root,&key,&backup.id,&dst).unwrap();
    assert!(receipt.verified&&receipt.offline_image_only&&!receipt.remote_lun_restore_certified);
    assert_eq!(fs::read(dst.join(path)).unwrap(),data);
    assert!(fc_snapshot::restore_new_local(&root,&key,&backup.id,&dst).is_err());
    let other=store.backup_stream(&key,"other","","posix/unrelated.raw",&mut &data[..],BackupKind::Full,None,||Ok(())).unwrap();
    assert!(fc_snapshot::restore_new_local(&root,&key,&other.id,&d.path().join("bad")).is_err());
}
