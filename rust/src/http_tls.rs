//! Central TLS client configuration. Keep native/private CA support without
//! ureq 2's legacy native-certs dependency. Never trust a certificate without
//! verification and never fall back to a different trust store.
use std::sync::{Arc,OnceLock};

fn config() -> Arc<rustls::ClientConfig> {
    static TLS: OnceLock<Arc<rustls::ClientConfig>> = OnceLock::new();
    TLS.get_or_init(||{
        let loaded=rustls_native_certs::load_native_certs();
        let mut roots=rustls::RootCertStore::empty();
        let (accepted,ignored)=roots.add_parsable_certificates(loaded.certs);
        if accepted==0 || ignored!=0 || !loaded.errors.is_empty(){
            eprintln!("Native TLS trust store: {accepted} valid certificates, {ignored} unparseable certificates, {} load errors",loaded.errors.len());
        }
        // If no trusted roots can be read, HTTPS verification fails closed.
        // Explicit provider avoids ambiguity when server enables aws-lc-rs too.
        Arc::new(rustls::ClientConfig::builder_with_provider(
                Arc::new(rustls::crypto::ring::default_provider()))
            .with_safe_default_protocol_versions()
            .expect("static Ring TLS provider must support standard TLS versions")
            .with_root_certificates(roots)
            .with_no_client_auth())
    }).clone()
}
pub fn agent_builder() -> ureq::AgentBuilder {
    ureq::AgentBuilder::new().tls_config(config())
}
