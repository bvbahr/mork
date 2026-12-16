//! TLS for QUIC: rustls on the `ring` provider, TLS 1.3 only, and both sides showing a certificate
//! that their own key signs (`trust`). The verifiers here check only that the peer holds the key
//! its certificate shows; who that key is, is judged once the handshake is done: by the server's
//! characters, or by the client's pins.

use std::sync::Arc;
use std::time::Duration;

use quinn::congestion::{BbrConfig, CubicConfig};
use quinn::crypto::rustls::{QuicClientConfig, QuicServerConfig};
use rustls::client::Resumption;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{CryptoProvider, ring};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::server::NoServerSessionStorage;
use rustls::server::danger::{ClientCertVerified, ClientCertVerifier};
use rustls::{CertificateError, DigitallySignedStruct, DistinguishedName, SignatureScheme};

use super::trust::{Credential, Fingerprint};
use crate::content::CongestionControl;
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
    // Every server is named `SERVER_NAME`, so a resumed session would take a server for the one a
    // stored session was made with, not for the key it proves now.
    tls.resumption = Resumption::disabled();
    let quic = QuicClientConfig::try_from(tls).expect("TLS 1.3 config is QUIC-capable");
    quinn::ClientConfig::new(Arc::new(quic))
}

/// The server's endpoint config: it shows the server's key and takes only a client that proves its
/// own. Bound attempts waiting for acceptance separately from the active connections.
pub fn server_config(server: &Credential, content: &crate::content::ServerConfig) -> quinn::ServerConfig {
    let provider = provider();
    let mut tls = rustls::ServerConfig::builder_with_provider(provider.clone())
        .with_protocol_versions(&[&rustls::version::TLS13])
        .expect("TLS 1.3 is supported by the provider")
        .with_client_cert_verifier(Arc::new(ProvenKey(provider)))
        .with_single_cert(vec![server.certificate()], server.key().into())
        .expect("a credential's key matches its certificate");
    tls.alpn_protocols = vec![ALPN.to_vec()];
    // A player is named by the key their client proves in each handshake, which a resumed session
    // would skip.
    tls.send_tls13_tickets = 0;
    tls.session_storage = Arc::new(NoServerSessionStorage {});
    let quic = QuicServerConfig::try_from(tls).expect("TLS 1.3 config is QUIC-capable");
    let mut config = quinn::ServerConfig::with_crypto(Arc::new(quic));
    let cap = content.capacity;
    config.max_incoming(cap.connections() as usize);
    config.incoming_buffer_size(cap.receive_bytes.into());
    config.incoming_buffer_size_total(u64::from(cap.connections()) * u64::from(cap.receive_bytes));
    let idle_timeout = Duration::from_millis(content.idle_timeout_ms.into());
    let mut transport = quinn::TransportConfig::default();
    transport.max_idle_timeout(Some(quinn::IdleTimeout::try_from(idle_timeout).expect("a bounded timeout fits")));
    transport.max_concurrent_bidi_streams(cap.control_streams.into());
    transport.max_concurrent_uni_streams(cap.input_streams.into());
    transport.stream_receive_window(cap.stream_receive_bytes.into());
    transport.receive_window(cap.receive_bytes.into());
    transport.send_window(cap.send_bytes.into());
    transport.datagram_receive_buffer_size(Some(cap.datagram_receive_bytes as usize));
    transport.datagram_send_buffer_size(cap.datagram_send_bytes as usize);
    match content.sending.congestion {
        CongestionControl::Cubic => transport.congestion_controller_factory(Arc::new(CubicConfig::default())),
        CongestionControl::Bbr => transport.congestion_controller_factory(Arc::new(BbrConfig::default())),
    };
    config.transport_config(Arc::new(transport));
    config
}

#[cfg(test)]
mod tests {
    use std::net::Ipv4Addr;

    use rustls::client::ResolvesClientCert;
    use rustls::pki_types::PrivateKeyDer;
    use rustls::server::{ClientHello, ResolvesServerCert};
    use rustls::sign::CertifiedKey;

    use super::*;

    /// Shows one credential's certificate and signs the handshake with another's key: a peer that
    /// passes for a key it does not hold.
    #[derive(Debug)]
    struct Posing(Arc<CertifiedKey>);

