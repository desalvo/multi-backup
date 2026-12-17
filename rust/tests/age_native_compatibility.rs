//! Real age interoperability fixture. No key material or password is logged.
//! Modern runners must test both PQ-default and explicitly requested legacy
//! fixture keys; older supported helpers exercise their native classic default.
use multi_backup_core::{age_format,archive,vault};
use std::fs;

#[test]
fn age_default_vault_recovery_and_classic_compatibility() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source");
    fs::create_dir(&source).unwrap();
    fs::write(source.join("payload"), b"age compatibility receipt").unwrap();
    let path = dir.path().join("native.agevault");
    let recovery = dir.path().join("recovery.agevault");
    let imported = dir.path().join("imported.agevault");
    let password = "temporary acceptance passphrase";
    let recovery_password = "temporary recovery passphrase";
    let recipient = vault::create(&path, password).expect("native default age vault creation");
    let hybrid = age_format::is_hybrid_recipient(&recipient);
    if std::env::var("MULTI_BACKUP_REQUIRE_AGE_PQ").as_deref() == Ok("1") {
        assert!(hybrid, "modern packaged age must generate a hybrid recipient");
    }
    assert!(vault::verify(&path,"incorrect acceptance passphrase").is_err());
    assert!(vault::create(&path,password).is_err());
    assert!(vault::export_recovery(&path,&recovery,password,recovery_password).is_ok());
    assert!(vault::import_recovery(&recovery,&imported,recovery_password,password).is_ok());
    assert_eq!(vault::verify(&imported,password).unwrap(),recipient);
    let identity = vault::unlock_identity(&imported,password).unwrap();
    let encrypted = dir.path().join("encrypted.tar.gz.age");
    archive::create(&source,&encrypted,&recipient,"payload").expect("real default age encryption");
    let extract = dir.path().join("restored");
    archive::extract_from_memory(&encrypted,&identity,&extract).expect("real recovered age decryption");
    assert_eq!(fs::read(extract.join("payload/payload")).unwrap(),b"age compatibility receipt");
    if hybrid {
        // Test a classic key only as a regression fixture, never as a production fallback.
        let classic = dir.path().join("classic.txt");
        let generated = multi_backup_core::age_runtime::command(multi_backup_core::age_runtime::AgeTool::Keygen).expect("authorized age-keygen").args(["-pq=false","-o"]).arg(&classic)
            .output().expect("classic compatibility fixture");
        assert!(generated.status.success(),"explicit classic fixture generation failed");
        let derived = multi_backup_core::age_runtime::command(multi_backup_core::age_runtime::AgeTool::Keygen).expect("authorized age-keygen").arg("-y").arg(&classic)
            .output().expect("derive classic recipient");
        assert!(derived.status.success());
        let legacy = String::from_utf8(derived.stdout).unwrap();
        let legacy = legacy.trim();
        assert!(legacy.starts_with("age1") && !age_format::is_hybrid_recipient(legacy));
        let classic_archive = dir.path().join("classic.tar.gz.age");
        archive::create(&source,&classic_archive,legacy,"payload").expect("classic encryption compatibility");
        archive::verify(&classic_archive,&classic).expect("classic recovery compatibility");
        println!("AGE_NATIVE_COMPATIBILITY=HYBRID_AND_CLASSIC");
    } else {
        println!("AGE_NATIVE_COMPATIBILITY=CLASSIC_HELPER");
    }
}
