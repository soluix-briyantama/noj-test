//! Clock-skew detection (`AR7.10`, `#907`) and strictly evidence-backed
//! mismatch diagnostic checklist evaluation (`AR7.11`, `#908`).

use base64::engine::general_purpose::{STANDARD as BASE64_STANDARD, URL_SAFE_NO_PAD};
use base64::Engine as _;

use crate::api::json_cst::minify_json_cst;
use crate::api::signing::transforms::{hex_decode, parse_iso8601_to_millis};
use crate::api::verification::model::{
    ChecklistItem, ChecklistItemKind, ClockSkewHint, VerificationReport, VerificationVerdict,
};
use crate::api::verification::probing::ProbeReport;

/// Parses Unix seconds (10 digits), Unix milliseconds (13 digits), or ISO-8601 / RFC 3339
/// (`Z` or `±HH:MM`) into UTC epoch seconds.
fn parse_timestamp_seconds(raw: &str) -> Option<i64> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }

    let unsigned = s.strip_prefix('-').unwrap_or(s);
    if !unsigned.is_empty() && unsigned.bytes().all(|b| b.is_ascii_digit()) {
        let len = unsigned.len();
        if len == 10 {
            return s.parse::<i64>().ok();
        }
        if len == 13 {
            return s.parse::<i64>().ok().map(|ms| ms.div_euclid(1000));
        }
        return None;
    }

    parse_iso8601_to_millis(s).map(|ms| ms.div_euclid(1000))
}

/// Detects clock skew between an expected and actual timestamp string.
/// Returns `Some(ClockSkewHint)` when both parse to valid timestamps and `delta_seconds != 0`.
pub fn detect_clock_skew(expected: &str, actual: &str) -> Option<ClockSkewHint> {
    let expected_sec = parse_timestamp_seconds(expected)?;
    let actual_sec = parse_timestamp_seconds(actual)?;
    let delta_seconds = actual_sec.checked_sub(expected_sec)?;
    if delta_seconds == 0 {
        return None;
    }
    Some(ClockSkewHint {
        expected_raw: expected.to_owned(),
        actual_raw: actual.to_owned(),
        delta_seconds,
    })
}

fn find_probe_delta<'a>(
    probe: Option<&'a ProbeReport>,
    dimension: &str,
) -> Option<(u8, &'a str, &'a str)> {
    let probe = probe?;
    for m in &probe.matches {
        for delta in &m.differing_dimensions {
            if delta.dimension == dimension {
                return Some((m.distance, &delta.baseline, &delta.matched));
            }
        }
    }
    None
}

fn decode_signature_bytes(s: &str) -> Option<(&'static str, Vec<u8>)> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(hex) = hex_decode(trimmed) {
        if !hex.is_empty() {
            return Some(("hex", hex));
        }
    }
    if let Ok(b64) = BASE64_STANDARD.decode(trimmed) {
        if !b64.is_empty() {
            return Some(("base64", b64));
        }
    }
    if let Ok(b64u) = URL_SAFE_NO_PAD.decode(trimmed) {
        if !b64u.is_empty() {
            return Some(("base64url", b64u));
        }
    }
    None
}

fn differs_only_by_url_encoding(expected: &str, actual: &str) -> bool {
    if expected == actual {
        return false;
    }
    let norm = |s: &str| s.replace('+', "%20").to_ascii_lowercase();
    (expected.contains("%20")
        || actual.contains("%20")
        || expected.contains('+')
        || actual.contains('+'))
        && norm(expected) == norm(actual)
}

