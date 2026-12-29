//! Exchange timing, TLS connection metadata, and redirect hop records (#504, #505).

/// Negotiated TLS session details for an HTTPS connection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TlsConnectionInfo {
    pub tls_version: Option<String>,
    pub cipher_suite: Option<String>,
    pub verify_disabled: bool,
}

/// Per-phase durations (milliseconds) captured during an HTTP exchange.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PhaseTimings {
    pub dns_ms: u64,
    pub connect_ms: u64,
    pub tls_ms: u64,
    pub ttfb_ms: u64,
    pub download_ms: u64,
}

/// Single HTTP redirect hop observed while following redirects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RedirectHop {
    pub status: u16,
    pub location: String,
}
