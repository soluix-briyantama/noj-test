//! Golden HTTP/1.1 byte-exact, redirect, decoder, TLS, timeout/cancel, and HTTP/2 suite (#491).
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::io::Write;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use brotli::CompressorWriter;
use bytes::Bytes;
use flate2::write::GzEncoder;
use flate2::Compression;
use noj_core::api::{
    EngineRequest, EngineResponseHead, HttpTransportError, HttpVersionPref, TlsErrorKind,
};
use noj_http::port::ResponseChunkSink;
use rcgen::{CertificateParams, KeyPair};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use rustls::ServerConfig;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio_rustls::TlsAcceptor;
use tokio_util::sync::CancellationToken;

type SharedHead = Arc<Mutex<Option<EngineResponseHead>>>;
type SharedBody = Arc<Mutex<Vec<u8>>>;

struct CollectSink {
    head: SharedHead,
    body: SharedBody,
}

impl CollectSink {
    fn new() -> (Self, SharedHead, SharedBody) {
        let head = Arc::new(Mutex::new(None));
        let body = Arc::new(Mutex::new(Vec::new()));
        (
            Self {
                head: head.clone(),
                body: body.clone(),
            },
            head,
            body,
        )
    }
}

#[async_trait]
impl ResponseChunkSink for CollectSink {
    async fn on_head(&self, head: EngineResponseHead) -> Result<(), HttpTransportError> {
        *self.head.lock().unwrap() = Some(head);
        Ok(())
    }

    async fn on_chunk(&self, chunk: Bytes) -> Result<(), HttpTransportError> {
        self.body.lock().unwrap().extend_from_slice(&chunk);
        Ok(())
    }
}

fn base_req(method: &str, url: String) -> EngineRequest {
    EngineRequest {
        method: method.to_owned(),
        url,
        auto_encode_url: false,
        headers: Vec::new(),
        body: Vec::new(),
        http_version: HttpVersionPref::Http1Only,
        connect_timeout_ms: 3_000,
        read_timeout_ms: 3_000,
        follow_redirects: false,
        max_redirects: 5,
        verify_tls: true,
        decompress: true,
    }
}

fn encode_zstd_raw_frame(payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&0xFD2F_B528_u32.to_le_bytes());
    out.push(0xA0);
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    let is_last: u32 = 1;
    let block_type: u32 = 0;
    let block_size: u32 = payload.len() as u32;
    let header: u32 = is_last | (block_type << 1) | (block_size << 3);
    out.extend_from_slice(&header.to_le_bytes()[..3]);
    out.extend_from_slice(payload);
    out
}

#[allow(deprecated)]
fn self_signed_server_config(alpn: Vec<Vec<u8>>) -> Arc<ServerConfig> {
    let key = KeyPair::generate().unwrap();
    let params =
        CertificateParams::new(vec!["127.0.0.1".to_owned(), "localhost".to_owned()]).unwrap();
    let cert = params.self_signed(&key).unwrap();
    let cert_der = CertificateDer::from(cert.der().to_vec());
    let key_der = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.serialize_der()));
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let mut cfg = ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![cert_der], key_der)
        .unwrap();
    cfg.alpn_protocols = alpn;
    Arc::new(cfg)
}

