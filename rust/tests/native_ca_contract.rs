//! Local TLS fixture runs only in the dedicated CI contract. No live service.
#[test]
#[ignore = "requires an ephemeral HTTPS fixture and explicit trust store"]
fn native_ca_contract() {
    let port=std::env::var("MB_TEST_TLS_PORT").expect("fixture port");
    let trusted=std::env::var("MB_TEST_TLS_TRUSTED").expect("fixture trust mode")=="yes";
    let agent=multi_backup_core::http_tls::agent_builder().redirects(0)
        .timeout(std::time::Duration::from_secs(8)).build();
    let result=agent.get(&format!("https://localhost:{port}/")).call();
    assert_eq!(result.is_ok(),trusted,"native CA acceptance did not match trust fixture");
    assert!(agent.get(&format!("https://127.0.0.1:{port}/")).call().is_err(),
        "certificate with DNS-only SAN must not authorize numeric IP");
}
