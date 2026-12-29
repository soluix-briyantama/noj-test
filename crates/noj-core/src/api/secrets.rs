//! API secrets core: names-only `SecretRef`, AES-256-GCM envelope encryption,
//! wire/text `SecretRedactor`, and plaintext `SecretScanner` (no IO, no async).

use std::collections::BTreeSet;
use std::ops::Range;
use std::sync::LazyLock;

use base64::engine::general_purpose::{STANDARD as BASE64_STANDARD, URL_SAFE_NO_PAD};
use base64::Engine;
use regex::Regex;
use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::secrets::{SECRET_MASK, SECRET_MIN_LEN};

/// Threshold above which secret values are stored as AES-256-GCM envelopes
/// rather than inline in the OS keyring (`AD4`, `AR11.7`).
pub const ENVELOPE_THRESHOLD_BYTES: usize = 2560;

/// Current envelope format version.
pub const ENVELOPE_VERSION: u8 = 1;

/// Names-only reference to a secret stored in the secret store.
/// Never carries or serializes secret values.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SecretRef {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<String>,
}

impl SecretRef {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            scope: None,
        }
    }

    pub fn scoped(name: impl Into<String>, scope: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            scope: Some(scope.into()),
        }
    }
}

/// Errors returned by AES-256-GCM envelope sealing/opening.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum EnvelopeError {
    #[error("invalid AES-256-GCM key")]
    InvalidKey,
    #[error("envelope encryption failed")]
    EncryptFailed,
    #[error("envelope decryption or authentication failed")]
    DecryptFailed,
    #[error("unsupported envelope version: {0}")]
    UnsupportedVersion(u8),
    #[error("invalid base64 in envelope: {0}")]
    InvalidBase64(String),
    #[error("invalid nonce length: expected 12 bytes, got {0}")]
    InvalidNonceLength(usize),
}

/// Serialized AES-256-GCM envelope payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvelopePayload {
    pub version: u8,
    pub nonce_b64: String,
    pub ciphertext_b64: String,
}

/// Encrypts `plaintext` with AES-256-GCM using an explicit 32-byte key, 12-byte nonce, and AAD.
pub fn seal_envelope(
    key_32: &[u8; 32],
    nonce_12: &[u8; 12],
    plaintext: &[u8],
    aad: &[u8],
) -> Result<EnvelopePayload, EnvelopeError> {
    let unbound = UnboundKey::new(&AES_256_GCM, key_32).map_err(|_| EnvelopeError::InvalidKey)?;
    let key = LessSafeKey::new(unbound);
    let mut in_out = plaintext.to_vec();
    key.seal_in_place_append_tag(
        Nonce::assume_unique_for_key(*nonce_12),
        Aad::from(aad),
        &mut in_out,
    )
    .map_err(|_| EnvelopeError::EncryptFailed)?;

    Ok(EnvelopePayload {
        version: ENVELOPE_VERSION,
        nonce_b64: BASE64_STANDARD.encode(nonce_12),
        ciphertext_b64: BASE64_STANDARD.encode(&in_out),
    })
}

/// Decrypts and authenticates an `EnvelopePayload` using AES-256-GCM.
pub fn open_envelope(
    key_32: &[u8; 32],
    payload: &EnvelopePayload,
    aad: &[u8],
) -> Result<Vec<u8>, EnvelopeError> {
    if payload.version != ENVELOPE_VERSION {
        return Err(EnvelopeError::UnsupportedVersion(payload.version));
    }

    let nonce_bytes = BASE64_STANDARD
        .decode(&payload.nonce_b64)
        .map_err(|e| EnvelopeError::InvalidBase64(e.to_string()))?;
    let nonce_arr: [u8; 12] = nonce_bytes
        .as_slice()
        .try_into()
        .map_err(|_| EnvelopeError::InvalidNonceLength(nonce_bytes.len()))?;

    let mut in_out = BASE64_STANDARD
        .decode(&payload.ciphertext_b64)
        .map_err(|e| EnvelopeError::InvalidBase64(e.to_string()))?;

    let unbound = UnboundKey::new(&AES_256_GCM, key_32).map_err(|_| EnvelopeError::InvalidKey)?;
    let key = LessSafeKey::new(unbound);
    let plain = key
        .open_in_place(
            Nonce::assume_unique_for_key(nonce_arr),
            Aad::from(aad),
            &mut in_out,
        )
        .map_err(|_| EnvelopeError::DecryptFailed)?;

    Ok(plain.to_vec())
}

