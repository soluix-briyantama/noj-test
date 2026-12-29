#![allow(clippy::unwrap_used, clippy::expect_used)]
//! Spike #488 (E19-S01-T06): verifies raw HTTP/1.1 wire fidelity, ALPN h2 vs http/1.1,
//! and rustls TLS error classification against local loopback servers.

use std::sync::Arc;

use noj_core::api::TlsErrorKind;
use rcgen::{date_time_ymd, CertificateParams, KeyPair};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, ServerName};
use rustls::{CertificateError, ClientConfig, Error as RustlsError, RootCertStore, ServerConfig};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio_rustls::{TlsAcceptor, TlsConnector};

#[allow(deprecated)]
fn crypto_provider() -> Arc<rustls::crypto::CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

fn make_cert(
    sans: Vec<String>,
    not_before: (i32, u8, u8),
    not_after: (i32, u8, u8),
) -> (CertificateDer<'static>, PrivateKeyDer<'static>) {
    let mut params = CertificateParams::new(sans).unwrap();
    params.not_before = date_time_ymd(not_before.0, not_before.1, not_before.2);
    params.not_after = date_time_ymd(not_after.0, not_after.1, not_after.2);
    let key_pair = KeyPair::generate().unwrap();
    let cert = params.self_signed(&key_pair).unwrap();
    let cert_der = cert.der().clone();
    let key_der = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key_pair.serialize_der()));
    (cert_der, key_der)
}

fn classify_tls_io_error(err: &std::io::Error) -> TlsErrorKind {
    let Some(inner) = err.get_ref() else {
        return TlsErrorKind::Other;
    };
    let Some(rustls_err) = inner.downcast_ref::<RustlsError>() else {
        return TlsErrorKind::Other;
    };
    match rustls_err {
        RustlsError::InvalidCertificate(CertificateError::Expired)
        | RustlsError::InvalidCertificate(CertificateError::ExpiredContext { .. }) => {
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
        | RustlsError::UnsupportedNameType => TlsErrorKind::VersionOrCipher,
        _ => TlsErrorKind::Other,
    }
}

async fn send_raw_and_capture(raw_request: &[u8]) -> Vec<u8> {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut buf = Vec::new();
        let mut tmp = [0_u8; 4096];
        loop {
            let n = socket.read(&mut tmp).await.unwrap();
            if n == 0 {
                break;
            }
            buf.extend_from_slice(&tmp[..n]);
            if buf.windows(4).any(|w| w == b"\r\n\r\n") {
                break;
            }
        }
        socket
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n")
            .await
            .unwrap();
        buf
    });

    let mut client = TcpStream::connect(addr).await.unwrap();
    client.write_all(raw_request).await.unwrap();
    let mut resp = [0_u8; 256];
    let _ = client.read(&mut resp).await.unwrap();

    server.await.unwrap()
}

#[tokio::test]
async fn custom_methods_preserved_on_wire() {
    for (method, target) in [
        ("PURGE", "/cache/item"),
        ("CONNECT", "proxy.example:443"),
        ("TRACE", "/echo"),
    ] {
        let wire = format!("{method} {target} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n");
        let captured = send_raw_and_capture(wire.as_bytes()).await;
        let captured_str = String::from_utf8(captured).unwrap();
        let expected_line = format!("{method} {target} HTTP/1.1\r\n");
        assert!(
            captured_str.starts_with(&expected_line),
            "expected request line {expected_line:?}, got {captured_str:?}"
        );
    }
}

#[tokio::test]
async fn duplicate_and_mixed_case_headers_preserved_in_order() {
    let raw = concat!(
        "POST /headers HTTP/1.1\r\n",
        "Host: 127.0.0.1\r\n",
        "X-Custom-Case: First\r\n",
        "x-custom-case: Second\r\n",
        "X-Order-Check: 1\r\n",
        "X-Order-Check: 2\r\n",
        "Content-Length: 0\r\n",
        "\r\n"
    );
    let captured = send_raw_and_capture(raw.as_bytes()).await;
    assert_eq!(captured, raw.as_bytes());
}

#[tokio::test]
async fn unnormalized_url_path_and_query_preserved_verbatim() {
    let target = "/a/../b?foo=1&foo=2&empty=";
    let raw = format!("GET {target} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n");
    let captured = send_raw_and_capture(raw.as_bytes()).await;
    let first_line = String::from_utf8(captured)
        .unwrap()
        .lines()
        .next()
        .unwrap()
        .to_string();
    assert_eq!(first_line, format!("GET {target} HTTP/1.1"));
}

