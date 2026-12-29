//! Reusable loopback byte-exact golden capture server for `noj-http` tests (E18-S04-T01).
#![allow(clippy::unwrap_used, clippy::expect_used, dead_code)]

use std::net::SocketAddr;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;

/// Exact bytes received by the loopback capture server on one HTTP/1.1 connection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapturedRequest {
    pub raw_bytes: Vec<u8>,
    pub head_bytes: Vec<u8>,
    pub body_bytes: Vec<u8>,
}

async fn handle_one(mut stream: TcpStream, raw_response: &[u8]) -> CapturedRequest {
    let mut buf = Vec::with_capacity(1024);
    let mut tmp = [0u8; 4096];

    let head_end = loop {
        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break pos;
        }
        let n = stream.read(&mut tmp).await.unwrap();
        if n == 0 {
            break buf.len();
        }
        buf.extend_from_slice(&tmp[..n]);
    };

    let head_bytes = buf[..head_end].to_vec();
    let content_length = String::from_utf8_lossy(&head_bytes)
        .lines()
        .find_map(|line| {
            let (k, v) = line.split_once(':')?;
            if k.trim().eq_ignore_ascii_case("content-length") {
                v.trim().parse::<usize>().ok()
            } else {
                None
            }
        })
        .unwrap_or(0);

    let body_start = (head_end + 4).min(buf.len());
    while buf.len() < body_start + content_length {
        let n = stream.read(&mut tmp).await.unwrap();
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&tmp[..n]);
    }

    let body_bytes = buf[body_start..].to_vec();
    stream.write_all(raw_response).await.unwrap();
    stream.shutdown().await.unwrap();

    CapturedRequest {
        raw_bytes: buf,
        head_bytes,
        body_bytes,
    }
}

/// Spawns a single-request loopback TCP capture server returning `(SocketAddr, JoinHandle<CapturedRequest>)`.
pub async fn spawn_capture_server(
    raw_response: Vec<u8>,
) -> (SocketAddr, JoinHandle<CapturedRequest>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        handle_one(stream, &raw_response).await
    });
    (addr, handle)
}

/// Spawns a multi-request loopback TCP capture server accepting `count` sequential connections.
pub async fn spawn_multi_capture_server(
    count: usize,
    raw_response: Vec<u8>,
) -> (SocketAddr, JoinHandle<Vec<CapturedRequest>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = tokio::spawn(async move {
        let mut captured = Vec::with_capacity(count);
        for _ in 0..count {
            let (stream, _) = listener.accept().await.unwrap();
            captured.push(handle_one(stream, &raw_response).await);
        }
        captured
    });
    (addr, handle)
}
