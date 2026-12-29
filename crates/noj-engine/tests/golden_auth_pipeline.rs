//! Golden auth & variable pipeline integration tests (#723).
//! Verifies exact wire headers, query params, cookies, variable substitution inside auth fields,
//! unresolved placeholder blocking vs confirmation, and secret redaction via `FakeHttpEngine`.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use bytes::Bytes;
use noj_core::api::{
    ApiKeyPlacement, ApiRequestFile, ApiVarScope, AuthConfig, BasicCharset, EngineResponseHead,
    KeyValueRow, SecretRef, WireCapture,
};
use noj_core::SECRET_MASK;
use noj_engine::api::pipeline::{
    execute_prepared_send, prepare_send, prepare_send_at, FullSendInput, PipelinePrepareError,
};
use noj_engine::api::{ApiSendEvent, ApiSendPipeline};
use noj_http::fake::FakeHttpEngine;
use tokio_util::sync::CancellationToken;

fn head_with_wire(wire_headers: &[u8]) -> EngineResponseHead {
    EngineResponseHead {
        status: 200,
        reason: "OK".into(),
        http_version: "HTTP/1.1".into(),
        headers: vec![("Content-Type".into(), "application/json".into())],
        header_wire_bytes: wire_headers.len() as u64,
        wire_capture: WireCapture {
            is_exact_wire: true,
            limitation_label: None,
            header_bytes: wire_headers.to_vec(),
            body_preview: Vec::new(),
            body_truncated: false,
        },
    }
}

fn default_head() -> EngineResponseHead {
    head_with_wire(b"GET /resource HTTP/1.1\r\nHost: api.example.test\r\n\r\n")
}

async fn run_pipeline(input: FullSendInput) -> (noj_core::api::EngineRequest, Vec<String>) {
    let fake = Arc::new(FakeHttpEngine::new());
    fake.push_response(default_head(), vec![Bytes::from_static(b"ok")]);

    let prepared = prepare_send_at(&input, 1_700_000_000_000).unwrap();
    let used_secrets = prepared.used_secrets.clone();
    let pipeline = ApiSendPipeline::new(fake.clone());
    execute_prepared_send(
        &pipeline,
        prepared,
        CancellationToken::new(),
        Arc::new(|_| {}),
    )
    .await
    .unwrap();

    let recorded = fake.recorded_requests();
    assert_eq!(recorded.len(), 1);
    (recorded[0].clone(), used_secrets)
}

#[tokio::test]
async fn golden_basic_auth_utf8_and_latin1() {
    // 1. Standard ASCII Basic auth (RFC 7617 vector: aladdin:opensesame)
    let mut secrets = BTreeMap::new();
    secrets.insert("pw".into(), "opensesame".into());
    let (req, used) = run_pipeline(FullSendInput {
        request: ApiRequestFile::new("r1", "Basic", "GET", "https://api.example.test/basic"),
        scope: ApiVarScope::default(),
        auth_resolved: AuthConfig::Basic {
            username: "aladdin".into(),
            password_ref: SecretRef::new("pw"),
            charset: BasicCharset::Utf8,
        },
        signature_resolved: None,
        secret_values: secrets,
        confirm_unresolved: false,
        dyn_seed: 1,
    })
    .await;

    assert_eq!(
        req.headers,
        vec![(
            "Authorization".into(),
            "Basic YWxhZGRpbjpvcGVuc2VzYW1l".into()
        )]
    );
    assert!(used.contains(&"opensesame".to_owned()));

    // 2. Non-ASCII UTF-8 vs Latin-1 ("user:café")
    // UTF-8 bytes:  "user:caf\xc3\xa9" -> base64 "dXNlcjpjYWbDqQ=="
    // Latin-1 bytes: "user:caf\xe9"    -> base64 "dXNlcjpjYWbp"
    let mut utf8_secrets = BTreeMap::new();
    utf8_secrets.insert("pw".into(), "caf\u{00e9}".into());
    let (req_utf8, _) = run_pipeline(FullSendInput {
        request: ApiRequestFile::new("r2", "Basic UTF8", "GET", "https://api.example.test/basic"),
        scope: ApiVarScope::default(),
        auth_resolved: AuthConfig::Basic {
            username: "user".into(),
            password_ref: SecretRef::new("pw"),
            charset: BasicCharset::Utf8,
        },
        signature_resolved: None,
        secret_values: utf8_secrets.clone(),
        confirm_unresolved: false,
        dyn_seed: 1,
    })
    .await;
    assert_eq!(
        req_utf8.headers,
        vec![("Authorization".into(), "Basic dXNlcjpjYWbDqQ==".into())]
    );

    let (req_latin1, _) = run_pipeline(FullSendInput {
        request: ApiRequestFile::new(
            "r3",
            "Basic Latin1",
            "GET",
            "https://api.example.test/basic",
        ),
        scope: ApiVarScope::default(),
        auth_resolved: AuthConfig::Basic {
            username: "user".into(),
            password_ref: SecretRef::new("pw"),
            charset: BasicCharset::Latin1,
        },
        signature_resolved: None,
        secret_values: utf8_secrets,
        confirm_unresolved: false,
        dyn_seed: 1,
    })
    .await;
    assert_eq!(
        req_latin1.headers,
        vec![("Authorization".into(), "Basic dXNlcjpjYWbp".into())]
    );
}

