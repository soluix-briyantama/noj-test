//! TLS client configuration, opt-in verification bypass, and error classification (#502, #505, #506).

use std::sync::Arc;

use noj_core::api::{HttpTransportError, HttpVersionPref, TlsErrorKind};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{
    AlertDescription, CertificateError, ClientConfig, DigitallySignedStruct, Error as RustlsError,
    RootCertStore, SignatureScheme,
};
use tokio::net::TcpStream;
use tokio_rustls::client::TlsStream;
use tokio_rustls::TlsConnector;

use crate::timeline::TlsConnectionInfo;

/// Isolated certificate verifier used strictly when `EngineRequest::verify_tls == false`.
#[derive(Debug)]
struct NoVerify;

impl ServerCertVerifier for NoVerify {
    fn verify_server_cert(
        &self,
        _end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, RustlsError> {
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, RustlsError> {
        Ok(HandshakeSignatureValid::assertion())
    }

    fn verify_tls13_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, RustlsError> {
        Ok(HandshakeSignatureValid::assertion())
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        crypto_provider()
            .signature_verification_algorithms
            .supported_schemes()
    }
}

#[allow(deprecated)]
fn crypto_provider() -> Arc<rustls::crypto::CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

/// Builds the default verified root store from native OS certs with `webpki-roots` fallback.
pub fn build_root_store() -> RootCertStore {
    let mut roots = RootCertStore::empty();
    let native = rustls_native_certs::load_native_certs();
    for cert in native.certs {
        let _ = roots.add(cert);
    }
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    roots
}

/// Builds a `rustls::ClientConfig` for the requested verification mode and HTTP version preference.
pub fn build_client_config(
    verify_tls: bool,
    http_version: HttpVersionPref,
) -> Result<ClientConfig, HttpTransportError> {
    let provider = crypto_provider();
    let builder = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| HttpTransportError::Tls {
            kind: TlsErrorKind::VersionOrCipher,
            detail: e.to_string(),
        })?;

    let mut config = if verify_tls {
        let roots = build_root_store();
        builder.with_root_certificates(roots).with_no_client_auth()
    } else {
        builder
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(NoVerify))
            .with_no_client_auth()
    };

    config.alpn_protocols = match http_version {
        HttpVersionPref::AlpnDefault => vec![b"h2".to_vec(), b"http/1.1".to_vec()],
        HttpVersionPref::Http1Only => vec![b"http/1.1".to_vec()],
        HttpVersionPref::Http2 => vec![b"h2".to_vec()],
    };

    Ok(config)
}

/// Builds a `TlsConnector` for the given verification mode and HTTP version preference.
pub fn build_connector(
    verify_tls: bool,
    http_version: HttpVersionPref,
) -> Result<TlsConnector, HttpTransportError> {
    let config = build_client_config(verify_tls, http_version)?;
    Ok(TlsConnector::from(Arc::new(config)))
}

/// Parses a host string (DNS name or IP address) into a `rustls::pki_types::ServerName`.
pub fn parse_server_name(host: &str) -> Result<ServerName<'static>, HttpTransportError> {
    ServerName::try_from(host.to_owned()).map_err(|e| {
        HttpTransportError::InvalidUrl(format!("invalid TLS server name '{host}': {e}"))
    })
}

/// Extracts negotiated TLS metadata from an established client `TlsStream`.
pub fn extract_connection_info(
    stream: &TlsStream<TcpStream>,
    verify_disabled: bool,
) -> TlsConnectionInfo {
    let (_, conn) = stream.get_ref();
    let tls_version = conn.protocol_version().map(|v| format!("{v:?}"));
    let cipher_suite = conn
        .negotiated_cipher_suite()
        .map(|cs| format!("{:?}", cs.suite()));
    TlsConnectionInfo {
        tls_version,
        cipher_suite,
        verify_disabled,
    }
}

/// Returns the ALPN protocol negotiated on an established client `TlsStream`, if any.
pub fn negotiated_alpn(stream: &TlsStream<TcpStream>) -> Option<&[u8]> {
    let (_, conn) = stream.get_ref();
    conn.alpn_protocol()
}

/// Classifies a `rustls::Error` into an actionable `TlsErrorKind`.
pub fn classify_rustls_error(err: &RustlsError) -> TlsErrorKind {
    match err {
        RustlsError::InvalidCertificate(CertificateError::Expired)
        | RustlsError::InvalidCertificate(CertificateError::ExpiredContext { .. })
        | RustlsError::InvalidCertificate(CertificateError::NotValidYet)
        | RustlsError::InvalidCertificate(CertificateError::NotValidYetContext { .. }) => {
            TlsErrorKind::Expired
        }
        RustlsError::InvalidCertificate(CertificateError::NotValidForName)
        | RustlsError::InvalidCertificate(CertificateError::NotValidForNameContext { .. }) => {
            TlsErrorKind::HostnameMismatch
        }
        RustlsError::InvalidCertificate(CertificateError::UnknownIssuer) => {
            TlsErrorKind::UntrustedCa
        }
        RustlsError::InappropriateHandshakeMessage { .. }
        | RustlsError::NoApplicationProtocol
        | RustlsError::UnsupportedNameType
        | RustlsError::InvalidMessage(_)
        | RustlsError::AlertReceived(
            AlertDescription::HandshakeFailure
            | AlertDescription::ProtocolVersion
            | AlertDescription::InsufficientSecurity
            | AlertDescription::UnexpectedMessage,
        ) => TlsErrorKind::VersionOrCipher,
        _ => TlsErrorKind::Other,
    }
}

/// Classifies an I/O error produced by `tokio_rustls` into `TlsErrorKind`.
pub fn classify_tls_io_error(err: &std::io::Error) -> TlsErrorKind {
    let Some(inner) = err.get_ref() else {
        return TlsErrorKind::Other;
    };
    if let Some(rustls_err) = inner.downcast_ref::<RustlsError>() {
        return classify_rustls_error(rustls_err);
    }
    TlsErrorKind::Other
}

/// Converts a `tokio_rustls` handshake I/O error into `HttpTransportError::Tls`.
pub fn map_tls_io_error(err: std::io::Error) -> HttpTransportError {
    let kind = classify_tls_io_error(&err);
    HttpTransportError::Tls {
        kind,
        detail: err.to_string(),
    }
}
