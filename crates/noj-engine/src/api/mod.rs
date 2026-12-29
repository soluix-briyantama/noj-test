//! Composable API send pipeline driven through `noj_http::port::HttpEngine` (E18-S01-T03).

use std::sync::Arc;

use async_trait::async_trait;
use bytes::Bytes;
use noj_core::api::{
    EngineExchangeSummary, EngineRequest, EngineResponseHead, HttpTransportError, WireCapture,
};
use noj_http::port::{HttpEngine, ResponseChunkSink};
use tokio_util::sync::CancellationToken;

/// Stage executed before and after an outbound API send in deterministic pipeline order.
#[async_trait]
pub trait PipelineStage: Send + Sync {
    fn name(&self) -> &'static str;

    async fn before_send(&self, req: &mut EngineRequest) -> Result<(), HttpTransportError>;

    async fn after_response(
        &self,
        _summary: &EngineExchangeSummary,
    ) -> Result<(), HttpTransportError> {
        Ok(())
    }
}

/// Pass-through variable resolution stage (filled in Bolt 5).
#[derive(Debug, Default)]
pub struct VariablesStage;

#[async_trait]
impl PipelineStage for VariablesStage {
    fn name(&self) -> &'static str {
        "variables"
    }

    async fn before_send(&self, _req: &mut EngineRequest) -> Result<(), HttpTransportError> {
        Ok(())
    }
}

/// Pass-through authentication stage (filled in Bolt 5).
#[derive(Debug, Default)]
pub struct AuthStage;

#[async_trait]
impl PipelineStage for AuthStage {
    fn name(&self) -> &'static str {
        "auth"
    }

    async fn before_send(&self, _req: &mut EngineRequest) -> Result<(), HttpTransportError> {
        Ok(())
    }
}

/// Pass-through transport pre/post stage (filled in Bolt 3).
#[derive(Debug, Default)]
pub struct TransportStage;

#[async_trait]
impl PipelineStage for TransportStage {
    fn name(&self) -> &'static str {
        "transport"
    }

    async fn before_send(&self, _req: &mut EngineRequest) -> Result<(), HttpTransportError> {
        Ok(())
    }
}

/// Pass-through history recording stage (filled in Bolt 4).
#[derive(Debug, Default)]
pub struct HistoryStage;

#[async_trait]
impl PipelineStage for HistoryStage {
    fn name(&self) -> &'static str {
        "history"
    }

    async fn before_send(&self, _req: &mut EngineRequest) -> Result<(), HttpTransportError> {
        Ok(())
    }
}

/// Streaming lifecycle events emitted during `ApiSendPipeline::execute`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApiSendEvent {
    Started {
        send_id: String,
    },
    RequestSent {
        wire_capture: WireCapture,
    },
    ResponseHead {
        head: EngineResponseHead,
    },
    ResponseChunk {
        bytes_len: u64,
        preview_utf8: String,
    },
    Finished {
        summary: EngineExchangeSummary,
    },
    Cancelled,
    Failed {
        message: String,
    },
}

struct EventChunkSink {
    on_event: Arc<dyn Fn(ApiSendEvent) + Send + Sync>,
}

#[async_trait]
impl ResponseChunkSink for EventChunkSink {
    async fn on_head(&self, head: EngineResponseHead) -> Result<(), HttpTransportError> {
        (self.on_event)(ApiSendEvent::RequestSent {
            wire_capture: head.wire_capture.clone(),
        });
        (self.on_event)(ApiSendEvent::ResponseHead { head });
        Ok(())
    }

    async fn on_chunk(&self, chunk: Bytes) -> Result<(), HttpTransportError> {
        let preview_utf8 = String::from_utf8_lossy(&chunk).into_owned();
        (self.on_event)(ApiSendEvent::ResponseChunk {
            bytes_len: chunk.len() as u64,
            preview_utf8,
        });
        Ok(())
    }
}

/// Composable API send pipeline: `VariablesStage -> AuthStage -> TransportStage -> HistoryStage`.
pub struct ApiSendPipeline {
    engine: Arc<dyn HttpEngine>,
    stages: Vec<Arc<dyn PipelineStage>>,
}

