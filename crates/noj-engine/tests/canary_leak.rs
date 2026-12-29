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
use noj_core::api::secrets::SecretRedactor;
use noj_core::api::signing::{
    compute_hmac, encode_signature, parse_rsa_private_key_pem, ComponentSource, HashAlgo,
    HmacKeyEncoding, KeyParseError, NonceConfig, RsaHashAlgo, SignatureAlgorithm,
    SignatureEncoding, SignaturePlacement, SignatureProfileSpec, SigningComponent, TimestampConfig,
    TimestampFormat, TrailingNewline,
};
use noj_core::api::verification::{ExpectedVerificationInput, VerificationVerdict};
use noj_core::api::{
    ApiKeyPlacement, ApiRequestFile, ApiVarScope, AuthConfig, BasicCharset, EngineRequest,
    EngineResponseHead, KeyValueRow, RequestBodySpec, SecretRef, WireCapture,
};
use noj_engine::api::history::{
    mask_and_record_history, HistoryRecordInput, HistoryRecordOptions, HistorySink,
    MaskedHistoryRecord,
};
use noj_engine::api::pipeline::{
    execute_prepared_send, prepare_send, prepare_send_at, FullSendInput,
};
use noj_engine::api::signature::SignatureService;
use noj_engine::api::verification::{
    format_verification_diff_text, run_cancellable_probe, verify_request_signature,
    VerificationHistoryRecord, VerificationHistoryRecorder, VerificationHistorySink,
    VERIFICATION_HISTORY_SCHEMA_VERSION,
};
use noj_engine::api::{ApiSendEvent, ApiSendPipeline};
use noj_http::fake::FakeHttpEngine;
use tokio_util::sync::CancellationToken;

const CANARY_VAR: &str = "CANARY_VAR_SECRET_991";
const CANARY_BASIC: &str = "CANARY_BASIC_PASS_992";
const CANARY_BEARER: &str = "CANARY_BEARER_TOK_993";
const CANARY_APIKEY: &str = "CANARY_APIKEY_VAL_994";
const CANARY_SIG_HMAC: &str = "CANARY_SIG_HMAC_995";
const CANARY_SIG_RSA_PEM: &str = "CANARY_SIG_RSA_PEM_996";
const CANARY_SIG_PEM_PASS: &str = "CANARY_SIG_PEM_PASS_997";

const ALL_CANARIES: [&str; 7] = [
    CANARY_VAR,
    CANARY_BASIC,
    CANARY_BEARER,
    CANARY_APIKEY,
    CANARY_SIG_HMAC,
    CANARY_SIG_RSA_PEM,
    CANARY_SIG_PEM_PASS,
];

