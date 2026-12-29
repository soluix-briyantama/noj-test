//! Pure domain signature verification, character/component diffing,
//! 1,152-variant Hamming-distance probing, and evidence-backed diagnostics (`E30`).

pub mod compare;
pub mod diagnostics;
pub mod diff;
pub mod model;
pub mod probing;

pub use compare::{compare_signature_expected_vs_actual, constant_time_eq};
pub use diagnostics::{detect_clock_skew, evaluate_mismatch_checklist};
pub use diff::{align_component_diffs, compute_char_diff, format_visible_whitespace};
pub use model::{
    CharDiff, ChecklistItem, ChecklistItemKind, ClockSkewHint, ComponentDiffRow, DiffSpan,
    DiffSpanKind, ExpectedVerificationInput, VerificationReport, VerificationVerdict,
};
pub use probing::{
    enumerate_variants_by_hamming, run_bounded_probe, variation_matrix_docs, BodyVariant,
    DimensionDelta, EncodingVariant, HeaderCaseVariant, HmacKeyVariant, ProbeInputs, ProbeMatch,
    ProbeReport, ProbeVariant, TimestampVariant, TrailingNewlineVariant, UrlEncodeVariant,
    VariationDimensionDoc, DEFAULT_PROBE_ATTEMPT_LIMIT,
};

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use std::collections::BTreeMap;
    use std::ops::ControlFlow;

    use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
    use base64::Engine as _;

    use super::*;
    use crate::api::secrets::SecretRef;
    use crate::api::signing::{
        ComponentSource, CustomSignatureBuilder, HashAlgo, HmacKeyEncoding, NonceConfig,
        ResolvedComponentValue, RsaHashAlgo, SignatureAlgorithm, SignatureEncoding,
        SignatureProfileSpec, SigningComponent, SigningRequestContext, SigningSecretInput,
        TimestampConfig, TimestampFormat, TrailingNewline,
    };

    fn hmac_test_spec(
        key_encoding: HmacKeyEncoding,
        trailing_newline: TrailingNewline,
        output_encoding: SignatureEncoding,
    ) -> SignatureProfileSpec {
        SignatureProfileSpec {
            algorithm: SignatureAlgorithm::Hmac {
                hash: HashAlgo::Sha256,
                secret_ref: SecretRef::new("test_secret"),
                key_encoding,
            },
            components: vec![
                SigningComponent::new(ComponentSource::Method).with_label("method"),
                SigningComponent::new(ComponentSource::Path).with_label("path"),
                SigningComponent::new(ComponentSource::Timestamp).with_label("timestamp"),
            ],
            separator: "\n".to_owned(),
            trailing_newline,
            output_encoding,
            placements: Vec::new(),
            timestamp: TimestampConfig {
                format: TimestampFormat::UnixSeconds,
                tz_offset_minutes: 0,
            },
            nonce: NonceConfig::default(),
        }
    }

    #[test]
    fn constant_time_eq_checks_exact_bytes_and_length() {
        assert!(constant_time_eq(b"abc123", b"abc123"));
        assert!(!constant_time_eq(b"abc123", b"abc124"));
        assert!(!constant_time_eq(b"abc123", b"abc12"));
        assert!(!constant_time_eq(b"", b"a"));
        assert!(constant_time_eq(b"", b""));
    }

    #[test]
    fn format_visible_whitespace_maps_all_markers() {
        let input = "a b\tc\nd\re\u{00A0}f";
        assert_eq!(format_visible_whitespace(input), "a·b→\tc↵\nd⏎e␣f");
    }

    #[test]
    fn compute_char_diff_handles_equal_edits_unicode_and_large_strings() {
        let eq = compute_char_diff("hello", "hello");
        assert!(eq.equal);
        assert_eq!(eq.spans.len(), 1);
        assert_eq!(eq.spans[0].kind, DiffSpanKind::Equal);

        let diff = compute_char_diff("POST\n/v1/pay\n", "POST\n/v2/pay");
        assert!(!diff.equal);
        assert_eq!(diff.expected_visible, "POST↵\n/v1/pay↵\n");
        assert_eq!(diff.actual_visible, "POST↵\n/v2/pay");
        let reconstructed_exp: String = diff
            .spans
            .iter()
            .filter(|s| s.kind != DiffSpanKind::Added)
            .map(|s| s.text.as_str())
            .collect();
        let reconstructed_act: String = diff
            .spans
            .iter()
            .filter(|s| s.kind != DiffSpanKind::Removed)
            .map(|s| s.text.as_str())
            .collect();
        assert_eq!(reconstructed_exp, "POST\n/v1/pay\n");
        assert_eq!(reconstructed_act, "POST\n/v2/pay");

        // Huge string > 8,192 chars gracefully falls back without hanging
        let huge_a = format!("prefix-{}x-suffix", "a".repeat(9000));
        let huge_b = format!("prefix-{}y-suffix", "b".repeat(9000));
        let huge_diff = compute_char_diff(&huge_a, &huge_b);
        assert!(!huge_diff.equal);
        assert!(huge_diff
            .spans
            .iter()
            .any(|s| s.kind == DiffSpanKind::Removed));
        assert!(huge_diff
            .spans
            .iter()
            .any(|s| s.kind == DiffSpanKind::Added));
    }

    #[test]
    fn align_component_diffs_marks_only_first_diverging_row() {
        let expected = vec![
            ("method".to_owned(), "POST".to_owned()),
            ("path".to_owned(), "/v1/a".to_owned()),
            ("ts".to_owned(), "1700000000".to_owned()),
        ];
        let actual = vec![
            ResolvedComponentValue {
                index: 0,
                label: Some("method".to_owned()),
                raw_value: "POST".to_owned(),
                transformed_value: "POST".to_owned(),
            },
            ResolvedComponentValue {
                index: 1,
                label: Some("path".to_owned()),
                raw_value: "/v1/b".to_owned(),
                transformed_value: "/v1/b".to_owned(),
            },
            ResolvedComponentValue {
                index: 2,
                label: Some("ts".to_owned()),
                raw_value: "1700000060".to_owned(),
                transformed_value: "1700000060".to_owned(),
            },
        ];

        let rows = align_component_diffs(&expected, &actual);
        assert_eq!(rows.len(), 3);
        assert!(rows[0].equal && !rows[0].first_diverging);
        assert!(!rows[1].equal && rows[1].first_diverging);
        assert!(!rows[2].equal && !rows[2].first_diverging);
    }

    #[test]
    fn compare_supports_all_three_expected_input_modes() {
        let comps = vec![
            ResolvedComponentValue {
                index: 0,
                label: Some("method".to_owned()),
                raw_value: "POST".to_owned(),
                transformed_value: "POST".to_owned(),
            },
            ResolvedComponentValue {
                index: 1,
                label: Some("ts".to_owned()),
                raw_value: "1700000060".to_owned(),
                transformed_value: "1700000060".to_owned(),
            },
        ];

        // 1. SignatureOnly match & mismatch
        let r1 = compare_signature_expected_vs_actual(
            &ExpectedVerificationInput::SignatureOnly {
                expected_signature: "deadbeef".to_owned(),
            },
            "deadbeef",
            "POST\n1700000060",
            &comps,
            None,
            None,
        );
        assert_eq!(r1.verdict, VerificationVerdict::Match);
        assert_eq!(r1.mode, "signatureOnly");
        assert!(r1.checklist.is_empty());

        let r1_case = compare_signature_expected_vs_actual(
            &ExpectedVerificationInput::SignatureOnly {
                expected_signature: "DEADBEEF".to_owned(),
            },
            "deadbeef",
            "POST\n1700000060",
            &comps,
            None,
            None,
        );
        assert_eq!(r1_case.verdict, VerificationVerdict::Mismatch);
        assert!(r1_case
            .checklist
            .iter()
            .any(|c| c.kind == ChecklistItemKind::OutputEncodingMismatch));

        // 2. SigningString mismatch with trailing newline
        let r2 = compare_signature_expected_vs_actual(
            &ExpectedVerificationInput::SigningString {
                expected_signing_string: "POST\n1700000060\n".to_owned(),
                expected_signature: None,
            },
            "deadbeef",
            "POST\n1700000060",
            &comps,
            None,
            None,
        );
        assert_eq!(r2.verdict, VerificationVerdict::Mismatch);
        assert_eq!(r2.mode, "signingString");
        assert!(r2
            .checklist
            .iter()
            .any(|c| c.kind == ChecklistItemKind::TrailingWhitespaceOrNewline));

        // 3. Components mode with clock skew detection
        let r3 = compare_signature_expected_vs_actual(
            &ExpectedVerificationInput::Components {
                expected_components: vec![
                    ("method".to_owned(), "POST".to_owned()),
                    ("ts".to_owned(), "1700000000".to_owned()),
                ],
                expected_signature: None,
            },
            "deadbeef",
            "POST\n1700000060",
            &comps,
            None,
            None,
        );
        assert_eq!(r3.verdict, VerificationVerdict::Mismatch);
        assert_eq!(r3.mode, "components");
        assert_eq!(r3.clock_skew.as_ref().unwrap().delta_seconds, 60);
        assert!(r3
            .checklist
            .iter()
            .any(|c| c.kind == ChecklistItemKind::ClockSkewDetected));
    }

    #[test]
    fn enumerate_variants_counts_1152_hmac_and_576_rsa_sorted_by_hamming() {
        let hmac_spec = hmac_test_spec(
            HmacKeyEncoding::PlainText,
            TrailingNewline::None,
            SignatureEncoding::HexLower,
        );
        let baseline = ProbeVariant::from_spec(&hmac_spec);

        let hmac_variants = enumerate_variants_by_hamming(&baseline, true);
        assert_eq!(hmac_variants.len(), 1_152);
        assert_eq!(hmac_variants[0].0, 0);
        assert_eq!(hmac_variants[0].1, baseline);
        for pair in hmac_variants.windows(2) {
            assert!(
                pair[0].0 <= pair[1].0,
                "variants must be sorted by non-decreasing Hamming distance"
            );
        }

        let rsa_variants = enumerate_variants_by_hamming(&baseline, false);
        assert_eq!(rsa_variants.len(), 576);
        assert_eq!(rsa_variants[0].0, 0);
        for pair in rsa_variants.windows(2) {
            assert!(pair[0].0 <= pair[1].0);
        }

        let docs = variation_matrix_docs();
        assert_eq!(docs.len(), 7);
        let product: usize = docs.iter().map(|d| d.count).product();
        assert_eq!(product, 1_152);
    }

    #[test]
    fn golden_probe_finds_base64_hmac_key_and_lf_at_hamming_distance_2_with_zero_secrets() {
        let raw_key_bytes = b"super-secret-canary-key-995";
        let b64_secret = BASE64_STANDARD.encode(raw_key_bytes);

        // Actual server expects Base64Decoded key + TrailingNewline::Lf
        let server_spec = hmac_test_spec(
            HmacKeyEncoding::Base64Decoded,
            TrailingNewline::Lf,
            SignatureEncoding::HexLower,
        );
        let utc_millis: i64 = 1_760_350_800_000; // 2025-10-13T10:20:00Z
        let ts_str = (utc_millis / 1000).to_string();
        let headers: Vec<(String, String)> = Vec::new();
        let vars = BTreeMap::new();
        let extracted = BTreeMap::new();

        let server_ctx = SigningRequestContext {
            method: "POST",
            path: "/v1/orders",
            query: "",
            headers: &headers,
            body: r#"{"amount":100}"#,
            timestamp: &ts_str,
            nonce: "nonce-1",
            variables: &vars,
            extracted_fields: &extracted,
        };
        let expected_sig = CustomSignatureBuilder::build(
            &server_spec,
            &server_ctx,
            SigningSecretInput::HmacSecret(b64_secret.as_bytes()),
        )
        .unwrap()
        .encoded_signature;

        // Baseline user profile has PlainText key + TrailingNewline::None
        let baseline_spec = hmac_test_spec(
            HmacKeyEncoding::PlainText,
            TrailingNewline::None,
            SignatureEncoding::HexLower,
        );
        let inputs = ProbeInputs {
            spec: &baseline_spec,
            method: "POST",
            path: "/v1/orders",
            query: "",
            headers: &headers,
            body: r#"{"amount":100}"#,
            utc_millis,
            nonce: "nonce-1",
            variables: &vars,
            extracted: &extracted,
            secret: SigningSecretInput::HmacSecret(b64_secret.as_bytes()),
            expected_signature: &expected_sig,
        };

        let report = run_bounded_probe(&inputs, DEFAULT_PROBE_ATTEMPT_LIMIT, &mut |_, _| {
            ControlFlow::Continue(())
        });

        assert_eq!(report.total_applicable, 1_152);
        assert_eq!(report.attempted, 1_152);
        assert!(!report.limit_reached);
        assert!(!report.cancelled);

        let hit = report
            .matches
            .iter()
            .find(|m| m.distance == 2)
            .expect("expected match at Hamming distance 2");
        assert_eq!(hit.differing_dimensions.len(), 2);
        assert!(hit
            .differing_dimensions
            .iter()
            .any(|d| d.dimension == "TrailingNewline" && d.matched == "Lf"));
        assert!(hit
            .differing_dimensions
            .iter()
            .any(|d| d.dimension == "HmacKeyEncoding" && d.matched == "Base64Decoded"));

        // Zero secret bytes in serialized ProbeReport
        let serialized = serde_json::to_string(&report).unwrap();
        assert!(!serialized.contains(&b64_secret));
        assert!(!serialized.contains("super-secret-canary-key-995"));

        // Evidence-backed checklist from probe report
        let base_report = compare_signature_expected_vs_actual(
            &ExpectedVerificationInput::SignatureOnly {
                expected_signature: expected_sig,
            },
            "0000",
            "POST\n/v1/orders\n1760350800",
            &[],
            None,
            None,
        );
        let checklist = evaluate_mismatch_checklist(&base_report, Some(&report));
        assert!(checklist
            .iter()
            .any(|c| c.kind == ChecklistItemKind::TrailingWhitespaceOrNewline));
        assert!(checklist
            .iter()
            .any(|c| c.kind == ChecklistItemKind::HmacKeyBase64Mismatch));
    }

    #[test]
    fn probe_respects_attempt_limit_and_early_cancellation() {
        let rsa_spec = SignatureProfileSpec {
            algorithm: SignatureAlgorithm::RsaPkcs1v15 {
                hash: RsaHashAlgo::Sha256,
                private_key_ref: SecretRef::new("rsa_key"),
            },
            components: vec![SigningComponent::new(ComponentSource::Method)],
            separator: "\n".to_owned(),
            trailing_newline: TrailingNewline::None,
            output_encoding: SignatureEncoding::Base64,
            placements: Vec::new(),
            timestamp: TimestampConfig::default(),
            nonce: NonceConfig::default(),
        };
        let headers: Vec<(String, String)> = Vec::new();
        let vars = BTreeMap::new();
        let extracted = BTreeMap::new();
        let inputs = ProbeInputs {
            spec: &rsa_spec,
            method: "GET",
            path: "/ping",
            query: "",
            headers: &headers,
            body: "",
            utc_millis: 1_760_350_800_000,
            nonce: "",
            variables: &vars,
            extracted: &extracted,
            secret: SigningSecretInput::None,
            expected_signature: "impossible",
        };

        let limited = run_bounded_probe(&inputs, 25, &mut |_, _| ControlFlow::Continue(()));
        assert_eq!(limited.total_applicable, 576);
        assert_eq!(limited.attempted, 25);
        assert!(limited.limit_reached);
        assert!(!limited.cancelled);

        let cancelled = run_bounded_probe(&inputs, 500, &mut |attempted, _| {
            if attempted >= 10 {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            }
        });
        assert_eq!(cancelled.attempted, 10);
        assert!(cancelled.cancelled);
        assert!(!cancelled.limit_reached);
    }

    #[test]
    fn detect_clock_skew_parses_unix_s_unix_ms_and_iso8601_offsets() {
        // Unix seconds
        let s = detect_clock_skew("1700000000", "1700000120").unwrap();
        assert_eq!(s.delta_seconds, 120);

        // Unix millis vs Unix seconds
        let ms = detect_clock_skew("1700000000000", "1699999950").unwrap();
        assert_eq!(ms.delta_seconds, -50);

        // ISO-8601 +07:00 vs Z (same instant -> None)
        assert!(detect_clock_skew("2026-10-13T17:00:00+07:00", "2026-10-13T10:00:00Z").is_none());

        // ISO-8601 +07:00 vs Z (90s skew)
        let iso = detect_clock_skew("2026-10-13T17:00:00+07:00", "2026-10-13T10:01:30Z").unwrap();
        assert_eq!(iso.delta_seconds, 90);

        // Unparseable returns None
        assert!(detect_clock_skew("not-a-timestamp", "1700000000").is_none());
    }

    #[test]
    fn evaluate_mismatch_checklist_emits_zero_speculative_items_without_evidence() {
        let report = compare_signature_expected_vs_actual(
            &ExpectedVerificationInput::SignatureOnly {
                expected_signature: "aaaa1111".to_owned(),
            },
            "bbbb2222",
            "POST\n/v1/test",
            &[],
            None,
            None,
        );
        assert_eq!(report.verdict, VerificationVerdict::Mismatch);
        assert!(
            report.checklist.is_empty(),
            "unrelated mismatch must not emit speculative checklist items"
        );
    }
}
