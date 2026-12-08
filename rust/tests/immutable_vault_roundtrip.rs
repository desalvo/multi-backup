//! Legacy CLI cannot fall back to local archive operations without signed provision.
//! Genuine signed positive roundtrip is in signed-s3-backend-fixture.sh.
use multi_backup_core::immutable_vault;
use std::{path::Path,process::Command};
#[test]
fn old_local_vault_symbols_and_cli_fail_closed(){
    let p=Path::new("/nonexistent-local-vault");
    assert!(immutable_vault::init(p,"age1invalid").is_err());
    assert!(immutable_vault::backup(p,p).is_err());
    assert!(immutable_vault::status(p).is_err());
    assert!(immutable_vault::list(p).is_err());
    assert!(immutable_vault::verify(p,"id",p).is_err());
    assert!(immutable_vault::restore(p,"id",p,p).is_err());
    assert!(immutable_vault::verify_from_memory(p,"id",b"").is_err());
    assert!(immutable_vault::restore_from_memory(p,"id",b"",p).is_err());
    for op in ["init","backup","status","list","verify","restore"]{
        let output=Command::new(env!("CARGO_BIN_EXE_multi-backup-native"))
            .env_remove("MULTI_BACKUP_LOCAL_VAULT_SIGNED_CONFIG")
            .args(["vault-store",op,"--root","/nonexistent-local-vault"]).output().unwrap();
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("Signed local vault provision required"));
    }
}
