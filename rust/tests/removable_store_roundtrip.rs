//! Genuine age encrypted mounted-directory test; simulated detachable path
//! change, not a physical USB, filesystem encryption or OS provisioning test.
use multi_backup_core::{chunk_store::{Store,Source,BackupKind},removable_store::AttachedStore};
use std::{fs, path::Path, process::Command};
fn make_key(path:&Path)->String{
    let output=Command::new("age-keygen").arg("-o").arg(path).output().unwrap();
    assert!(output.status.success(),"age-keygen must run");
    fs::read_to_string(path).unwrap().lines()
        .find_map(|s|s.strip_prefix("# public key: ")).unwrap().trim().to_string()
}
#[test]
fn encrypted_local_store_can_move_and_restore_to_new_path(){
    let tmp=tempfile::tempdir().unwrap();
    let base=fs::canonicalize(tmp.path()).unwrap();
    let key=base.join("identity");let recipient=make_key(&key);
    let wrong=base.join("wrong");make_key(&wrong);
    let source=base.join("source");
    let media=base.join("simulated-usb");
    let moved=base.join("other-drive");
    fs::create_dir(&source).unwrap();fs::create_dir(&media).unwrap();
    let payload=b"real removable store roundtrip: \0\xff\x01";
    fs::write(source.join("file.bin"),payload).unwrap();
    fs::write(source.join("unselected.txt"),b"second object").unwrap();
    Store::init(&media,&recipient,1024*1024).unwrap();
    let id=Store::open(&media,&key).unwrap().storage_id();
    assert!(AttachedStore::attach(&media,&wrong,&id).is_err());
    assert!(AttachedStore::attach(&media,&key,&"0".repeat(64)).is_err());
    let attached=AttachedStore::attach(&media,&key,&id).unwrap();
    let src=[Source{namespace:"documents".into(),directory:source.clone()}];
    let deny=|_:bool|Err("simulated device detached".to_string());
    assert!(attached.backup(&key,"deny","user-a",&src,BackupKind::Full,None,None,&deny).is_err());
    assert!(Store::open(&media,&key).unwrap().list(&key).unwrap().is_empty());
    let ok=|_:bool|Ok(());
    let backup=attached.backup(&key,"test","user-a",&src,BackupKind::Full,None,None,&ok).unwrap();
    let health=Store::open(&media,&key).unwrap().verify(&key,&backup.id).unwrap();
    assert!(health.healthy && health.protected_chunks>0);
    for entry in walkdir::WalkDir::new(&media).into_iter(){
        let entry=entry.unwrap();
        if entry.file_type().is_file(){
            let bytes=fs::read(entry.path()).unwrap();
            assert!(!bytes.windows(payload.len()).any(|x|x==payload),"plaintext found on simulated removable medium");
        }
    }
    fs::rename(&media,&moved).unwrap();
    assert!(AttachedStore::attach(&media,&key,&id).is_err());
    assert!(!media.exists(),"missing mount was recreated");
    let imported=AttachedStore::attach(&moved,&key,&id).unwrap();
    let dest=base.join("restore");
    let selection=["user-a/documents/file.bin".into()];
    assert_eq!(imported.restore(&key,&backup.id,&selection,&dest,None,&ok).unwrap(),1);
    assert_eq!(fs::read(dest.join("user-a/documents/file.bin")).unwrap(),payload);
    assert!(!dest.join("user-a/documents/unselected.txt").exists());
    assert!(imported.restore(&key,&backup.id,&selection,&dest,None,&ok).is_err());
}
