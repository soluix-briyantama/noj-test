//! Outbound HTTP/1.1 and HTTP/2 adapter behind `noj_http::port::HttpEngine`.
#![forbid(unsafe_code)]

pub mod fake;
pub mod http1;
pub mod http2;
pub mod port;

use std::sync::Arc;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use bytes::Bytes;
use noj_core::api::{
    EngineExchangeSummary, EngineRequest, EngineResponseHead, HttpTransportError, WireCapture,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio_util::sync::CancellationToken;

use crate::port::{HttpEngine, ResponseChunkSink};

const MAX_BODY_PREVIEW: usize = 1024 * 1024;
const READ_BUF_SIZE: usize = 16 * 1024;

/// Returns the default outbound `HttpEngine` implementation.
///
/// ponytail: Bolt 1 walking-skeleton raw TCP HTTP/1.1 engine; Bolt 3 (E19) replaces this
/// with full HTTP/1.1 + HTTP/2 + TLS + redirects + streaming decoders.
pub fn default_engine() -> Arc<dyn HttpEngine> {
    Arc::new(BasicHttpEngine)
}

#[derive(Debug, Default)]
struct BasicHttpEngine;

fn parse_http_url(url: &str) -> Result<(String, String, String), HttpTransportError> {
    if url.starts_with("https://") {
        return Err(HttpTransportError::Protocol(
            "HTTPS transport is implemented in Bolt 3 (E19)".into(),
        ));
    }
    let Some(rest) = url.strip_prefix("http://") else {
        return Err(HttpTransportError::InvalidUrl(url.to_string()));
    };
    let split_idx = rest.find(['/', '?']);
    let (authority, target) = match split_idx {
        Some(idx) if rest.as_bytes()[idx] == b'/' => (&rest[..idx], rest[idx..].to_string()),
        Some(idx) => (&rest[..idx], format!("/{}", &rest[idx..])),
        None => (rest, "/".to_string()),
    };
    if authority.is_empty() {
        return Err(HttpTransportError::InvalidUrl(url.to_string()));
    }
    let has_port = if let Some(bracket_end) = authority.rfind(']') {
        authority[bracket_end + 1..].starts_with(':')
    } else {
        authority.contains(':')
    };
    let connect_addr = if has_port {
        authority.to_string()
    } else {
        format!("{authority}:80")
    };
    Ok((connect_addr, authority.to_string(), target))
}

fn find_header_end(buf: &[u8]) -> Option<usize> {
    buf.windows(4).position(|w| w == b"\r\n\r\n")
}

fn parse_response_head(
    head_bytes: &[u8],
    wire_capture: WireCapture,
) -> Result<EngineResponseHead, HttpTransportError> {
    let text = String::from_utf8_lossy(head_bytes);
    let mut lines = text.split("\r\n");
    let status_line = lines
        .next()
        .ok_or_else(|| HttpTransportError::Protocol("empty HTTP response".into()))?;
    let mut parts = status_line.splitn(3, ' ');
    let http_version = parts
        .next()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| HttpTransportError::Protocol(format!("bad status line: {status_line}")))?
        .to_string();
    let status: u16 = parts
        .next()
        .ok_or_else(|| HttpTransportError::Protocol(format!("bad status line: {status_line}")))?
        .parse()
        .map_err(|_| HttpTransportError::Protocol(format!("invalid status code: {status_line}")))?;
    let reason = parts.next().unwrap_or_default().to_string();

    let mut headers = Vec::new();
    for line in lines {
        if line.is_empty() {
            continue;
        }
        if let Some((k, v)) = line.split_once(':') {
            headers.push((k.trim().to_string(), v.trim().to_string()));
        }
    }

    Ok(EngineResponseHead {
        status,
        reason,
        http_version,
        headers,
        header_wire_bytes: (head_bytes.len() + 4) as u64,
        wire_capture,
    })
}

async fn connect_with_timeout(
    addr: &str,
    timeout_ms: u32,
    cancel: &CancellationToken,
) -> Result<TcpStream, HttpTransportError> {
    let connect_fut = TcpStream::connect(addr);
    let res = if timeout_ms > 0 {
        let dur = Duration::from_millis(u64::from(timeout_ms));
        tokio::select! {
            _ = cancel.cancelled() => return Err(HttpTransportError::Cancelled),
            r = tokio::time::timeout(dur, connect_fut) => {
                match r {
                    Ok(inner) => inner,
                    Err(_) => return Err(HttpTransportError::ConnectTimeout),
                }
            }
        }
    } else {
        tokio::select! {
            _ = cancel.cancelled() => return Err(HttpTransportError::Cancelled),
            r = connect_fut => r,
        }
    };
    res.map_err(|e| match e.kind() {
        std::io::ErrorKind::ConnectionRefused => {
            HttpTransportError::ConnectionRefused(e.to_string())
        }
        _ => HttpTransportError::Io(e.to_string()),
    })
}

async fn read_with_timeout(
    stream: &mut TcpStream,
    buf: &mut [u8],
    timeout_ms: u32,
    cancel: &CancellationToken,
) -> Result<usize, HttpTransportError> {
    let read_fut = stream.read(buf);
    let res = if timeout_ms > 0 {
        let dur = Duration::from_millis(u64::from(timeout_ms));
        tokio::select! {
            _ = cancel.cancelled() => return Err(HttpTransportError::Cancelled),
            r = tokio::time::timeout(dur, read_fut) => {
                match r {
                    Ok(inner) => inner,
                    Err(_) => return Err(HttpTransportError::ReadTimeout),
                }
            }
        }
    } else {
        tokio::select! {
            _ = cancel.cancelled() => return Err(HttpTransportError::Cancelled),
            r = read_fut => r,
        }
    };
    res.map_err(|e| HttpTransportError::Io(e.to_string()))
}