#[tokio::test]
async fn exact_wire_bytes_custom_method_duplicate_headers_and_url_encoding() {
    let raw_resp = b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok".to_vec();
    let (addr, server) = support::spawn_multi_capture_server(2, raw_resp).await;
    let engine = noj_http::default_engine();

    // 1. auto_encode_url = false: verbatim /a/../b?x=1%2f2& + custom method + duplicate mixed-case headers
    let mut req1 = base_req("PURGE", format!("http://{addr}/a/../b?x=1%2f2&"));
    req1.auto_encode_url = false;
    req1.headers = vec![
        ("X-Dup".into(), "first".into()),
        ("x-dup".into(), "second".into()),
        ("X-Mixed-Case".into(), "Val".into()),
    ];
    let (sink1, _, body1) = CollectSink::new();
    let summary1 = engine
        .send(req1, CancellationToken::new(), Box::new(sink1))
        .await
        .unwrap();
    assert_eq!(summary1.head.status, 200);
    assert_eq!(*body1.lock().unwrap(), b"ok");
    assert!(summary1.head.wire_capture.is_exact_wire);
    assert!(summary1.head.wire_capture.limitation_label.is_none());

    // 2. auto_encode_url = true: encodes spaces while keeping %2F intact
    let mut req2 = base_req("GET", format!("http://{addr}/hello world/%2Fkeep?q=a b"));
    req2.auto_encode_url = true;
    let (sink2, _, _) = CollectSink::new();
    let _ = engine
        .send(req2, CancellationToken::new(), Box::new(sink2))
        .await
        .unwrap();

    let captured = server.await.unwrap();
    let req1_head = String::from_utf8(captured[0].head_bytes.clone()).unwrap();
    assert!(req1_head.starts_with("PURGE /a/../b?x=1%2f2& HTTP/1.1\r\n"));
    let dup1 = req1_head.find("X-Dup: first\r\n").unwrap();
    let dup2 = req1_head.find("x-dup: second\r\n").unwrap();
    let mixed = req1_head.find("X-Mixed-Case: Val").unwrap();
    assert!(dup1 < dup2 && dup2 < mixed);
    // WireCapture header_bytes must match exact bytes sent on the wire (including \r\n\r\n).
    assert_eq!(
        summary1.head.wire_capture.header_bytes,
        [captured[0].head_bytes.as_slice(), b"\r\n\r\n"].concat()
    );

    let req2_head = String::from_utf8(captured[1].head_bytes.clone()).unwrap();
    assert!(req2_head.starts_with("GET /hello%20world/%2Fkeep?q=a%20b HTTP/1.1\r\n"));
}

#[tokio::test]
async fn chunked_eof_delimited_204_and_100_continue() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    let server = tokio::spawn(async move {
        let responses: [&[u8]; 4] = [
            // 1. Chunked with extension and trailer
            b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5;ext=1\r\nhello\r\n6\r\n world\r\n0\r\nX-Trailer: done\r\n\r\n",
            // 2. Close/EOF-delimited body (no Content-Length, no Transfer-Encoding)
            b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\neof-body-bytes",
            // 3. 204 No Content (bodyless)
            b"HTTP/1.1 204 No Content\r\nX-Empty: yes\r\n\r\n",
            // 4. 100 Continue followed by 200 OK
            b"HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 200 OK\r\nContent-Length: 4\r\n\r\ndone",
        ];
        for resp in responses {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut buf = [0u8; 1024];
            let _ = sock.read(&mut buf).await.unwrap();
            sock.write_all(resp).await.unwrap();
            sock.shutdown().await.unwrap();
        }
    });

    let engine = noj_http::default_engine();

    // 1. Chunked
    let (sink, _, body) = CollectSink::new();
    let s1 = engine
        .send(
            base_req("GET", format!("http://{addr}/chunked")),
            CancellationToken::new(),
            Box::new(sink),
        )
        .await
        .unwrap();
    assert_eq!(s1.head.status, 200);
    assert_eq!(*body.lock().unwrap(), b"hello world");
    assert_eq!(s1.decoded_body_bytes, 11);

    // 2. Close-delimited
    let (sink, _, body) = CollectSink::new();
    let s2 = engine
        .send(
            base_req("GET", format!("http://{addr}/eof")),
            CancellationToken::new(),
            Box::new(sink),
        )
        .await
        .unwrap();
    assert_eq!(*body.lock().unwrap(), b"eof-body-bytes");
    assert_eq!(s2.decoded_body_bytes, 14);

    // 3. 204 No Content
    let (sink, _, body) = CollectSink::new();
    let s3 = engine
        .send(
            base_req("DELETE", format!("http://{addr}/item")),
            CancellationToken::new(),
            Box::new(sink),
        )
        .await
        .unwrap();
    assert_eq!(s3.head.status, 204);
    assert!(body.lock().unwrap().is_empty());
    assert_eq!(s3.decoded_body_bytes, 0);

    // 4. 100 Continue skipped
    let (sink, _, body) = CollectSink::new();
    let s4 = engine
        .send(
            base_req("POST", format!("http://{addr}/cont")),
            CancellationToken::new(),
            Box::new(sink),
        )
        .await
        .unwrap();
    assert_eq!(s4.head.status, 200);
    assert_eq!(*body.lock().unwrap(), b"done");

    server.await.unwrap();
}

