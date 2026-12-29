//! Pure domain HTTP port contracts for the API module (no IO, no async).

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Preferred HTTP protocol negotiation mode for an outbound request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HttpVersionPref {
    #[default]
    AlpnDefault,
    Http1Only,
    Http2,
}

/// Outbound HTTP request passed across the `HttpEngine` port.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineRequest {
    pub method: String,
    pub url: String,
    pub auto_encode_url: bool,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    pub http_version: HttpVersionPref,
    pub connect_timeout_ms: u32,
    pub read_timeout_ms: u32,
    pub follow_redirects: bool,
    pub max_redirects: u32,
    pub verify_tls: bool,
    pub decompress: bool,
}

/// Captured sent-request wire bytes or logical representation (e.g. HTTP/2).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WireCapture {
    pub is_exact_wire: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limitation_label: Option<String>,
    pub header_bytes: Vec<u8>,
    pub body_preview: Vec<u8>,
    pub body_truncated: bool,
}

/// Response status, headers, and captured request wire metadata delivered before body chunks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineResponseHead {
    pub status: u16,
    pub reason: String,
    pub http_version: String,
    pub headers: Vec<(String, String)>,
    pub header_wire_bytes: u64,
    pub wire_capture: WireCapture,
}

/// Completed exchange metrics returned once the response body finishes streaming.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineExchangeSummary {
    pub head: EngineResponseHead,
    pub wire_body_bytes: u64,
    pub decoded_body_bytes: u64,
    pub elapsed_ms: u64,
}

/// Specific TLS handshake failure classification for actionable diagnostics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TlsErrorKind {
    Expired,
    HostnameMismatch,
    UntrustedCa,
    VersionOrCipher,
    Other,
}

/// Transport-level failure returned by `HttpEngine::send`.
#[derive(Debug, Clone, PartialEq, Eq, Error, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HttpTransportError {
    #[error("invalid URL: {0}")]
    InvalidUrl(String),
    #[error("DNS resolution failed: {0}")]
    Dns(String),
    #[error("connection timed out")]
    ConnectTimeout,
    #[error("read timed out")]
    ReadTimeout,
    #[error("connection refused: {0}")]
    ConnectionRefused(String),
    #[error("TLS error ({kind:?}): {detail}")]
    Tls { kind: TlsErrorKind, detail: String },
    #[error("request cancelled")]
    Cancelled,
    #[error("HTTP protocol error: {0}")]
    Protocol(String),
    #[error("I/O error: {0}")]
    Io(String),
}