impl ApiSendPipeline {
    /// Creates a pipeline with the deterministic default stage order.
    pub fn new(engine: Arc<dyn HttpEngine>) -> Self {
        Self {
            engine,
            stages: vec![
                Arc::new(VariablesStage),
                Arc::new(AuthStage),
                Arc::new(TransportStage),
                Arc::new(HistoryStage),
            ],
        }
    }

    /// Creates a pipeline with custom stages (used by tests and extensions).
    pub fn with_stages(engine: Arc<dyn HttpEngine>, stages: Vec<Arc<dyn PipelineStage>>) -> Self {
        Self { engine, stages }
    }

    /// Returns stage names in execution order.
    pub fn stage_names(&self) -> Vec<&'static str> {
        self.stages.iter().map(|s| s.name()).collect()
    }

    /// Runs all `before_send` stages, sends through `HttpEngine`, runs `after_response` stages,
    /// and streams `ApiSendEvent` updates via `on_event`.
    pub async fn execute(
        &self,
        send_id: String,
        mut req: EngineRequest,
        cancel: CancellationToken,
        on_event: Arc<dyn Fn(ApiSendEvent) + Send + Sync>,
    ) -> Result<EngineExchangeSummary, HttpTransportError> {
        on_event(ApiSendEvent::Started { send_id });

        if cancel.is_cancelled() {
            on_event(ApiSendEvent::Cancelled);
            return Err(HttpTransportError::Cancelled);
        }

        for stage in &self.stages {
            if cancel.is_cancelled() {
                on_event(ApiSendEvent::Cancelled);
                return Err(HttpTransportError::Cancelled);
            }
            if let Err(err) = stage.before_send(&mut req).await {
                emit_error(&on_event, &err);
                return Err(err);
            }
        }

        let sink = Box::new(EventChunkSink {
            on_event: on_event.clone(),
        });
        let summary = match self.engine.send(req, cancel.clone(), sink).await {
            Ok(s) => s,
            Err(err) => {
                emit_error(&on_event, &err);
                return Err(err);
            }
        };

        for stage in &self.stages {
            if let Err(err) = stage.after_response(&summary).await {
                emit_error(&on_event, &err);
                return Err(err);
            }
        }

        on_event(ApiSendEvent::Finished {
            summary: summary.clone(),
        });
        Ok(summary)
    }
}

