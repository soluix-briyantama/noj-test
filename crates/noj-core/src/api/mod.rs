//! Pure domain contracts for the API module (no IO, no async).

pub mod auth;
pub mod body_formats;
pub mod charset;
pub mod content_type;
pub mod errors;
pub mod formatters;
pub mod implicit_headers;
pub mod inheritance;
pub mod json_cst;
pub mod method;
pub mod naming;
pub mod network_policy;
pub mod path_variables;
pub mod query;
pub mod query_sync;
pub mod response;
pub mod schema;
pub mod secrets;
pub mod signing;
pub mod url_validation;
pub mod vars;
pub mod verification;

pub use auth::{
    ApiKeyAuthScheme, ApiKeyPlacement, AuthApplyTarget, AuthConfig, AuthError, AuthRegistry,
    AuthScheme, BasicAuthScheme, BasicCharset, BearerAuthScheme, NoAuthScheme,
};
pub use body_formats::{
    body_format_id, resolve_workspace_file_ref, BinaryBodyFormat, BodyFormat, BodyFormatError,
    BodyFormatRegistry, EncodedBody, FileRefResolution, JsonBodyFormat, MultipartBodyFormat,
    NoneBodyFormat, RawBodyFormat, UrlEncodedBodyFormat, DEFAULT_MULTIPART_BOUNDARY,
};
pub use charset::{decode_response_text, DecodedText};
pub use content_type::resolve_content_type;
pub use errors::{lookup_error_code, ErrorCodeDef, ERROR_CODES};
pub use formatters::{pretty_print_xml, pretty_print_yaml};
pub use implicit_headers::{
    resolve_implicit_headers, ImplicitHeaderAction, ResolvedImplicitHeader, DEFAULT_USER_AGENT,
};
pub use inheritance::{
    resolve_effective_auth, resolve_effective_headers, resolve_effective_signature,
    EffectiveHeader, InheritedSource,
};
pub use json_cst::{parse_json_cst, pretty_print_cst, JsonCst, JsonCstError, JsonNode};
pub use method::{validate_http_method, STANDARD_HTTP_METHODS};
pub use naming::{resolve_case_collision, safe_filename, MAX_SAFE_FILENAME_LEN};
pub use network_policy::{
    is_loopback_host, DefaultOutboundPolicy, NetworkPurpose, OutboundDecision, OutboundPolicy,
};
pub use path_variables::{extract_path_variables, substitute_path_variables};
pub use query::{eval_jsonpath_cst, eval_xpath_simple};
pub use query_sync::{parse_query_params, sync_query_params_to_url};
pub use response::{sniff_media_kind, ResponseMediaKind, ResponseSummary};
pub use schema::{
    apply_explicit_order, sort_item_ids, ApiCollectionFile, ApiFolderFile, ApiRequestFile,
    ApiRequestSettings, ExtractionRule, ExtractionSource, ExtractionTargetScope, FormField,
    KeyValueRow, RequestBodySpec, API_SCHEMA_VERSION,
};
pub use secrets::{
    open_envelope, seal_envelope, EnvelopeError, EnvelopePayload, RedactedText, SecretFinding,
    SecretRedactor, SecretRef, SecretScanner, SecretSeverity, ENVELOPE_THRESHOLD_BYTES,
    ENVELOPE_VERSION,
};
pub use url_validation::validate_request_url;
pub use vars::{
    evaluate_extraction, is_protected_environment, substitute_template, ApiVarScope,
    MemoizedDynamicCtx, ResolvedVar, TemplateResolution, VarOrigin,
};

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
