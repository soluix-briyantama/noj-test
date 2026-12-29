//! Outbound HTTP/1.1 and HTTP/2 adapter behind `noj_http::port::HttpEngine`.
#![forbid(unsafe_code)]

pub mod audit;
pub mod decoders;
pub mod fake;
pub mod http1;
pub mod http2;
pub mod port;
pub mod redirect;
pub mod timeline;
pub mod timeouts;
pub mod tls;

use std::sync::Arc;
use std::time::Instant;

use async_trait::async_trait;
use noj_core::api::{EngineExchangeSummary, EngineRequest, HttpTransportError, HttpVersionPref};
use tokio_util::sync::CancellationToken;

use crate::http1::reader::Http1ReadOutcome;
use crate::http1::target::{ParsedUrl, Scheme};
#[allow(clippy::disallowed_types)]
use crate::http1::Http1Transport;
#[allow(clippy::disallowed_types)]
use crate::http2::{Http2ExchangeOutcome, Http2Transport};
use crate::port::{HttpEngine, ResponseChunkSink};
use crate::redirect::apply_redirect;
use crate::timeline::{PhaseTimings, RedirectHop, TlsConnectionInfo};
use crate::timeouts::{connect_tcp, remaining_budget, resolve_host, with_timeout_and_cancel};
use crate::tls::{
    build_connector, extract_connection_info, map_tls_io_error, negotiated_alpn, parse_server_name,
};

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

struct CompletedHop {
    summary: EngineExchangeSummary,
    _timings: PhaseTimings,
    _tls: Option<TlsConnectionInfo>,
}

enum HopOutcome {
    Redirect { status: u16, location: String },
    Complete(Box<CompletedHop>),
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
        let mut hops: Vec<RedirectHop> = Vec::new();

