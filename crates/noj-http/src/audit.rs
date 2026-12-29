//! Outbound connection audit log and policy-enforcing `HttpEngine` decorator (#695).

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use noj_core::api::{
    is_loopback_host, EngineExchangeSummary, EngineRequest, HttpTransportError, NetworkPurpose,
    OutboundDecision, OutboundPolicy,
};
use tokio_util::sync::CancellationToken;

use crate::http1::target::ParsedUrl;
use crate::port::{HttpEngine, ResponseChunkSink};

/// Single recorded outbound HTTP attempt evaluated against an `OutboundPolicy`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditRecord {
    pub purpose: NetworkPurpose,
    pub url: String,
    pub allowed: bool,
}

/// Thread-safe log of outbound HTTP attempts.
#[derive(Debug, Clone, Default)]
pub struct OutboundAuditLog {
    records: Arc<Mutex<Vec<AuditRecord>>>,
}

impl OutboundAuditLog {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record(&self, entry: AuditRecord) {
        let mut guard = self
            .records
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.push(entry);
    }

    pub fn records(&self) -> Vec<AuditRecord> {
        self.records
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    pub fn clear(&self) {
        let mut guard = self
            .records
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.clear();
    }

    /// Number of allowed outbound records targeting a non-loopback host.
    pub fn non_loopback_count(&self) -> usize {
        self.records
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
            .filter(|rec| rec.allowed && !url_is_loopback(&rec.url))
            .count()
    }
}

fn url_is_loopback(url: &str) -> bool {
    ParsedUrl::parse(url).is_ok_and(|parsed| is_loopback_host(&parsed.host))
}

/// `HttpEngine` decorator that enforces an `OutboundPolicy` and records every attempt.
pub struct AuditingHttpEngine<E: HttpEngine> {
    inner: E,
    policy: Arc<dyn OutboundPolicy>,
    audit_log: OutboundAuditLog,
    purpose: NetworkPurpose,
}

impl<E: HttpEngine> AuditingHttpEngine<E> {
    pub fn new(inner: E, policy: Arc<dyn OutboundPolicy>, audit_log: OutboundAuditLog) -> Self {
        Self::with_purpose(inner, policy, audit_log, NetworkPurpose::ApiCall)
    }

    pub fn with_purpose(
        inner: E,
        policy: Arc<dyn OutboundPolicy>,
        audit_log: OutboundAuditLog,
        purpose: NetworkPurpose,
    ) -> Self {
        Self {
            inner,
            policy,
            audit_log,
            purpose,
        }
    }

    pub fn audit_log(&self) -> &OutboundAuditLog {
        &self.audit_log
    }

    pub fn inner(&self) -> &E {
        &self.inner
    }
}

#[async_trait]
impl<E: HttpEngine> HttpEngine for AuditingHttpEngine<E> {
    async fn send(
        &self,
        req: EngineRequest,
        cancel: CancellationToken,
        sink: Box<dyn ResponseChunkSink>,
    ) -> Result<EngineExchangeSummary, HttpTransportError> {
        let parsed = match ParsedUrl::parse(&req.url) {
            Ok(parsed) => parsed,
            Err(err) => {
                self.audit_log.record(AuditRecord {
                    purpose: self.purpose,
                    url: req.url.clone(),
                    allowed: false,
                });
                return Err(err);
            }
        };

        match self.policy.check(self.purpose, &parsed.host) {
            OutboundDecision::Allow => {
                self.audit_log.record(AuditRecord {
                    purpose: self.purpose,
                    url: req.url.clone(),
                    allowed: true,
                });
                self.inner.send(req, cancel, sink).await
            }
            OutboundDecision::Deny { reason } => {
                self.audit_log.record(AuditRecord {
                    purpose: self.purpose,
                    url: req.url.clone(),
                    allowed: false,
                });
                Err(HttpTransportError::Protocol(format!(
                    "blocked by outbound policy: {reason}"
                )))
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use bytes::Bytes;
    use noj_core::api::{DefaultOutboundPolicy, EngineResponseHead, HttpVersionPref, WireCapture};

    struct NoopSink;

    #[async_trait]
    impl ResponseChunkSink for NoopSink {
        async fn on_head(&self, _head: EngineResponseHead) -> Result<(), HttpTransportError> {
            Ok(())
        }

        async fn on_chunk(&self, _chunk: Bytes) -> Result<(), HttpTransportError> {
            Ok(())
        }
    }

    struct StubOkEngine;

    #[async_trait]
    impl HttpEngine for StubOkEngine {
        async fn send(
            &self,
            _req: EngineRequest,
            _cancel: CancellationToken,
            sink: Box<dyn ResponseChunkSink>,
        ) -> Result<EngineExchangeSummary, HttpTransportError> {
            let head = EngineResponseHead {
                status: 200,
                reason: "OK".to_owned(),
                http_version: "HTTP/1.1".to_owned(),
                headers: Vec::new(),
                header_wire_bytes: 0,
                wire_capture: WireCapture::default(),
            };
            sink.on_head(head.clone()).await?;
            Ok(EngineExchangeSummary {
                head,
                wire_body_bytes: 0,
                decoded_body_bytes: 0,
                elapsed_ms: 0,
            })
        }
    }

    fn req_for(url: &str) -> EngineRequest {
        EngineRequest {
            method: "GET".to_owned(),
            url: url.to_owned(),
            auto_encode_url: false,
            headers: Vec::new(),
            body: Vec::new(),
            http_version: HttpVersionPref::AlpnDefault,
            connect_timeout_ms: 1000,
            read_timeout_ms: 1000,
            follow_redirects: false,
            max_redirects: 0,
            verify_tls: true,
            decompress: true,
        }
    }

    #[tokio::test]
    async fn offline_policy_allows_loopback_and_blocks_external() {
        let policy = Arc::new(DefaultOutboundPolicy {
            offline_mode: true,
            allow_update_check: false,
        });
        let log = OutboundAuditLog::new();
        let engine = AuditingHttpEngine::new(StubOkEngine, policy, log.clone());

        let ok = engine
            .send(
                req_for("http://127.0.0.1:8080/health"),
                CancellationToken::new(),
                Box::new(NoopSink),
            )
            .await;
        assert!(ok.is_ok());

        let blocked = engine
            .send(
                req_for("https://api.example.com/v1/items"),
                CancellationToken::new(),
                Box::new(NoopSink),
            )
            .await;
        match blocked {
            Err(HttpTransportError::Protocol(msg)) => {
                assert!(msg.starts_with("blocked by outbound policy:"));
            }
            other => panic!("expected policy block error, got {other:?}"),
        }

        let records = log.records();
        assert_eq!(records.len(), 2);
        assert!(records[0].allowed);
        assert!(!records[1].allowed);
        assert_eq!(log.non_loopback_count(), 0);

        log.clear();
        assert!(log.records().is_empty());
    }

    #[tokio::test]
    async fn online_policy_counts_non_loopback_connections() {
        let policy = Arc::new(DefaultOutboundPolicy {
            offline_mode: false,
            allow_update_check: false,
        });
        let log = OutboundAuditLog::new();
        let engine = AuditingHttpEngine::new(StubOkEngine, policy, log.clone());

        let res = engine
            .send(
                req_for("https://api.example.com/v1/ping"),
                CancellationToken::new(),
                Box::new(NoopSink),
            )
            .await;
        assert!(res.is_ok());
        assert_eq!(log.non_loopback_count(), 1);
    }
}
