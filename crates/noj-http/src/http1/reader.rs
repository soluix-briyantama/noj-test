//! Streaming HTTP/1.1 response parser supporting 1xx skips, Content-Length,
//! Transfer-Encoding: chunked (extensions & trailers), and EOF-delimited bodies (#490).

use std::time::Instant;

use noj_core::api::{EngineResponseHead, HttpTransportError, WireCapture};
use tokio::io::AsyncRead;
use tokio_util::sync::CancellationToken;

use crate::decoders::DecoderPipeline;
use crate::port::ResponseChunkSink;
use crate::redirect::{find_location, is_redirect_status};
use crate::timeouts::read_with_timeout;

const READ_BUF_SIZE: usize = 16 * 1024;
const MAX_HEADER_BYTES: usize = 512 * 1024;

/// Outcome of reading a complete HTTP/1.1 response.
pub struct Http1ReadResult {
    pub head: EngineResponseHead,
    pub wire_body_bytes: u64,
    pub decoded_body_bytes: u64,
    pub ttfb_ms: u64,
    pub download_ms: u64,
}

/// Either a redirect instruction (when `follow_redirects == true`) or a completed response.
pub enum Http1ReadOutcome {
    Redirect { status: u16, location: String },
    Complete(Http1ReadResult),
}

fn find_crlf_crlf(buf: &[u8]) -> Option<usize> {
    buf.windows(4).position(|w| w == b"\r\n\r\n")
}

fn find_crlf(buf: &[u8]) -> Option<usize> {
    buf.windows(2).position(|w| w == b"\r\n")
}