#[tokio::test]
async fn golden_bearer_default_and_custom_token_prefix() {
    let mut secrets = BTreeMap::new();
    secrets.insert("tok".into(), "eyJhbGciOiJIUzI1NiJ9.payload.sig".into());

    // Default "Bearer" prefix
    let (req_default, used) = run_pipeline(FullSendInput {
        request: ApiRequestFile::new("r1", "Bearer", "GET", "https://api.example.test/me"),
        scope: ApiVarScope::default(),
        auth_resolved: AuthConfig::Bearer {
            token_ref: SecretRef::new("tok"),
            prefix: "Bearer".into(),
        },
        signature_resolved: None,
        secret_values: secrets.clone(),
        confirm_unresolved: false,
        dyn_seed: 2,
    })
    .await;
    assert_eq!(
        req_default.headers,
        vec![(
            "Authorization".into(),
            "Bearer eyJhbGciOiJIUzI1NiJ9.payload.sig".into()
        )]
    );
    assert!(used.contains(&"eyJhbGciOiJIUzI1NiJ9.payload.sig".to_owned()));

    // Custom "Token" prefix
    let (req_custom, _) = run_pipeline(FullSendInput {
        request: ApiRequestFile::new("r2", "Token", "GET", "https://api.example.test/me"),
        scope: ApiVarScope::default(),
        auth_resolved: AuthConfig::Bearer {
            token_ref: SecretRef::new("tok"),
            prefix: "Token".into(),
        },
        signature_resolved: None,
        secret_values: secrets,
        confirm_unresolved: false,
        dyn_seed: 2,
    })
    .await;
    assert_eq!(
        req_custom.headers,
        vec![(
            "Authorization".into(),
            "Token eyJhbGciOiJIUzI1NiJ9.payload.sig".into()
        )]
    );
}

#[tokio::test]
async fn golden_api_key_header_query_and_cookie_placements() {
    let mut secrets = BTreeMap::new();
    secrets.insert("k".into(), "sk_live_abc12345".into());

    // Header placement
    let (req_hdr, used) = run_pipeline(FullSendInput {
        request: ApiRequestFile::new("r1", "ApiKey Header", "GET", "https://api.example.test/v1"),
        scope: ApiVarScope::default(),
        auth_resolved: AuthConfig::ApiKey {
            key: "X-API-Key".into(),
            value_ref: SecretRef::new("k"),
            placement: ApiKeyPlacement::Header,
        },
        signature_resolved: None,
        secret_values: secrets.clone(),
        confirm_unresolved: false,
        dyn_seed: 3,
    })
    .await;
    assert_eq!(
        req_hdr.headers,
        vec![("X-API-Key".into(), "sk_live_abc12345".into())]
    );
    assert!(used.contains(&"sk_live_abc12345".to_owned()));

    // Query placement (with existing query param)
    let mut req_q = ApiRequestFile::new(
        "r2",
        "ApiKey Query",
        "GET",
        "https://api.example.test/v1?page=2",
    );
    req_q.params.push(KeyValueRow::new("limit", "50"));
    let (sent_q, _) = run_pipeline(FullSendInput {
        request: req_q,
        scope: ApiVarScope::default(),
        auth_resolved: AuthConfig::ApiKey {
            key: "api_key".into(),
            value_ref: SecretRef::new("k"),
            placement: ApiKeyPlacement::Query,
        },
        signature_resolved: None,
        secret_values: secrets.clone(),
        confirm_unresolved: false,
        dyn_seed: 3,
    })
    .await;
    assert_eq!(
        sent_q.url,
        "https://api.example.test/v1?page=2&limit=50&api_key=sk_live_abc12345"
    );

    // Cookie placement (merges with existing Cookie header)
    let mut req_c =
        ApiRequestFile::new("r3", "ApiKey Cookie", "GET", "https://api.example.test/v1");
    req_c.headers.push(KeyValueRow::new("Cookie", "theme=dark"));
    let (sent_c, _) = run_pipeline(FullSendInput {
        request: req_c,
        scope: ApiVarScope::default(),
        auth_resolved: AuthConfig::ApiKey {
            key: "session_key".into(),
            value_ref: SecretRef::new("k"),
            placement: ApiKeyPlacement::Cookie,
        },
        signature_resolved: None,
        secret_values: secrets,
        confirm_unresolved: false,
        dyn_seed: 3,
    })
    .await;
    assert_eq!(
        sent_c.headers,
        vec![(
            "Cookie".into(),
            "theme=dark; session_key=sk_live_abc12345".into()
        )]
    );
}

