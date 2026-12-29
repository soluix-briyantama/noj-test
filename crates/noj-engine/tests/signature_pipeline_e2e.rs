//! Golden wire E2E tests for Stage 2.5 signature generation, placement, BI SNAP,
//! and redacted live preview over `FakeHttpEngine` (`E29`, `#841`, `#847`, `#854`, `#856`).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;
use std::sync::Arc;

use bytes::Bytes;
use noj_core::api::json_cst::{minify_json_cst, CstPathSegment};
use noj_core::api::secrets::SecretRef;
use noj_core::api::signing::{
    compute_hash, compute_hmac, encode_signature, find_signature_template, ComponentSource,
    HashAlgo, HmacKeyEncoding, NonceConfig, SignatureAlgorithm, SignatureEncoding,
    SignaturePlacement, SignatureProfileSpec, SigningComponent, TimestampConfig, TimestampFormat,
    TrailingNewline,
};
use noj_core::api::{
    ApiRequestFile, ApiVarScope, AuthConfig, EngineResponseHead, KeyValueRow, RequestBodySpec,
    WireCapture,
};
use noj_core::secrets::SECRET_MASK;
use noj_engine::api::pipeline::{execute_prepared_send, prepare_send_at, FullSendInput};
use noj_engine::api::signature::SignatureService;
use noj_engine::api::{ApiSendEvent, ApiSendPipeline};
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
            header_bytes: b"POST / HTTP/1.1\r\nHost: api.example.test\r\n\r\n".to_vec(),
            body_preview: Vec::new(),
            body_truncated: false,
        },
    }
}

fn find_header<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(name))
        .map(|(_, v)| v.as_str())
}

#[tokio::test]
async fn hmac_sha256_shares_single_timestamp_and_nonce_across_headers_and_signing_string() {
    let fake = Arc::new(FakeHttpEngine::new());
    fake.push_response(ok_head(), vec![Bytes::from_static(b"{\"ok\":true}")]);

    let mut req = ApiRequestFile::new(
        "req-hmac-e2e",
        "HMAC Shared Dynamic Vars",
        "POST",
        "https://api.example.test/v1/orders?env=prod",
    );
    req.headers
        .push(KeyValueRow::new("X-Timestamp", "{{$timestamp}}"));
    req.headers.push(KeyValueRow::new("X-Nonce", "{{$nonce}}"));
    req.body = RequestBodySpec::Json {
        raw: "{\"amount\":100}".to_owned(),
    };

    let spec = SignatureProfileSpec {
        algorithm: SignatureAlgorithm::Hmac {
            hash: HashAlgo::Sha256,
            secret_ref: SecretRef::new("hmac_secret"),
            key_encoding: HmacKeyEncoding::PlainText,
        },
        components: vec![
            SigningComponent::new(ComponentSource::Method),
            SigningComponent::new(ComponentSource::Path),
            SigningComponent::new(ComponentSource::Timestamp),
            SigningComponent::new(ComponentSource::Nonce),
            SigningComponent::new(ComponentSource::BodyRaw),
        ],
        separator: "\n".to_owned(),
        trailing_newline: TrailingNewline::None,
        output_encoding: SignatureEncoding::HexLower,
        placements: vec![SignaturePlacement::Header {
            name: "X-Signature".to_owned(),
        }],
        timestamp: TimestampConfig {
            format: TimestampFormat::UnixSeconds,
            tz_offset_minutes: 0,
        },
        nonce: NonceConfig::default(),
    };

    let secret = "super-secret-hmac-key-2026";
    let mut secret_values = BTreeMap::new();
    secret_values.insert("hmac_secret".to_owned(), secret.to_owned());

    let input = FullSendInput {
        request: req,
        scope: ApiVarScope::default(),
        auth_resolved: AuthConfig::None,
        signature_resolved: Some(spec),
        secret_values,
        confirm_unresolved: false,
        dyn_seed: 777,
    };

    // 2026-10-13T03:00:00Z
    let utc_millis = 1_791_860_400_000_i64;
    let prepared = prepare_send_at(&input, utc_millis).unwrap();
    assert!(prepared.used_secrets.iter().any(|s| s == secret));

    let pipeline = ApiSendPipeline::new(fake.clone());
    let events = Arc::new(std::sync::Mutex::new(Vec::<ApiSendEvent>::new()));
    let events_sink = events.clone();
    execute_prepared_send(
        &pipeline,
        prepared,
        CancellationToken::new(),
        Arc::new(move |ev| events_sink.lock().unwrap().push(ev)),
    )
    .await
    .unwrap();

    let recorded = fake.recorded_requests();
    assert_eq!(recorded.len(), 1);
    let sent = &recorded[0];

    let sent_ts = find_header(&sent.headers, "X-Timestamp").unwrap();
    let sent_nonce = find_header(&sent.headers, "X-Nonce").unwrap();
    let sent_sig = find_header(&sent.headers, "X-Signature").unwrap();
    let sent_body = std::str::from_utf8(&sent.body).unwrap();

    assert_eq!(sent_ts, "1791860400");
    assert_eq!(sent_nonce.len(), 32);

    let canonical = format!("POST\n/v1/orders\n{sent_ts}\n{sent_nonce}\n{sent_body}");
    let expected_sig = encode_signature(
        &compute_hmac(HashAlgo::Sha256, secret.as_bytes(), canonical.as_bytes()),
        SignatureEncoding::HexLower,
    );
    assert_eq!(sent_sig, expected_sig);
}

