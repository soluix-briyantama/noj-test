//! Outbound HTTP/1.1 and HTTP/2 adapter behind `noj_http::port::HttpEngine`.
#![forbid(unsafe_code)]

pub mod decoders;
#[cfg(any(test, feature = "fake"))]
pub mod fake;
pub mod http1;
pub mod http2;
pub mod port;
pub mod redirect;
pub mod timeouts;
pub mod tls;

use std::sync::Arc;
use std::time::Instant;

use async_trait::async_trait;
use noj_core::api::{EngineExchangeSummary, EngineRequest, HttpTransportError, HttpVersionPref};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio_util::sync::CancellationToken;

use crate::http1::reader::Http1ReadOutcome;
use crate::http1::target::{ParsedUrl, Scheme};
#[allow(clippy::disallowed_types)]
use crate::http1::Http1Transport;
#[allow(clippy::disallowed_types)]
use crate::http2::{Http2ExchangeOutcome, Http2Transport};
use crate::port::{HttpEngine, ResponseChunkSink};
use crate::redirect::apply_redirect;
use crate::timeouts::{connect_tcp, remaining_budget, resolve_host, with_timeout_and_cancel};
use crate::tls::{build_connector, map_tls_io_error, negotiated_alpn, parse_server_name};

/// Returns the default outbound `HttpEngine` implementation.
pub fn default_engine() -> Arc<dyn HttpEngine> {
    Arc::new(NativeHttpEngine::new())
}

/// Native outbound HTTP/1.1 + HTTP/2 engine with TLS, redirects, timeouts, and decoders.
#[derive(Debug, Default)]
pub struct NativeHttpEngine {
    #[allow(clippy::disallowed_types)]
    http1: Http1Transport,
    #[allow(clippy::disallowed_types)]
    http2: Http2Transport,
}

impl NativeHttpEngine {
    pub fn new() -> Self {
        Self::default()
    }
}

enum HopOutcome {
    Redirect { status: u16, location: String },
    Complete(Box<EngineExchangeSummary>),
}

#[async_trait]
impl HttpEngine for NativeHttpEngine {
    async fn send(
        &self,
        mut req: EngineRequest,
        cancel: CancellationToken,
        sink: Box<dyn ResponseChunkSink>,
    ) -> Result<EngineExchangeSummary, HttpTransportError> {
        if cancel.is_cancelled() {
            return Err(HttpTransportError::Cancelled);
        }

        let overall_started = Instant::now();
        let mut current_url = ParsedUrl::parse(&req.url)?;
        let mut redirects: u32 = 0;

        loop {
            match self
                .execute_hop(&req, &current_url, &cancel, sink.as_ref(), overall_started)
                .await?
            {
                HopOutcome::Complete(summary) => return Ok(*summary),
                HopOutcome::Redirect { status, location } => {
                    if redirects >= req.max_redirects {
                        return Err(HttpTransportError::Protocol(format!(
                            "exceeded maximum redirects ({})",
                            req.max_redirects
                        )));
                    }
                    redirects = redirects.saturating_add(1);
                    current_url = apply_redirect(&mut req, &current_url, status, &location)?;
                }
            }
        }
    }
}

impl NativeHttpEngine {
    async fn execute_hop(
        &self,
        req: &EngineRequest,
        parsed: &ParsedUrl,
        cancel: &CancellationToken,
        sink: &dyn ResponseChunkSink,
        overall_started: Instant,
    ) -> Result<HopOutcome, HttpTransportError> {
        let connect_started = Instant::now();

        // 1. DNS resolution
        let addrs = resolve_host(
            &parsed.host,
            parsed.port,
            connect_started,
            req.connect_timeout_ms,
            cancel,
        )
        .await?;

        // 2. TCP connect
        let tcp = connect_tcp(&addrs, connect_started, req.connect_timeout_ms, cancel).await?;

        match parsed.scheme {
            Scheme::Http => {
                let use_h2 = req.http_version == HttpVersionPref::Http2;
                self.exchange_stream(tcp, use_h2, req, parsed, cancel, sink, overall_started)
                    .await
            }
            Scheme::Https => {
                // 3. TLS handshake with ALPN
                let connector = build_connector(req.verify_tls, req.http_version)?;
                let server_name = parse_server_name(&parsed.host)?;
                let budget = remaining_budget(connect_started, req.connect_timeout_ms)?;
                let tls_stream = with_timeout_and_cancel(
                    async move {
                        connector
                            .connect(server_name, tcp)
                            .await
                            .map_err(map_tls_io_error)
                    },
                    budget,
                    HttpTransportError::ConnectTimeout,
                    cancel,
                )
                .await?;
                let use_h2 = match req.http_version {
                    HttpVersionPref::Http1Only => false,
                    HttpVersionPref::Http2 => true,
                    HttpVersionPref::AlpnDefault => negotiated_alpn(&tls_stream) == Some(b"h2"),
                };
                self.exchange_stream(
                    tls_stream,
                    use_h2,
                    req,
                    parsed,
                    cancel,
                    sink,
                    overall_started,
                )
                .await
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    async fn exchange_stream<S>(
        &self,
        stream: S,
        use_h2: bool,
        req: &EngineRequest,
        parsed: &ParsedUrl,
        cancel: &CancellationToken,
        sink: &dyn ResponseChunkSink,
        overall_started: Instant,
    ) -> Result<HopOutcome, HttpTransportError>
    where
        S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
    {
        let elapsed_ms =
            || u64::try_from(overall_started.elapsed().as_millis()).unwrap_or(u64::MAX);
        if use_h2 {
            match self
                .http2
                .exchange(stream, req, parsed, cancel, sink)
                .await?
            {
                Http2ExchangeOutcome::Redirect { status, location } => {
                    Ok(HopOutcome::Redirect { status, location })
                }
                Http2ExchangeOutcome::Complete(res) => {
                    Ok(HopOutcome::Complete(Box::new(EngineExchangeSummary {
                        head: res.head,
                        wire_body_bytes: res.wire_body_bytes,
                        decoded_body_bytes: res.decoded_body_bytes,
                        elapsed_ms: elapsed_ms(),
                    })))
                }
            }
        } else {
            match self
                .http1
                .exchange(stream, req, parsed, cancel, sink)
                .await?
            {
                Http1ReadOutcome::Redirect { status, location } => {
                    Ok(HopOutcome::Redirect { status, location })
                }
                Http1ReadOutcome::Complete(res) => {
                    Ok(HopOutcome::Complete(Box::new(EngineExchangeSummary {
                        head: res.head,
                        wire_body_bytes: res.wire_body_bytes,
                        decoded_body_bytes: res.decoded_body_bytes,
                        elapsed_ms: elapsed_ms(),
                    })))
                }
            }
        }
    }
}
