//! Constant-time signature comparison and structured verification report assembly (`#887`, `#888`).

use crate::api::signing::ResolvedComponentValue;
use crate::api::verification::diagnostics::{detect_clock_skew, evaluate_mismatch_checklist};
use crate::api::verification::diff::{align_component_diffs, compute_char_diff};
use crate::api::verification::model::{
    ExpectedVerificationInput, VerificationReport, VerificationVerdict,
};

/// Constant-time byte slice comparison using an XOR accumulator without early-exit on content.
pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    let mut diff: usize = a.len() ^ b.len();
    let min_len = a.len().min(b.len());
    for i in 0..min_len {
        diff |= usize::from(a[i] ^ b[i]);
    }
    std::hint::black_box(diff) == 0
}

/// Compares expected verification inputs against computed signing outputs and produces
/// a complete `VerificationReport` with diffs, clock-skew hint, and evidence-backed checklist.
pub fn compare_signature_expected_vs_actual(
    expected: &ExpectedVerificationInput,
    actual_signature: &str,
    actual_signing_string: &str,
    actual_components: &[ResolvedComponentValue],
    expected_timestamp_hint: Option<&str>,
    actual_timestamp_hint: Option<&str>,
) -> VerificationReport {
    let (
        mode,
        expected_signature,
        expected_signing_string,
        string_diff,
        signature_diff,
        component_diffs,
        verdict,
    ) = match expected {
        ExpectedVerificationInput::SignatureOnly { expected_signature } => {
            let sig_match =
                constant_time_eq(expected_signature.as_bytes(), actual_signature.as_bytes());
            let sig_diff = compute_char_diff(expected_signature, actual_signature);
            let verdict = if sig_match {
                VerificationVerdict::Match
            } else {
                VerificationVerdict::Mismatch
            };
            (
                "signatureOnly".to_owned(),
                Some(expected_signature.clone()),
                None,
                None,
                Some(sig_diff),
                Vec::new(),
                verdict,
            )
        }
        ExpectedVerificationInput::SigningString {
            expected_signing_string,
            expected_signature,
        } => {
            let str_match = constant_time_eq(
                expected_signing_string.as_bytes(),
                actual_signing_string.as_bytes(),
            );
            let str_diff = compute_char_diff(expected_signing_string, actual_signing_string);
            let (sig_match, sig_diff) = match expected_signature {
                Some(exp_sig) => (
                    constant_time_eq(exp_sig.as_bytes(), actual_signature.as_bytes()),
                    Some(compute_char_diff(exp_sig, actual_signature)),
                ),
                None => (true, None),
            };
            let verdict = if str_match && sig_match {
                VerificationVerdict::Match
            } else {
                VerificationVerdict::Mismatch
            };
            (
                "signingString".to_owned(),
                expected_signature.clone(),
                Some(expected_signing_string.clone()),
                Some(str_diff),
                sig_diff,
                Vec::new(),
                verdict,
            )
        }
        ExpectedVerificationInput::Components {
            expected_components,
            expected_signature,
        } => {
            let rows = align_component_diffs(expected_components, actual_components);
            let comps_match = rows.iter().all(|r| r.equal);
            let (sig_match, sig_diff) = match expected_signature {
                Some(exp_sig) => (
                    constant_time_eq(exp_sig.as_bytes(), actual_signature.as_bytes()),
                    Some(compute_char_diff(exp_sig, actual_signature)),
                ),
                None => (true, None),
            };
            let verdict = if comps_match && sig_match {
                VerificationVerdict::Match
            } else {
                VerificationVerdict::Mismatch
            };
            (
                "components".to_owned(),
                expected_signature.clone(),
                None,
                None,
                sig_diff,
                rows,
                verdict,
            )
        }
    };

    let mut clock_skew = match (expected_timestamp_hint, actual_timestamp_hint) {
        (Some(exp_ts), Some(act_ts)) => detect_clock_skew(exp_ts, act_ts),
        _ => None,
    };

    if clock_skew.is_none() {
        for row in &component_diffs {
            if !row.equal {
                if let (Some(exp_v), Some(act_v)) = (&row.expected, &row.actual) {
                    if let Some(skew) = detect_clock_skew(exp_v, act_v) {
                        clock_skew = Some(skew);
                        break;
                    }
                }
            }
        }
    }

    let mut report = VerificationReport {
        verdict,
        mode,
        computed_signature: actual_signature.to_owned(),
        expected_signature,
        computed_signing_string: actual_signing_string.to_owned(),
        expected_signing_string,
        string_diff,
        signature_diff,
        component_diffs,
        clock_skew,
        checklist: Vec::new(),
    };

    report.checklist = evaluate_mismatch_checklist(&report, None);
    report
}
