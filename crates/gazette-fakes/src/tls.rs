//! A self-signed certificate for `localhost`, trusted by the code under test
//! through `SSL_CERT_FILE`.

use std::path::{Path, PathBuf};
use std::sync::Arc;

pub struct Authority {
    /// The PEM certificate to trust.
    pub certificate: PathBuf,
    pub config: Arc<rustls::ServerConfig>,
}

impl Authority {
    pub fn create(dir: &Path) -> Self {
        let key = rcgen::generate_simple_self_signed(vec!["localhost".to_string()])
            .expect("rcgen makes a certificate");
        let certificate = dir.join("test-ca.pem");
        std::fs::write(&certificate, key.cert.pem()).expect("the certificate is written");
        let private = rustls::pki_types::PrivateKeyDer::try_from(key.signing_key.serialize_der())
            .expect("rcgen's key is DER");
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let config = rustls::ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .expect("ring supports the default versions")
            .with_no_client_auth()
            .with_single_cert(vec![key.cert.der().clone()], private)
            .expect("the certificate and key match");
        Self {
            certificate,
            config: Arc::new(config),
        }
    }
}
