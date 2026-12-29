//! Public port traits for outbound HTTP execution.

use async_trait::async_trait;
use bytes::Bytes;
use noj_core::api::{EngineExchangeSummary, EngineRequest, EngineResponseHead, HttpTransportError};
use tokio_util::sync::CancellationToken;

/// Streaming consumer for response head and decoded body chunks.
#[async_trait]
pub trait ResponseChunkSink: Send + Sync {
    async fn on_head(&self, head: EngineResponseHead) -> Result<(), HttpTransportError>;
    async fn on_chunk(&self, chunk: Bytes) -> Result<(), HttpTransportError>;
}

/// Outbound HTTP transport port implemented by real transports and `FakeHttpEngine`.
#[async_trait]
pub trait HttpEngine: Send + Sync {
    async fn send(
        &self,
        req: EngineRequest,
        cancel: CancellationToken,
        sink: Box<dyn ResponseChunkSink>,
    ) -> Result<EngineExchangeSummary, HttpTransportError>;
}
