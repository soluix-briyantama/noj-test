//! API history pre-write secret masking, reopen-as-request, and save-to-collection use cases
//! (#611, #613, #614, #615, #676, #677).

use noj_core::api::schema::{ApiRequestFile, KeyValueRow};
use noj_core::api::secrets::{SecretRedactor, SecretScanner};
use noj_core::secrets::SECRET_MASK;

use crate::api::collections::{ApiCollectionRepo, CollectionError};

/// Unmasked request/response exchange captured at send completion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryRecordInput {
    pub id: String,
    pub method: String,
    pub url: String,
    pub status: Option<u16>,
    pub duration_ms: u64,
    pub request_headers: Vec<(String, String)>,
    pub raw_request: String,
    pub response_headers: Vec<(String, String)>,
    pub response_body: Option<String>,
    pub response_size_bytes: u64,
    pub created_at: String,
}

/// Privacy and redaction controls applied BEFORE any history row is written to SQLite.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HistoryRecordOptions {
    pub known_secrets: Vec<String>,
    pub skip_response_bodies: bool,
}

/// Masked history record ready for SQLite insertion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaskedHistoryRecord {
    pub id: String,
    pub method: String,
    pub url: String,
    pub status: Option<u16>,
    pub duration_ms: u64,
    pub request_headers_json: String,
    pub raw_request_masked: String,
    pub response_headers_json: String,
    pub response_body_masked: Option<String>,
    pub response_size_bytes: u64,
    pub pinned: bool,
    pub created_at: String,
}

/// Persistence sink port for recording masked history entries (implemented over `ApiHistoryStore`).
pub trait HistorySink {
    fn record(&self, entry: &MaskedHistoryRecord) -> Result<(), String>;
}

/// Masks known secrets, scanner-detected secret patterns, and sensitive headers (`Authorization`)
/// before persisting to `sink`.
pub fn mask_and_record_history(
    input: &HistoryRecordInput,
    opts: &HistoryRecordOptions,
    sink: &dyn HistorySink,
) -> Result<MaskedHistoryRecord, String> {
    let masked = mask_history_entry(input, opts);
    sink.record(&masked)?;
    Ok(masked)
}

/// Pure masking transform applied before SQLite insert.
pub fn mask_history_entry(
    input: &HistoryRecordInput,
    opts: &HistoryRecordOptions,
) -> MaskedHistoryRecord {
    let redactor = SecretRedactor::new(&opts.known_secrets);

    let url = mask_text(&input.url, &redactor);
    let masked_req_headers: Vec<(String, String)> = input
        .request_headers
        .iter()
        .map(|(k, v)| {
            if is_always_masked_header(k) {
                (k.clone(), SECRET_MASK.to_owned())
            } else {
                (k.clone(), mask_text(v, &redactor))
            }
        })
        .collect();

    let masked_resp_headers: Vec<(String, String)> = input
        .response_headers
        .iter()
        .map(|(k, v)| {
            if is_always_masked_header(k) {
                (k.clone(), SECRET_MASK.to_owned())
            } else {
                (k.clone(), mask_text(v, &redactor))
            }
        })
        .collect();

    let raw_request_masked = mask_raw_http_headers(&mask_text(&input.raw_request, &redactor));

    let response_body_masked = if opts.skip_response_bodies {
        None
    } else {
        input
            .response_body
            .as_deref()
            .map(|body| mask_text(body, &redactor))
    };

    let request_headers_json =
        serde_json::to_string(&masked_req_headers).unwrap_or_else(|_| "[]".to_owned());
    let response_headers_json =
        serde_json::to_string(&masked_resp_headers).unwrap_or_else(|_| "[]".to_owned());

    MaskedHistoryRecord {
        id: input.id.clone(),
        method: input.method.clone(),
        url,
        status: input.status,
        duration_ms: input.duration_ms,
        request_headers_json,
        raw_request_masked,
        response_headers_json,
        response_body_masked,
        response_size_bytes: input.response_size_bytes,
        pinned: false,
        created_at: input.created_at.clone(),
    }
}

/// Reopens a persisted history entry as an editable `ApiRequestFile`.
pub fn reopen_as_request(
    entry: &MaskedHistoryRecord,
    new_id: impl Into<String>,
    name: Option<&str>,
) -> ApiRequestFile {
    let default_name = format!("{} {}", entry.method, entry.url);
    let mut req = ApiRequestFile::new(
        new_id,
        name.unwrap_or(&default_name),
        &entry.method,
        &entry.url,
    );
    if let Ok(headers) = serde_json::from_str::<Vec<(String, String)>>(&entry.request_headers_json)
    {
        req.headers = headers
            .into_iter()
            .map(|(k, v)| KeyValueRow::new(k, v))
            .collect();
    }
    req
}

/// Saves a history entry as a new request inside a collection/folder via `ApiCollectionRepo`.
pub fn save_history_to_collection(
    entry: &MaskedHistoryRecord,
    repo: &dyn ApiCollectionRepo,
    target_dir_rel: &str,
    new_id: impl Into<String>,
    name: &str,
) -> Result<(ApiRequestFile, String), CollectionError> {
    let req = reopen_as_request(entry, new_id, Some(name));
    let saved_path = repo
        .save_request(target_dir_rel, name, &req)
        .map_err(CollectionError::Repo)?;
    Ok((req, saved_path))
}

fn is_always_masked_header(name: &str) -> bool {
    name.eq_ignore_ascii_case("authorization") || name.eq_ignore_ascii_case("proxy-authorization")
}

