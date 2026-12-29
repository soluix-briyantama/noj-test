//! HTTP/2 transport implementation over ALPN or cleartext prior-knowledge (#496, #497, #498).
#![allow(clippy::disallowed_types)]

use std::future::poll_fn;
use std::time::{Duration, Instant};

use bytes::Bytes;
use http::header::{HeaderName, HeaderValue};
use http::{Method, Request, Uri};
use noj_core::api::{EngineRequest, EngineResponseHead, HttpTransportError, WireCapture};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use crate::decoders::DecoderPipeline;
use crate::http1::target::ParsedUrl;
use crate::http1::writer::{validate_method_token, MAX_BODY_PREVIEW};
use crate::port::ResponseChunkSink;
use crate::redirect::{find_location, is_redirect_status};
use crate::timeouts::with_timeout_and_cancel;

const H2_LIMITATION_LABEL: &str =
    "HTTP/2: header casing and frame order cannot be preserved on the wire";

/// Outcome of reading a complete HTTP/2 response.
pub struct Http2ReadResult {
    pub head: EngineResponseHead,
    pub wire_body_bytes: u64,
    pub decoded_body_bytes: u64,
    pub ttfb_ms: u64,
    pub download_ms: u64,
}

/// Either a redirect instruction (when `follow_redirects == true`) or a completed response.
pub enum Http2ExchangeOutcome {
    Redirect { status: u16, location: String },
    Complete(Http2ReadResult),
}

struct AbortOnDrop(JoinHandle<()>);

