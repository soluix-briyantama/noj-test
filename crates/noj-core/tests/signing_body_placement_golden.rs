//! Golden tests for lossless JSON `BodyJsonField` signature placement (`#844`, `AR6.18`).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;

use noj_core::api::json_cst::CstPathSegment;
use noj_core::api::secrets::SecretRef;
use noj_core::api::signing::{
    apply_placements, prepare_body_for_signing, ComponentSource, CustomSignatureBuilder, HashAlgo,
    HmacKeyEncoding, NonceConfig, PlacementTarget, SignatureAlgorithm, SignatureEncoding,
    SignaturePlacement, SignatureProfileSpec, SigningComponent, SigningRequestContext,
    SigningSecretInput, TimestampConfig, TrailingNewline, TransformStep,
};

#[test]
fn body_json_field_omits_existing_signature_before_hashing_and_splices_losslessly() {
    let original_body =
        "{\r\n  \"id\": 9007199254740993,\r\n  \"price\": 1.00,\r\n  \"signature\": \"stale-sig\"\r\n}\r\n";

    let placements = vec![
        SignaturePlacement::Header {
            name: "X-Signature".to_owned(),
        },
        SignaturePlacement::QueryParam {
            name: "sig".to_owned(),
        },
        SignaturePlacement::BodyJsonField {
            path: vec![CstPathSegment::ObjectEntry {
                index: 2,
                key: "signature".to_owned(),
            }],
        },
    ];

    let spec = SignatureProfileSpec {
        algorithm: SignatureAlgorithm::Hmac {
            hash: HashAlgo::Sha256,
            secret_ref: SecretRef::new("body_hmac_secret"),
            key_encoding: HmacKeyEncoding::PlainText,
        },
        components: vec![
            SigningComponent::new(ComponentSource::Method),
            SigningComponent::new(ComponentSource::BodyRaw).with_transforms(vec![
                TransformStep::JsonMinify,
                TransformStep::Hash {
                    algo: HashAlgo::Sha256,
                },
                TransformStep::HexEncode { uppercase: false },
            ]),
        ],
        separator: ":".to_owned(),
        trailing_newline: TrailingNewline::None,
        output_encoding: SignatureEncoding::HexLower,
        placements: placements.clone(),
        timestamp: TimestampConfig::default(),
        nonce: NonceConfig::default(),
    };

    // 1. Prepare body for signing: existing "signature" field is omitted before hashing.
    let body_for_signing = prepare_body_for_signing(original_body, &placements).unwrap();
    assert!(!body_for_signing.contains("stale-sig"));
    assert!(body_for_signing.contains("9007199254740993"));
    assert!(body_for_signing.contains("1.00"));

    let empty_map = BTreeMap::new();
    let ctx = SigningRequestContext {
        method: "POST",
        path: "/v1/orders",
        query: "",
        headers: &[],
        body: &body_for_signing,
        timestamp: "1791860400",
        nonce: "nonce-1",
        variables: &empty_map,
        extracted_fields: &empty_map,
    };

    let computed =
        CustomSignatureBuilder::build(&spec, &ctx, SigningSecretInput::HmacSecret(b"top-secret"))
            .unwrap();

    // Verify that hashing a body without "signature" at all produces the exact same signature.
    let body_without_sig = "{\r\n  \"id\": 9007199254740993,\r\n  \"price\": 1.00\r\n}\r\n";
    let body_for_signing_2 = prepare_body_for_signing(body_without_sig, &placements).unwrap();
    let ctx2 = SigningRequestContext {
        body: &body_for_signing_2,
        ..ctx
    };
    let computed_2 =
        CustomSignatureBuilder::build(&spec, &ctx2, SigningSecretInput::HmacSecret(b"top-secret"))
            .unwrap();
    assert_eq!(computed.encoded_signature, computed_2.encoded_signature);

    // 2. Apply all placements simultaneously onto the original body (replacing "stale-sig").
    let mut target = PlacementTarget {
        headers: vec![("Content-Type".to_owned(), "application/json".to_owned())],
        query_params: vec![],
        body: Some(original_body.to_owned()),
    };
    apply_placements(&mut target, &placements, &computed.encoded_signature).unwrap();

    let expected_body = format!(
        "{{\r\n  \"id\": 9007199254740993,\r\n  \"price\": 1.00,\r\n  \"signature\": \"{}\"\r\n}}\r\n",
        computed.encoded_signature
    );
    assert_eq!(target.body.as_deref(), Some(expected_body.as_str()));
    assert!(target
        .headers
        .iter()
        .any(|(k, v)| k == "X-Signature" && v == &computed.encoded_signature));
    assert!(target
        .query_params
        .iter()
        .any(|(k, v)| k == "sig" && v == &computed.encoded_signature));

    // 3. Also prove insertion when "signature" field was initially absent preserves 9007199254740993, 1.00, CRLF.
    let mut target_insert = PlacementTarget {
        headers: vec![],
        query_params: vec![],
        body: Some(body_without_sig.to_owned()),
    };
    apply_placements(&mut target_insert, &placements, &computed.encoded_signature).unwrap();
    let inserted = target_insert.body.unwrap();
    assert!(inserted.contains("9007199254740993"));
    assert!(inserted.contains("1.00"));
    assert!(inserted.contains("\r\n"));
    assert!(inserted.contains(&format!(
        "\"signature\": \"{}\"",
        computed.encoded_signature
    )));
}