// Test-only 2048-bit RSA key (PKCS#8 unencrypted) for signing canary verification.
const TEST_RSA_PKCS8_PEM: &str = "\
-----BEGIN PRIVATE KEY-----
MIIEvgIBADANBgkqhkiG9w0BAQEFAASCBKgwggSkAgEAAoIBAQDDQeLl+XdqTfzj
6sol27FQeD9KCLKaAYqbj0zrMAF/NdM2Meu7YDVT/Cd/qF1XVmBsfdSU9Yp1H+gy
pFBjHiPH5pBFM1WCOVc+idZnwvl+nTHFpY9izjIZQwp5OGYbOBkGM2fA5HVnqDmd
LsgT0J5Rqfx4frAiwsRyZJodV88ULDDGw8xMGQnALFoCFpwzMHuqO26nVrXGIis0
uTFFxKe8Vi3/AtNkTjhnOZLTEKS62jSLUhbVFEOEnlmTU7yb8NIhBMdPETDq0p+j
Js1p6djOKAu2q9yRw6a8bxcomuPaDBJYqFw2UpeqhfAKlp1RjNlwFHCjssc/ABAr
zIRO9SEHAgMBAAECggEAEjUQHTrHIwoKVWRyR4J2GoIEAM7RJ2GSama77khn3f6y
ZyDTkaxAfMg2v1rUorgYE2B5FLoqwuOKnuz0iVw+S5Mui81kIVm1zsvtSs1YajE/
+rqxUAODPMN5dAv0ICtPJhAKvObGIzgsGyyev+jvAmrJSKEjood/6FzaLsyehOEK
TnojxNq4FdIbV/oxN/vAyDXfKOPcAqDBw1+Wdl6LJUuBpP05gLtMthkx//1H1O9C
sL004a7HCtqCKPZiGD7pHXObG3Ykdc1bjOd5KP+8iMmmxvTKrRrxTtcbCKfkx6PX
AUjM28W2gGx/BEHbaUC+Ioj4aXSU3qnNCVPbnSpBYQKBgQDnJ4jWYgaNxpeSmJCQ
fTTrmS+7WDJ1LpNbnMQu7vkCpAC6rd+89V5e+82CcOMRgfwVi1/JyNiIPLaODYRA
BcnrldG4wAECXqUrjBe1sVmHjOdaR4yIwkatA8MSAoBJawyyQwcvOLohym1u5FwU
dgN8n7VWNLT9/Cy+vxx6DKm0JwKBgQDYPprmim/G6liN71PTIyhVJiqCZeFg1ZRd
sBJBb1meRg7TWBw+77PkcrU/5owdk9mbC23GdUnBZfzZ9lHVaPV2K9OO1ro5yl8m
F8i4ijPF2WQtu5Ohgf4idH3j0/Pgzuo1Im9wUAh6a/fhmUBZryk8SANvXqW3+lkC
oxZBYszYIQKBgQDLhQ1/5BLtJRszIUy3SuYbQWa7Rm42qmln0eERiaqI3qkdtBU4
I7mRW5aX8JicQ5wVw/70hPfRC9OXwuLcE7yyxdg/GB5LXdWDP/doK9wt8quH21Mq
3hKoJpXL95PIEI6/LTDYLNQFCFvNtRY1laqAQYXBfuqUbUFgOJf0Bc4tJQKBgA8h
wmEjitLWjz/PYYRCz421z/+z9WN7TpiHu59MlW7X5C2x2rgkuefghwJjtaZUNEP/
Nr1Oc8zOwDTYYb2XTKXqRzGVoQ5uNN5Lh8YyFZFgtvvkRl5k5E2w7SZGLKiskgMJ
19Z6Iz291Gi6+p/L/Ay11VezvdDz+cqPcv08Vq1BAoGBAL0XkeUGFlXRuHk4ekdi
sH/X1BzFc8lDvoF3Nf5ZRzGeTJ14nooFcZxWJ0/8VJvN4vCzrzlNEpP2/aNESq1s
DQ961mK3ZUEXpnEc3aI93ETJ1xIHLEctGdche7P+TJF3YehdkZqBxyeUa90TPvGd
yUmov305tM+XPwpl0M8KvvoQ
-----END PRIVATE KEY-----";

