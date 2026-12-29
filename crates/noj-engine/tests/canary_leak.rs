//! Canary-secret leak harness (#711).
//! Injects 4 distinct canary secrets (environment secret variable, Basic auth password,
//! Bearer token, and API Key across header/query/cookie) through `prepare_send`,
//! `execute_prepared_send` (with `FakeHttpEngine` returning `WireCapture`), and
//! `mask_and_record_history`, asserting ZERO occurrences of any canary in emitted
//! `RequestSent` previews, wire captures, or masked history records.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use bytes::Bytes;
use noj_core::api::{
    ApiKeyPlacement, ApiRequestFile, ApiVarScope, AuthConfig, BasicCharset, EngineRequest,
    EngineResponseHead, KeyValueRow, RequestBodySpec, SecretRef, WireCapture,
};
use noj_engine::api::history::{
    mask_and_record_history, HistoryRecordInput, HistoryRecordOptions, HistorySink,
    MaskedHistoryRecord,
};
use noj_engine::api::pipeline::{execute_prepared_send, prepare_send, FullSendInput};
use noj_engine::api::{ApiSendEvent, ApiSendPipeline};
use noj_http::fake::FakeHttpEngine;
use tokio_util::sync::CancellationToken;

const CANARY_VAR: &str = "CANARY_VAR_SECRET_991";
const CANARY_BASIC: &str = "CANARY_BASIC_PASS_992";
const CANARY_BEARER: &str = "CANARY_BEARER_TOK_993";
const CANARY_APIKEY: &str = "CANARY_APIKEY_VAL_994";

const ALL_CANARIES: [&str; 4] = [CANARY_VAR, CANARY_BASIC, CANARY_BEARER, CANARY_APIKEY];

fn contains_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() || needle.len() > haystack.len() {
        return false;
    }
    haystack.windows(needle.len()).any(|w| w == needle)
}

fn assert_zero_canaries(surface: &str, bytes: &[u8]) {
    for canary in ALL_CANARIES {
        assert!(
            !contains_bytes(bytes, canary.as_bytes()),
            "canary secret '{canary}' leaked into surface '{surface}'"
        );
    }
}

struct CapturingHistorySink {
    records: Mutex<Vec<MaskedHistoryRecord>>,
}

impl CapturingHistorySink {
    fn new() -> Self {
        Self {
            records: Mutex::new(Vec::new()),
        }
    }

    fn take(&self) -> Vec<MaskedHistoryRecord> {
        self.records.lock().unwrap().clone()
    }
}

impl HistorySink for CapturingHistorySink {
    fn record(&self, entry: &MaskedHistoryRecord) -> Result<(), String> {
        self.records.lock().unwrap().push(entry.clone());
        Ok(())
    }
}

fn wire_capture_for(req: &EngineRequest) -> EngineResponseHead {
    let mut raw = format!("{} {} HTTP/1.1\r\n", req.method, req.url);
    for (k, v) in &req.headers {
        raw.push_str(&format!("{k}: {v}\r\n"));
    }
    raw.push_str("\r\n");
    let header_bytes = raw.into_bytes();
    EngineResponseHead {
        status: 200,
        reason: "OK".to_owned(),
        http_version: "HTTP/1.1".to_owned(),
        headers: vec![("Content-Type".to_owned(), "application/json".to_owned())],
        header_wire_bytes: header_bytes.len() as u64,
        wire_capture: WireCapture {
            is_exact_wire: true,
            limitation_label: None,
            header_bytes,
            body_preview: req.body.clone(),
            body_truncated: false,
        },
    }
}