#[tokio::test]
async fn golden_variables_inside_auth_fields_and_redaction_in_request_sent() {
    let mut scope = ApiVarScope::default();
    scope
        .env_current
        .insert("base_url".into(), "https://api.example.test".into());
    scope
        .env_current
        .insert("auth_prefix".into(), "Token".into());
    scope
        .env_secrets
        .insert("env_bearer".into(), "super_secret_token_999".into());

    let mut secrets = BTreeMap::new();
    secrets.insert("tok_ref".into(), "{{env_bearer}}".into());

    let input = FullSendInput {
        request: ApiRequestFile::new("r1", "Templated Auth", "GET", "{{base_url}}/profile"),
        scope,
        auth_resolved: AuthConfig::Bearer {
            token_ref: SecretRef::new("tok_ref"),
            prefix: "{{auth_prefix}}".into(),
        },
        signature_resolved: None,
        secret_values: secrets,
        confirm_unresolved: false,
        dyn_seed: 7,
    };

    let prepared = prepare_send(&input).unwrap();
    assert_eq!(
        prepared.engine_request.url,
        "https://api.example.test/profile"
    );
    assert_eq!(
        prepared.engine_request.headers,
        vec![(
            "Authorization".into(),
            "Token super_secret_token_999".into()
        )]
    );
    assert!(prepared
        .used_secrets
        .contains(&"super_secret_token_999".to_owned()));

    let fake = Arc::new(FakeHttpEngine::new());
    fake.push_response(
        head_with_wire(
            b"GET /profile HTTP/1.1\r\nHost: api.example.test\r\nAuthorization: Token super_secret_token_999\r\n\r\n",
        ),
        vec![Bytes::from_static(b"{}")],
    );

    let events = Arc::new(Mutex::new(Vec::new()));
    let events_sink = events.clone();
    let pipeline = ApiSendPipeline::new(fake.clone());
    execute_prepared_send(
        &pipeline,
        prepared,
        CancellationToken::new(),
        Arc::new(move |ev| {
            events_sink.lock().unwrap().push(ev);
        }),
    )
    .await
    .unwrap();

    let captured = events.lock().unwrap();
    let req_sent = captured
        .iter()
        .find_map(|ev| match ev {
            ApiSendEvent::RequestSent { header_preview, .. } => Some(header_preview.clone()),
            _ => None,
        })
        .unwrap();
    assert!(!req_sent.contains("super_secret_token_999"));
    assert!(req_sent.contains(SECRET_MASK));
}

#[tokio::test]
async fn golden_unresolved_placeholder_blocks_by_default_and_sends_when_confirmed() {
    let mut secrets = BTreeMap::new();
    secrets.insert("tok".into(), "{{missing_token}}".into());

    let mut req = ApiRequestFile::new(
        "r1",
        "Unresolved",
        "GET",
        "https://api.example.test/{{missing_path}}",
    );
    req.headers
        .push(KeyValueRow::new("X-Env", "{{missing_hdr}}"));

    let blocked_input = FullSendInput {
        request: req.clone(),
        scope: ApiVarScope::default(),
        auth_resolved: AuthConfig::Bearer {
            token_ref: SecretRef::new("tok"),
            prefix: "Bearer".into(),
        },
        signature_resolved: None,
        secret_values: secrets.clone(),
        confirm_unresolved: false,
        dyn_seed: 9,
    };

    let err = prepare_send(&blocked_input).unwrap_err();
    assert_eq!(
        err,
        PipelinePrepareError::UnresolvedPlaceholders(vec![
            "missing_path".into(),
            "missing_hdr".into(),
            "missing_token".into(),
        ])
    );

    // Now confirm_unresolved: true allows send and preserves placeholders verbatim
    let confirmed_input = FullSendInput {
        request: req,
        scope: ApiVarScope::default(),
        auth_resolved: AuthConfig::Bearer {
            token_ref: SecretRef::new("tok"),
            prefix: "Bearer".into(),
        },
        signature_resolved: None,
        secret_values: secrets,
        confirm_unresolved: true,
        dyn_seed: 9,
    };

    let prepared = prepare_send(&confirmed_input).unwrap();
    assert_eq!(
        prepared.unresolved,
        vec![
            "missing_path".to_owned(),
            "missing_hdr".to_owned(),
            "missing_token".to_owned(),
        ]
    );

    let fake = Arc::new(FakeHttpEngine::new());
    fake.push_response(default_head(), vec![Bytes::from_static(b"ok")]);
    let pipeline = ApiSendPipeline::new(fake.clone());
    execute_prepared_send(
        &pipeline,
        prepared,
        CancellationToken::new(),
        Arc::new(|_| {}),
    )
    .await
    .unwrap();

    let recorded = fake.recorded_requests();
    assert_eq!(recorded.len(), 1);
    assert_eq!(recorded[0].url, "https://api.example.test/{{missing_path}}");
    assert_eq!(
        recorded[0].headers,
        vec![
            ("X-Env".into(), "{{missing_hdr}}".into()),
            ("Authorization".into(), "Bearer {{missing_token}}".into()),
        ]
    );
}
