//! Shared minimal loopback-only HTTP/1.1 client over `tokio::net::TcpStream`
//! used by both CDP endpoint resolution and W3C WebDriver (SEC-23 compliant).

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

#[derive(Debug)]
pub(crate) enum LoopbackHttpError {
    Io(String),
    Protocol(String),
}

#[derive(Debug)]
pub(crate) struct RawHttpResponse {
    pub status: u16,
    pub status_line: String,
    pub body: Vec<u8>,
}

/// Sends a single HTTP/1.1 request to a loopback `(host, port)` and reads the response.
///
/// Handles `Content-Length` (Chrome keeps HTTP/1.1 sockets open after the body),
/// `Transfer-Encoding: chunked` (WebDriver), and EOF-terminated bodies.
pub(crate) async fn request(
    host: &str,
    port: u16,
    method: &str,
    path: &str,
    json_body: Option<&[u8]>,
    max_response: Option<usize>,
) -> Result<RawHttpResponse, LoopbackHttpError> {
    let connect_host = host.trim_matches(['[', ']']);
    let mut stream = TcpStream::connect((connect_host, port))
        .await
        .map_err(|e| LoopbackHttpError::Io(e.to_string()))?;

    let head = match json_body {
        Some(body) => format!(
            "{method} {path} HTTP/1.1\r\nHost: {host}:{port}\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        ),
        None => {
            format!("{method} {path} HTTP/1.1\r\nHost: {host}:{port}\r\nConnection: close\r\n\r\n")
        }
    };

    stream
        .write_all(head.as_bytes())
        .await
        .map_err(|e| LoopbackHttpError::Io(e.to_string()))?;
    if let Some(body) = json_body {
        if !body.is_empty() {
            stream
                .write_all(body)
                .await
                .map_err(|e| LoopbackHttpError::Io(e.to_string()))?;
        }
    }
    stream
        .flush()
        .await
        .map_err(|e| LoopbackHttpError::Io(e.to_string()))?;

    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    let head_split = loop {
        if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break i;
        }
        if max_response.is_some_and(|cap| buf.len() > cap) {
            return Err(LoopbackHttpError::Protocol("response too large".into()));
        }
        let n = stream
            .read(&mut chunk)
            .await
            .map_err(|e| LoopbackHttpError::Io(e.to_string()))?;
        if n == 0 {
            return Err(LoopbackHttpError::Protocol(
                "malformed http response".into(),
            ));
        }
        buf.extend_from_slice(&chunk[..n]);
    };

    let head_str = std::str::from_utf8(&buf[..head_split])
        .map_err(|e| LoopbackHttpError::Protocol(format!("non-UTF8 HTTP headers: {e}")))?;
    let mut lines = head_str.lines();
    let status_line = lines
        .next()
        .ok_or_else(|| LoopbackHttpError::Protocol("empty HTTP status line".into()))?
        .to_owned();
    let status: u16 = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| {
            LoopbackHttpError::Protocol(format!("invalid HTTP status: {status_line}"))
        })?;

    let mut content_length: Option<usize> = None;
    let mut chunked = false;
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            let key = k.trim();
            if key.eq_ignore_ascii_case("content-length") {
                content_length = v.trim().parse::<usize>().ok();
            } else if key.eq_ignore_ascii_case("transfer-encoding")
                && v.to_ascii_lowercase().contains("chunked")
            {
                chunked = true;
            }
        }
    }

    let head_end = head_split + 4;
    if let (Some(cap), Some(cl)) = (max_response, content_length) {
        if cl > cap {
            return Err(LoopbackHttpError::Protocol("response too large".into()));
        }
    }

    while content_length.is_none_or(|cl| buf.len() - head_end < cl) {
        if max_response.is_some_and(|cap| buf.len() > cap) {
            return Err(LoopbackHttpError::Protocol("response too large".into()));
        }
        let n = stream
            .read(&mut chunk)
            .await
            .map_err(|e| LoopbackHttpError::Io(e.to_string()))?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&chunk[..n]);
    }

    let body_raw = if let Some(cl) = content_length {
        let end = head_end.saturating_add(cl).min(buf.len());
        &buf[head_end..end]
    } else {
        &buf[head_end..]
    };

    let body = if chunked {
        decode_chunked(body_raw)?
    } else {
        body_raw.to_vec()
    };

    Ok(RawHttpResponse {
        status,
        status_line,
        body,
    })
}

fn decode_chunked(mut data: &[u8]) -> Result<Vec<u8>, LoopbackHttpError> {
    let mut out = Vec::new();
    while let Some(pos) = data.windows(2).position(|w| w == b"\r\n") {
        let size_str = std::str::from_utf8(&data[..pos])
            .map_err(|e| LoopbackHttpError::Protocol(format!("invalid chunk header: {e}")))?
            .split(';')
            .next()
            .unwrap_or("")
            .trim();
        let size = usize::from_str_radix(size_str, 16).map_err(|e| {
            LoopbackHttpError::Protocol(format!("invalid chunk size '{size_str}': {e}"))
        })?;
        data = &data[pos + 2..];
        if size == 0 {
            break;
        }
        if data.len() < size {
            return Err(LoopbackHttpError::Protocol("truncated chunked body".into()));
        }
        out.extend_from_slice(&data[..size]);
        data = &data[size..];
        if data.starts_with(b"\r\n") {
            data = &data[2..];
        }
    }
    Ok(out)
}
