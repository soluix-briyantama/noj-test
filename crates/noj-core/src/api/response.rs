//! Response media-kind sniffer and summary mapper (#533).

use serde::{Deserialize, Serialize};

use crate::api::EngineExchangeSummary;

/// High-level media category for choosing a response viewer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ResponseMediaKind {
    Json,
    Xml,
    Html,
    Yaml,
    Image,
    Pdf,
    Text,
    Binary,
}

/// Sniffs `ResponseMediaKind` from the `Content-Type` header and magic bytes/prefix.
pub fn sniff_media_kind(content_type: Option<&str>, body_prefix: &[u8]) -> ResponseMediaKind {
    if let Some(mime) = content_type.and_then(extract_mime_type) {
        if let Some(kind) = kind_from_mime(&mime) {
            return kind;
        }
    }
    sniff_body_prefix(body_prefix)
}

fn extract_mime_type(content_type: &str) -> Option<String> {
    let mime = content_type.split(';').next()?.trim().to_ascii_lowercase();
    if mime.is_empty() {
        None
    } else {
        Some(mime)
    }
}

fn kind_from_mime(mime: &str) -> Option<ResponseMediaKind> {
    if mime == "application/json" || mime == "text/json" || mime.ends_with("+json") {
        return Some(ResponseMediaKind::Json);
    }
    if mime == "text/html" || mime == "application/xhtml+xml" {
        return Some(ResponseMediaKind::Html);
    }
    if mime == "application/xml" || mime == "text/xml" || mime.ends_with("+xml") {
        return Some(ResponseMediaKind::Xml);
    }
    if matches!(
        mime,
        "application/yaml" | "text/yaml" | "application/x-yaml" | "text/x-yaml"
    ) || mime.ends_with("+yaml")
    {
        return Some(ResponseMediaKind::Yaml);
    }
    if mime == "application/pdf" {
        return Some(ResponseMediaKind::Pdf);
    }
    if mime.starts_with("image/") {
        return Some(ResponseMediaKind::Image);
    }
    if mime == "application/octet-stream" {
        return None;
    }
    if mime.starts_with("text/") {
        return Some(ResponseMediaKind::Text);
    }
    None
}

fn sniff_body_prefix(prefix: &[u8]) -> ResponseMediaKind {
    if prefix.is_empty() {
        return ResponseMediaKind::Text;
    }
    // PNG: 89 50 4E 47 0D 0A 1A 0A
    if prefix.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        return ResponseMediaKind::Image;
    }
    // JPEG: FF D8 FF
    if prefix.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return ResponseMediaKind::Image;
    }
    // GIF: GIF87a / GIF89a
    if prefix.starts_with(b"GIF87a") || prefix.starts_with(b"GIF89a") {
        return ResponseMediaKind::Image;
    }
    // WEBP: RIFF....WEBP
    if prefix.len() >= 12 && &prefix[0..4] == b"RIFF" && &prefix[8..12] == b"WEBP" {
        return ResponseMediaKind::Image;
    }
    // PDF: %PDF-
    if prefix.starts_with(b"%PDF-") {
        return ResponseMediaKind::Pdf;
    }

    let body = prefix.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(prefix);
    if body.contains(&0x00) {
        return ResponseMediaKind::Binary;
    }

    if let Ok(text) = std::str::from_utf8(body) {
        let trimmed = text.trim_start();
        let lower = trimmed.to_ascii_lowercase();
        if lower.starts_with("<!doctype html")
            || lower.starts_with("<html")
            || lower.starts_with("<head")
            || lower.starts_with("<body")
        {
            return ResponseMediaKind::Html;
        }
        if lower.starts_with("<?xml")
            || (trimmed.starts_with('<')
                && trimmed
                    .as_bytes()
                    .get(1)
                    .is_some_and(|b| b.is_ascii_alphabetic()))
        {
            return ResponseMediaKind::Xml;
        }
        if trimmed.starts_with('{') || trimmed.starts_with('[') {
            return ResponseMediaKind::Json;
        }
        return ResponseMediaKind::Text;
    }

    let non_text = body
        .iter()
        .filter(|&&b| b < 0x09 || (b > 0x0D && b < 0x20))
        .count();
    if non_text * 10 > body.len() {
        ResponseMediaKind::Binary
    } else {
        ResponseMediaKind::Text
    }
}

