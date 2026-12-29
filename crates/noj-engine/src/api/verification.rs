//! Signature verification, cancellable 1,152-variant probing, redacted plain-text diff export,
//! and redacted verification history recording (`E30`, `#889`, `#901`, `#909`, `#913`).

use std::collections::BTreeMap;
use std::ops::ControlFlow;

use noj_core::api::secrets::{SecretRedactor, SecretRef, SecretScanner};
use noj_core::api::signing::{
    format_timestamp, generate_nonce, parse_rsa_private_key_pem, prepare_body_for_signing,
    ComponentSource, NonceFormat, SignatureAlgorithm, SignaturePlacement, SignatureProfileSpec,
    SigningComponent, SigningError, SigningSecretInput, TransformError,
};
use noj_core::api::vars::{substitute_template, MemoizedDynamicCtx};
use noj_core::api::verification::{
    compare_signature_expected_vs_actual, enumerate_variants_by_hamming, run_bounded_probe,
    CharDiff, ClockSkewHint, ComponentDiffRow, ExpectedVerificationInput, ProbeInputs, ProbeReport,
    ProbeVariant, VerificationReport, VerificationVerdict,
};
use noj_core::secrets::SECRET_MASK;
use tokio_util::sync::CancellationToken;

use crate::api::pipeline::{prepare_send_internal, FullSendInput, PipelinePrepareError};

/// Schema version for persisted `api_history.verification_json` payloads (`#913`).
pub const VERIFICATION_HISTORY_SCHEMA_VERSION: u32 = 1;

/// Progress snapshot emitted while running a cancellable variant probe (`#901`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProbeProgressEvent {
    pub attempted: usize,
    pub total: usize,
}

/// Redacted verification summary persisted in `api_history.verification_json` (`#913`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerificationHistoryRecord {
    pub schema_version: u32,
    pub verdict: VerificationVerdict,
    pub mode: String,
    pub verified_at: String,
    pub report: VerificationReport,
    pub probe: Option<ProbeReport>,
}

impl VerificationHistoryRecord {
    /// Serializes this record as camelCase JSON suitable for `api_history.verification_json`.
    pub fn to_json_string(&self) -> Result<String, String> {
        let val = serde_json::json!({
            "schemaVersion": self.schema_version,
            "verdict": self.verdict,
            "mode": self.mode,
            "verifiedAt": self.verified_at,
            "report": self.report,
            "probe": self.probe,
        });
        serde_json::to_string(&val)
            .map_err(|e| format!("failed to serialize verification record: {e}"))
    }
}

/// Persistence sink port for attaching redacted verification JSON to an API history row.
pub trait VerificationHistorySink {
    fn attach_verification(
        &self,
        history_id: &str,
        verification_json: &str,
    ) -> Result<bool, String>;
}

/// Sole production recorder that scrubs secrets before attaching verification JSON to history (`#913`).
#[derive(Debug, Default, Clone, Copy)]
pub struct VerificationHistoryRecorder;

impl VerificationHistoryRecorder {
    /// Redacts known secrets and scanner-detected secret patterns from a serialized JSON string.
    pub fn scrub_json(raw_json: &str, redactor: &SecretRedactor) -> String {
        scrub_text(raw_json, redactor)
    }

    /// Serializes and redacts a `VerificationHistoryRecord`.
    pub fn serialize_redacted(
        record: &VerificationHistoryRecord,
        redactor: &SecretRedactor,
    ) -> Result<String, String> {
        let raw = record.to_json_string()?;
        Ok(Self::scrub_json(&raw, redactor))
    }

    /// Serializes, redacts, and persists `record` to `sink` for `history_id`.
    pub fn record(
        sink: &dyn VerificationHistorySink,
        history_id: &str,
        record: &VerificationHistoryRecord,
        redactor: &SecretRedactor,
    ) -> Result<bool, String> {
        let redacted = Self::serialize_redacted(record, redactor)?;
        sink.attach_verification(history_id, &redacted)
    }
}

