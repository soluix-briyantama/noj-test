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

#[inline]
pub(crate) fn is_rfc3986_unreserved(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~')
}

/// Appends percent-encoded `bytes` to `out` using a caller-supplied unreserved predicate.
pub(crate) fn percent_encode_bytes_into(
    bytes: &[u8],
    is_unreserved: fn(u8) -> bool,
    uppercase: bool,
    space_as_plus: bool,
    out: &mut String,
) {
    const UPPER: &[u8; 16] = b"0123456789ABCDEF";
    const LOWER: &[u8; 16] = b"0123456789abcdef";
    let hex = if uppercase { UPPER } else { LOWER };
    out.reserve(bytes.len());
    for &b in bytes {
        if is_unreserved(b) {
            out.push(char::from(b));
        } else if space_as_plus && b == b' ' {
            out.push('+');
        } else {
            out.push('%');
            out.push(char::from(hex[usize::from(b >> 4)]));
            out.push(char::from(hex[usize::from(b & 0x0F)]));
        }
    }
}

/// Percent-encodes `input` per RFC 3986 (leaves `ALPHA / DIGIT / "-" / "." / "_" / "~"` untouched,
/// encodes all other UTF-8 bytes as uppercase `%XX`).
pub fn percent_encode_rfc3986(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    percent_encode_bytes_into(
        input.as_bytes(),
        is_rfc3986_unreserved,
        true,
        false,
        &mut out,
    );
    out
}

/// Percent-encodes `input` with a custom `is_unreserved` predicate and optional `space_as_plus` (`+`).
pub fn percent_encode_with(
    input: &str,
    is_unreserved: fn(u8) -> bool,
    space_as_plus: bool,
) -> String {
    let mut out = String::with_capacity(input.len());
    percent_encode_bytes_into(
        input.as_bytes(),
        is_unreserved,
        true,
        space_as_plus,
        &mut out,
    );
    out
}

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
