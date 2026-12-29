//! Deterministic in-memory `HttpEngine` double for unit and pipeline tests.

use std::collections::VecDeque;
use std::sync::Mutex;

use async_trait::async_trait;
use bytes::Bytes;
use noj_core::api::{EngineExchangeSummary, EngineRequest, EngineResponseHead, HttpTransportError};
use tokio_util::sync::CancellationToken;

use crate::port::{HttpEngine, ResponseChunkSink};

/// Scripted outcome returned by `FakeHttpEngine`.
#[derive(Debug, Clone)]
pub enum FakeScriptItem {
    Response {
        head: EngineResponseHead,
        chunks: Vec<Bytes>,
        wire_body_bytes: u64,
        elapsed_ms: u64,
    },
    Error(HttpTransportError),
}

/// Records every sent `EngineRequest` and replays scripted responses or errors in FIFO order.
#[derive(Debug, Default)]
pub struct FakeHttpEngine {
    recorded: Mutex<Vec<EngineRequest>>,
    script: Mutex<VecDeque<FakeScriptItem>>,
}

impl FakeHttpEngine {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push_response(&self, head: EngineResponseHead, chunks: Vec<Bytes>) {
        let wire_body_bytes = chunks.iter().map(|c| c.len() as u64).sum();
        self.push_item(FakeScriptItem::Response {
            head,
            chunks,
            wire_body_bytes,
            elapsed_ms: 0,
        });
    }

    pub fn push_error(&self, err: HttpTransportError) {
        self.push_item(FakeScriptItem::Error(err));
    }

    pub fn push_item(&self, item: FakeScriptItem) {
        let mut guard = self
            .script
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.push_back(item);
    }

    pub fn recorded_requests(&self) -> Vec<EngineRequest> {
        self.recorded
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}

#[async_trait]
impl HttpEngine for FakeHttpEngine {
    async fn send(
        &self,
        req: EngineRequest,
        cancel: CancellationToken,
        sink: Box<dyn ResponseChunkSink>,
    ) -> Result<EngineExchangeSummary, HttpTransportError> {
        if cancel.is_cancelled() {
            return Err(HttpTransportError::Cancelled);
        }

        {
            let mut rec = self
                .recorded
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            rec.push(req);
        }

        let next = {
            let mut script = self
                .script
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            script.pop_front()
        };

        match next {
            None => Err(HttpTransportError::Protocol(
                "FakeHttpEngine has no scripted response".into(),
            )),
            Some(FakeScriptItem::Error(err)) => Err(err),
            Some(FakeScriptItem::Response {
                head,
                chunks,
                wire_body_bytes,
                elapsed_ms,
            }) => {
                sink.on_head(head.clone()).await?;
                let mut decoded_body_bytes = 0_u64;
                for chunk in chunks {
                    if cancel.is_cancelled() {
                        return Err(HttpTransportError::Cancelled);
                    }
                    decoded_body_bytes = decoded_body_bytes.saturating_add(chunk.len() as u64);
                    sink.on_chunk(chunk).await?;
                }
                Ok(EngineExchangeSummary {
                    head,
                    wire_body_bytes,
                    decoded_body_bytes,
                    elapsed_ms,
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use noj_core::api::{HttpVersionPref, WireCapture};

    use super::*;

    struct CollectSink {
        head: Arc<Mutex<Option<EngineResponseHead>>>,
        body: Arc<Mutex<Vec<u8>>>,
    }

    #[async_trait]
    impl ResponseChunkSink for CollectSink {
        async fn on_head(&self, head: EngineResponseHead) -> Result<(), HttpTransportError> {
            *self.head.lock().unwrap() = Some(head);
            Ok(())
        }

        async fn on_chunk(&self, chunk: Bytes) -> Result<(), HttpTransportError> {
            self.body.lock().unwrap().extend_from_slice(&chunk);
            Ok(())
        }
    }

    fn sample_req() -> EngineRequest {
        EngineRequest {
            method: "GET".into(),
            url: "https://example.test/items".into(),
            auto_encode_url: false,
            headers: vec![("X-Test".into(), "1".into())],
            body: Vec::new(),
            http_version: HttpVersionPref::AlpnDefault,
            connect_timeout_ms: 5_000,
            read_timeout_ms: 5_000,
            follow_redirects: true,
            max_redirects: 10,
            verify_tls: true,
            decompress: true,
        }
    }

    #[tokio::test]
    async fn records_requests_and_replays_chunks() {
        let engine = FakeHttpEngine::new();
        let head = EngineResponseHead {
            status: 200,
            reason: "OK".into(),
            http_version: "HTTP/1.1".into(),
            headers: vec![("Content-Type".into(), "text/plain".into())],
            header_wire_bytes: 42,
            wire_capture: WireCapture {
                is_exact_wire: true,
                ..WireCapture::default()
            },
        };
        engine.push_response(
            head.clone(),
            vec![Bytes::from_static(b"hello "), Bytes::from_static(b"world")],
        );

        let got_head = Arc::new(Mutex::new(None));
        let got_body = Arc::new(Mutex::new(Vec::new()));
        let sink = Box::new(CollectSink {
            head: Arc::clone(&got_head),
            body: Arc::clone(&got_body),
        });

        let summary = engine
            .send(sample_req(), CancellationToken::new(), sink)
            .await
            .unwrap();

        assert_eq!(summary.head, head);
        assert_eq!(summary.decoded_body_bytes, 11);
        assert_eq!(*got_body.lock().unwrap(), b"hello world");
        assert_eq!(engine.recorded_requests().len(), 1);
    }

    #[tokio::test]
    async fn replays_scripted_error_and_respects_cancellation() {
        let engine = FakeHttpEngine::new();
        engine.push_error(HttpTransportError::ConnectTimeout);

        let sink = Box::new(CollectSink {
            head: Arc::new(Mutex::new(None)),
            body: Arc::new(Mutex::new(Vec::new())),
        });
        let err = engine
            .send(sample_req(), CancellationToken::new(), sink)
            .await
            .unwrap_err();
        assert_eq!(err, HttpTransportError::ConnectTimeout);

        let cancel = CancellationToken::new();
        cancel.cancel();
        let sink2 = Box::new(CollectSink {
            head: Arc::new(Mutex::new(None)),
            body: Arc::new(Mutex::new(Vec::new())),
        });
        let cancelled = engine.send(sample_req(), cancel, sink2).await.unwrap_err();
        assert_eq!(cancelled, HttpTransportError::Cancelled);
    }
}