#[tokio::test]
async fn redirects_302_get_cross_vs_same_origin_and_307_preserve() {
    // Server A (origin 1) and Server B (origin 2, different port -> cross-origin).
    let listener_b = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr_b = listener_b.local_addr().unwrap();

    let server_b = tokio::spawn(async move {
        let (mut sock, _) = listener_b.accept().await.unwrap();
        let mut buf = vec![0u8; 2048];
        let n = sock.read(&mut buf).await.unwrap();
        let captured = String::from_utf8_lossy(&buf[..n]).into_owned();
        sock.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 6\r\n\r\nfrom-b")
            .await
            .unwrap();
        captured
    });

    let listener_a = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr_a = listener_a.local_addr().unwrap();

    let server_a = tokio::spawn(async move {
        let mut seen = Vec::new();
        for i in 0..5 {
            let (mut sock, _) = listener_a.accept().await.unwrap();
            let mut buf = vec![0u8; 4096];
            let n = sock.read(&mut buf).await.unwrap();
            let req_text = String::from_utf8_lossy(&buf[..n]).into_owned();
            seen.push(req_text);
            let resp = match i {
                // Case 1: 302 cross-origin to Server B
                0 => format!("HTTP/1.1 302 Found\r\nLocation: http://{addr_b}/dest\r\nContent-Length: 0\r\n\r\n"),
                // Case 2: 302 same-origin relative Location
                1 => "HTTP/1.1 302 Found\r\nLocation: /same-dest\r\nContent-Length: 0\r\n\r\n".to_owned(),
                2 => "HTTP/1.1 200 OK\r\nContent-Length: 4\r\n\r\nsame".to_owned(),
                // Case 3: 307 same-origin preserving POST + body
                3 => "HTTP/1.1 307 Temporary Redirect\r\nLocation: /keep-post\r\nContent-Length: 0\r\n\r\n".to_owned(),
                _ => "HTTP/1.1 200 OK\r\nContent-Length: 4\r\n\r\nkept".to_owned(),
            };
            sock.write_all(resp.as_bytes()).await.unwrap();
        }
        seen
    });

    let engine = noj_http::default_engine();

    // 1. 302 cross-origin: POST -> GET, body dropped, Authorization & Cookie stripped
    let mut r1 = base_req("POST", format!("http://{addr_a}/start-cross"));
    r1.follow_redirects = true;
    r1.body = b"secret-body".to_vec();
    r1.headers = vec![
        ("Authorization".into(), "Bearer tok".into()),
        ("Cookie".into(), "sid=abc".into()),
        ("X-Keep".into(), "yes".into()),
    ];
    let (sink, _, body) = CollectSink::new();
    let s1 = engine
        .send(r1, CancellationToken::new(), Box::new(sink))
        .await
        .unwrap();
    assert_eq!(s1.head.status, 200);
    assert_eq!(*body.lock().unwrap(), b"from-b");

    let req_on_b = server_b.await.unwrap();
    assert!(req_on_b.starts_with("GET /dest HTTP/1.1\r\n"));
    assert!(!req_on_b.to_ascii_lowercase().contains("authorization:"));
    assert!(!req_on_b.to_ascii_lowercase().contains("cookie:"));
    assert!(req_on_b.contains("X-Keep: yes"));
    assert!(!req_on_b.contains("secret-body"));

    // 2. 302 same-origin: Authorization preserved, POST -> GET
    let mut r2 = base_req("POST", format!("http://{addr_a}/start-same"));
    r2.follow_redirects = true;
    r2.headers = vec![("Authorization".into(), "Bearer same-tok".into())];
    let (sink, _, body) = CollectSink::new();
    let _ = engine
        .send(r2, CancellationToken::new(), Box::new(sink))
        .await
        .unwrap();
    assert_eq!(*body.lock().unwrap(), b"same");

    // 3. 307 same-origin: POST + body preserved
    let mut r3 = base_req("POST", format!("http://{addr_a}/start-307"));
    r3.follow_redirects = true;
    r3.body = b"preserve-me".to_vec();
    let (sink, _, body) = CollectSink::new();
    let _ = engine
        .send(r3, CancellationToken::new(), Box::new(sink))
        .await
        .unwrap();
    assert_eq!(*body.lock().unwrap(), b"kept");

    let seen_a = server_a.await.unwrap();
    // Second hop of case 2:
    assert!(seen_a[2].starts_with("GET /same-dest HTTP/1.1\r\n"));
    assert!(seen_a[2].contains("Authorization: Bearer same-tok"));
    // Second hop of case 3:
    assert!(seen_a[4].starts_with("POST /keep-post HTTP/1.1\r\n"));
    assert!(seen_a[4].contains("preserve-me"));
}