async fn run_canary_scenario(
    label: &str,
    auth: AuthConfig,
    secret_values: BTreeMap<String, String>,
) {
    let mut req = ApiRequestFile::new(
        format!("canary-{label}"),
        format!("Canary {label}"),
        "POST",
        "https://api.example.test/v1/echo?env_token={{env_secret}}",
    );
    req.headers = vec![KeyValueRow {
        key: "X-Env-Secret".to_owned(),
        value: "{{env_secret}}".to_owned(),
        enabled: true,
        description: None,
    }];
    req.body = RequestBodySpec::Json {
        raw: r#"{"secret":"{{env_secret}}"}"#.to_owned(),
    };

    let mut scope = ApiVarScope::default();
    scope
        .env_secrets
        .insert("env_secret".to_owned(), CANARY_VAR.to_owned());

    let prepared = prepare_send(&FullSendInput {
        request: req,
        scope,
        auth_resolved: auth,
        signature_resolved: None,
        secret_values,
        confirm_unresolved: false,
        dyn_seed: 42,
    })
    .expect("prepare_send should succeed");

    let wire_head = wire_capture_for(&prepared.engine_request);
    let raw_request_text = format!(
        "{}{}",
        String::from_utf8_lossy(&wire_head.wire_capture.header_bytes),
        String::from_utf8_lossy(&wire_head.wire_capture.body_preview)
    );
    let sent_url = prepared.engine_request.url.clone();
    let sent_headers = prepared.engine_request.headers.clone();
    let used_secrets = prepared.used_secrets.clone();

    let fake = Arc::new(FakeHttpEngine::new());
    fake.push_response(
        wire_head,
        vec![Bytes::from(format!(
            r#"{{"echo":"{CANARY_VAR}","b":"{CANARY_BASIC}","t":"{CANARY_BEARER}","k":"{CANARY_APIKEY}"}}"#
        ))],
    );
    let pipeline = ApiSendPipeline::new(fake);

    let events: Arc<Mutex<Vec<ApiSendEvent>>> = Arc::new(Mutex::new(Vec::new()));
    let events_sink = Arc::clone(&events);
    let summary = execute_prepared_send(
        &pipeline,
        prepared,
        CancellationToken::new(),
        Arc::new(move |ev| {
            events_sink.lock().unwrap().push(ev);
        }),
    )
    .await
    .expect("execute_prepared_send should succeed");
    assert_eq!(summary.head.status, 200);

    // 1. Scan emitted RequestSent event previews and redacted wire capture.
    let captured_events = events.lock().unwrap().clone();
    let req_sent = captured_events
        .iter()
        .find_map(|ev| match ev {
            ApiSendEvent::RequestSent {
                wire_capture,
                header_preview,
                body_preview,
                ..
            } => Some((wire_capture, header_preview, body_preview)),
            _ => None,
        })
        .expect("ApiSendEvent::RequestSent must be emitted");

    assert_zero_canaries(&format!("{label}:header_preview"), req_sent.1.as_bytes());
    assert_zero_canaries(&format!("{label}:body_preview"), req_sent.2.as_bytes());
    assert_zero_canaries(
        &format!("{label}:wire_capture.header_bytes"),
        &req_sent.0.header_bytes,
    );
    assert_zero_canaries(
        &format!("{label}:wire_capture.body_preview"),
        &req_sent.0.body_preview,
    );

    // 2. Run mask_and_record_history with all active secrets and scan every output field.
    let sink = CapturingHistorySink::new();
    let mut known_secrets = used_secrets;
    for c in ALL_CANARIES {
        if !known_secrets.iter().any(|s| s == c) {
            known_secrets.push(c.to_owned());
        }
    }

    let history_input = HistoryRecordInput {
        id: format!("hist-{label}"),
        method: "POST".to_owned(),
        url: sent_url,
        status: Some(200),
        duration_ms: 5,
        request_headers: sent_headers,
        raw_request: raw_request_text,
        response_headers: vec![
            ("X-Echo-Var".to_owned(), CANARY_VAR.to_owned()),
            (
                "Authorization".to_owned(),
                format!("Bearer {CANARY_BEARER}"),
            ),
        ],
        response_body: Some(format!(
            r#"{{"var":"{CANARY_VAR}","basic":"{CANARY_BASIC}","bearer":"{CANARY_BEARER}","apikey":"{CANARY_APIKEY}"}}"#
        )),
        response_size_bytes: 128,
        created_at: "2026-12-29T00:00:00Z".to_owned(),
    };
    let opts = HistoryRecordOptions {
        known_secrets,
        skip_response_bodies: false,
    };

    let masked = mask_and_record_history(&history_input, &opts, &sink)
        .expect("mask_and_record_history should succeed");
    assert_eq!(sink.take().len(), 1);

    assert_zero_canaries(&format!("{label}:history.url"), masked.url.as_bytes());
    assert_zero_canaries(
        &format!("{label}:history.request_headers_json"),
        masked.request_headers_json.as_bytes(),
    );
    assert_zero_canaries(
        &format!("{label}:history.raw_request_masked"),
        masked.raw_request_masked.as_bytes(),
    );
    assert_zero_canaries(
        &format!("{label}:history.response_headers_json"),
        masked.response_headers_json.as_bytes(),
    );
    if let Some(body) = &masked.response_body_masked {
        assert_zero_canaries(
            &format!("{label}:history.response_body_masked"),
            body.as_bytes(),
        );
    }
}

#[tokio::test]
async fn canary_secrets_never_leak_across_send_preview_and_history_masking() {
    // 1. Environment secret variable only (AuthConfig::None)
    run_canary_scenario("env-var", AuthConfig::None, BTreeMap::new()).await;

    // 2. Basic auth password
    let mut basic_secrets = BTreeMap::new();
    basic_secrets.insert("basic_pass".to_owned(), CANARY_BASIC.to_owned());
    run_canary_scenario(
        "basic-auth",
        AuthConfig::Basic {
            username: "canary-user".to_owned(),
            password_ref: SecretRef::new("basic_pass"),
            charset: BasicCharset::Utf8,
        },
        basic_secrets,
    )
    .await;

    // 3. Bearer auth token
    let mut bearer_secrets = BTreeMap::new();
    bearer_secrets.insert("bearer_tok".to_owned(), CANARY_BEARER.to_owned());
    run_canary_scenario(
        "bearer-auth",
        AuthConfig::Bearer {
            token_ref: SecretRef::new("bearer_tok"),
            prefix: "Bearer".to_owned(),
        },
        bearer_secrets,
    )
    .await;

    // 4. API Key auth across ALL 3 placements: Header, Query, Cookie
    for (suffix, placement) in [
        ("apikey-header", ApiKeyPlacement::Header),
        ("apikey-query", ApiKeyPlacement::Query),
        ("apikey-cookie", ApiKeyPlacement::Cookie),
    ] {
        let mut apikey_secrets = BTreeMap::new();
        apikey_secrets.insert("api_key".to_owned(), CANARY_APIKEY.to_owned());
        run_canary_scenario(
            suffix,
            AuthConfig::ApiKey {
                key: "X-Canary-Key".to_owned(),
                value_ref: SecretRef::new("api_key"),
                placement,
            },
            apikey_secrets,
        )
        .await;
    }
}
