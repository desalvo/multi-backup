//! Test-only exchange with the native Windows driver. All protocol traffic
//! uses the same TLS endpoints as the Unix-only test. No production hooks.
use super::*;

pub(super) fn exchange(
    case: &str,
    phase: &str,
    metadata: serde_json::Value,
    source: &Path,
    ca: &Path,
    backup: &str,
) -> (bool, Vec<u8>) {
    let lab = std::path::PathBuf::from(env::var_os("MB_WINDOWS_EXCHANGE").unwrap());
    assert!(lab.starts_with("/mnt/c") && lab.is_dir());
    let channel = lab.join(format!("{case}-{phase}"));
    fs::create_dir(&channel).unwrap();
    let name = format!("pending-afs-{backup}.age");
    let payload = source.join(&name);
    if phase == "upload" {
        for file in ["key", "token", "daily.json", &name] {
            fs::copy(source.join(file), channel.join(file)).unwrap();
        }
        fs::copy(ca, channel.join("trust.pem")).unwrap();
    }
    fs::write(
        channel.join("request.json"),
        serde_json::to_vec(&metadata).unwrap(),
    )
    .unwrap();
    fs::write(channel.join("ready"), b"1").unwrap();
    let start = std::time::Instant::now();
    while !channel.join("complete").is_file() {
        assert!(
            start.elapsed() < Duration::from_secs(90),
            "Windows client timeout for {case} {phase}"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    let report: serde_json::Value =
        serde_json::from_slice(&fs::read(channel.join("result.json")).unwrap()).unwrap();
    assert_eq!(report["case"], case);
    assert_eq!(report["phase"], phase);
    let ok = report["success"].as_bool().unwrap();
    let retained = report["retained"].as_bool().unwrap();
    if retained {
        assert_eq!(
            report["sha256"],
            wire::hex_sha(&fs::read(&payload).unwrap())
        );
    } else {
        assert!(phase == "upload" && ok && matches!(case, "push" | "pull"));
        fs::remove_file(payload).unwrap();
    }
    if phase == "compare" {
        let old = fs::read_to_string(source.join("sequence"))
            .unwrap()
            .parse::<u64>()
            .unwrap();
        let delta = if matches!(case, "check_local_acl" | "check_local_link") {
            0
        } else {
            1
        };
        assert_eq!(report["sequence"].as_u64().unwrap(), old + delta, "{case}");
    }
    if phase == "upload" {
        assert!(ok, "native Windows fixture failed for {case}");
        let seq = report["sequence"].as_u64().unwrap();
        assert!(seq > 0);
        private(&source.join("sequence"), seq.to_string().as_bytes());
    }
    let stdout = report["stdout"].as_str().unwrap().as_bytes().to_vec();
    (ok, stdout)
}