#[tokio::test]
async fn decoders_gzip_br_zstd_and_decompress_false() {
    let payload = b"Nodra golden decoder test payload repeated aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa!";

    let mut gz_enc = GzEncoder::new(Vec::new(), Compression::default());
    gz_enc.write_all(payload).unwrap();
    let gz_bytes = gz_enc.finish().unwrap();

    let mut br_bytes = Vec::new();
    {
        let mut br_enc = CompressorWriter::new(&mut br_bytes, 4096, 4, 22);
        br_enc.write_all(payload).unwrap();
        br_enc.flush().unwrap();
    }

    let zstd_bytes = encode_zstd_raw_frame(payload);

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    let gz_wire = gz_bytes.clone();
    let br_wire = br_bytes.clone();
    let zstd_wire = zstd_bytes.clone();
    let gz_raw_wire = gz_bytes.clone();

    let server = tokio::spawn(async move {
        let cases: [(&str, Vec<u8>); 4] = [
            ("gzip", gz_wire),
            ("br", br_wire),
            ("zstd", zstd_wire),
            ("gzip", gz_raw_wire),
        ];
        for (enc, body) in cases {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut buf = [0u8; 1024];
            let _ = sock.read(&mut buf).await.unwrap();
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Encoding: {enc}\r\nContent-Length: {}\r\n\r\n",
                body.len()
            );
            sock.write_all(head.as_bytes()).await.unwrap();
            sock.write_all(&body).await.unwrap();
            sock.shutdown().await.unwrap();
        }
    });

    let engine = noj_http::default_engine();

    // gzip
    let (sink, _, body) = CollectSink::new();
    let s_gz = engine
        .send(
            base_req("GET", format!("http://{addr}/gz")),
            CancellationToken::new(),
            Box::new(sink),
        )
        .await
        .unwrap();
    assert_eq!(*body.lock().unwrap(), payload);
    assert_eq!(s_gz.wire_body_bytes, gz_bytes.len() as u64);
    assert_eq!(s_gz.decoded_body_bytes, payload.len() as u64);

    // br
    let (sink, _, body) = CollectSink::new();
    let s_br = engine
        .send(
            base_req("GET", format!("http://{addr}/br")),
            CancellationToken::new(),
            Box::new(sink),
        )
        .await
        .unwrap();
    assert_eq!(*body.lock().unwrap(), payload);
    assert_eq!(s_br.wire_body_bytes, br_bytes.len() as u64);
    assert_eq!(s_br.decoded_body_bytes, payload.len() as u64);

    // zstd
    let (sink, _, body) = CollectSink::new();
    let s_zstd = engine
        .send(
            base_req("GET", format!("http://{addr}/zstd")),
            CancellationToken::new(),
            Box::new(sink),
        )
        .await
        .unwrap();
    assert_eq!(*body.lock().unwrap(), payload);
    assert_eq!(s_zstd.wire_body_bytes, zstd_bytes.len() as u64);
    assert_eq!(s_zstd.decoded_body_bytes, payload.len() as u64);

    // decompress: false returns raw compressed bytes
    let mut raw_req = base_req("GET", format!("http://{addr}/gz-raw"));
    raw_req.decompress = false;
    let (sink, _, body) = CollectSink::new();
    let s_raw = engine
        .send(raw_req, CancellationToken::new(), Box::new(sink))
        .await
        .unwrap();
    assert_eq!(*body.lock().unwrap(), gz_bytes);
    assert_eq!(s_raw.wire_body_bytes, gz_bytes.len() as u64);
    assert_eq!(s_raw.decoded_body_bytes, gz_bytes.len() as u64);

    server.await.unwrap();
}

#[tokio::test]
async fn tls_verify_false_succeeds_and_verify_true_reports_untrusted_ca() {
    let acceptor = TlsAcceptor::from(self_signed_server_config(vec![b"http/1.1".to_vec()]));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    let server = tokio::spawn(async move {
        // Expect 2 connections: first rejected by client (verify_tls=true), second succeeds (verify_tls=false).
        for _ in 0..2 {
            let (tcp, _) = listener.accept().await.unwrap();
            if let Ok(mut tls) = acceptor.accept(tcp).await {
                let mut buf = [0u8; 1024];
                let _ = tls.read(&mut buf).await;
                let _ = tls
                    .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\ntls")
                    .await;
                let _ = tls.shutdown().await;
            }
        }
    });

    let engine = noj_http::default_engine();

    // 1. verify_tls = true -> UntrustedCa
    let mut strict_req = base_req("GET", format!("https://{addr}/secret"));
    strict_req.verify_tls = true;
    let (sink, _, _) = CollectSink::new();
    let err = engine
        .send(strict_req, CancellationToken::new(), Box::new(sink))
        .await
        .unwrap_err();
    assert!(
        matches!(
            err,
            HttpTransportError::Tls {
                kind: TlsErrorKind::UntrustedCa,
                ..
            }
        ),
        "expected UntrustedCa, got {err:?}"
    );

    // 2. verify_tls = false -> succeeds
    let mut insecure_req = base_req("GET", format!("https://{addr}/secret"));
    insecure_req.verify_tls = false;
    let (sink, _, body) = CollectSink::new();
    let summary = engine
        .send(insecure_req, CancellationToken::new(), Box::new(sink))
        .await
        .unwrap();
    assert_eq!(summary.head.status, 200);
    assert_eq!(*body.lock().unwrap(), b"tls");

    server.await.unwrap();
}