impl Drop for AbortOnDrop {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// HTTP/2 transport; disallowed outside `noj-http` via `clippy.toml`.
#[derive(Debug, Default)]
pub struct Http2Transport;

impl Http2Transport {
    /// Executes a single HTTP/2 request/response exchange over an already-connected
    /// TLS (ALPN `h2`) or cleartext (h2c prior-knowledge) stream.
    pub async fn exchange<S>(
        &self,
        stream: S,
        req: &EngineRequest,
        parsed: &ParsedUrl,
        cancel: &CancellationToken,
        sink: &dyn ResponseChunkSink,
    ) -> Result<Http2ExchangeOutcome, HttpTransportError>
    where
        S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
    {
        validate_method_token(&req.method)?;
        let (http_req, wire_capture) = build_h2_request(req, parsed)?;

        let handshake_timeout = (req.connect_timeout_ms > 0)
            .then(|| Duration::from_millis(u64::from(req.connect_timeout_ms)));
        let (send_req, connection) = with_timeout_and_cancel(
            async move {
                h2::client::handshake(stream).await.map_err(|e| {
                    HttpTransportError::Protocol(format!("HTTP/2 handshake failed: {e}"))
                })
            },
            handshake_timeout,
            HttpTransportError::ConnectTimeout,
            cancel,
        )
        .await?;

        let _conn_guard = AbortOnDrop(tokio::spawn(async move {
            let _ = connection.await;
        }));

        let mut ready = with_timeout_and_cancel(
            async move {
                send_req
                    .ready()
                    .await
                    .map_err(|e| HttpTransportError::Protocol(format!("HTTP/2 not ready: {e}")))
            },
            handshake_timeout,
            HttpTransportError::ConnectTimeout,
            cancel,
        )
        .await?;

        let sent_at = Instant::now();
        let end_of_stream = req.body.is_empty();
        let (response_fut, mut send_stream) =
            ready.send_request(http_req, end_of_stream).map_err(|e| {
                HttpTransportError::Protocol(format!("HTTP/2 send_request failed: {e}"))
            })?;

        if !end_of_stream {
            send_h2_body(&mut send_stream, &req.body, cancel).await?;
        }

        let read_timeout = (req.read_timeout_ms > 0)
            .then(|| Duration::from_millis(u64::from(req.read_timeout_ms)));
        let response = with_timeout_and_cancel(
            async move {
                response_fut.await.map_err(|e| {
                    HttpTransportError::Protocol(format!("HTTP/2 response error: {e}"))
                })
            },
            read_timeout,
            HttpTransportError::ReadTimeout,
            cancel,
        )
        .await?;

        let ttfb_ms = u64::try_from(sent_at.elapsed().as_millis()).unwrap_or(u64::MAX);
        let status = response.status().as_u16();
        let reason = response
            .status()
            .canonical_reason()
            .unwrap_or("")
            .to_owned();

        let mut headers = Vec::with_capacity(response.headers().len());
        let mut header_wire_bytes = 0_u64;
        for (name, value) in response.headers() {
            let n = name.as_str().to_owned();
            let v = String::from_utf8_lossy(value.as_bytes()).into_owned();
            header_wire_bytes = header_wire_bytes.saturating_add((n.len() + v.len() + 4) as u64);
            headers.push((n, v));
        }

        if req.follow_redirects && is_redirect_status(status) {
            if let Some(location) = find_location(&headers) {
                return Ok(Http2ExchangeOutcome::Redirect {
                    status,
                    location: location.to_owned(),
                });
            }
        }

        let head = EngineResponseHead {
            status,
            reason,
            http_version: "HTTP/2".to_owned(),
            headers,
            header_wire_bytes,
            wire_capture,
        };

        let download_started = Instant::now();
        sink.on_head(head.clone()).await?;

        let bodyless = req.method.eq_ignore_ascii_case("HEAD") || status == 204 || status == 304;
        if bodyless {
            return Ok(Http2ExchangeOutcome::Complete(Http2ReadResult {
                head,
                wire_body_bytes: 0,
                decoded_body_bytes: 0,
                ttfb_ms,
                download_ms: 0,
            }));
        }

        let mut decoder = DecoderPipeline::from_headers(&head.headers, req.decompress)?;
        let mut body_stream = response.into_body();

        loop {
            let next_chunk = with_timeout_and_cancel(
                async {
                    match body_stream.data().await {
                        Some(Ok(bytes)) => Ok(Some(bytes)),
                        Some(Err(e)) => Err(HttpTransportError::Protocol(format!(
                            "HTTP/2 data frame error: {e}"
                        ))),
                        None => Ok(None),
                    }
                },
                read_timeout,
                HttpTransportError::ReadTimeout,
                cancel,
            )
            .await?;

            let Some(chunk) = next_chunk else {
                break;
            };
            let _ = body_stream.flow_control().release_capacity(chunk.len());
            if let Some(decoded) = decoder.push(&chunk)? {
                sink.on_chunk(decoded).await?;
            }
        }

        let (tail, wire_body_bytes, decoded_body_bytes) = decoder.finish()?;
        if let Some(chunk) = tail {
            sink.on_chunk(chunk).await?;
        }

        let download_ms = u64::try_from(download_started.elapsed().as_millis()).unwrap_or(u64::MAX);
        Ok(Http2ExchangeOutcome::Complete(Http2ReadResult {
            head,
            wire_body_bytes,
            decoded_body_bytes,
            ttfb_ms,
            download_ms,
        }))
    }
}

fn build_h2_request(
    req: &EngineRequest,
    parsed: &ParsedUrl,
) -> Result<(Request<()>, WireCapture), HttpTransportError> {
    let method = Method::from_bytes(req.method.as_bytes()).map_err(|e| {
        HttpTransportError::Protocol(format!("invalid HTTP/2 method '{}': {e}", req.method))
    })?;
    let authority = parsed.authority();
    let target = parsed.serialize_target(req.auto_encode_url);

    let uri = Uri::builder()
        .scheme(parsed.scheme.as_str())
        .authority(authority.as_str())
        .path_and_query(target.as_str())
        .build()
        .map_err(|e| HttpTransportError::InvalidUrl(format!("invalid HTTP/2 URI: {e}")))?;

    let mut builder = Request::builder().method(method).uri(uri);
    let mut logical_headers = Vec::with_capacity(256 + req.headers.len() * 32);
    logical_headers.extend_from_slice(format!(":method: {}\r\n", req.method).as_bytes());
    logical_headers
        .extend_from_slice(format!(":scheme: {}\r\n", parsed.scheme.as_str()).as_bytes());
    logical_headers.extend_from_slice(format!(":authority: {authority}\r\n").as_bytes());
    logical_headers.extend_from_slice(format!(":path: {target}\r\n").as_bytes());

    for (k, v) in &req.headers {
        let lower = k.to_ascii_lowercase();
        if matches!(
            lower.as_str(),
            "connection"
                | "keep-alive"
                | "proxy-connection"
                | "transfer-encoding"
                | "upgrade"
                | "host"
        ) {
            continue;
        }
        let header_name = HeaderName::from_bytes(lower.as_bytes()).map_err(|e| {
            HttpTransportError::Protocol(format!("invalid HTTP/2 header name '{k}': {e}"))
        })?;
        let header_val = HeaderValue::from_str(v).map_err(|e| {
            HttpTransportError::Protocol(format!("invalid HTTP/2 header value for '{k}': {e}"))
        })?;
        builder = builder.header(header_name, header_val);
        logical_headers.extend_from_slice(lower.as_bytes());
        logical_headers.extend_from_slice(b": ");
        logical_headers.extend_from_slice(v.as_bytes());
        logical_headers.extend_from_slice(b"\r\n");
    }
    logical_headers.extend_from_slice(b"\r\n");

    let http_req = builder.body(()).map_err(|e| {
        HttpTransportError::Protocol(format!("failed to build HTTP/2 request: {e}"))
    })?;

    let preview_len = req.body.len().min(MAX_BODY_PREVIEW);
    let wire_capture = WireCapture {
        is_exact_wire: false,
        limitation_label: Some(H2_LIMITATION_LABEL.to_owned()),
        header_bytes: logical_headers,
        body_preview: req.body[..preview_len].to_vec(),
        body_truncated: req.body.len() > MAX_BODY_PREVIEW,
    };

    Ok((http_req, wire_capture))
}

async fn send_h2_body(
    send_stream: &mut h2::SendStream<Bytes>,
    body: &[u8],
    cancel: &CancellationToken,
) -> Result<(), HttpTransportError> {
    let mut offset = 0;
    while offset < body.len() {
        let remaining = body.len() - offset;
        send_stream.reserve_capacity(remaining);
        let cap = with_timeout_and_cancel(
            poll_fn(|cx| {
                send_stream.poll_capacity(cx).map(|opt| match opt {
                    Some(Ok(n)) => Ok(n),
                    Some(Err(e)) => Err(HttpTransportError::Protocol(format!(
                        "HTTP/2 flow control error: {e}"
                    ))),
                    None => Err(HttpTransportError::Protocol(
                        "HTTP/2 send stream closed unexpectedly".into(),
                    )),
                })
            }),
            None,
            HttpTransportError::Io("HTTP/2 send timed out".into()),
            cancel,
        )
        .await?;

        let take = cap.min(remaining);
        let end = offset + take;
        let is_last = end == body.len();
        send_stream
            .send_data(Bytes::copy_from_slice(&body[offset..end]), is_last)
            .map_err(|e| HttpTransportError::Protocol(format!("HTTP/2 send_data failed: {e}")))?;
        offset = end;
    }
    Ok(())
}