/// Evaluates an evidence-only mismatch checklist (`AR7.11`, `#908`).
/// Never emits speculative items when concrete supporting evidence is absent.
pub fn evaluate_mismatch_checklist(
    report: &VerificationReport,
    probe: Option<&ProbeReport>,
) -> Vec<ChecklistItem> {
    if report.verdict == VerificationVerdict::Match {
        return Vec::new();
    }

    let mut items = Vec::new();

    // 1. Trailing whitespace or newline mismatch
    if let Some((dist, base, matched)) = find_probe_delta(probe, "TrailingNewline") {
        items.push(ChecklistItem {
            kind: ChecklistItemKind::TrailingWhitespaceOrNewline,
            title: "Trailing newline mismatch".to_owned(),
            evidence: format!(
                "Variant probe matched at Hamming distance {dist} with TrailingNewline changed from {base} to {matched}."
            ),
        });
    } else if let Some(exp) = &report.expected_signing_string {
        let act = &report.computed_signing_string;
        if exp != act && exp.trim_end() == act.trim_end() {
            items.push(ChecklistItem {
                kind: ChecklistItemKind::TrailingWhitespaceOrNewline,
                title: "Trailing whitespace or newline mismatch".to_owned(),
                evidence: "Expected and computed signing strings are identical after stripping trailing whitespace/newlines.".to_owned(),
            });
        }
    } else if let Some(exp_sig) = &report.expected_signature {
        if exp_sig != &report.computed_signature
            && exp_sig.trim() == report.computed_signature.trim()
        {
            items.push(ChecklistItem {
                kind: ChecklistItemKind::TrailingWhitespaceOrNewline,
                title: "Surrounding whitespace on signature".to_owned(),
                evidence:
                    "Expected and computed signatures match after trimming surrounding whitespace."
                        .to_owned(),
            });
        }
    }

    // 2. Clock skew detected
    if let Some(skew) = &report.clock_skew {
        items.push(ChecklistItem {
            kind: ChecklistItemKind::ClockSkewDetected,
            title: "Timestamp clock skew detected".to_owned(),
            evidence: format!(
                "Expected timestamp '{}' vs actual '{}' differ by {} seconds.",
                skew.expected_raw, skew.actual_raw, skew.delta_seconds
            ),
        });
    }

    // 3. Body minification mismatch
    if let Some((dist, base, matched)) = find_probe_delta(probe, "BodyFormat") {
        items.push(ChecklistItem {
            kind: ChecklistItemKind::BodyMinificationMismatch,
            title: "JSON body minification mismatch".to_owned(),
            evidence: format!(
                "Variant probe matched at Hamming distance {dist} with BodyFormat changed from {base} to {matched}."
            ),
        });
    } else {
        let json_min_evidence = report.component_diffs.iter().find_map(|row| {
            if row.equal {
                return None;
            }
            let (exp, act) = (row.expected.as_deref()?, row.actual.as_deref()?);
            let min_exp = minify_json_cst(exp).ok()?;
            let min_act = minify_json_cst(act).ok()?;
            if min_exp == min_act {
                Some(format!(
                    "Component '{}' expected and actual JSON payloads are identical after lossless minification.",
                    row.label
                ))
            } else {
                None
            }
        });
        if let Some(evidence) = json_min_evidence {
            items.push(ChecklistItem {
                kind: ChecklistItemKind::BodyMinificationMismatch,
                title: "JSON body minification mismatch".to_owned(),
                evidence,
            });
        }
    }

    // 4. Header case mismatch
    if let Some((dist, base, matched)) = find_probe_delta(probe, "HeaderCase") {
        items.push(ChecklistItem {
            kind: ChecklistItemKind::HeaderCaseMismatch,
            title: "Header casing mismatch".to_owned(),
            evidence: format!(
                "Variant probe matched at Hamming distance {dist} with HeaderCase changed from {base} to {matched}."
            ),
        });
    } else if let Some(row) = report.component_diffs.iter().find(|r| {
        !r.equal
            && r.expected
                .as_deref()
                .zip(r.actual.as_deref())
                .is_some_and(|(e, a)| e != a && e.eq_ignore_ascii_case(a))
    }) {
        items.push(ChecklistItem {
            kind: ChecklistItemKind::HeaderCaseMismatch,
            title: "Component casing mismatch".to_owned(),
            evidence: format!(
                "Component '{}' expected and actual values differ only in ASCII letter case.",
                row.label
            ),
        });
    }

    // 5. URL encoding mismatch
    if let Some((dist, base, matched)) = find_probe_delta(probe, "UrlEncoding") {
        items.push(ChecklistItem {
            kind: ChecklistItemKind::UrlEncodingMismatch,
            title: "URL encoding mismatch".to_owned(),
            evidence: format!(
                "Variant probe matched at Hamming distance {dist} with UrlEncoding changed from {base} to {matched}."
            ),
        });
    } else {
        let url_evidence = report
            .expected_signing_string
            .as_deref()
            .filter(|exp| differs_only_by_url_encoding(exp, &report.computed_signing_string))
            .map(|_| {
                "Expected and computed signing strings differ only by URL percent-encoding (%20 vs + or hex case)."
                    .to_owned()
            })
            .or_else(|| {
                report.component_diffs.iter().find_map(|row| {
                    let (e, a) = (row.expected.as_deref()?, row.actual.as_deref()?);
                    if differs_only_by_url_encoding(e, a) {
                        Some(format!(
                            "Component '{}' differs only by URL percent-encoding (%20 vs + or hex case).",
                            row.label
                        ))
                    } else {
                        None
                    }
                })
            });
        if let Some(evidence) = url_evidence {
            items.push(ChecklistItem {
                kind: ChecklistItemKind::UrlEncodingMismatch,
                title: "URL encoding mismatch".to_owned(),
                evidence,
            });
        }
    }

    // 6. Output encoding mismatch
    if let Some((dist, base, matched)) = find_probe_delta(probe, "OutputEncoding") {
        items.push(ChecklistItem {
            kind: ChecklistItemKind::OutputEncodingMismatch,
            title: "Signature output encoding mismatch".to_owned(),
            evidence: format!(
                "Variant probe matched at Hamming distance {dist} with OutputEncoding changed from {base} to {matched}."
            ),
        });
    } else if let Some(exp_sig) = &report.expected_signature {
        let act_sig = &report.computed_signature;
        if exp_sig != act_sig {
            if exp_sig.eq_ignore_ascii_case(act_sig) && hex_decode(exp_sig).is_ok() {
                items.push(ChecklistItem {
                    kind: ChecklistItemKind::OutputEncodingMismatch,
                    title: "Signature hex case mismatch".to_owned(),
                    evidence: "Expected and computed hex signatures decode to identical bytes and differ only in case.".to_owned(),
                });
            } else if let (Some((exp_fmt, exp_bytes)), Some((act_fmt, act_bytes))) = (
                decode_signature_bytes(exp_sig),
                decode_signature_bytes(act_sig),
            ) {
                if exp_bytes == act_bytes {
                    items.push(ChecklistItem {
                        kind: ChecklistItemKind::OutputEncodingMismatch,
                        title: "Signature output encoding mismatch".to_owned(),
                        evidence: format!(
                            "Expected ({exp_fmt}) and computed ({act_fmt}) signatures decode to the exact same raw bytes."
                        ),
                    });
                }
            }
        }
    }

    // 7. HMAC key Base64 decoding mismatch
    if let Some((dist, base, matched)) = find_probe_delta(probe, "HmacKeyEncoding") {
        items.push(ChecklistItem {
            kind: ChecklistItemKind::HmacKeyBase64Mismatch,
            title: "HMAC key encoding mismatch".to_owned(),
            evidence: format!(
                "Variant probe matched at Hamming distance {dist} with HmacKeyEncoding changed from {base} to {matched}."
            ),
        });
    }

    items
}