fn scrub_text(input: &str, redactor: &SecretRedactor) -> String {
    let after_redactor = redactor.redact(input).text;
    let findings = SecretScanner.scan_text(&after_redactor);
    if findings.is_empty() {
        return after_redactor;
    }

    let mut out = String::with_capacity(after_redactor.len());
    let mut cursor = 0usize;
    for f in findings {
        if f.byte_range.start < cursor || f.byte_range.end > after_redactor.len() {
            continue;
        }
        out.push_str(&after_redactor[cursor..f.byte_range.start]);
        out.push_str(SECRET_MASK);
        cursor = f.byte_range.end;
    }
    out.push_str(&after_redactor[cursor..]);
    out
}

fn redact_char_diff(diff: &mut CharDiff, redactor: &SecretRedactor) {
    for span in &mut diff.spans {
        span.text = redactor.redact(&span.text).text;
    }
    diff.expected_visible = redactor.redact(&diff.expected_visible).text;
    diff.actual_visible = redactor.redact(&diff.actual_visible).text;
}

fn redact_component_row(row: &mut ComponentDiffRow, redactor: &SecretRedactor) {
    row.label = redactor.redact(&row.label).text;
    if let Some(exp) = &mut row.expected {
        *exp = redactor.redact(exp).text;
    }
    if let Some(act) = &mut row.actual {
        *act = redactor.redact(act).text;
    }
    if let Some(diff) = &mut row.diff {
        redact_char_diff(diff, redactor);
    }
}

fn redact_clock_skew(skew: &mut ClockSkewHint, redactor: &SecretRedactor) {
    skew.expected_raw = redactor.redact(&skew.expected_raw).text;
    skew.actual_raw = redactor.redact(&skew.actual_raw).text;
}

fn redact_report(report: &mut VerificationReport, redactor: &SecretRedactor) {
    report.computed_signature = redactor.redact(&report.computed_signature).text;
    if let Some(exp) = &mut report.expected_signature {
        *exp = redactor.redact(exp).text;
    }
    report.computed_signing_string = redactor.redact(&report.computed_signing_string).text;
    if let Some(exp) = &mut report.expected_signing_string {
        *exp = redactor.redact(exp).text;
    }
    if let Some(diff) = &mut report.string_diff {
        redact_char_diff(diff, redactor);
    }
    if let Some(diff) = &mut report.signature_diff {
        redact_char_diff(diff, redactor);
    }
    for row in &mut report.component_diffs {
        redact_component_row(row, redactor);
    }
    if let Some(skew) = &mut report.clock_skew {
        redact_clock_skew(skew, redactor);
    }
    for item in &mut report.checklist {
        item.title = redactor.redact(&item.title).text;
        item.evidence = redactor.redact(&item.evidence).text;
    }
}

/// Runs Stage 1–2.5 via `prepare_send_internal`, compares computed vs expected signature outputs,
/// and redacts all used secrets across every string field in the resulting `VerificationReport` (`#889`).
pub fn verify_request_signature(
    input: &FullSendInput,
    expected: &ExpectedVerificationInput,
    expected_timestamp_hint: Option<&str>,
    utc_millis: i64,
) -> Result<VerificationReport, PipelinePrepareError> {
    let internal = prepare_send_internal(input, utc_millis)?;
    let redactor = SecretRedactor::new(&internal.prepared.used_secrets);

    let details = internal.signature_details.ok_or_else(|| {
        PipelinePrepareError::Signing(SigningError::TransformFailed(TransformError::InvalidJson(
            "no signature profile configured".to_owned(),
        )))
    })?;

    let actual_ts_hint = input
        .signature_resolved
        .as_ref()
        .map(|spec| format_timestamp(utc_millis, &spec.timestamp));

    let mut report = compare_signature_expected_vs_actual(
        expected,
        &details.signature,
        &details.signing_string,
        &details.components,
        expected_timestamp_hint,
        actual_ts_hint.as_deref(),
    );
    redact_report(&mut report, &redactor);
    Ok(report)
}

