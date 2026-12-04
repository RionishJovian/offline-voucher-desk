//! TLS client that trusts exactly one router certificate (SHA-256 fingerprint pin).
//! RouterOS certificates are usually self-signed, so CA validation does not apply; the
//! pin identifies the certificate. There is no fallback to plain HTTP or to "trust anything".
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{ring, verify_tls12_signature, verify_tls13_signature, CryptoProvider};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{DigitallySignedStruct, Error, SignatureScheme};
use sha2::{Digest, Sha256};
use std::sync::Arc;

/// Accepts "AA:BB:..", "aabb..", with spaces; returns 32 bytes.
pub fn parse_fingerprint(text: &str) -> Result<[u8; 32], String> {
    let hex: String = text
        .chars()
        .filter(|c| !matches!(c, ':' | ' ' | '-'))
        .collect();
    if hex.len() != 64 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Fingerprint must be a SHA-256 value (64 hex characters).".into());
    }
    let mut out = [0u8; 32];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).map_err(|e| e.to_string())?;
    }
    Ok(out)
}

#[derive(Debug)]
struct PinnedVerifier {
    pin: [u8; 32],
    provider: Arc<CryptoProvider>,
}

impl ServerCertVerifier for PinnedVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, Error> {
        let seen: [u8; 32] = Sha256::digest(end_entity.as_ref()).into();
        if seen == self.pin {
            Ok(ServerCertVerified::assertion())
        } else {
            Err(Error::General(
                "router certificate does not match the pinned fingerprint".into(),
            ))
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        verify_tls12_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        verify_tls13_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}

// ring is kept on purpose: aws-lc-rs needs extra native build tools on Windows. The deprecation
// is only the missing post-quantum key exchange; certificate pinning is unaffected.
#[allow(deprecated)]
pub(crate) fn crypto_provider() -> CryptoProvider {
    ring::default_provider()
}

pub fn pinned_agent(pin: [u8; 32], timeout: std::time::Duration) -> Result<ureq::Agent, String> {
    let provider = Arc::new(crypto_provider());
    let config = rustls::ClientConfig::builder_with_provider(provider.clone())
        .with_safe_default_protocol_versions()
        .map_err(|e| e.to_string())?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(PinnedVerifier { pin, provider }))
        .with_no_client_auth();
    Ok(ureq::AgentBuilder::new()
        .tls_config(Arc::new(config))
        .https_only(true)
        .redirects(0)
        .timeout(timeout)
        .build())
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use rustls::pki_types::PrivateKeyDer;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    /// Serves `body` once per connection over TLS with a fresh self-signed cert.
    /// Returns (host:port, certificate fingerprint).
    pub fn tls_test_server(body: &'static str) -> (String, [u8; 32]) {
        let key = rcgen::generate_simple_self_signed(vec!["router.test".into()]).unwrap();
        let der = key.cert.der().to_vec();
        let fingerprint: [u8; 32] = Sha256::digest(&der).into();
        let config = rustls::ServerConfig::builder_with_provider(Arc::new(crypto_provider()))
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(
                vec![CertificateDer::from(der)],
                PrivateKeyDer::try_from(key.key_pair.serialize_der()).unwrap(),
            )
            .unwrap();
        let config = Arc::new(config);
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap().to_string();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut conn = rustls::ServerConnection::new(config.clone()).unwrap();
                let mut stream = stream;
                let mut tls = rustls::Stream::new(&mut conn, &mut stream);
                let mut buf = [0u8; 4096];
                if tls.read(&mut buf).is_err() {
                    continue;
                }
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = tls.write_all(response.as_bytes());
                tls.conn.send_close_notify();
                let _ = tls.flush();
            }
        });
        (addr, fingerprint)
    }

    #[test]
    fn accepts_matching_pin_and_rejects_other_certificates() {
        let (addr, fingerprint) = tls_test_server(r#"{"ok":true}"#);
        let agent = pinned_agent(fingerprint, std::time::Duration::from_secs(5)).unwrap();
        let body: serde_json::Value = agent
            .get(&format!("https://{addr}/rest/system/identity"))
            .call()
            .unwrap()
            .into_json()
            .unwrap();
        assert_eq!(body["ok"], true);

        let wrong = pinned_agent([7u8; 32], std::time::Duration::from_secs(5)).unwrap();
        assert!(wrong
            .get(&format!("https://{addr}/rest/system/identity"))
            .call()
            .is_err());
        // Plain http is refused outright (no downgrade).
        assert!(agent.get(&format!("http://{addr}/")).call().is_err());
    }

    #[test]
    fn parses_fingerprint_formats() {
        let colon = "AA:".repeat(31) + "AA";
        assert_eq!(parse_fingerprint(&colon).unwrap(), [0xAA; 32]);
        assert_eq!(parse_fingerprint(&"bb".repeat(32)).unwrap(), [0xBB; 32]);
        assert!(parse_fingerprint("abc").is_err());
        assert!(parse_fingerprint(&"zz".repeat(32)).is_err());
    }
}
