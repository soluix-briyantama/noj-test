//! Golden E2E tests proving unedited and VFE-patched JSON bodies with unquoted `{{var}}`
//! placeholders reach `FakeHttpEngine` byte-for-byte intact (E28-S09, #822, #825).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;
use std::sync::Arc;

use bytes::Bytes;
use noj_core::api::json_cst::{CstPatchOp, CstPathSegment, CstValueInput};
use noj_core::api::{
    ApiRequestFile, ApiVarScope, AuthConfig, EngineResponseHead, RequestBodySpec, WireCapture,
};
use noj_engine::api::pipeline::{execute_prepared_send, prepare_send_at, FullSendInput};
use noj_engine::api::vfe::patch_json_for_vfe;
use noj_engine::api::ApiSendPipeline;
use noj_http::fake::FakeHttpEngine;
use tokio_util::sync::CancellationToken;

const GOLDEN_JSON_BODY: &str =
    "{\"id\": 9007199254740993, \"price\": 1.00, \"dup\": 1, \"dup\": 2, \"dyn\": {{req_id}}, \"name\": \"old\"}\r\n";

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
        "req-vfe-e2e",
        "VFE Byte-Exact E2E",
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

    let prepared = prepare_send_at(&input, 1_700_000_000_000).unwrap();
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
async fn unedited_json_body_substitutes_unquoted_placeholder_byte_for_byte() {
    let mut scope = ApiVarScope::default();
    scope.global.insert("req_id".into(), "42".into());

    let sent = send_json_body(GOLDEN_JSON_BODY, scope).await;
    let expected = b"{\"id\": 9007199254740993, \"price\": 1.00, \"dup\": 1, \"dup\": 2, \"dyn\": 42, \"name\": \"old\"}\r\n";
    assert_eq!(sent, expected);
}

#[tokio::test]
async fn vfe_patched_json_body_preserves_all_surrounding_bytes_and_substitutes_placeholder() {
    let outcome = patch_json_for_vfe(
        GOLDEN_JSON_BODY,
        &CstPatchOp::SetValue {
            path: vec![CstPathSegment::ObjectEntry {
                index: 5,
                key: "name".into(),
            }],
            value: CstValueInput::String {
                decoded: "new".into(),
            },
        },
    )
    .unwrap();

    assert_eq!(
        outcome.source,
        "{\"id\": 9007199254740993, \"price\": 1.00, \"dup\": 1, \"dup\": 2, \"dyn\": {{req_id}}, \"name\": \"new\"}\r\n"
    );
    assert_eq!(outcome.duplicate_paths.len(), 2);

    let mut scope = ApiVarScope::default();
    scope.global.insert("req_id".into(), "42".into());

    let sent = send_json_body(&outcome.source, scope).await;
    let expected = b"{\"id\": 9007199254740993, \"price\": 1.00, \"dup\": 1, \"dup\": 2, \"dyn\": 42, \"name\": \"new\"}\r\n";
    assert_eq!(sent, expected);
}