#[tokio::test]
async fn alpn_negotiates_h2_and_http11_over_tokio_rustls() {
    let (cert_der, key_der) = make_cert(vec!["localhost".into()], (2025, 1, 1), (2035, 1, 1));

    let mut server_cfg = ServerConfig::builder_with_provider(crypto_provider())
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![cert_der.clone()], key_der)
        .unwrap();
    server_cfg.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];
    let acceptor = TlsAcceptor::from(Arc::new(server_cfg));

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    // Accept two connections: first negotiates h2, second negotiates http/1.1.
    let server = tokio::spawn(async move {
        // Connection 1: h2
        let (tcp1, _) = listener.accept().await.unwrap();
        let tls1 = acceptor.accept(tcp1).await.unwrap();
        assert_eq!(tls1.get_ref().1.alpn_protocol(), Some(&b"h2"[..]));
        let mut h2_conn = h2::server::handshake(tls1).await.unwrap();
        if let Some(Ok((req, mut respond))) = h2_conn.accept().await {
            assert_eq!(req.uri().path(), "/h2-check");
            let resp = http::Response::builder().status(200).body(()).unwrap();
            let mut send = respond.send_response(resp, false).unwrap();
            send.send_data(bytes::Bytes::from_static(b"ok-h2"), true)
                .unwrap();
        }
        // Keep connection alive briefly until client reads response
        let _ = h2_conn.accept().await;

        // Connection 2: http/1.1
        let (tcp2, _) = listener.accept().await.unwrap();
        let mut tls2 = acceptor.accept(tcp2).await.unwrap();
        assert_eq!(tls2.get_ref().1.alpn_protocol(), Some(&b"http/1.1"[..]));
        let mut buf = [0_u8; 256];
        let _ = tls2.read(&mut buf).await.unwrap();
        tls2.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nok-11")
            .await
            .unwrap();
    });

    let mut roots = RootCertStore::empty();
    roots.add(cert_der).unwrap();

    // Client 1: offer h2 + http/1.1 -> selects h2
    let mut cfg_h2 = ClientConfig::builder_with_provider(crypto_provider())
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_root_certificates(roots.clone())
        .with_no_client_auth();
    cfg_h2.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];
    let tcp1 = TcpStream::connect(addr).await.unwrap();
    let tls1 = TlsConnector::from(Arc::new(cfg_h2))
        .connect(ServerName::try_from("localhost").unwrap(), tcp1)
        .await
        .unwrap();
    assert_eq!(tls1.get_ref().1.alpn_protocol(), Some(&b"h2"[..]));
    let (mut h2_client, h2_driver) = h2::client::handshake(tls1).await.unwrap();
    tokio::spawn(async move {
        let _ = h2_driver.await;
    });
    let req = http::Request::builder()
        .method("GET")
        .uri("https://localhost/h2-check")
        .body(())
        .unwrap();
    let (resp_fut, _) = h2_client.send_request(req, true).unwrap();
    let resp = resp_fut.await.unwrap();
    assert_eq!(resp.status(), 200);
    let mut body = resp.into_body();
    let chunk = body.data().await.unwrap().unwrap();
    assert_eq!(&chunk[..], b"ok-h2");
    drop(body);
    drop(h2_client);

    // Client 2: offer http/1.1 only -> selects http/1.1
    let mut cfg_h1 = ClientConfig::builder_with_provider(crypto_provider())
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_root_certificates(roots)
        .with_no_client_auth();
    cfg_h1.alpn_protocols = vec![b"http/1.1".to_vec()];
    let tcp2 = TcpStream::connect(addr).await.unwrap();
    let mut tls2 = TlsConnector::from(Arc::new(cfg_h1))
        .connect(ServerName::try_from("localhost").unwrap(), tcp2)
        .await
        .unwrap();
    assert_eq!(tls2.get_ref().1.alpn_protocol(), Some(&b"http/1.1"[..]));
    tls2.write_all(b"GET /h1-check HTTP/1.1\r\nHost: localhost\r\n\r\n")
        .await
        .unwrap();
    let mut out = vec![0_u8; 64];
    let n = tls2.read(&mut out).await.unwrap();
    assert!(String::from_utf8_lossy(&out[..n]).ends_with("ok-11"));

    server.await.unwrap();
}

async fn run_tls_failure_case(
    cert_sans: Vec<String>,
    not_before: (i32, u8, u8),
    not_after: (i32, u8, u8),
    trust_cert: bool,
    connect_host: &'static str,
) -> TlsErrorKind {
    let (cert_der, key_der) = make_cert(cert_sans, not_before, not_after);
    let server_cfg = ServerConfig::builder_with_provider(crypto_provider())
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![cert_der.clone()], key_der)
        .unwrap();
    let acceptor = TlsAcceptor::from(Arc::new(server_cfg));

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        if let Ok((tcp, _)) = listener.accept().await {
            let _ = acceptor.accept(tcp).await;
        }
    });

    let mut roots = RootCertStore::empty();
    if trust_cert {
        roots.add(cert_der).unwrap();
    }
    let client_cfg = ClientConfig::builder_with_provider(crypto_provider())
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_root_certificates(roots)
        .with_no_client_auth();

    let tcp = TcpStream::connect(addr).await.unwrap();
    let err = TlsConnector::from(Arc::new(client_cfg))
        .connect(ServerName::try_from(connect_host).unwrap(), tcp)
        .await
        .unwrap_err();
    classify_tls_io_error(&err)
}

#[tokio::test]
async fn tls_error_extraction_distinguishes_expired_untrusted_and_hostname_mismatch() {
    let expired = run_tls_failure_case(
        vec!["localhost".into()],
        (2020, 1, 1),
        (2021, 1, 1),
        true,
        "localhost",
    )
    .await;
    assert_eq!(expired, TlsErrorKind::Expired);

    let untrusted = run_tls_failure_case(
        vec!["localhost".into()],
        (2025, 1, 1),
        (2035, 1, 1),
        false,
        "localhost",
    )
    .await;
    assert_eq!(untrusted, TlsErrorKind::UntrustedCa);

    let mismatch = run_tls_failure_case(
        vec!["other.local".into()],
        (2025, 1, 1),
        (2035, 1, 1),
        true,
        "localhost",
    )
    .await;
    assert_eq!(mismatch, TlsErrorKind::HostnameMismatch);
}