#[tokio::test]
async fn read_timeout_and_fast_cancellation() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    // Server accepts connections and stalls without sending any response bytes.
    let server = tokio::spawn(async move {
        let mut sockets = Vec::new();
        for _ in 0..2 {
            let (sock, _) = listener.accept().await.unwrap();
            sockets.push(sock);
        }
        tokio::time::sleep(Duration::from_secs(2)).await;
        drop(sockets);
    });

    let engine = noj_http::default_engine();

    // 1. Read timeout triggers within budget
    let mut timeout_req = base_req("GET", format!("http://{addr}/stall"));
    timeout_req.read_timeout_ms = 120;
    let (sink, _, _) = CollectSink::new();
    let err = engine
        .send(timeout_req, CancellationToken::new(), Box::new(sink))
        .await
        .unwrap_err();
    assert_eq!(err, HttpTransportError::ReadTimeout);

    // 2. CancellationToken aborts stalled request in < 1s
    let mut cancel_req = base_req("GET", format!("http://{addr}/cancel"));
    cancel_req.read_timeout_ms = 10_000;
    let token = CancellationToken::new();
    let cancel_trigger = token.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(80)).await;
        cancel_trigger.cancel();
    });

    let started = Instant::now();
    let (sink, _, _) = CollectSink::new();
    let err = engine
        .send(cancel_req, token, Box::new(sink))
        .await
        .unwrap_err();
    assert_eq!(err, HttpTransportError::Cancelled);
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "cancellation took too long: {:?}",
        started.elapsed()
    );

    server.abort();
}

#[tokio::test]
async fn http2_over_alpn_populates_limitation_label_and_streams_body() {
    let acceptor = TlsAcceptor::from(self_signed_server_config(vec![b"h2".to_vec()]));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    let server = tokio::spawn(async move {
        let (tcp, _) = listener.accept().await.unwrap();
        let tls = acceptor.accept(tcp).await.unwrap();
        let mut h2_conn = h2::server::handshake(tls).await.unwrap();
        if let Some(Ok((req, mut respond))) = h2_conn.accept().await {
            assert_eq!(req.method(), http::Method::POST);
            assert_eq!(req.uri().path(), "/h2-echo");
            let response = http::Response::builder()
                .status(200)
                .header("x-proto", "h2")
                .body(())
                .unwrap();
            let mut send_stream = respond.send_response(response, false).unwrap();
            send_stream
                .send_data(Bytes::from_static(b"hello-"), false)
                .unwrap();
            send_stream
                .send_data(Bytes::from_static(b"http2"), true)
                .unwrap();
        }
        while let Some(Ok(_)) = h2_conn.accept().await {}
    });

    let engine = noj_http::default_engine();
    let mut req = base_req("POST", format!("https://{addr}/h2-echo"));
    req.http_version = HttpVersionPref::AlpnDefault;
    req.verify_tls = false;
    req.headers = vec![("X-Custom".into(), "Val".into())];
    req.body = b"ping".to_vec();

    let (sink, _, body) = CollectSink::new();
    let summary = engine
        .send(req, CancellationToken::new(), Box::new(sink))
        .await
        .unwrap();

    assert_eq!(summary.head.status, 200);
    assert_eq!(summary.head.http_version, "HTTP/2");
    assert!(!summary.head.wire_capture.is_exact_wire);
    assert_eq!(
        summary.head.wire_capture.limitation_label.as_deref(),
        Some("HTTP/2: header casing and frame order cannot be preserved on the wire")
    );
    assert_eq!(*body.lock().unwrap(), b"hello-http2");
    assert_eq!(summary.decoded_body_bytes, 11);

    server.abort();
}
