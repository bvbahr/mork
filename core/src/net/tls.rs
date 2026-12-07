//! TLS for QUIC: rustls on the `ring` provider, a self-signed server certificate, and a client
//! that accepts any certificate until trust on first use replaces it.
//!
//! Trust on first use (D-PGXHPDFUMPM7NPDX) replaces `AcceptAnyCertificate` with a verifier that
//! looks the server up in a client-side pin store: on first contact it records the certificate's
//! public-key hash and asks the player; afterwards it fails closed on any change. It needs
//! persistent storage, a prompt path through the API (a view state the client answers), and a
//! stable server key rather than the throwaway one generated here.

use std::sync::Arc;
use std::time::Duration;

use quinn::crypto::rustls::{QuicClientConfig, QuicServerConfig};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{CryptoProvider, ring};
use rustls::pki_types::{CertificateDer, PrivatePkcs8KeyDer, ServerName, UnixTime};
use rustls::{DigitallySignedStruct, SignatureScheme};

use crate::protocol::ALPN;

/// The name clients ask for; the server's certificate is made for it.
pub const SERVER_NAME: &str = "mork.local";

// rustls deprecates its ring provider for lacking post-quantum key exchange; that matters for
// the transport once trust on first use lands (D-2ALCNHCOIESHETD5), and ring is what cross-builds cleanly.
#[allow(deprecated)]
fn provider() -> Arc<CryptoProvider> {
    Arc::new(ring::default_provider())
}

#[derive(Debug)]
struct AcceptAnyCertificate(Arc<CryptoProvider>);

impl ServerCertVerifier for AcceptAnyCertificate {
    fn verify_server_cert(
        &self,
        _end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(message, cert, dss, &self.0.signature_verification_algorithms)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(message, cert, dss, &self.0.signature_verification_algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.0.signature_verification_algorithms.supported_schemes()
    }
}

pub fn client_config() -> quinn::ClientConfig {
    let provider = provider();
    let mut tls = rustls::ClientConfig::builder_with_provider(provider.clone())
        .with_protocol_versions(&[&rustls::version::TLS13])
        .expect("TLS 1.3 is supported by the provider")
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(AcceptAnyCertificate(provider)))
        .with_no_client_auth();
    tls.alpn_protocols = vec![ALPN.to_vec()];
    let quic = QuicClientConfig::try_from(tls).expect("TLS 1.3 config is QUIC-capable");
    quinn::ClientConfig::new(Arc::new(quic))
}

/// The streams a client opens: the control stream, both ways, and its inputs, one way. It may open
/// no more, so that no second input stream can interleave its steps with the first's.
const CLIENT_BIDI_STREAMS: u32 = 1;
const CLIENT_UNI_STREAMS: u32 = 1;

/// The server's endpoint config; a connection silent for `idle_timeout` is closed.
pub fn server_config(idle_timeout: Duration) -> quinn::ServerConfig {
    let certified = rcgen::generate_simple_self_signed(vec![SERVER_NAME.to_string()])
        .expect("a self-signed certificate can be generated");
    let key = PrivatePkcs8KeyDer::from(certified.signing_key.serialize_der());
    let mut tls = rustls::ServerConfig::builder_with_provider(provider())
        .with_protocol_versions(&[&rustls::version::TLS13])
        .expect("TLS 1.3 is supported by the provider")
        .with_no_client_auth()
        .with_single_cert(vec![certified.cert.der().clone()], key.into())
        .expect("the generated key matches its certificate");
    tls.alpn_protocols = vec![ALPN.to_vec()];
    let quic = QuicServerConfig::try_from(tls).expect("TLS 1.3 config is QUIC-capable");
    let mut config = quinn::ServerConfig::with_crypto(Arc::new(quic));
    let mut transport = quinn::TransportConfig::default();
    transport.max_idle_timeout(Some(quinn::IdleTimeout::try_from(idle_timeout).expect("a bounded timeout fits")));
    transport.max_concurrent_bidi_streams(CLIENT_BIDI_STREAMS.into());
    transport.max_concurrent_uni_streams(CLIENT_UNI_STREAMS.into());
    config.transport_config(Arc::new(transport));
    config
}
