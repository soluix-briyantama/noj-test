//! Golden body fidelity integration tests (#624).
//! Verifies unedited JSON bodies with UTF-8 BOM, CRLF, tabs, duplicate keys,
//! trailing decimals (`1.00`), and >2^53 integers (`9007199254740993`) reach
//! `FakeHttpEngine` byte-for-byte identical.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;
use std::sync::Arc;

use bytes::Bytes;
use noj_core::api::{
    ApiRequestFile, ApiVarScope, AuthConfig, EngineResponseHead, RequestBodySpec, WireCapture,
};
use noj_engine::api::pipeline::{execute_prepared_send, prepare_send, FullSendInput};
use noj_engine::api::ApiSendPipeline;
use noj_http::fake::FakeHttpEngine;
use tokio_util::sync::CancellationToken;

fn ok_head() -> EngineResponseHead {
    EngineResponseHead {
        status: 200,
        reason: "OK".into(),
        http_version: "HTTP/1.1".into(),
        headers: vec![("Content-Type".into(), "application/json".into())],
        header_wire_bytes: 32,
        wire_capture: WireCapture {
            is_exact_wire: true,
            limitation_label: None,
            header_bytes: b"POST /items HTTP/1.1\r\nHost: api.example.test\r\n\r\n".to_vec(),
            body_preview: Vec::new(),
            body_truncated: false,
        },
    }
}

async fn send_json_body(raw: &str, scope: ApiVarScope) -> Vec<u8> {
    let fake = Arc::new(FakeHttpEngine::new());
    fake.push_response(ok_head(), vec![Bytes::from_static(b"{}")]);

    let mut req = ApiRequestFile::new(
        "req-body",
        "Body Fidelity",
        "POST",
        "https://api.example.test/items",
    );
    req.body = RequestBodySpec::Json {
        raw: raw.to_owned(),
    };

    let input = FullSendInput {
        request: req,
        scope,
        auth_resolved: AuthConfig::None,
        signature_resolved: None,
        secret_values: BTreeMap::new(),
        confirm_unresolved: false,
        dyn_seed: 1,
    };

    let prepared = prepare_send(&input).unwrap();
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
    recorded[0].body.clone()
}

#[tokio::test]
async fn golden_unedited_json_utf8_bom_is_byte_identical() {
    let raw = "\u{feff}{\"bom\":true}";
    let sent = send_json_body(raw, ApiVarScope::default()).await;
    assert_eq!(sent, raw.as_bytes());
    assert_eq!(&sent[..3], &[0xEF, 0xBB, 0xBF]);
}

#[tokio::test]
async fn golden_unedited_json_crlf_and_tabs_are_byte_identical() {
    let raw = "{\r\n\t\"first\":\t1,\r\n\t\"second\":\t\"two\"\r\n}";
    let sent = send_json_body(raw, ApiVarScope::default()).await;
    assert_eq!(sent, raw.as_bytes());
}

#[tokio::test]
async fn golden_unedited_json_duplicate_keys_are_byte_identical() {
    let raw = "{\"dup\": 1, \"dup\": 2, \"dup\": \"last\"}";
    let sent = send_json_body(raw, ApiVarScope::default()).await;
    assert_eq!(sent, raw.as_bytes());
}

#[tokio::test]
async fn golden_unedited_json_trailing_decimals_and_large_integers_are_byte_identical() {
    let raw = "{\"price\": 1.00, \"rate\": 0.500, \"bigId\": 9007199254740993, \"negBig\": -9007199254740993}";
    let sent = send_json_body(raw, ApiVarScope::default()).await;
    assert_eq!(sent, raw.as_bytes());
}

#[tokio::test]
async fn golden_unedited_json_combined_fixture_is_byte_identical() {
    let raw = "\u{feff}{\r\n\t\"id\": 9007199254740993,\r\n\t\"amount\": 1.00,\r\n\t\"key\": \"first\",\r\n\t\"key\": \"second\"\r\n}";
    let sent = send_json_body(raw, ApiVarScope::default()).await;
    assert_eq!(sent, raw.as_bytes());
}

#[tokio::test]
async fn json_body_with_template_substitutes_variables_without_reformatting_numbers() {
    let raw = "{\r\n\t\"id\": 9007199254740993,\r\n\t\"amount\": 1.00,\r\n\t\"owner\": \"{{owner}}\"\r\n}";
    let mut scope = ApiVarScope::default();
    scope.env_current.insert("owner".into(), "alice".into());

    let sent = send_json_body(raw, scope).await;
    let expected =
        "{\r\n\t\"id\": 9007199254740993,\r\n\t\"amount\": 1.00,\r\n\t\"owner\": \"alice\"\r\n}";
    assert_eq!(sent, expected.as_bytes());
}