#[async_trait]
impl HttpEngine for BasicHttpEngine {
    async fn send(
        &self,
        req: EngineRequest,
        cancel: CancellationToken,
        sink: Box<dyn ResponseChunkSink>,
    ) -> Result<EngineExchangeSummary, HttpTransportError> {
        if cancel.is_cancelled() {
            return Err(HttpTransportError::Cancelled);
        }
        let started = Instant::now();
        let (connect_addr, host_header, target) = parse_http_url(&req.url)?;

        let mut header_bytes = Vec::with_capacity(256);
        header_bytes.extend_from_slice(req.method.as_bytes());
        header_bytes.push(b' ');
        header_bytes.extend_from_slice(target.as_bytes());
        header_bytes.extend_from_slice(b" HTTP/1.1\r\n");

        let has_host = req
            .headers
            .iter()
            .any(|(k, _)| k.eq_ignore_ascii_case("host"));
        if !has_host {
            header_bytes.extend_from_slice(b"Host: ");
            header_bytes.extend_from_slice(host_header.as_bytes());
            header_bytes.extend_from_slice(b"\r\n");
        }
        let has_connection = req
            .headers
            .iter()
            .any(|(k, _)| k.eq_ignore_ascii_case("connection"));
        if !has_connection {
            header_bytes.extend_from_slice(b"Connection: close\r\n");
        }
        let has_content_length = req
            .headers
            .iter()
            .any(|(k, _)| k.eq_ignore_ascii_case("content-length"));
        if !req.body.is_empty() && !has_content_length {
            header_bytes
                .extend_from_slice(format!("Content-Length: {}\r\n", req.body.len()).as_bytes());
        }
        for (k, v) in &req.headers {
            header_bytes.extend_from_slice(k.as_bytes());
            header_bytes.extend_from_slice(b": ");
            header_bytes.extend_from_slice(v.as_bytes());
            header_bytes.extend_from_slice(b"\r\n");
        }
        header_bytes.extend_from_slice(b"\r\n");

        let preview_len = req.body.len().min(MAX_BODY_PREVIEW);
        let wire_capture = WireCapture {
            is_exact_wire: true,
            limitation_label: None,
            header_bytes: header_bytes.clone(),
            body_preview: req.body[..preview_len].to_vec(),
            body_truncated: req.body.len() > MAX_BODY_PREVIEW,
        };

        let mut stream =
            connect_with_timeout(&connect_addr, req.connect_timeout_ms, &cancel).await?;
        stream
            .write_all(&header_bytes)
            .await
            .map_err(|e| HttpTransportError::Io(e.to_string()))?;
        if !req.body.is_empty() {
            stream
                .write_all(&req.body)
                .await
                .map_err(|e| HttpTransportError::Io(e.to_string()))?;
        }
        stream
            .flush()
            .await
            .map_err(|e| HttpTransportError::Io(e.to_string()))?;

        let mut raw = Vec::with_capacity(4096);
        let mut tmp = [0u8; READ_BUF_SIZE];
        let head_end = loop {
            if let Some(pos) = find_header_end(&raw) {
                break pos;
            }
            let n = read_with_timeout(&mut stream, &mut tmp, req.read_timeout_ms, &cancel).await?;
            if n == 0 {
                return Err(HttpTransportError::Protocol(
                    "unexpected EOF while reading response headers".into(),
                ));
            }
            raw.extend_from_slice(&tmp[..n]);
        };

        let head = parse_response_head(&raw[..head_end], wire_capture)?;
        let content_length: Option<u64> = head
            .headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("content-length"))
            .and_then(|(_, v)| v.parse::<u64>().ok());

        sink.on_head(head.clone()).await?;

        let mut body_bytes: u64 = 0;
        let bodyless =
            req.method.eq_ignore_ascii_case("HEAD") || head.status == 204 || head.status == 304;

        if !bodyless {
            let leftover = &raw[head_end + 4..];
            if !leftover.is_empty() {
                let take = match content_length {
                    Some(cl) => (cl as usize).min(leftover.len()),
                    None => leftover.len(),
                };
                if take > 0 {
                    body_bytes += take as u64;
                    sink.on_chunk(Bytes::copy_from_slice(&leftover[..take]))
                        .await?;
                }
            }

            while content_length.is_none_or(|cl| body_bytes < cl) {
                let n =
                    read_with_timeout(&mut stream, &mut tmp, req.read_timeout_ms, &cancel).await?;
                if n == 0 {
                    break;
                }
                let take = match content_length {
                    Some(cl) => ((cl - body_bytes) as usize).min(n),
                    None => n,
                };
                if take > 0 {
                    body_bytes += take as u64;
                    sink.on_chunk(Bytes::copy_from_slice(&tmp[..take])).await?;
                }
            }
        }

        let elapsed_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        Ok(EngineExchangeSummary {
            head,
            wire_body_bytes: body_bytes,
            decoded_body_bytes: body_bytes,
            elapsed_ms,
        })
    }
}