#[tokio::test]
async fn bi_snap_symmetric_transactional_preserves_unminified_body_bytes_and_signs_minified_hash() {
    let fake = Arc::new(FakeHttpEngine::new());
    fake.push_response(
        ok_head(),
        vec![Bytes::from_static(b"{\"responseCode\":\"2002700\"}")],
    );

    let unminified_body = "{\r\n  \"partnerServiceId\": \" 088899\",\r\n  \"customerNo\": 9007199254740993,\r\n  \"totalAmount\": {\r\n    \"value\": 1.00,\r\n    \"currency\": \"IDR\"\r\n  }\r\n}\r\n";

    let mut req = ApiRequestFile::new(
        "req-bi-snap-sym",
        "BI SNAP Create VA",
        "POST",
        "https://sandbox.bank.example.test/v1.0/transfer-va/create-va",
    );
    req.headers
        .push(KeyValueRow::new("X-TIMESTAMP", "{{$isoOffsetTimestamp}}"));
    req.body = RequestBodySpec::Json {
        raw: unminified_body.to_owned(),
    };

    let mut scope = ApiVarScope::default();
    let access_token = "eyJhbGciOiJSUzI1NiJ9.payload.sig";
    scope
        .local
        .insert("access_token".to_owned(), access_token.to_owned());

    let client_secret = "bi-snap-client-secret-value";
    let mut secret_values = BTreeMap::new();
    secret_values.insert("client_secret".to_owned(), client_secret.to_owned());

    let bi_snap_spec = find_signature_template("bi-snap-symmetric-transactional")
        .unwrap()
        .spec;

    let input = FullSendInput {
        request: req,
        scope,
        auth_resolved: AuthConfig::None,
        signature_resolved: Some(bi_snap_spec),
        secret_values,
        confirm_unresolved: false,
        dyn_seed: 1,
    };

    // 2026-10-13T03:00:00Z == 2026-10-13T10:00:00+07:00
    let utc_millis = 1_791_860_400_000_i64;
    let prepared = prepare_send_at(&input, utc_millis).unwrap();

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
    let sent = &recorded[0];

    // Sent body bytes must remain byte-for-byte unminified (preserving 1.00, 9007199254740993, CRLF)
    assert_eq!(sent.body, unminified_body.as_bytes());
    assert_eq!(
        find_header(&sent.headers, "X-TIMESTAMP"),
        Some("2026-10-13T10:00:00+07:00")
    );

    let minified = minify_json_cst(unminified_body).unwrap();
    assert!(minified.contains("9007199254740993"));
    assert!(minified.contains("1.00"));
    let body_hash_hex = encode_signature(
        &compute_hash(HashAlgo::Sha256, minified.as_bytes()),
        SignatureEncoding::HexLower,
    );
    let canonical = format!(
        "POST:/v1.0/transfer-va/create-va:{access_token}:{body_hash_hex}:2026-10-13T10:00:00+07:00"
    );
    let expected_sig = encode_signature(
        &compute_hmac(
            HashAlgo::Sha512,
            client_secret.as_bytes(),
            canonical.as_bytes(),
        ),
        SignatureEncoding::Base64,
    );
    assert_eq!(
        find_header(&sent.headers, "X-SIGNATURE"),
        Some(expected_sig.as_str())
    );
}

