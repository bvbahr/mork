//! TLS for QUIC: rustls on the `ring` provider, TLS 1.3 only, and both sides showing a certificate
//! that their own key signs (`trust`). The verifiers here check only that the peer holds the key
//! its certificate shows; who that key is, is judged once the handshake is done: by the server's
//! characters, or by the client's pins.

use std::sync::Arc;
use std::time::Duration;

use quinn::crypto::rustls::{QuicClientConfig, QuicServerConfig};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{CryptoProvider, ring};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::server::danger::{ClientCertVerified, ClientCertVerifier};
use rustls::{CertificateError, DigitallySignedStruct, DistinguishedName, SignatureScheme};

use super::trust::{Credential, Fingerprint};
use crate::protocol::ALPN;

/// The name clients ask for, and every certificate is made for. A self-made certificate is not
/// known by its name, so it is never checked.
pub const SERVER_NAME: &str = "mork.local";

// rustls deprecates its ring provider for lacking post-quantum key exchange; why it stays is in
// core/Cargo.toml.
#[allow(deprecated)]
fn provider() -> Arc<CryptoProvider> {
    Arc::new(ring::default_provider())
}

/// Takes a certificate whose key can be fingerprinted, and checks the handshake's signature with
/// that key: what the peer proves is that it holds the key, which is all a self-made certificate
/// can say.
#[derive(Debug)]
struct ProvenKey(Arc<CryptoProvider>);

impl ProvenKey {
    fn check(certificate: &CertificateDer<'_>) -> Result<(), rustls::Error> {
        match Fingerprint::of_certificate(certificate) {
            Some(_) => Ok(()),
            None => Err(rustls::Error::InvalidCertificate(CertificateError::BadEncoding)),
        }
    }

    fn verify_tls12(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(message, cert, dss, &self.0.signature_verification_algorithms)
    }

    fn verify_tls13(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(message, cert, dss, &self.0.signature_verification_algorithms)
    }

    fn schemes(&self) -> Vec<SignatureScheme> {
        self.0.signature_verification_algorithms.supported_schemes()
    }
}

impl ServerCertVerifier for ProvenKey {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        Self::check(end_entity).map(|()| ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        self.verify_tls12(message, cert, dss)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        self.verify_tls13(message, cert, dss)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.schemes()
    }
}

impl ClientCertVerifier for ProvenKey {
    fn root_hint_subjects(&self) -> &[DistinguishedName] {
        &[]
    }

    fn verify_client_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _now: UnixTime,
    ) -> Result<ClientCertVerified, rustls::Error> {
        Self::check(end_entity).map(|()| ClientCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        self.verify_tls12(message, cert, dss)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        self.verify_tls13(message, cert, dss)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.schemes()
    }
}

/// The client's endpoint config: it shows the player's key and takes any server that proves its own.
pub fn client_config(player: &Credential) -> quinn::ClientConfig {
    let provider = provider();
    let mut tls = rustls::ClientConfig::builder_with_provider(provider.clone())
        .with_protocol_versions(&[&rustls::version::TLS13])
        .expect("TLS 1.3 is supported by the provider")
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(ProvenKey(provider)))
        .with_client_auth_cert(vec![player.certificate()], player.key().into())
        .expect("a credential's key matches its certificate");
    tls.alpn_protocols = vec![ALPN.to_vec()];
    let quic = QuicClientConfig::try_from(tls).expect("TLS 1.3 config is QUIC-capable");
    quinn::ClientConfig::new(Arc::new(quic))
}

/// The server's endpoint config: it shows the server's key and takes only a client that proves its
/// own. A connection silent for `idle_timeout` is closed.
pub fn server_config(server: &Credential, idle_timeout: Duration) -> quinn::ServerConfig {
    let provider = provider();
    let mut tls = rustls::ServerConfig::builder_with_provider(provider.clone())
        .with_protocol_versions(&[&rustls::version::TLS13])
        .expect("TLS 1.3 is supported by the provider")
        .with_client_cert_verifier(Arc::new(ProvenKey(provider)))
        .with_single_cert(vec![server.certificate()], server.key().into())
        .expect("a credential's key matches its certificate");
    tls.alpn_protocols = vec![ALPN.to_vec()];
    let quic = QuicServerConfig::try_from(tls).expect("TLS 1.3 config is QUIC-capable");
    let mut config = quinn::ServerConfig::with_crypto(Arc::new(quic));
    let mut transport = quinn::TransportConfig::default();
    transport.max_idle_timeout(Some(quinn::IdleTimeout::try_from(idle_timeout).expect("a bounded timeout fits")));
    config.transport_config(Arc::new(transport));
    config
}