// Same test-only RSA key encrypted with PKCS#8 PBES2 (passphrase "test-pass-123").
const TEST_RSA_PKCS8_ENC_PEM: &str = "\
-----BEGIN ENCRYPTED PRIVATE KEY-----
MIIFNTBfBgkqhkiG9w0BBQ0wUjAxBgkqhkiG9w0BBQwwJAQQtijbOd34esS7Q5yg
xcOceQICCAAwDAYIKoZIhvcNAgkFADAdBglghkgBZQMEASoEEEoD5ix8ICsE8oXU
rSMZFv0EggTQMXOJN7l3fMQ98tD7SzRZ53j148ZPrB2zZqW3EEmtKkGk3j+8Itsr
Ne+fAq5/vTm8Z77JLKxB4cf2DoJnJwgxwG42wdBHr2yVowLkDGd1Wn3m9SsVA29t
dcKjs2SRrfBblww4O7OvpFMebubNGtCkPL7U2t99OEvcmxgMxLbj5EROndwEo3vf
hP8dwNpr8Zy+aaEYfEHLpwcPqPpPghs2hf+7OaZEgqRNzTaBVUkX+RPVf/DbHSHu
EBxELHldzR1LNhDULnwsfA+mz6A4QBlZavgfFFxY6wk6U2TQx1EY26SdSNwz/ET+
7DmQJqM8DjTqv5WVi6/bkYl72WmPdfz8VteNnfHOOjWag4SaE06QV73PNpAv39fv
2hoLWvcN+I4RFxyTkkoE0xZ+TI0l2lDP+VJzAVrsgbUnpog0lBWIGp0u/O0AKVTp
EWoL8gq+FXS0mOein7RLUfsOBY3nvSdPYM2wfsWa2MNEsVYXKrV/C2cuhpFcglQZ
m34RWYHh3yLfywnq2W4uLPk4EU163FTNlYv4H1+TUv8CSKuIzGLqOV4tDrMSFBOU
VEcz0cbv1HmgF13al0zRDDtXy8EhwlJsVBNFkUhTUFEicqs8O+MMKbPQjO7dCKVm
XPYS/nlPmoedrIh+ic4niiKnW5L5eLAvg1abb2cJF5jOhvGpfsWW/p5nbCYBAVP0
Bh0tyfmUm+nk5hXSuOPAuvgjEEEDS9g00XsOJuw66Lt8qnW2HP3DIb1gJA3vFgwN
w4jcMgrggJ+6gnNPa+REPMx+wi9n/Q4udO6j6bqo2Ai8hYSVZjEWcD6OnDmG5Tyi
seEL1j+P+ENydI1lU6yJYk/v0fIEHn3fMU/w/IBn6/D+fOuHC0bng/K3ILQbMay/
ERQjK20nBVrBxql4Ci4X+NQseyZRgO4umrX+ezdZ44N2EH5+x+97A0ByIwPD3eF/
59Trp15e8J8Pgbe2VWwJ4o0AB654dtcApaHSq+WvQGblgWl4/9CG7EjNtopdmvwy
bBSJrMwqnOeKPcgymQHcQZiH4/z4Uy7Hjf7uKEgzvUAaDzvMab/3N6t9X+ZY8GpK
L3uLj3HhgC8exE7WlXyIbGQ7ovjxD4gG9uPmLk4dMP7VPDxFVtoPIpcgqxdibZ3z
60yOXICo82P+N3x/+7PSX4DaqL+R2QSBqNTPtV5OodPtSokqko9eJfjkf9uQySkU
teo0qDHyE1qrH7AM2FeJYUtfOZr32QsLUKdqa3wtq5XjI/6o8otMl4sOInevVExl
X5jePfmu4hRvWxdA6kLklruRdvd8NC3dfHAmQgVyQFhs7fF2AICzhussViYhOut0
YT5XckB/EEDVFBjiXAhfNIrhc1DUTPS9kiFoSAb/gD4gYYR/aBmMWmjBUSL4zyvP
4WQGlEc2FXFuIVTQMdYoB3LUzADukdL+GhJovfqgcHNklw+Hwd10N8dGqNlfaGEm
TbWgvp6lS0QPC4uTlc+V3eJDNiT+MRbO2/0VAAdmP6FoFOL7aJUAQ1r7G4har39X
7O5yAGqK/j7fo/SogOiF2vqlLSsWbAg7+RwgvFbTQiP5GjeWmxy+PlsGBp3laPHJ
J2efy6TPK4NIcHlfA35EWDclMTLxhSQB4Hv/fHkKnEjVZuN2KNudR2k=
-----END ENCRYPTED PRIVATE KEY-----";

fn contains_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() || needle.len() > haystack.len() {
        return false;
    }
    haystack.windows(needle.len()).any(|w| w == needle)
}

fn url_encode_rfc3986(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            use std::fmt::Write;
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}