fn mask_text(input: &str, redactor: &SecretRedactor) -> String {
    let after_known = redactor.redact(input).text;
    let findings = SecretScanner.scan_text(&after_known);
    if findings.is_empty() {
        return after_known;
    }

    let mut ranges: Vec<(usize, usize)> = findings
        .into_iter()
        .map(|f| (f.byte_range.start, f.byte_range.end))
        .collect();
    ranges.sort_unstable();

    let mut merged: Vec<(usize, usize)> = Vec::with_capacity(ranges.len());
    for (start, end) in ranges {
        if let Some(last) = merged.last_mut() {
            if start <= last.1 {
                last.1 = last.1.max(end);
                continue;
            }
        }
        merged.push((start, end));
    }

    let mut out = String::with_capacity(after_known.len());
    let mut cursor = 0usize;
    for (start, end) in merged {
        if start > cursor {
            out.push_str(&after_known[cursor..start]);
        }
        out.push_str(SECRET_MASK);
        cursor = end;
    }
    if cursor < after_known.len() {
        out.push_str(&after_known[cursor..]);
    }
    out
}

fn mask_raw_http_headers(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut in_headers = true;
    for (i, line) in raw.split('\n').enumerate() {
        if i > 0 {
            out.push('\n');
        }
        let trimmed = line.trim_end_matches('\r');
        let cr = if line.ends_with('\r') { "\r" } else { "" };
        if trimmed.is_empty() {
            in_headers = false;
            out.push_str(line);
            continue;
        }
        if in_headers {
            if let Some((name, _val)) = trimmed.split_once(':') {
                if is_always_masked_header(name.trim()) {
                    out.push_str(name);
                    out.push_str(": ");
                    out.push_str(SECRET_MASK);
                    out.push_str(cr);
                    continue;
                }
            }
        }
        out.push_str(line);
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[derive(Default)]
    struct CaptureSink(Mutex<Vec<MaskedHistoryRecord>>);

    impl HistorySink for CaptureSink {
        fn record(&self, entry: &MaskedHistoryRecord) -> Result<(), String> {
            self.0.lock().unwrap().push(entry.clone());
            Ok(())
        }
    }

    #[test]
    fn masks_authorization_known_secrets_and_scanner_patterns_before_record() {
        let sink = CaptureSink::default();
        let input = HistoryRecordInput {
            id: "h1".into(),
            method: "POST".into(),
            url: "https://api.example.com/v1?api_key=my-super-secret-val".into(),
            status: Some(200),
            duration_ms: 55,
            request_headers: vec![
                ("Authorization".into(), "Bearer tok-12345".into()),
                ("X-Custom".into(), "ok".into()),
            ],
            raw_request: "POST /v1 HTTP/1.1\r\nAuthorization: Bearer tok-12345\r\n\r\n{\"aws\":\"AKIAIOSFODNN7EXAMPLE\"}".into(),
            response_headers: vec![("Content-Type".into(), "application/json".into())],
            response_body: Some(r#"{"token":"my-super-secret-val","aws":"AKIAIOSFODNN7EXAMPLE"}"#.into()),
            response_size_bytes: 64,
            created_at: "2026-12-29T10:00:00.000Z".into(),
        };
        let opts = HistoryRecordOptions {
            known_secrets: vec!["my-super-secret-val".into()],
            skip_response_bodies: false,
        };

        let recorded = mask_and_record_history(&input, &opts, &sink).unwrap();
        assert!(!recorded.url.contains("my-super-secret-val"));
        assert!(!recorded.request_headers_json.contains("tok-12345"));
        assert!(recorded.request_headers_json.contains(SECRET_MASK));
        assert!(!recorded.raw_request_masked.contains("tok-12345"));
        assert!(!recorded.raw_request_masked.contains("AKIAIOSFODNN7EXAMPLE"));
        let body = recorded.response_body_masked.as_deref().unwrap();
        assert!(!body.contains("my-super-secret-val"));
        assert!(!body.contains("AKIAIOSFODNN7EXAMPLE"));

        let captured = sink.0.lock().unwrap();
        assert_eq!(captured.len(), 1);
        assert_eq!(captured[0], recorded);
    }

    #[test]
    fn skip_response_bodies_sets_none_and_reopen_preserves_request() {
        let sink = CaptureSink::default();
        let input = HistoryRecordInput {
            id: "h2".into(),
            method: "GET".into(),
            url: "https://api.example.com/health".into(),
            status: Some(200),
            duration_ms: 12,
            request_headers: vec![("Accept".into(), "application/json".into())],
            raw_request: "GET /health HTTP/1.1\r\nAccept: application/json".into(),
            response_headers: vec![],
            response_body: Some(r#"{"ok":true}"#.into()),
            response_size_bytes: 11,
            created_at: "2026-12-29T10:01:00.000Z".into(),
        };
        let opts = HistoryRecordOptions {
            known_secrets: vec![],
            skip_response_bodies: true,
        };

        let recorded = mask_and_record_history(&input, &opts, &sink).unwrap();
        assert!(recorded.response_body_masked.is_none());

        let reopened = reopen_as_request(&recorded, "req-reopen", Some("Health Check"));
        assert_eq!(reopened.id, "req-reopen");
        assert_eq!(reopened.name, "Health Check");
        assert_eq!(reopened.method, "GET");
        assert_eq!(reopened.url, "https://api.example.com/health");
        assert_eq!(reopened.headers.len(), 1);
        assert_eq!(reopened.headers[0].key, "Accept");
    }
}