fn emit_error(on_event: &Arc<dyn Fn(ApiSendEvent) + Send + Sync>, err: &HttpTransportError) {
    if matches!(err, HttpTransportError::Cancelled) {
        on_event(ApiSendEvent::Cancelled);
    } else {
        on_event(ApiSendEvent::Failed {
            message: err.to_string(),
        });
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use noj_core::api::HttpVersionPref;
    use noj_http::fake::FakeHttpEngine;

    use super::*;

    fn sample_req() -> EngineRequest {
        EngineRequest {
            method: "GET".into(),
            url: "http://127.0.0.1:8080/health".into(),
            auto_encode_url: false,
            headers: vec![("Accept".into(), "application/json".into())],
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

    fn sample_head() -> EngineResponseHead {
        EngineResponseHead {
            status: 200,
            reason: "OK".into(),
            http_version: "HTTP/1.1".into(),
            headers: vec![("Content-Type".into(), "application/json".into())],
            header_wire_bytes: 48,
            wire_capture: WireCapture {
                is_exact_wire: true,
                limitation_label: None,
                header_bytes: b"GET /health HTTP/1.1\r\nHost: 127.0.0.1:8080\r\n\r\n".to_vec(),
                body_preview: Vec::new(),
                body_truncated: false,
            },
        }
    }

    struct RecordingStage {
        name: &'static str,
        log: Arc<Mutex<Vec<String>>>,
    }

    #[async_trait]
    impl PipelineStage for RecordingStage {
        fn name(&self) -> &'static str {
            self.name
        }

        async fn before_send(&self, _req: &mut EngineRequest) -> Result<(), HttpTransportError> {
            self.log
                .lock()
                .unwrap()
                .push(format!("before:{}", self.name));
            Ok(())
        }

        async fn after_response(
            &self,
            _summary: &EngineExchangeSummary,
        ) -> Result<(), HttpTransportError> {
            self.log
                .lock()
                .unwrap()
                .push(format!("after:{}", self.name));
            Ok(())
        }
    }

    #[test]
    fn default_pipeline_stage_order_is_deterministic() {
        let engine = Arc::new(FakeHttpEngine::new());
        let pipeline = ApiSendPipeline::new(engine);
        assert_eq!(
            pipeline.stage_names(),
            vec!["variables", "auth", "transport", "history"]
        );
    }

    #[tokio::test]
    async fn execute_streams_events_and_runs_stages_in_order() {
        let fake = Arc::new(FakeHttpEngine::new());
        fake.push_response(
            sample_head(),
            vec![
                Bytes::from_static(b"{\"ok\":"),
                Bytes::from_static(b"true}"),
            ],
        );

        let log = Arc::new(Mutex::new(Vec::new()));
        let stages: Vec<Arc<dyn PipelineStage>> = ["variables", "auth", "transport", "history"]
            .into_iter()
            .map(|name| {
                Arc::new(RecordingStage {
                    name,
                    log: log.clone(),
                }) as Arc<dyn PipelineStage>
            })
            .collect();

        let pipeline = ApiSendPipeline::with_stages(fake.clone(), stages);
        let events = Arc::new(Mutex::new(Vec::new()));
        let events_cb = events.clone();

        let summary = pipeline
            .execute(
                "send-1".into(),
                sample_req(),
                CancellationToken::new(),
                Arc::new(move |ev| {
                    events_cb.lock().unwrap().push(ev);
                }),
            )
            .await
            .unwrap();

        assert_eq!(summary.head.status, 200);
        assert_eq!(summary.decoded_body_bytes, 11);

        let recorded_log = log.lock().unwrap().clone();
        assert_eq!(
            recorded_log,
            vec![
                "before:variables",
                "before:auth",
                "before:transport",
                "before:history",
                "after:variables",
                "after:auth",
                "after:transport",
                "after:history",
            ]
        );

        let evs = events.lock().unwrap();
        assert_eq!(evs.len(), 6);
        assert!(matches!(&evs[0], ApiSendEvent::Started { send_id } if send_id == "send-1"));
        assert!(matches!(&evs[1], ApiSendEvent::RequestSent { .. }));
        assert!(matches!(&evs[2], ApiSendEvent::ResponseHead { head } if head.status == 200));
        assert!(
            matches!(&evs[3], ApiSendEvent::ResponseChunk { bytes_len: 6, preview_utf8 } if preview_utf8 == "{\"ok\":")
        );
        assert!(
            matches!(&evs[4], ApiSendEvent::ResponseChunk { bytes_len: 5, preview_utf8 } if preview_utf8 == "true}")
        );
        assert!(matches!(&evs[5], ApiSendEvent::Finished { .. }));
    }

    #[tokio::test]
    async fn execute_honors_cancellation() {
        let fake = Arc::new(FakeHttpEngine::new());
        let pipeline = ApiSendPipeline::new(fake.clone());
        let cancel = CancellationToken::new();
        cancel.cancel();

        let events = Arc::new(Mutex::new(Vec::new()));
        let events_cb = events.clone();
        let err = pipeline
            .execute(
                "send-cancel".into(),
                sample_req(),
                cancel,
                Arc::new(move |ev| {
                    events_cb.lock().unwrap().push(ev);
                }),
            )
            .await
            .unwrap_err();

        assert_eq!(err, HttpTransportError::Cancelled);
        assert!(fake.recorded_requests().is_empty());
        let evs = events.lock().unwrap();
        assert_eq!(evs.len(), 2);
        assert!(matches!(&evs[0], ApiSendEvent::Started { .. }));
        assert!(matches!(&evs[1], ApiSendEvent::Cancelled));
    }
}