fn assert_zero_secret_variants(surface: &str, bytes: &[u8], secrets: &[&str]) {
    for &secret in secrets {
        let raw = secret.as_bytes();
        let b64 = encode_signature(raw, SignatureEncoding::Base64);
        let b64url = encode_signature(raw, SignatureEncoding::Base64Url);
        let hex_lower = encode_signature(raw, SignatureEncoding::HexLower);
        let hex_upper = encode_signature(raw, SignatureEncoding::HexUpper);
        let url_enc = url_encode_rfc3986(secret);

        for (form, needle) in [
            ("raw", raw),
            ("base64", b64.as_bytes()),
            ("base64url", b64url.as_bytes()),
            ("hex_lower", hex_lower.as_bytes()),
            ("hex_upper", hex_upper.as_bytes()),
            ("url_encoded", url_enc.as_bytes()),
        ] {
            assert!(
                !contains_bytes(bytes, needle),
                "canary secret '{secret}' ({form}) leaked into surface '{surface}'"
            );
        }
    }
}

fn assert_zero_canaries(surface: &str, bytes: &[u8]) {
    assert_zero_secret_variants(surface, bytes, &ALL_CANARIES);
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

struct CapturingVerificationSink {
    attached: Mutex<Vec<(String, String)>>,
}

impl CapturingVerificationSink {
    fn new() -> Self {
        Self {
            attached: Mutex::new(Vec::new()),
        }
    }

    fn take(&self) -> Vec<(String, String)> {
        self.attached.lock().unwrap().clone()
    }
}

impl VerificationHistorySink for CapturingVerificationSink {
    fn attach_verification(
        &self,
        history_id: &str,
        verification_json: &str,
    ) -> Result<bool, String> {
        self.attached
            .lock()
            .unwrap()
            .push((history_id.to_owned(), verification_json.to_owned()));
        Ok(true)
    }
}

fn hmac_spec(key_encoding: HmacKeyEncoding) -> SignatureProfileSpec {
    SignatureProfileSpec {
        algorithm: SignatureAlgorithm::Hmac {
            hash: HashAlgo::Sha256,
            secret_ref: SecretRef::new("sig_hmac_key"),
            key_encoding,
        },
        components: vec![
            SigningComponent::new(ComponentSource::Method),
            SigningComponent::new(ComponentSource::Path),
            SigningComponent::new(ComponentSource::Timestamp),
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
    }
}

#[test]
fn canary_signature_hmac_preview_and_rsa_pem_errors_never_leak() {
    let utc_millis = 1_791_860_400_000_i64;

    // 1. HMAC signing + SignatureService::preview with PlainText and Base64Decoded keys.
    let hmac_b64 = encode_signature(CANARY_SIG_HMAC.as_bytes(), SignatureEncoding::Base64);
    for (label, key_encoding, secret_val) in [
        (
            "hmac-plain",
            HmacKeyEncoding::PlainText,
            CANARY_SIG_HMAC.to_owned(),
        ),
        ("hmac-b64", HmacKeyEncoding::Base64Decoded, hmac_b64.clone()),
    ] {
        let mut req = ApiRequestFile::new(
            format!("req-{label}"),
            format!("Req {label}"),
            "POST",
            "https://api.example.test/v1/sign",
        );
        req.headers = vec![KeyValueRow::new("X-Env-Secret", "{{env_secret}}")];
        req.body = RequestBodySpec::Json {
            raw: r#"{"amount":100,"token":"{{env_secret}}"}"#.to_owned(),
        };

        let mut scope = ApiVarScope::default();
        scope
            .env_secrets
            .insert("env_secret".to_owned(), CANARY_VAR.to_owned());

        let mut secret_values = BTreeMap::new();
        secret_values.insert("sig_hmac_key".to_owned(), secret_val);

        let input = FullSendInput {
            request: req,
            scope,
            auth_resolved: AuthConfig::None,
            signature_resolved: Some(hmac_spec(key_encoding)),
            secret_values,
            confirm_unresolved: false,
            dyn_seed: 99,
        };

        let preview = SignatureService::preview(&input, utc_millis)
            .expect("SignatureService::preview must succeed");
        let preview_debug = format!("{preview:?}");
        assert_zero_canaries(&format!("{label}:preview_debug"), preview_debug.as_bytes());
        assert_zero_canaries(
            &format!("{label}:preview_signing_string"),
            preview.signing_string.as_bytes(),
        );
        assert_zero_canaries(
            &format!("{label}:preview_signature"),
            preview.signature.as_bytes(),
        );
        if let Some(hb) = &preview.hashed_body {
            assert_zero_canaries(&format!("{label}:preview_hashed_body"), hb.as_bytes());
        }
        if let Some(fb) = &preview.final_body {
            assert_zero_canaries(&format!("{label}:preview_final_body"), fb.as_bytes());
        }
    }

    // 2. RSA PKCS#1 v1.5 signing (unencrypted PKCS#8 PEM) via SignatureService::preview.
    let rsa_spec = SignatureProfileSpec {
        algorithm: SignatureAlgorithm::RsaPkcs1v15 {
            hash: RsaHashAlgo::Sha256,
            private_key_ref: SecretRef::new("sig_rsa_key"),
        },
        components: vec![
            SigningComponent::new(ComponentSource::Method),
            SigningComponent::new(ComponentSource::Path),
            SigningComponent::new(ComponentSource::Timestamp),
        ],
        separator: "|".to_owned(),
        trailing_newline: TrailingNewline::None,
        output_encoding: SignatureEncoding::Base64,
        placements: vec![SignaturePlacement::Header {
            name: "X-SIGNATURE".to_owned(),
        }],
        timestamp: TimestampConfig {
            format: TimestampFormat::Iso8601Offset,
            tz_offset_minutes: 420,
        },
        nonce: NonceConfig::default(),
    };
    let rsa_req = ApiRequestFile::new(
        "req-rsa-canary",
        "RSA Canary",
        "POST",
        "https://api.example.test/v1.0/access-token/b2b",
    );
    let rsa_input = FullSendInput {
        request: rsa_req,
        scope: ApiVarScope::default(),
        auth_resolved: AuthConfig::None,
        signature_resolved: Some(rsa_spec),
        secret_values: BTreeMap::from([("sig_rsa_key".to_owned(), TEST_RSA_PKCS8_PEM.to_owned())]),
        confirm_unresolved: false,
        dyn_seed: 101,
    };
    let rsa_preview = SignatureService::preview(&rsa_input, utc_millis)
        .expect("RSA SignatureService::preview must succeed");
    let rsa_preview_debug = format!("{rsa_preview:?}");
    assert_zero_secret_variants(
        "rsa-unencrypted:preview",
        rsa_preview_debug.as_bytes(),
        &[
            CANARY_SIG_RSA_PEM,
            CANARY_SIG_PEM_PASS,
            "BEGIN PRIVATE KEY",
            "MIIEvgIBADANBgkqhkiG9w0BAQEFAASCBKgwggSk",
        ],
    );
    let rsa_prepared = prepare_send_at(&rsa_input, utc_millis).expect("RSA prepare_send_at");
    assert!(rsa_prepared
        .used_secrets
        .iter()
        .any(|s| s == TEST_RSA_PKCS8_PEM));

    // 3. Encrypted PKCS#8 PEM: valid passphrase succeeds; wrong passphrase CANARY_SIG_PEM_PASS_997 never leaks.
    assert!(parse_rsa_private_key_pem(TEST_RSA_PKCS8_ENC_PEM, Some("test-pass-123")).is_ok());

    let wrong_pass_err =
        parse_rsa_private_key_pem(TEST_RSA_PKCS8_ENC_PEM, Some(CANARY_SIG_PEM_PASS))
            .expect_err("wrong passphrase must return KeyParseError::WrongPassphrase");
    assert_eq!(wrong_pass_err, KeyParseError::WrongPassphrase);
    assert_zero_canaries(
        "KeyParseError::WrongPassphrase Display",
        wrong_pass_err.to_string().as_bytes(),
    );
    assert_zero_canaries(
        "KeyParseError::WrongPassphrase Debug",
        format!("{wrong_pass_err:?}").as_bytes(),
    );

    // 4. Invalid PEM & unsupported key type containing CANARY_SIG_RSA_PEM_996 never leak in Display/Debug.
    let bad_pem = format!(
        "-----BEGIN RSA PRIVATE KEY-----\n{CANARY_SIG_RSA_PEM}\n-----END RSA PRIVATE KEY-----"
    );
    let invalid_err = parse_rsa_private_key_pem(&bad_pem, Some(CANARY_SIG_PEM_PASS))
        .expect_err("corrupt PEM must fail");
    assert_eq!(invalid_err, KeyParseError::InvalidPem);
    assert_zero_canaries(
        "KeyParseError::InvalidPem Display",
        invalid_err.to_string().as_bytes(),
    );
    assert_zero_canaries(
        "KeyParseError::InvalidPem Debug",
        format!("{invalid_err:?}").as_bytes(),
    );

    let ec_pem = format!(
        "-----BEGIN EC PRIVATE KEY-----\n{}\n-----END EC PRIVATE KEY-----",
        encode_signature(CANARY_SIG_RSA_PEM.as_bytes(), SignatureEncoding::Base64)
    );
    let unsup_err = parse_rsa_private_key_pem(&ec_pem, None)
        .expect_err("EC key must return UnsupportedKeyType");
    assert_eq!(unsup_err, KeyParseError::UnsupportedKeyType);
    assert_zero_canaries(
        "KeyParseError::UnsupportedKeyType Display",
        unsup_err.to_string().as_bytes(),
    );
    assert_zero_canaries(
        "KeyParseError::UnsupportedKeyType Debug",
        format!("{unsup_err:?}").as_bytes(),
    );
}

#[test]
fn canary_verification_probe_diff_and_history_recorder_never_leak() {
    let utc_millis = 1_791_860_400_000_i64;
    let hmac_b64 = encode_signature(CANARY_SIG_HMAC.as_bytes(), SignatureEncoding::Base64);

    let mut req = ApiRequestFile::new(
        "req-verify-canary",
        "Verify Canary",
        "POST",
        "https://api.example.test/v1/orders",
    );
    req.headers = vec![KeyValueRow::new("X-Env-Secret", "{{env_secret}}")];
    req.body = RequestBodySpec::Json {
        raw: r#"{"orderId":"ord-1","secret":"{{env_secret}}"}"#.to_owned(),
    };

    let mut scope = ApiVarScope::default();
    scope
        .env_secrets
        .insert("env_secret".to_owned(), CANARY_VAR.to_owned());

    // Configure profile with PlainText key + TrailingNewline::None, but provide Base64 string as secret value
    // so Base64Decoded + TrailingNewline::Lf is a Hamming-distance-2 variant in the 1,152-variant matrix.
    let input = FullSendInput {
        request: req,
        scope,
        auth_resolved: AuthConfig::None,
        signature_resolved: Some(hmac_spec(HmacKeyEncoding::PlainText)),
        secret_values: BTreeMap::from([("sig_hmac_key".to_owned(), hmac_b64.clone())]),
        confirm_unresolved: false,
        dyn_seed: 77,
    };

    // Compute a target signature using Base64-decoded CANARY_SIG_HMAC + TrailingNewline::Lf.
    let target_signing_string = format!(
        "POST\n/v1/orders\n{}\n{{\"orderId\":\"ord-1\",\"secret\":\"{CANARY_VAR}\"}}\n",
        utc_millis / 1000
    );
    let target_mac = compute_hmac(
        HashAlgo::Sha256,
        CANARY_SIG_HMAC.as_bytes(),
        target_signing_string.as_bytes(),
    );
    let target_sig = encode_signature(&target_mac, SignatureEncoding::HexLower);

    // 1. verify_request_signature (SignatureOnly + SigningString containing canary).
    let report = verify_request_signature(
        &input,
        &ExpectedVerificationInput::SignatureOnly {
            expected_signature: target_sig.clone(),
        },
        None,
        utc_millis,
    )
    .expect("verify_request_signature must succeed");
    assert_eq!(report.verdict, VerificationVerdict::Mismatch);

    let report_json = serde_json::to_vec(&report).unwrap();
    assert_zero_canaries("VerificationReport JSON", &report_json);

    let mut b64_input = input.clone();
    b64_input.signature_resolved = Some(hmac_spec(HmacKeyEncoding::Base64Decoded));
    let report_with_string = verify_request_signature(
        &b64_input,
        &ExpectedVerificationInput::SigningString {
            expected_signing_string: format!(
                "POST\n/v1/orders\n{CANARY_VAR}\n{CANARY_SIG_HMAC}\n{hmac_b64}"
            ),
            expected_signature: Some(target_sig.clone()),
        },
        None,
        utc_millis,
    )
    .expect("verify_request_signature SigningString must succeed");
    let report_str_json = serde_json::to_vec(&report_with_string).unwrap();
    assert_zero_canaries("VerificationReport(SigningString) JSON", &report_str_json);

    // 2. 1,152-variant run_cancellable_probe.
    let probe = run_cancellable_probe(
        &input,
        &target_sig,
        1200,
        utc_millis,
        CancellationToken::new(),
        &|_| {},
    )
    .expect("run_cancellable_probe must succeed");
    assert!(
        !probe.matches.is_empty(),
        "expected probe to match Base64Decoded + TrailingNewline::Lf variant"
    );
    let probe_json = serde_json::to_vec(&probe).unwrap();
    assert_zero_canaries("ProbeReport JSON", &probe_json);

    // 3. format_verification_diff_text.
    let redactor = SecretRedactor::new(&[
        CANARY_VAR.to_owned(),
        CANARY_SIG_HMAC.to_owned(),
        hmac_b64.clone(),
        CANARY_SIG_RSA_PEM.to_owned(),
        CANARY_SIG_PEM_PASS.to_owned(),
    ]);
    let diff_text = format_verification_diff_text(&report, Some(&probe), &redactor);
    assert_zero_canaries("format_verification_diff_text", diff_text.as_bytes());

    // 4. VerificationHistoryRecorder::scrub_json & record.
    let dirty_json = format!(
        r#"{{"note":"{CANARY_SIG_HMAC}","b64":"{hmac_b64}","pem":"{CANARY_SIG_RSA_PEM}","pass":"{CANARY_SIG_PEM_PASS}"}}"#
    );
    let scrubbed = VerificationHistoryRecorder::scrub_json(&dirty_json, &redactor);
    assert_zero_canaries(
        "VerificationHistoryRecorder::scrub_json",
        scrubbed.as_bytes(),
    );

    let sink = CapturingVerificationSink::new();
    let rec = VerificationHistoryRecord {
        schema_version: VERIFICATION_HISTORY_SCHEMA_VERSION,
        verdict: report.verdict,
        mode: "signatureOnly".to_owned(),
        verified_at: "2026-12-30T00:00:00Z".to_owned(),
        report,
        probe: Some(probe),
    };
    let attached = VerificationHistoryRecorder::record(&sink, "hist-canary-sig", &rec, &redactor)
        .expect("VerificationHistoryRecorder::record must succeed");
    assert!(attached);

    let saved = sink.take();
    assert_eq!(saved.len(), 1);
    assert_zero_canaries("VerificationHistoryRecorder::record", saved[0].1.as_bytes());
}