fn extract_url_path_and_query(url: &str) -> (&str, &str) {
    let after_scheme = url.find("://").map(|i| &url[i + 3..]).unwrap_or(url);
    let path_and_query = match after_scheme.find('/') {
        Some(idx) => &after_scheme[idx..],
        None => "/",
    };
    let without_frag = path_and_query
        .split_once('#')
        .map_or(path_and_query, |(before, _)| before);
    match without_frag.split_once('?') {
        Some((path, query)) => (path, query),
        None => (without_frag, ""),
    }
}

fn resolve_secret_value(
    secret_ref: &SecretRef,
    input: &FullSendInput,
    dyn_ctx: &mut MemoizedDynamicCtx,
) -> Option<String> {
    if let Some(v) = input.secret_values.get(&secret_ref.name) {
        return Some(substitute_template(v, &input.scope, dyn_ctx).rendered);
    }
    if let Some(resolved) = input.scope.resolve(&secret_ref.name, dyn_ctx) {
        return Some(resolved.value);
    }
    None
}

/// Resolves request/signing inputs via Stage 1–2 and runs a bounded, cancellable 1,152-variant
/// Hamming-distance probe without mutating request state (`#901`).
/// Emits `on_progress` every 32 attempts and on the final attempt; halts immediately on cancellation.
pub fn run_cancellable_probe(
    input: &FullSendInput,
    expected_signature: &str,
    limit: usize,
    utc_millis: i64,
    cancel: CancellationToken,
    on_progress: &dyn Fn(ProbeProgressEvent),
) -> Result<ProbeReport, PipelinePrepareError> {
    let spec = input.signature_resolved.as_ref().ok_or_else(|| {
        PipelinePrepareError::Signing(SigningError::TransformFailed(TransformError::InvalidJson(
            "no signature profile configured".to_owned(),
        )))
    })?;

    // Resolve Stage 1 (variables) + Stage 2 (auth) without applying baseline signature placements.
    let mut base_input = input.clone();
    base_input.signature_resolved = None;
    let base_internal = prepare_send_internal(&base_input, utc_millis)?;

    let mut dyn_ctx = MemoizedDynamicCtx::new(utc_millis, input.dyn_seed);
    let mut sig_variables: BTreeMap<String, String> = BTreeMap::new();
    let mut sig_extracted: BTreeMap<String, String> = BTreeMap::new();

    let mut resolved_components = Vec::with_capacity(spec.components.len());
    for comp in &spec.components {
        let resolved_source = match &comp.source {
            ComponentSource::Header {
                name,
                case_insensitive,
            } => ComponentSource::Header {
                name: substitute_template(name, &input.scope, &mut dyn_ctx).rendered,
                case_insensitive: *case_insensitive,
            },
            ComponentSource::Literal { value } => ComponentSource::Literal {
                value: substitute_template(value, &input.scope, &mut dyn_ctx).rendered,
            },
            ComponentSource::Variable { name } => {
                let var_name = substitute_template(name, &input.scope, &mut dyn_ctx).rendered;
                if let Some(resolved) = input.scope.resolve(&var_name, &mut dyn_ctx) {
                    sig_variables.insert(var_name.clone(), resolved.value);
                } else if let Some(sec_val) = input.secret_values.get(&var_name) {
                    let rendered =
                        substitute_template(sec_val, &input.scope, &mut dyn_ctx).rendered;
                    sig_variables.insert(var_name.clone(), rendered);
                }
                ComponentSource::Variable { name: var_name }
            }
            ComponentSource::ExtractedField { name } => {
                let field_name = substitute_template(name, &input.scope, &mut dyn_ctx).rendered;
                if let Some(resolved) = input.scope.resolve(&field_name, &mut dyn_ctx) {
                    sig_extracted.insert(field_name.clone(), resolved.value);
                }
                ComponentSource::ExtractedField { name: field_name }
            }
            other => other.clone(),
        };
        resolved_components.push(SigningComponent {
            label: comp.label.clone(),
            source: resolved_source,
            transforms: comp.transforms.clone(),
        });
    }

    let resolved_spec = SignatureProfileSpec {
        algorithm: spec.algorithm.clone(),
        components: resolved_components,
        separator: spec.separator.clone(),
        trailing_newline: spec.trailing_newline,
        output_encoding: spec.output_encoding,
        placements: spec.placements.clone(),
        timestamp: spec.timestamp,
        nonce: spec.nonce.clone(),
    };

    let include_hmac_key_variants = matches!(
        resolved_spec.algorithm,
        SignatureAlgorithm::Hmac { .. }
            | SignatureAlgorithm::Custom {
                secret_ref: Some(_),
                ..
            }
    );
    let total_applicable = enumerate_variants_by_hamming(
        &ProbeVariant::from_spec(&resolved_spec),
        include_hmac_key_variants,
    )
    .len();

    if cancel.is_cancelled() {
        return Ok(ProbeReport {
            attempted: 0,
            total_applicable,
            limit,
            limit_reached: false,
            cancelled: true,
            matches: Vec::new(),
        });
    }

    let nonce = match &resolved_spec.nonce.format {
        NonceFormat::UuidV4 | NonceFormat::Hex { byte_len: 16 } => dyn_ctx
            .resolve("$nonce")
            .unwrap_or_else(|| generate_nonce(utc_millis, input.dyn_seed, &resolved_spec.nonce)),
        _ => generate_nonce(utc_millis, input.dyn_seed, &resolved_spec.nonce),
    };

    let engine_req = &base_internal.prepared.engine_request;
    let has_body_placement = resolved_spec
        .placements
        .iter()
        .any(|p| matches!(p, SignaturePlacement::BodyJsonField { .. }));
    let signing_body = if has_body_placement {
        let body_utf8 = std::str::from_utf8(&engine_req.body).map_err(|_| {
            SigningError::BodyPlacementInvalidJson("request body is not valid UTF-8".to_owned())
        })?;
        prepare_body_for_signing(body_utf8, &resolved_spec.placements)?
    } else {
        String::from_utf8_lossy(&engine_req.body).into_owned()
    };

    let (url_path, url_query) = extract_url_path_and_query(&engine_req.url);

    let mut hmac_secret_buf: Option<String> = None;
    let mut rsa_key_buf = None;

    match &resolved_spec.algorithm {
        SignatureAlgorithm::Hmac { secret_ref, .. } => {
            let raw = resolve_secret_value(secret_ref, input, &mut dyn_ctx)
                .ok_or_else(|| SigningError::MissingSigningSecret(secret_ref.name.clone()))?;
            hmac_secret_buf = Some(raw);
        }
        SignatureAlgorithm::RsaPkcs1v15 {
            private_key_ref, ..
        } => {
            let pem = resolve_secret_value(private_key_ref, input, &mut dyn_ctx)
                .ok_or_else(|| SigningError::MissingSigningSecret(private_key_ref.name.clone()))?;
            let pass_colon = SecretRef::new(format!("{}:passphrase", private_key_ref.name));
            let pass_under = SecretRef::new(format!("{}_passphrase", private_key_ref.name));
            let passphrase = resolve_secret_value(&pass_colon, input, &mut dyn_ctx)
                .or_else(|| resolve_secret_value(&pass_under, input, &mut dyn_ctx));
            let parsed = parse_rsa_private_key_pem(&pem, passphrase.as_deref())
                .map_err(SigningError::from)?;
            rsa_key_buf = Some(parsed);
        }
        SignatureAlgorithm::Custom {
            hash: Some(_),
            secret_ref: Some(secret_ref),
            ..
        } => {
            let raw = resolve_secret_value(secret_ref, input, &mut dyn_ctx)
                .ok_or_else(|| SigningError::MissingSigningSecret(secret_ref.name.clone()))?;
            hmac_secret_buf = Some(raw);
        }
        SignatureAlgorithm::Custom { .. } => {}
    }

    let secret_input = if let Some(raw) = hmac_secret_buf.as_deref() {
        SigningSecretInput::HmacSecret(raw.as_bytes())
    } else if let Some(key) = rsa_key_buf.as_ref() {
        SigningSecretInput::RsaPrivateKey(key)
    } else {
        SigningSecretInput::None
    };

    let probe_inputs = ProbeInputs {
        spec: &resolved_spec,
        method: &engine_req.method,
        path: url_path,
        query: url_query,
        headers: &engine_req.headers,
        body: &signing_body,
        utc_millis,
        nonce: &nonce,
        variables: &sig_variables,
        extracted: &sig_extracted,
        secret: secret_input,
        expected_signature,
    };

    let report = run_bounded_probe(&probe_inputs, limit, &mut |attempted, total| {
        if cancel.is_cancelled() {
            on_progress(ProbeProgressEvent { attempted, total });
            return ControlFlow::Break(());
        }
        if attempted % 32 == 0 || attempted == total || attempted == limit {
            on_progress(ProbeProgressEvent { attempted, total });
        }
        ControlFlow::Continue(())
    });

    Ok(report)
}

