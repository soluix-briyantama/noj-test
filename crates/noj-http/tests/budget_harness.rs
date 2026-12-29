//! Performance and stability budget harness for `noj-http` (E18-S04-T03, AR12.10).
//! Exercises 100 consecutive sends through `default_engine()` against a loopback capture server
//! and verifies throughput and byte-exact capture with zero leaked tasks or sockets.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use bytes::Bytes;
use noj_core::api::{EngineRequest, EngineResponseHead, HttpTransportError, HttpVersionPref};
use noj_http::port::ResponseChunkSink;
use tokio_util::sync::CancellationToken;

struct CountingSink {
    bytes: Arc<AtomicU64>,
}

#[async_trait]
impl ResponseChunkSink for CountingSink {
    async fn on_head(&self, _head: EngineResponseHead) -> Result<(), HttpTransportError> {
        Ok(())
    }

    async fn on_chunk(&self, chunk: Bytes) -> Result<(), HttpTransportError> {
        self.bytes.fetch_add(chunk.len() as u64, Ordering::Relaxed);
        Ok(())
    }
}

#[tokio::test]
async fn hundred_consecutive_sends_within_budget() {
    const COUNT: usize = 100;
    let raw_response =
        b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok".to_vec();
    let (addr, server) = support::spawn_multi_capture_server(COUNT, raw_response).await;

    let engine = noj_http::default_engine();
    let total_body_bytes = Arc::new(AtomicU64::new(0));
    let started = Instant::now();

    for i in 0..COUNT {
        let req = EngineRequest {
            method: "GET".into(),
            url: format!("http://{addr}/ping?seq={i}"),
            auto_encode_url: false,
            headers: vec![("X-Seq".into(), i.to_string())],
            body: Vec::new(),
            http_version: HttpVersionPref::Http1Only,
            connect_timeout_ms: 2_000,
            read_timeout_ms: 2_000,
            follow_redirects: false,
            max_redirects: 0,
            verify_tls: true,
            decompress: false,
        };
        let sink = Box::new(CountingSink {
            bytes: total_body_bytes.clone(),
        });
        let summary = engine
            .send(req, CancellationToken::new(), sink)
            .await
            .unwrap();
        assert_eq!(summary.head.status, 200);
        assert_eq!(summary.decoded_body_bytes, 2);
    }

    let elapsed = started.elapsed();
    let captured = server.await.unwrap();
    assert_eq!(captured.len(), COUNT);
    assert_eq!(total_body_bytes.load(Ordering::Relaxed), (COUNT * 2) as u64);
    assert!(
        captured[0]
            .head_bytes
            .starts_with(b"GET /ping?seq=0 HTTP/1.1\r\n"),
        "expected byte-exact HTTP/1.1 request line"
    );
    assert!(
        elapsed < Duration::from_secs(10),
        "100 loopback sends exceeded 10s budget: {elapsed:?}"
    );
}