/// Redacted text along with byte ranges of each `SECRET_MASK` insertion in `text`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RedactedText {
    pub text: String,
    pub ranges: Vec<Range<usize>>,
}

/// Redacts known secret values (and their base64 / URL-encoded representations) from text.
#[derive(Debug, Clone, Default)]
pub struct SecretRedactor {
    /// Sorted longest-first for deterministic, greedy redaction.
    needles: Vec<String>,
}

impl SecretRedactor {
    pub fn new<I, S>(secrets: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut unique = BTreeSet::new();
        for secret in secrets {
            let raw = secret.as_ref();
            if raw.chars().count() < SECRET_MIN_LEN {
                continue;
            }
            unique.insert(raw.to_owned());

            let b64_std = BASE64_STANDARD.encode(raw.as_bytes());
            if b64_std.len() >= SECRET_MIN_LEN {
                unique.insert(b64_std);
            }
            let b64_url = URL_SAFE_NO_PAD.encode(raw.as_bytes());
            if b64_url.len() >= SECRET_MIN_LEN {
                unique.insert(b64_url);
            }

            let pct_upper = percent_encode(raw, true, false);
            if pct_upper != raw {
                unique.insert(pct_upper);
            }
            let pct_lower = percent_encode(raw, false, false);
            if pct_lower != raw {
                unique.insert(pct_lower);
            }
            if raw.contains(' ') {
                let form_upper = percent_encode(raw, true, true);
                if form_upper != raw {
                    unique.insert(form_upper);
                }
                let form_lower = percent_encode(raw, false, true);
                if form_lower != raw {
                    unique.insert(form_lower);
                }
            }
        }

        let mut needles: Vec<String> = unique.into_iter().collect();
        needles.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
        Self { needles }
    }

    pub fn is_empty(&self) -> bool {
        self.needles.is_empty()
    }

    /// Replaces all occurrences of registered secrets and their encoded forms with `SECRET_MASK`.
    pub fn redact(&self, input: &str) -> RedactedText {
        if self.needles.is_empty() || input.is_empty() {
            return RedactedText {
                text: input.to_owned(),
                ranges: Vec::new(),
            };
        }

        let mut out = String::with_capacity(input.len());
        let mut ranges = Vec::new();
        let mut cursor = 0;

        while cursor < input.len() {
            let tail = &input[cursor..];
            if let Some(matched) = self.needles.iter().find(|n| tail.starts_with(n.as_str())) {
                let start = out.len();
                out.push_str(SECRET_MASK);
                let end = out.len();
                ranges.push(start..end);
                cursor += matched.len();
            } else if let Some(ch) = tail.chars().next() {
                out.push(ch);
                cursor += ch.len_utf8();
            } else {
                break;
            }
        }

        RedactedText { text: out, ranges }
    }
}

fn percent_encode(input: &str, uppercase: bool, space_as_plus: bool) -> String {
    let mut out = String::with_capacity(input.len());
    for &b in input.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(b));
        } else if space_as_plus && b == b' ' {
            out.push('+');
        } else if uppercase {
            out.push_str(&format!("%{b:02X}"));
        } else {
            out.push_str(&format!("%{b:02x}"));
        }
    }
    out
}

/// Severity of a detected potential secret leak.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SecretSeverity {
    High,
    Medium,
    Low,
}

/// Single finding produced by `SecretScanner`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecretFinding {
    pub rule_id: &'static str,
    pub label: &'static str,
    pub byte_range: Range<usize>,
    pub severity: SecretSeverity,
}

struct ScannerRule {
    rule_id: &'static str,
    label: &'static str,
    severity: SecretSeverity,
    regex: Regex,
    skip_placeholder_group: Option<usize>,
}

