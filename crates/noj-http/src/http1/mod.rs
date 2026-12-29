//! Byte-exact HTTP/1.1 transport implementation (#487, #489, #490, #495).
#![allow(clippy::disallowed_types)]

pub mod reader;
pub mod target;
pub mod writer;

use std::time::Instant;

use noj_core::api::{EngineRequest, HttpTransportError};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio_util::sync::CancellationToken;

use crate::http1::reader::{read_response, Http1ReadOutcome};
use crate::http1::target::ParsedUrl;
use crate::http1::writer::{build_request_head, write_request};
use crate::port::ResponseChunkSink;

/// Raw HTTP/1.1 transport; disallowed outside `noj-http` via `clippy.toml`.
#[derive(Debug, Default)]
pub struct Http1Transport;

impl Http1Transport {
    /// Executes a single HTTP/1.1 request/response exchange over `stream`.
    pub async fn exchange<S: AsyncRead + AsyncWrite + Unpin>(
        &self,
        mut stream: S,
        req: &EngineRequest,
        parsed: &ParsedUrl,
        cancel: &CancellationToken,
        sink: &dyn ResponseChunkSink,
    ) -> Result<Http1ReadOutcome, HttpTransportError> {
        let (header_bytes, wire_capture) = build_request_head(req, parsed)?;
        let sent_at = Instant::now();
        write_request(&mut stream, &header_bytes, &req.body, cancel).await?;
        read_response(
            &mut stream,
            &req.method,
            wire_capture,
            req.decompress,
            req.follow_redirects,
            req.read_timeout_ms,
            cancel,
            sink,
            sent_at,
        )
        .await
    }
}