/// UI-ready summary mapped from a completed `EngineExchangeSummary`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResponseSummary {
    pub status: u16,
    pub reason: String,
    pub http_version: String,
    pub status_class: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_type: Option<String>,
    pub media_kind: ResponseMediaKind,
    pub header_wire_bytes: u64,
    pub wire_body_bytes: u64,
    pub decoded_body_bytes: u64,
    pub total_wire_bytes: u64,
    pub elapsed_ms: u64,
    pub header_count: usize,
}

impl ResponseSummary {
    /// Builds a `ResponseSummary` from an `EngineExchangeSummary` and response body prefix bytes.
    pub fn from_exchange(exchange: &EngineExchangeSummary, body_prefix: &[u8]) -> Self {
        let content_type = exchange
            .head
            .headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("content-type"))
            .map(|(_, v)| v.clone());
        let media_kind = sniff_media_kind(content_type.as_deref(), body_prefix);

        Self {
            status: exchange.head.status,
            reason: exchange.head.reason.clone(),
            http_version: exchange.head.http_version.clone(),
            status_class: (exchange.head.status / 100) * 100,
            content_type,
            media_kind,
            header_wire_bytes: exchange.head.header_wire_bytes,
            wire_body_bytes: exchange.wire_body_bytes,
            decoded_body_bytes: exchange.decoded_body_bytes,
            total_wire_bytes: exchange
                .head
                .header_wire_bytes
                .saturating_add(exchange.wire_body_bytes),
            elapsed_ms: exchange.elapsed_ms,
            header_count: exchange.head.headers.len(),
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::api::{EngineResponseHead, WireCapture};

    #[test]
    fn sniffs_mime_types() {
        assert_eq!(
            sniff_media_kind(Some("application/problem+json; charset=utf-8"), b""),
            ResponseMediaKind::Json
        );
        assert_eq!(
            sniff_media_kind(Some("application/yaml"), b""),
            ResponseMediaKind::Yaml
        );
        assert_eq!(
            sniff_media_kind(Some("image/svg+xml"), b""),
            ResponseMediaKind::Xml
        );
        assert_eq!(
            sniff_media_kind(Some("image/png"), b""),
            ResponseMediaKind::Image
        );
    }

    #[test]
    fn sniffs_magic_bytes_when_octet_stream_or_missing() {
        assert_eq!(
            sniff_media_kind(None, &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]),
            ResponseMediaKind::Image
        );
        assert_eq!(
            sniff_media_kind(Some("application/octet-stream"), &[0xFF, 0xD8, 0xFF, 0xE0]),
            ResponseMediaKind::Image
        );
        assert_eq!(
            sniff_media_kind(None, b"GIF89a..."),
            ResponseMediaKind::Image
        );
        assert_eq!(
            sniff_media_kind(None, b"RIFF1234WEBP"),
            ResponseMediaKind::Image
        );
        assert_eq!(sniff_media_kind(None, b"%PDF-1.7"), ResponseMediaKind::Pdf);
        assert_eq!(
            sniff_media_kind(None, b"<!DOCTYPE html><html></html>"),
            ResponseMediaKind::Html
        );
        assert_eq!(
            sniff_media_kind(None, b"<?xml version=\"1.0\"?><a/>"),
            ResponseMediaKind::Xml
        );
        assert_eq!(
            sniff_media_kind(None, b"  {\"ok\":true}"),
            ResponseMediaKind::Json
        );
        assert_eq!(
            sniff_media_kind(None, &[0x00, 0x01, 0x02]),
            ResponseMediaKind::Binary
        );
    }

    #[test]
    fn maps_exchange_summary() {
        let ex = EngineExchangeSummary {
            head: EngineResponseHead {
                status: 201,
                reason: "Created".into(),
                http_version: "HTTP/1.1".into(),
                headers: vec![("Content-Type".into(), "application/json".into())],
                header_wire_bytes: 120,
                wire_capture: WireCapture::default(),
            },
            wire_body_bytes: 40,
            decoded_body_bytes: 60,
            elapsed_ms: 15,
        };
        let summary = ResponseSummary::from_exchange(&ex, br#"{"id":1}"#);
        assert_eq!(summary.status, 201);
        assert_eq!(summary.status_class, 200);
        assert_eq!(summary.media_kind, ResponseMediaKind::Json);
        assert_eq!(summary.total_wire_bytes, 160);
        assert_eq!(summary.header_count, 1);
    }
}