#[tokio::test]
async fn body_json_field_placement_splices_signature_losslessly_and_signs_without_field() {
    let fake = Arc::new(FakeHttpEngine::new());
    fake.push_response(ok_head(), vec![Bytes::from_static(b"{}")]);

    let original_body =
        "{\r\n  \"id\": 9007199254740993,\r\n  \"price\": 1.00,\r\n  \"signature\": \"stale\"\r\n}\r\n";

    let mut req = ApiRequestFile::new(
        "req-body-sig",
        "Body JSON Signature",
        "POST",
        "https://api.example.test/v1/signed-body",
    );
    req.body = RequestBodySpec::Json {
        raw: original_body.to_owned(),
    };

    let spec = SignatureProfileSpec {
        algorithm: SignatureAlgorithm::Hmac {
            hash: HashAlgo::Sha256,
            secret_ref: SecretRef::new("body_hmac_key"),
            key_encoding: HmacKeyEncoding::PlainText,
        },
        components: vec![SigningComponent::new(ComponentSource::BodyJsonMinified)],
        separator: String::new(),
        trailing_newline: TrailingNewline::None,
        output_encoding: SignatureEncoding::HexLower,
        placements: vec![SignaturePlacement::BodyJsonField {
            path: vec![CstPathSegment::ObjectEntry {
                index: 2,
                key: "signature".to_owned(),
            }],
        }],
        timestamp: TimestampConfig::default(),
        nonce: NonceConfig::default(),
    };

    let secret = "body-signing-secret";
    let mut secret_values = BTreeMap::new();
    secret_values.insert("body_hmac_key".to_owned(), secret.to_owned());

    let input = FullSendInput {
        request: req,
        scope: ApiVarScope::default(),
        auth_resolved: AuthConfig::None,
        signature_resolved: Some(spec),
        secret_values,
        confirm_unresolved: false,
        dyn_seed: 9,
    };

    let prepared = prepare_send_at(&input, 1_791_860_400_000).unwrap();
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
    let sent_body = std::str::from_utf8(&recorded[0].body).unwrap();

    let expected_minified_without_sig = "{\"id\":9007199254740993,\"price\":1.00}";
    let expected_sig = encode_signature(
        &compute_hmac(
            HashAlgo::Sha256,
            secret.as_bytes(),
            expected_minified_without_sig.as_bytes(),
        ),
        SignatureEncoding::HexLower,
    );

    let expected_sent_body = format!(
        "{{\r\n  \"id\": 9007199254740993,\r\n  \"price\": 1.00,\r\n  \"signature\": \"{expected_sig}\"\r\n}}\r\n"
    );
    assert_eq!(sent_body, expected_sent_body);
}

#[test]
fn signature_service_preview_redacts_hmac_secret_even_when_echoed_in_literal_or_header() {
    let secret = "CANARY_ECHOED_HMAC_SECRET_999";

    let mut req = ApiRequestFile::new(
        "req-preview-redact",
        "Preview Redaction",
        "POST",
        "https://api.example.test/v1/echo",
    );
    req.headers.push(KeyValueRow::new(
        "X-Echo",
        format!("prefix-{secret}-suffix"),
    ));
    req.body = RequestBodySpec::Json {
        raw: format!("{{\"leaked\":\"{secret}\"}}"),
    };

    let spec = SignatureProfileSpec {
        algorithm: SignatureAlgorithm::Hmac {
            hash: HashAlgo::Sha256,
            secret_ref: SecretRef::new("preview_secret"),
            key_encoding: HmacKeyEncoding::PlainText,
        },
        components: vec![
            SigningComponent::new(ComponentSource::Literal {
                value: format!("lit:{secret}"),
            })
            .with_label("Literal"),
            SigningComponent::new(ComponentSource::Header {
                name: "X-Echo".to_owned(),
                case_insensitive: true,
            })
            .with_label("EchoHeader"),
            SigningComponent::new(ComponentSource::BodyRaw).with_label("Body"),
        ],
        separator: "|".to_owned(),
        trailing_newline: TrailingNewline::None,
        output_encoding: SignatureEncoding::HexLower,
        placements: vec![SignaturePlacement::Header {
            name: "X-Signature".to_owned(),
        }],
        timestamp: TimestampConfig::default(),
        nonce: NonceConfig::default(),
    };

    let mut secret_values = BTreeMap::new();
    secret_values.insert("preview_secret".to_owned(), secret.to_owned());

    let input = FullSendInput {
        request: req,
        scope: ApiVarScope::default(),
        auth_resolved: AuthConfig::None,
        signature_resolved: Some(spec),
        secret_values,
        confirm_unresolved: false,
        dyn_seed: 123,
    };

    let preview = SignatureService::preview(&input, 1_791_860_400_000).unwrap();

    assert!(!preview.signing_string.contains(secret));
    assert!(preview.signing_string.contains(SECRET_MASK));
    for comp in &preview.components {
        assert!(!comp.raw_value.contains(secret));
        assert!(!comp.transformed_value.contains(secret));
    }
    if let Some(hb) = &preview.hashed_body {
        assert!(!hb.contains(secret));
    }
    if let Some(fb) = &preview.final_body {
        assert!(!fb.contains(secret));
        assert!(fb.contains(SECRET_MASK));
    }
    assert!(!preview.signature.is_empty());
    assert_eq!(preview.placements_applied, vec!["header:X-Signature"]);
}