    impl Posing {
        fn as_(shown: &Credential, signer: &Credential) -> Arc<Self> {
            let signing = provider()
                .key_provider
                .load_private_key(PrivateKeyDer::Pkcs8(signer.key()))
                .expect("ring loads an Ed25519 key");
            Arc::new(Self(Arc::new(CertifiedKey::new(vec![shown.certificate()], signing))))
        }
    }

    impl ResolvesClientCert for Posing {
        fn resolve(&self, _: &[&[u8]], _: &[SignatureScheme]) -> Option<Arc<CertifiedKey>> {
            Some(self.0.clone())
        }

        fn has_certs(&self) -> bool {
            true
        }
    }

    impl ResolvesServerCert for Posing {
        fn resolve(&self, _: ClientHello<'_>) -> Option<Arc<CertifiedKey>> {
            Some(self.0.clone())
        }
    }

    /// A client as `client_config` makes one, but showing what `shows` gives, or no certificate.
    fn client_showing(shows: Option<Arc<Posing>>) -> quinn::ClientConfig {
        let provider = provider();
        let builder = rustls::ClientConfig::builder_with_provider(provider.clone())
            .with_protocol_versions(&[&rustls::version::TLS13])
            .expect("TLS 1.3 is supported by the provider")
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(ProvenKey(provider)));
        let mut tls = match shows {
            Some(shows) => builder.with_client_cert_resolver(shows),
            None => builder.with_no_client_auth(),
        };
        tls.alpn_protocols = vec![ALPN.to_vec()];
        quinn::ClientConfig::new(Arc::new(QuicClientConfig::try_from(tls).expect("QUIC-capable")))
    }

    /// A server as `server_config` makes one, but showing what `shows` gives.
    fn server_showing(shows: Arc<Posing>) -> quinn::ServerConfig {
        let provider = provider();
        let mut tls = rustls::ServerConfig::builder_with_provider(provider.clone())
            .with_protocol_versions(&[&rustls::version::TLS13])
            .expect("TLS 1.3 is supported by the provider")
            .with_client_cert_verifier(Arc::new(ProvenKey(provider)))
            .with_cert_resolver(shows);
        tls.alpn_protocols = vec![ALPN.to_vec()];
        quinn::ServerConfig::with_crypto(Arc::new(QuicServerConfig::try_from(tls).expect("QUIC-capable")))
    }

    /// Whether the client, and the server, take a handshake between the two.
    async fn handshake(server: quinn::ServerConfig, client: quinn::ClientConfig) -> (bool, bool) {
        let listener = quinn::Endpoint::server(server, (Ipv4Addr::LOCALHOST, 0).into()).expect("a listener");
        let address = listener.local_addr().expect("a bound address");
        let caller = quinn::Endpoint::client((Ipv4Addr::LOCALHOST, 0).into()).expect("a client endpoint");
        let client = async { caller.connect_with(client, address, SERVER_NAME).expect("a connect").await.is_ok() };
        let server = async { listener.accept().await.expect("a connection comes").await.is_ok() };
        tokio::join!(client, server)
    }

    fn server() -> quinn::ServerConfig {
        server_config(&Credential::generate(), &crate::content::tests_support::base_server())
    }

    #[tokio::test]
    async fn peers_that_hold_the_keys_they_show_are_taken() {
        let taken = handshake(server(), client_config(&Credential::generate())).await;
        assert_eq!(taken, (true, true));
    }

    #[tokio::test]
    async fn a_client_showing_a_key_it_does_not_hold_is_refused() {
        let (player, impostor) = (Credential::generate(), Credential::generate());
        let client = client_showing(Some(Posing::as_(&player, &impostor)));
        let (_, server_took) = handshake(server(), client).await;
        assert!(!server_took, "the server took a player's certificate from one without their key");
    }

    #[tokio::test]
    async fn a_client_showing_no_key_is_refused() {
        let (_, server_took) = handshake(server(), client_showing(None)).await;
        assert!(!server_took, "the server took a client with no certificate");
    }

    #[tokio::test]
    async fn a_server_showing_a_key_it_does_not_hold_is_refused() {
        let (pinned, impostor) = (Credential::generate(), Credential::generate());
        let server = server_showing(Posing::as_(&pinned, &impostor));
        let (client_took, _) = handshake(server, client_config(&Credential::generate())).await;
        assert!(!client_took, "the client took a server's certificate from one without its key");
    }
}
