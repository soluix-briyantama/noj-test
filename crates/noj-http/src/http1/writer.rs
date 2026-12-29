//! Byte-exact HTTP/1.1 request serializer and wire capture (#489, #495).

use noj_core::api::{EngineRequest, HttpTransportError, WireCapture};
use tokio::io::AsyncWrite;
use tokio_util::sync::CancellationToken;

use crate::http1::target::ParsedUrl;
use crate::timeouts::{flush_cancellable, write_all_cancellable};

/// Maximum sent body bytes retained in `WireCapture::body_preview` (1 MiB).
pub const MAX_BODY_PREVIEW: usize = 1024 * 1024;

/// Validates an RFC 9110 HTTP method token (`1*tchar`).
pub fn validate_method_token(method: &str) -> Result<(), HttpTransportError> {
    if method.is_empty() || !method.bytes().all(is_tchar) {
        return Err(HttpTransportError::Protocol(format!(
            "invalid HTTP method token: '{method}'"
        )));
    }
    Ok(())
}

fn is_tchar(b: u8) -> bool {
    b.is_ascii_alphanumeric()
        || matches!(
            b,
            b'!' | b'#'
                | b'$'
                | b'%'
                | b'&'
                | b'\''
                | b'*'
                | b'+'
                | b'-'
                | b'.'
                | b'^'
                | b'_'
                | b'`'
                | b'|'
                | b'~'
        )
}

/// Serializes an HTTP/1.1 request head preserving exact method token, target, header order,
/// duplicate headers, and original header casing, returning `(header_bytes, WireCapture)`.
pub fn build_request_head(
    req: &EngineRequest,
    parsed: &ParsedUrl,
) -> Result<(Vec<u8>, WireCapture), HttpTransportError> {
    validate_method_token(&req.method)?;
    let target = parsed.serialize_target(req.auto_encode_url);
    let authority = parsed.authority();

    let mut header_bytes = Vec::with_capacity(256 + req.headers.len() * 32);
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
        header_bytes.extend_from_slice(authority.as_bytes());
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
    let has_transfer_encoding = req
        .headers
        .iter()
        .any(|(k, _)| k.eq_ignore_ascii_case("transfer-encoding"));
    if !req.body.is_empty() && !has_content_length && !has_transfer_encoding {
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

    Ok((header_bytes, wire_capture))
}

/// Writes serialized HTTP/1.1 request head and body to `stream` and flushes.
pub async fn write_request<W: AsyncWrite + Unpin>(
    stream: &mut W,
    header_bytes: &[u8],
    body: &[u8],
    cancel: &CancellationToken,
) -> Result<(), HttpTransportError> {
    write_all_cancellable(stream, header_bytes, cancel).await?;
    if !body.is_empty() {
        write_all_cancellable(stream, body, cancel).await?;
    }
    flush_cancellable(stream, cancel).await
}