static SCANNER_RULES: LazyLock<Vec<ScannerRule>> = LazyLock::new(|| {
    let specs: &[(&str, &str, SecretSeverity, &str, Option<usize>)] = &[
        (
            "aws-access-key",
            "AWS Access Key ID",
            SecretSeverity::High,
            r"\b(?:AKIA|ASIA)[0-9A-Z]{16}\b",
            None,
        ),
        (
            "github-token",
            "GitHub Personal Access Token",
            SecretSeverity::High,
            r"\b(?:ghp_[A-Za-z0-9]{36}|github_pat_[A-Za-z0-9_]{22,255})\b",
            None,
        ),
        (
            "jwt",
            "JSON Web Token",
            SecretSeverity::High,
            r"\beyJ[A-Za-z0-9_-]{10,}\.eyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}\b",
            None,
        ),
        (
            "pem-private-key",
            "PEM Private Key",
            SecretSeverity::High,
            r"-----BEGIN [A-Z0-9 ]*PRIVATE KEY-----",
            None,
        ),
        (
            "slack-token",
            "Slack Token",
            SecretSeverity::High,
            r"\bxox[baprs]-[0-9A-Za-z-]{10,}\b",
            None,
        ),
        (
            "stripe-live-key",
            "Stripe Live Secret Key",
            SecretSeverity::High,
            r"\bsk_live_[0-9A-Za-z]{16,}\b",
            None,
        ),
        (
            "generic-secret-assignment",
            "Hardcoded Secret Assignment",
            SecretSeverity::Medium,
            r#"(?i)\b(?:password|passwd|secret|token|api[_-]?key)\b\s*[:=]\s*["']?([^\s"';,]{8,})["']?"#,
            Some(1),
        ),
    ];

    specs
        .iter()
        .filter_map(|(rule_id, label, severity, pat, group)| {
            Regex::new(pat).ok().map(|regex| ScannerRule {
                rule_id,
                label,
                severity: *severity,
                regex,
                skip_placeholder_group: *group,
            })
        })
        .collect()
});

/// Scans text and key-value pairs for common hardcoded secret patterns.
#[derive(Debug, Default, Clone, Copy)]
pub struct SecretScanner;

impl SecretScanner {
    pub fn scan_text(&self, input: &str) -> Vec<SecretFinding> {
        let mut findings = Vec::new();
        for rule in SCANNER_RULES.iter() {
            for caps in rule.regex.captures_iter(input) {
                let Some(full) = caps.get(0) else {
                    continue;
                };
                if let Some(group_idx) = rule.skip_placeholder_group {
                    if let Some(val) = caps.get(group_idx) {
                        let v = val.as_str();
                        if is_placeholder_or_mask(v) {
                            continue;
                        }
                    }
                }
                findings.push(SecretFinding {
                    rule_id: rule.rule_id,
                    label: rule.label,
                    byte_range: full.start()..full.end(),
                    severity: rule.severity,
                });
            }
        }
        findings.sort_by_key(|f| (f.byte_range.start, f.byte_range.end, f.rule_id));
        findings
    }

    /// Scans `(key, value)` pairs (such as headers, query params, or form fields).
    /// Returns `(pair_index, finding)` for each finding in the value.
    pub fn scan_pairs<'a>(
        &self,
        pairs: impl IntoIterator<Item = (&'a str, &'a str)>,
    ) -> Vec<(usize, SecretFinding)> {
        let mut out = Vec::new();
        for (idx, (key, value)) in pairs.into_iter().enumerate() {
            let value_findings = self.scan_text(value);
            if !value_findings.is_empty() {
                for f in value_findings {
                    out.push((idx, f));
                }
                continue;
            }
            if is_sensitive_key(key)
                && value.chars().count() >= SECRET_MIN_LEN
                && !is_placeholder_or_mask(value)
            {
                out.push((
                    idx,
                    SecretFinding {
                        rule_id: "sensitive-key-value",
                        label: "Sensitive Key With Literal Value",
                        byte_range: 0..value.len(),
                        severity: SecretSeverity::Medium,
                    },
                ));
            }
        }
        out
    }
}

fn is_placeholder_or_mask(v: &str) -> bool {
    let trimmed = v.trim();
    if trimmed == SECRET_MASK || (trimmed.starts_with("{{") && trimmed.ends_with("}}")) {
        return true;
    }
    if let Some((prefix, rest)) = trimmed.split_once(' ') {
        let rest = rest.trim();
        if !prefix.is_empty()
            && prefix
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            && (rest == SECRET_MASK || (rest.starts_with("{{") && rest.ends_with("}}")))
        {
            return true;
        }
    }
    false
}

