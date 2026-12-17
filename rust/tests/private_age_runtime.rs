//! CI-only exact private installed-helper policy and negative lifecycle tests.
use multi_backup_core::age_runtime::{command, AgeTool};

#[test]
fn explicit_private_policy() {
    // Qualification explicitly supplies a state; default core runs do not
    // pretend to have installed the system package.
    let Ok(state) = std::env::var("MULTI_BACKUP_TEST_PRIVATE_AGE") else { return; };
    let expected = match state.as_str() {
        "installed" => true,
        "missing" | "unsafe-mode" | "tampered-binary" | "tampered-receipt" | "unsafe-receipt" | "missing-receipt" | "invalid-policy" => false,
        _ => panic!("Unknown private helper acceptance state"),
    };
    for (tool, name) in [(AgeTool::Encrypt, "age"), (AgeTool::Keygen, "age-keygen")] {
        let result = command(tool);
        if expected {
            let mut cmd = result.expect("private helper must resolve");
            assert_eq!(cmd.get_program(), std::ffi::OsStr::new(
                &format!("/usr/lib/multi-backup/age/1.4.0/bin/{name}")));
            let out = cmd.arg("--version").output().expect("private helper probe");
            assert!(out.status.success());
            assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "v1.4.0");
        } else {
            assert!(result.is_err(), "must not select system helper after {state}");
        }
    }
    // Signed legacy workers must never start under the strict candidate
    // policy: they clear environment and some still call distribution age.
    if state != "invalid-policy" {
        use multi_backup_core::{dynamic_plugins, dynamic_task::Role};
        use std::{path::Path, time::Duration};
        let rejected = dynamic_plugins::execute_local(
            Path::new("/nonexistent-private-age-module-root"),
            Path::new("/nonexistent-private-age-policy"), "afs",
            Role::BackupInput, Path::new("/nonexistent-private-age-host"),
            b"{}", Duration::from_secs(1)).unwrap_err();
        assert_eq!(rejected.to_string(), "Private age mode is not yet qualified for signed module tasks");
    }
    println!("PRIVATE_AGE_POLICY={}", state.to_ascii_uppercase());
}