fn parse_head_block(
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
        .filter(|v| v.starts_with("HTTP/"))
        .ok_or_else(|| {
            HttpTransportError::Protocol(format!("invalid HTTP status line: {status_line}"))
        })?
        .to_owned();
    let status_str = parts.next().ok_or_else(|| {
        HttpTransportError::Protocol(format!("missing status code: {status_line}"))
    })?;
    let status = status_str
        .parse::<u16>()
        .map_err(|_| HttpTransportError::Protocol(format!("invalid status code: {status_str}")))?;
    let reason = parts.next().unwrap_or("").to_owned();

    let mut headers = Vec::new();
    for line in lines {
        if line.is_empty() {
            continue;
        }
        let Some((name, value)) = line.split_once(':') else {
            return Err(HttpTransportError::Protocol(format!(
                "malformed response header line: {line}"
            )));
        };
        headers.push((name.trim().to_owned(), value.trim().to_owned()));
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

fn is_chunked(headers: &[(String, String)]) -> bool {
    headers.iter().any(|(k, v)| {
        k.eq_ignore_ascii_case("transfer-encoding")
            && v.split(',')
                .any(|tok| tok.trim().eq_ignore_ascii_case("chunked"))
    })
}

fn parse_content_length(headers: &[(String, String)]) -> Result<Option<u64>, HttpTransportError> {
    let mut found: Option<u64> = None;
    for (k, v) in headers {
        if !k.eq_ignore_ascii_case("content-length") {
            continue;
        }
        let parsed = v.trim().parse::<u64>().map_err(|_| {
            HttpTransportError::Protocol(format!("invalid Content-Length header: '{v}'"))
        })?;
        if let Some(prev) = found {
            if prev != parsed {
                return Err(HttpTransportError::Protocol(
                    "conflicting Content-Length headers".into(),
                ));
            }
        } else {
            found = Some(parsed);
        }
    }
    Ok(found)
}

/// Reads an HTTP/1.1 response, skipping any `1xx` informational heads.
/// When `follow_redirects` is true and the response is a redirect with a `Location` header,
/// returns `Http1ReadOutcome::Redirect` without invoking `sink`.
#[allow(clippy::too_many_arguments)]
pub async fn read_response<R: AsyncRead + Unpin>(
    stream: &mut R,
    request_method: &str,
    wire_capture: WireCapture,
    decompress: bool,
    follow_redirects: bool,
    read_timeout_ms: u32,
    cancel: &CancellationToken,
    sink: &dyn ResponseChunkSink,
    sent_at: Instant,
) -> Result<Http1ReadOutcome, HttpTransportError> {
    let mut buf = Vec::with_capacity(4096);
    let mut tmp = [0u8; READ_BUF_SIZE];
    let mut ttfb_ms: Option<u64> = None;

    // Read response heads, skipping 1xx informational responses (except 101).
    let head = loop {
        let head_end = loop {
            if let Some(pos) = find_crlf_crlf(&buf) {
                break pos;
            }
            if buf.len() > MAX_HEADER_BYTES {
                return Err(HttpTransportError::Protocol(
                    "response headers exceeded 512 KiB limit".into(),
                ));
            }
            let n = read_with_timeout(stream, &mut tmp, read_timeout_ms, cancel).await?;
            if n == 0 {
                return Err(HttpTransportError::Protocol(
                    "unexpected EOF while reading response headers".into(),
                ));
            }
            if ttfb_ms.is_none() {
                ttfb_ms = Some(u64::try_from(sent_at.elapsed().as_millis()).unwrap_or(u64::MAX));
            }
            buf.extend_from_slice(&tmp[..n]);
        };

        let parsed = parse_head_block(&buf[..head_end], wire_capture.clone())?;
        buf.drain(..head_end + 4);

        if (100..200).contains(&parsed.status) && parsed.status != 101 {
            continue;
        }
        break parsed;
    };

    let ttfb_ms = ttfb_ms.unwrap_or(0);

    if follow_redirects && is_redirect_status(head.status) {
        if let Some(location) = find_location(&head.headers) {
            return Ok(Http1ReadOutcome::Redirect {
                status: head.status,
                location: location.to_owned(),
            });
        }
    }

    let download_started = Instant::now();
    sink.on_head(head.clone()).await?;

    let bodyless = request_method.eq_ignore_ascii_case("HEAD")
        || head.status == 204
        || head.status == 304
        || (100..200).contains(&head.status);

    if bodyless {
        return Ok(Http1ReadOutcome::Complete(Http1ReadResult {
            head,
            wire_body_bytes: 0,
            decoded_body_bytes: 0,
            ttfb_ms,
            download_ms: 0,
        }));
    }

    let mut decoder = DecoderPipeline::from_headers(&head.headers, decompress)?;

    if is_chunked(&head.headers) {
        read_chunked_body(
            stream,
            &mut buf,
            &mut tmp,
            read_timeout_ms,
            cancel,
            &mut decoder,
            sink,
        )
        .await?;
    } else if let Some(content_length) = parse_content_length(&head.headers)? {
        read_fixed_body(
            stream,
            &mut buf,
            &mut tmp,
            content_length,
            read_timeout_ms,
            cancel,
            &mut decoder,
            sink,
        )
        .await?;
    } else {
        read_eof_body(
            stream,
            &mut buf,
            &mut tmp,
            read_timeout_ms,
            cancel,
            &mut decoder,
            sink,
        )
        .await?;
    }

    let (tail, wire_body_bytes, decoded_body_bytes) = decoder.finish()?;
    if let Some(chunk) = tail {
        sink.on_chunk(chunk).await?;
    }

    let download_ms = u64::try_from(download_started.elapsed().as_millis()).unwrap_or(u64::MAX);
    Ok(Http1ReadOutcome::Complete(Http1ReadResult {
        head,
        wire_body_bytes,
        decoded_body_bytes,
        ttfb_ms,
        download_ms,
    }))
}

async fn emit_wire_slice(
    slice: &[u8],
    decoder: &mut DecoderPipeline,
    sink: &dyn ResponseChunkSink,
) -> Result<(), HttpTransportError> {
    if slice.is_empty() {
        return Ok(());
    }
    if let Some(decoded) = decoder.push(slice)? {
        sink.on_chunk(decoded).await?;
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn read_fixed_body<R: AsyncRead + Unpin>(
    stream: &mut R,
    buf: &mut Vec<u8>,
    tmp: &mut [u8],
    content_length: u64,
    read_timeout_ms: u32,
    cancel: &CancellationToken,
    decoder: &mut DecoderPipeline,
    sink: &dyn ResponseChunkSink,
) -> Result<(), HttpTransportError> {
    let mut remaining = content_length;

    if !buf.is_empty() && remaining > 0 {
        let take = (remaining as usize).min(buf.len());
        emit_wire_slice(&buf[..take], decoder, sink).await?;
        buf.drain(..take);
        remaining -= take as u64;
    }

    while remaining > 0 {
        let n = read_with_timeout(stream, tmp, read_timeout_ms, cancel).await?;
        if n == 0 {
            return Err(HttpTransportError::Protocol(format!(
                "unexpected EOF with {remaining} bytes remaining in Content-Length body"
            )));
        }
        let take = (remaining as usize).min(n);
        emit_wire_slice(&tmp[..take], decoder, sink).await?;
        remaining -= take as u64;
    }
    Ok(())
}

async fn read_eof_body<R: AsyncRead + Unpin>(
    stream: &mut R,
    buf: &mut Vec<u8>,
    tmp: &mut [u8],
    read_timeout_ms: u32,
    cancel: &CancellationToken,
    decoder: &mut DecoderPipeline,
    sink: &dyn ResponseChunkSink,
) -> Result<(), HttpTransportError> {
    if !buf.is_empty() {
        emit_wire_slice(buf, decoder, sink).await?;
        buf.clear();
    }
    loop {
        let n = read_with_timeout(stream, tmp, read_timeout_ms, cancel).await?;
        if n == 0 {
            break;
        }
        emit_wire_slice(&tmp[..n], decoder, sink).await?;
    }
    Ok(())
}

async fn read_line_crlf<R: AsyncRead + Unpin>(
    stream: &mut R,
    buf: &mut Vec<u8>,
    tmp: &mut [u8],
    read_timeout_ms: u32,
    cancel: &CancellationToken,
) -> Result<Vec<u8>, HttpTransportError> {
    loop {
        if let Some(pos) = find_crlf(buf) {
            let line = buf[..pos].to_vec();
            buf.drain(..pos + 2);
            return Ok(line);
        }
        if buf.len() > MAX_HEADER_BYTES {
            return Err(HttpTransportError::Protocol(
                "chunked line exceeded limit".into(),
            ));
        }
        let n = read_with_timeout(stream, tmp, read_timeout_ms, cancel).await?;
        if n == 0 {
            return Err(HttpTransportError::Protocol(
                "unexpected EOF inside chunked transfer encoding".into(),
            ));
        }
        buf.extend_from_slice(&tmp[..n]);
    }
}

async fn read_chunked_body<R: AsyncRead + Unpin>(
    stream: &mut R,
    buf: &mut Vec<u8>,
    tmp: &mut [u8],
    read_timeout_ms: u32,
    cancel: &CancellationToken,
    decoder: &mut DecoderPipeline,
    sink: &dyn ResponseChunkSink,
) -> Result<(), HttpTransportError> {
    loop {
        let size_line = read_line_crlf(stream, buf, tmp, read_timeout_ms, cancel).await?;
        let size_str = std::str::from_utf8(&size_line)
            .map_err(|_| HttpTransportError::Protocol("non-UTF8 chunk size line".into()))?;
        // Strip optional chunk extensions (`;ext=val`).
        let hex_part = size_str.split_once(';').map_or(size_str, |(s, _)| s).trim();
        let chunk_size = u64::from_str_radix(hex_part, 16).map_err(|_| {
            HttpTransportError::Protocol(format!("invalid chunk size: '{hex_part}'"))
        })?;

        if chunk_size == 0 {
            // Consume optional trailer headers until empty line (`\r\n`).
            loop {
                let trailer = read_line_crlf(stream, buf, tmp, read_timeout_ms, cancel).await?;
                if trailer.is_empty() {
                    return Ok(());
                }
            }
        }

        // Stream chunk payload incrementally as bytes arrive.
        let mut remaining = chunk_size;
        if !buf.is_empty() {
            let take = (remaining as usize).min(buf.len());
            emit_wire_slice(&buf[..take], decoder, sink).await?;
            buf.drain(..take);
            remaining -= take as u64;
        }
        while remaining > 0 {
            let n = read_with_timeout(stream, tmp, read_timeout_ms, cancel).await?;
            if n == 0 {
                return Err(HttpTransportError::Protocol(
                    "unexpected EOF inside chunk data".into(),
                ));
            }
            let take = (remaining as usize).min(n);
            emit_wire_slice(&tmp[..take], decoder, sink).await?;
            remaining -= take as u64;
            if n > take {
                buf.extend_from_slice(&tmp[take..n]);
            }
        }

        // Consume trailing `\r\n` after chunk data.
        while buf.len() < 2 {
            let n = read_with_timeout(stream, tmp, read_timeout_ms, cancel).await?;
            if n == 0 {
                return Err(HttpTransportError::Protocol(
                    "unexpected EOF expecting CRLF after chunk".into(),
                ));
            }
            buf.extend_from_slice(&tmp[..n]);
        }
        if &buf[..2] != b"\r\n" {
            return Err(HttpTransportError::Protocol(
                "missing CRLF after chunk data".into(),
            ));
        }
        buf.drain(..2);
    }
}