        loop {
            match self
                .execute_hop(&req, &current_url, &cancel, sink.as_ref(), overall_started)
                .await?
            {
                HopOutcome::Complete(done) => return Ok(done.summary),
                HopOutcome::Redirect { status, location } => {
                    if u32::try_from(hops.len()).unwrap_or(u32::MAX) >= req.max_redirects {
                        return Err(HttpTransportError::Protocol(format!(
                            "exceeded maximum redirects ({})",
                            req.max_redirects
                        )));
                    }
                    hops.push(RedirectHop {
                        status,
                        location: location.clone(),
                    });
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
        let dns_started = Instant::now();
        let addrs = resolve_host(
            &parsed.host,
            parsed.port,
            connect_started,
            req.connect_timeout_ms,
            cancel,
        )
        .await?;
        let dns_ms = u64::try_from(dns_started.elapsed().as_millis()).unwrap_or(u64::MAX);

        // 2. TCP connect
        let tcp_started = Instant::now();
        let tcp = connect_tcp(&addrs, connect_started, req.connect_timeout_ms, cancel).await?;
        let connect_ms = u64::try_from(tcp_started.elapsed().as_millis()).unwrap_or(u64::MAX);

        match parsed.scheme {
            Scheme::Http => {
                if req.http_version == HttpVersionPref::Http2 {
                    match self.http2.exchange(tcp, req, parsed, cancel, sink).await? {
                        Http2ExchangeOutcome::Redirect { status, location } => {
                            Ok(HopOutcome::Redirect { status, location })
                        }
                        Http2ExchangeOutcome::Complete(res) => {
                            Ok(HopOutcome::Complete(Box::new(CompletedHop {
                                summary: EngineExchangeSummary {
                                    head: res.head,
                                    wire_body_bytes: res.wire_body_bytes,
                                    decoded_body_bytes: res.decoded_body_bytes,
                                    elapsed_ms: u64::try_from(
                                        overall_started.elapsed().as_millis(),
                                    )
                                    .unwrap_or(u64::MAX),
                                },
                                _timings: PhaseTimings {
                                    dns_ms,
                                    connect_ms,
                                    tls_ms: 0,
                                    ttfb_ms: res.ttfb_ms,
                                    download_ms: res.download_ms,
                                },
                                _tls: None,
                            })))
                        }
                    }
                } else {
                    match self.http1.exchange(tcp, req, parsed, cancel, sink).await? {
                        Http1ReadOutcome::Redirect { status, location } => {
                            Ok(HopOutcome::Redirect { status, location })
                        }
                        Http1ReadOutcome::Complete(res) => {
                            Ok(HopOutcome::Complete(Box::new(CompletedHop {
                                summary: EngineExchangeSummary {
                                    head: res.head,
                                    wire_body_bytes: res.wire_body_bytes,
                                    decoded_body_bytes: res.decoded_body_bytes,
                                    elapsed_ms: u64::try_from(
                                        overall_started.elapsed().as_millis(),
                                    )
                                    .unwrap_or(u64::MAX),
                                },
                                _timings: PhaseTimings {
                                    dns_ms,
                                    connect_ms,
                                    tls_ms: 0,
                                    ttfb_ms: res.ttfb_ms,
                                    download_ms: res.download_ms,
                                },
                                _tls: None,
                            })))
                        }
                    }
                }
            }
            Scheme::Https => {
                // 3. TLS handshake with ALPN
                let tls_started = Instant::now();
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
                let tls_ms = u64::try_from(tls_started.elapsed().as_millis()).unwrap_or(u64::MAX);
                let tls_info = extract_connection_info(&tls_stream, !req.verify_tls);
                let use_h2 = match req.http_version {
                    HttpVersionPref::Http1Only => false,
                    HttpVersionPref::Http2 => true,
                    HttpVersionPref::AlpnDefault => negotiated_alpn(&tls_stream) == Some(b"h2"),
                };

                if use_h2 {
                    match self
                        .http2
                        .exchange(tls_stream, req, parsed, cancel, sink)
                        .await?
                    {
                        Http2ExchangeOutcome::Redirect { status, location } => {
                            Ok(HopOutcome::Redirect { status, location })
                        }
                        Http2ExchangeOutcome::Complete(res) => {
                            Ok(HopOutcome::Complete(Box::new(CompletedHop {
                                summary: EngineExchangeSummary {
                                    head: res.head,
                                    wire_body_bytes: res.wire_body_bytes,
                                    decoded_body_bytes: res.decoded_body_bytes,
                                    elapsed_ms: u64::try_from(
                                        overall_started.elapsed().as_millis(),
                                    )
                                    .unwrap_or(u64::MAX),
                                },
                                _timings: PhaseTimings {
                                    dns_ms,
                                    connect_ms,
                                    tls_ms,
                                    ttfb_ms: res.ttfb_ms,
                                    download_ms: res.download_ms,
                                },
                                _tls: Some(tls_info),
                            })))
                        }
                    }
                } else {
                    match self
                        .http1
                        .exchange(tls_stream, req, parsed, cancel, sink)
                        .await?
                    {
                        Http1ReadOutcome::Redirect { status, location } => {
                            Ok(HopOutcome::Redirect { status, location })
                        }
                        Http1ReadOutcome::Complete(res) => {
                            Ok(HopOutcome::Complete(Box::new(CompletedHop {
                                summary: EngineExchangeSummary {
                                    head: res.head,
                                    wire_body_bytes: res.wire_body_bytes,
                                    decoded_body_bytes: res.decoded_body_bytes,
                                    elapsed_ms: u64::try_from(
                                        overall_started.elapsed().as_millis(),
                                    )
                                    .unwrap_or(u64::MAX),
                                },
                                _timings: PhaseTimings {
                                    dns_ms,
                                    connect_ms,
                                    tls_ms,
                                    ttfb_ms: res.ttfb_ms,
                                    download_ms: res.download_ms,
                                },
                                _tls: Some(tls_info),
                            })))
                        }
                    }
                }
            }
        }
    }
}