fn is_sensitive_key(key: &str) -> bool {
    let lower = key.to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "authorization"
            | "proxy-authorization"
            | "x-api-key"
            | "api-key"
            | "api_key"
            | "apikey"
            | "password"
            | "passwd"
            | "secret"
            | "token"
            | "access_token"
            | "client_secret"
    )
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn secret_ref_serializes_name_only() {
        let r = SecretRef::scoped("api_token", "prod");
        let json = serde_json::to_string(&r).unwrap();
        assert_eq!(json, r#"{"name":"api_token","scope":"prod"}"#);
        let back: SecretRef = serde_json::from_str(&json).unwrap();
        assert_eq!(back, r);
    }

    #[test]
    fn envelope_roundtrip_and_tamper_rejection() {
        let key = [0x42u8; 32];
        let nonce = [0x11u8; 12];
        let plaintext = b"super-secret-payload-exceeding-normal-limits";
        let aad = b"ws:123/env:prod/key:cert";

        let sealed = seal_envelope(&key, &nonce, plaintext, aad).unwrap();
        assert_eq!(sealed.version, ENVELOPE_VERSION);
        let opened = open_envelope(&key, &sealed, aad).unwrap();
        assert_eq!(opened, plaintext);

        // Wrong AAD fails authentication
        assert_eq!(
            open_envelope(&key, &sealed, b"wrong-aad"),
            Err(EnvelopeError::DecryptFailed)
        );

        // Wrong key fails authentication
        let wrong_key = [0x99u8; 32];
        assert_eq!(
            open_envelope(&wrong_key, &sealed, aad),
            Err(EnvelopeError::DecryptFailed)
        );

        // Tampered ciphertext fails authentication
        let mut tampered = sealed.clone();
        let mut raw = BASE64_STANDARD.decode(&tampered.ciphertext_b64).unwrap();
        raw[0] ^= 0xFF;
        tampered.ciphertext_b64 = BASE64_STANDARD.encode(&raw);
        assert_eq!(
            open_envelope(&key, &tampered, aad),
            Err(EnvelopeError::DecryptFailed)
        );

        // Unsupported version rejected
        let mut bad_ver = sealed;
        bad_ver.version = 99;
        assert_eq!(
            open_envelope(&key, &bad_ver, aad),
            Err(EnvelopeError::UnsupportedVersion(99))
        );
    }

    #[test]
    fn redactor_masks_raw_base64_and_url_encoded() {
        let secret = "p@ss/word 123";
        let b64 = BASE64_STANDARD.encode(secret.as_bytes());
        let url = "p%40ss%2Fword%20123";
        let form = "p%40ss%2Fword+123";

        let redactor = SecretRedactor::new(["abc", secret]); // "abc" ignored (< 4 chars)
        let input = format!("raw={secret} b64={b64} url={url} form={form} short=abc");
        let redacted = redactor.redact(&input);

        assert!(!redacted.text.contains(secret));
        assert!(!redacted.text.contains(&b64));
        assert!(!redacted.text.contains(url));
        assert!(!redacted.text.contains(form));
        assert!(redacted.text.contains("short=abc"));
        assert_eq!(redacted.ranges.len(), 4);
        for range in &redacted.ranges {
            assert_eq!(&redacted.text[range.clone()], SECRET_MASK);
        }
    }

    #[test]
    fn scanner_detects_common_secret_patterns() {
        let scanner = SecretScanner;
        let sample = concat!(
            "aws=AKIAIOSFODNN7EXAMPLE ",
            "gh=ghp_1234567890abcdef1234567890abcdef1234 ",
            "jwt=eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.dozjgNryP4J3jVmNHl0w5N_XgL0n3I9PlFUP0THsR8U ",
            "-----BEGIN RSA PRIVATE KEY-----\n",
            "slack=xoxb-1234567890-abcdef1234 ",
            "stripe=sk_live_51H1234567890abcdef ",
            "password=myLiteralPassword99 ",
            "token={{safe_placeholder}}"
        );
        let findings = scanner.scan_text(sample);
        let ids: BTreeSet<&str> = findings.iter().map(|f| f.rule_id).collect();
        assert!(ids.contains("aws-access-key"));
        assert!(ids.contains("github-token"));
        assert!(ids.contains("jwt"));
        assert!(ids.contains("pem-private-key"));
        assert!(ids.contains("slack-token"));
        assert!(ids.contains("stripe-live-key"));
        assert!(ids.contains("generic-secret-assignment"));
        // Placeholder token must not trigger a finding
        assert!(!findings
            .iter()
            .any(|f| sample[f.byte_range.clone()].contains("safe_placeholder")));
    }

    #[test]
    fn scanner_pairs_flags_sensitive_headers_and_skips_placeholders() {
        let scanner = SecretScanner;
        let pairs = [
            ("Authorization", "Bearer {{auth_token}}"),
            ("X-Api-Key", "raw-secret-value-1234"),
            ("Content-Type", "application/json"),
        ];
        let findings = scanner.scan_pairs(pairs);
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].0, 1);
        assert_eq!(findings[0].1.rule_id, "sensitive-key-value");
    }
}