/// Formats a bug-report-ready plain-text diff summary guaranteed free of raw/encoded secrets (`AR7.12`, `#909`).
pub fn format_verification_diff_text(
    report: &VerificationReport,
    probe: Option<&ProbeReport>,
    redactor: &SecretRedactor,
) -> String {
    let mut lines: Vec<String> = Vec::new();
    let verdict_label = match report.verdict {
        VerificationVerdict::Match => "MATCH",
        VerificationVerdict::Mismatch => "MISMATCH",
    };

    lines.push(format!("Signature Verification: {verdict_label}"));
    lines.push(format!("Mode: {}", report.mode));
    lines.push(format!("Computed Signature: {}", report.computed_signature));
    if let Some(exp) = &report.expected_signature {
        lines.push(format!("Expected Signature: {exp}"));
    }

    lines.push(String::new());
    lines.push("Signing String:".to_owned());
    lines.push(format!("  Actual:   {}", report.computed_signing_string));
    if let Some(exp) = &report.expected_signing_string {
        lines.push(format!("  Expected: {exp}"));
    }
    if let Some(diff) = &report.string_diff {
        lines.push(format!("  Actual (visible):   {}", diff.actual_visible));
        lines.push(format!("  Expected (visible): {}", diff.expected_visible));
    }

    let diverging: Vec<&ComponentDiffRow> =
        report.component_diffs.iter().filter(|r| !r.equal).collect();
    if !diverging.is_empty() {
        lines.push(String::new());
        lines.push("Diverging Components:".to_owned());
        for row in diverging {
            let marker = if row.first_diverging {
                " [first diverging]"
            } else {
                ""
            };
            let exp = row.expected.as_deref().unwrap_or("<missing>");
            let act = row.actual.as_deref().unwrap_or("<missing>");
            lines.push(format!(
                "  #{} {}{}: expected={:?} actual={:?}",
                row.index, row.label, marker, exp, act
            ));
        }
    }

    if let Some(skew) = &report.clock_skew {
        lines.push(String::new());
        lines.push(format!(
            "Clock Skew: delta={}s (expected={}, actual={})",
            skew.delta_seconds, skew.expected_raw, skew.actual_raw
        ));
    }

    if !report.checklist.is_empty() {
        lines.push(String::new());
        lines.push("Diagnostics Checklist:".to_owned());
        for item in &report.checklist {
            lines.push(format!("  - {}: {}", item.title, item.evidence));
        }
    }

    if let Some(p) = probe {
        lines.push(String::new());
        lines.push(format!(
            "Variant Probe: attempted {}/{} (limit {}, cancelled={})",
            p.attempted, p.total_applicable, p.limit, p.cancelled
        ));
        if p.matches.is_empty() {
            lines.push("  Matches: none".to_owned());
        } else {
            for m in &p.matches {
                let dims: Vec<String> = m
                    .differing_dimensions
                    .iter()
                    .map(|d| format!("{}: {} -> {}", d.dimension, d.baseline, d.matched))
                    .collect();
                lines.push(format!(
                    "  Match (distance {}): {}",
                    m.distance,
                    dims.join(", ")
                ));
            }
        }
    }

    let raw = lines.join("\n");
    scrub_text(&raw, redactor)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use std::cell::RefCell;
    use std::collections::BTreeMap;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use noj_core::api::auth::AuthConfig;
    use noj_core::api::schema::{ApiRequestFile, RequestBodySpec};
    use noj_core::api::signing::{
        HashAlgo, HmacKeyEncoding, NonceConfig, SignatureAlgorithm, SignatureEncoding,
        SignaturePlacement, SignatureProfileSpec, SigningComponent, TimestampConfig,
        TimestampFormat, TrailingNewline,
    };
    use noj_core::api::vars::ApiVarScope;

    use super::*;

    fn sample_hmac_spec(
        key_encoding: HmacKeyEncoding,
        trailing_newline: TrailingNewline,
    ) -> SignatureProfileSpec {
        SignatureProfileSpec {
            algorithm: SignatureAlgorithm::Hmac {
                hash: HashAlgo::Sha256,
                secret_ref: SecretRef::new("sig_secret"),
                key_encoding,
            },
            components: vec![
                SigningComponent {
                    label: Some("Method".to_owned()),
                    source: ComponentSource::Method,
                    transforms: vec![],
                },
                SigningComponent {
                    label: Some("Path".to_owned()),
                    source: ComponentSource::Path,
                    transforms: vec![],
                },
                SigningComponent {
                    label: Some("Timestamp".to_owned()),
                    source: ComponentSource::Timestamp,
                    transforms: vec![],
                },
            ],
            separator: ":".to_owned(),
            trailing_newline,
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

    fn sample_input(secret: &str, spec: SignatureProfileSpec) -> FullSendInput {
        let mut req = ApiRequestFile::new("r1", "Pay", "POST", "https://api.example.com/v1/pay");
        req.body = RequestBodySpec::Json {
            raw: r#"{"amount": 100}"#.to_owned(),
        };
        let mut secret_values = BTreeMap::new();
        secret_values.insert("sig_secret".to_owned(), secret.to_owned());
        FullSendInput {
            request: req,
            scope: ApiVarScope::default(),
            auth_resolved: AuthConfig::None,
            signature_resolved: Some(spec),
            secret_values,
            confirm_unresolved: true,
            dyn_seed: 7,
        }
    }

    #[test]
    fn verify_request_signature_matches_and_redacts_secrets() {
        let secret = "CANARY_HMAC_SECRET_VERIFY_901";
        let utc_millis = 1_760_350_000_000;
        let input = sample_input(
            secret,
            sample_hmac_spec(HmacKeyEncoding::PlainText, TrailingNewline::None),
        );

        let initial = verify_request_signature(
            &input,
            &ExpectedVerificationInput::SignatureOnly {
                expected_signature: "0000".to_owned(),
            },
            None,
            utc_millis,
        )
        .unwrap();
        assert_eq!(initial.verdict, VerificationVerdict::Mismatch);

        let matched = verify_request_signature(
            &input,
            &ExpectedVerificationInput::SignatureOnly {
                expected_signature: initial.computed_signature.clone(),
            },
            None,
            utc_millis,
        )
        .unwrap();
        assert_eq!(matched.verdict, VerificationVerdict::Match);
        assert!(!serde_json::to_string(&matched).unwrap().contains(secret));

        // Even if the user accidentally pastes the secret into expected_signing_string, it is redacted.
        let leaked_attempt = verify_request_signature(
            &input,
            &ExpectedVerificationInput::SigningString {
                expected_signing_string: format!("POST:/v1/pay:{secret}"),
                expected_signature: None,
            },
            None,
            utc_millis,
        )
        .unwrap();
        let serialized = serde_json::to_string(&leaked_attempt).unwrap();
        assert!(!serialized.contains(secret));
        assert!(serialized.contains(SECRET_MASK));
    }

    #[test]
    fn run_cancellable_probe_emits_progress_finds_variant_and_honors_cancellation() {
        let secret = "c3VwZXItc2VjcmV0LWtleQ=="; // base64("super-secret-key")
        let utc_millis = 1_760_350_000_000;

        // Compute target signature with Base64Decoded key + Lf trailing newline.
        let target_input = sample_input(
            secret,
            sample_hmac_spec(HmacKeyEncoding::Base64Decoded, TrailingNewline::Lf),
        );
        let target_sig = verify_request_signature(
            &target_input,
            &ExpectedVerificationInput::SignatureOnly {
                expected_signature: String::new(),
            },
            None,
            utc_millis,
        )
        .unwrap()
        .computed_signature;

        // Probe from PlainText + None baseline.
        let baseline_input = sample_input(
            secret,
            sample_hmac_spec(HmacKeyEncoding::PlainText, TrailingNewline::None),
        );
        let progress_calls = AtomicUsize::new(0);
        let probe = run_cancellable_probe(
            &baseline_input,
            &target_sig,
            1200,
            utc_millis,
            CancellationToken::new(),
            &|ev| {
                assert!(ev.attempted <= ev.total);
                progress_calls.fetch_add(1, Ordering::Relaxed);
            },
        )
        .unwrap();

        assert!(!probe.cancelled);
        assert!(progress_calls.load(Ordering::Relaxed) >= 1);
        assert!(probe.matches.iter().any(|m| m.distance == 2));
        let json = serde_json::to_string(&probe).unwrap();
        assert!(!json.contains(secret));
        assert!(!json.contains("super-secret-key"));

        // Immediate cancellation on first progress callback stops early.
        let cancel = CancellationToken::new();
        let cancel_clone = cancel.clone();
        let cancelled = run_cancellable_probe(
            &baseline_input,
            "never-matches",
            1200,
            utc_millis,
            cancel,
            &|ev| {
                if ev.attempted >= 32 {
                    cancel_clone.cancel();
                }
            },
        )
        .unwrap();
        assert!(cancelled.cancelled);
        assert!(cancelled.attempted <= 64);
    }

    #[test]
    fn format_verification_diff_text_and_recorder_scrub_known_and_pattern_secrets() {
        let secret = "MY_SUPER_SECRET_SIGNING_KEY_909";
        let redactor = SecretRedactor::new(&[secret.to_owned()]);
        let report = VerificationReport {
            verdict: VerificationVerdict::Mismatch,
            mode: "signingString".to_owned(),
            computed_signature: "abc123".to_owned(),
            expected_signature: Some("def456".to_owned()),
            computed_signing_string: format!("POST:/pay:{secret}"),
            expected_signing_string: Some(
                "POST:/pay:ghp_1234567890abcdefghijklmnopqrstuv1234".to_owned(),
            ),
            string_diff: None,
            signature_diff: None,
            component_diffs: vec![],
            clock_skew: Some(ClockSkewHint {
                expected_raw: "1760350000".to_owned(),
                actual_raw: "1760350060".to_owned(),
                delta_seconds: 60,
            }),
            checklist: vec![],
        };

        let text = format_verification_diff_text(&report, None, &redactor);
        assert!(text.contains("Signature Verification: MISMATCH"));
        assert!(text.contains("Clock Skew: delta=60s"));
        assert!(!text.contains(secret));
        assert!(!text.contains("ghp_1234567890"));
        assert!(text.contains(SECRET_MASK));

        struct MemSink(RefCell<Option<(String, String)>>);
        impl VerificationHistorySink for MemSink {
            fn attach_verification(
                &self,
                history_id: &str,
                verification_json: &str,
            ) -> Result<bool, String> {
                *self.0.borrow_mut() = Some((history_id.to_owned(), verification_json.to_owned()));
                Ok(true)
            }
        }

        let sink = MemSink(RefCell::new(None));
        let rec = VerificationHistoryRecord {
            schema_version: VERIFICATION_HISTORY_SCHEMA_VERSION,
            verdict: VerificationVerdict::Mismatch,
            mode: "signingString".to_owned(),
            verified_at: "2026-12-30T00:00:00.000Z".to_owned(),
            report,
            probe: None,
        };

        assert!(VerificationHistoryRecorder::record(&sink, "hist-1", &rec, &redactor).unwrap());
        let (id, saved_json) = sink.0.borrow().clone().unwrap();
        assert_eq!(id, "hist-1");
        assert!(!saved_json.contains(secret));
        assert!(!saved_json.contains("ghp_1234567890"));
        assert!(saved_json.contains("\"schemaVersion\":1"));
    }
}
