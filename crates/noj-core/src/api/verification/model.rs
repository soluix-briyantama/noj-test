//! Domain models for signature verification, character/component diffs,
//! clock-skew diagnostics, and evidence-backed mismatch checklists (`E30`, `#887`).

use serde::{Deserialize, Serialize};

/// Expected reference input supplied by the user when verifying a computed signature.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ExpectedVerificationInput {
    /// Only the expected encoded signature string is known.
    SignatureOnly { expected_signature: String },
    /// The expected canonical signing string is known, optionally with the expected signature.
    SigningString {
        expected_signing_string: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        expected_signature: Option<String>,
    },
    /// Individual expected `(label, value)` component pairs are known, optionally with the expected signature.
    Components {
        expected_components: Vec<(String, String)>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        expected_signature: Option<String>,
    },
}

/// Overall pass/fail verdict of a signature verification run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VerificationVerdict {
    Match,
    Mismatch,
}

/// Classification of a contiguous span within a character-level diff.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DiffSpanKind {
    Equal,
    Removed,
    Added,
}

/// A single contiguous span in a character-level diff (`expected` -> `actual`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffSpan {
    pub kind: DiffSpanKind,
    pub text: String,
}

/// Character-level diff between an expected string and an actual string,
/// including parallel visible-whitespace renderings (`#892`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CharDiff {
    pub spans: Vec<DiffSpan>,
    pub expected_visible: String,
    pub actual_visible: String,
    pub equal: bool,
}

/// Aligned expected-vs-actual comparison row for a single signing component (`#893`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ComponentDiffRow {
    pub index: usize,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actual: Option<String>,
    pub equal: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diff: Option<CharDiff>,
    pub first_diverging: bool,
}

/// Detected timestamp difference between expected and actual signing timestamps (`AR7.10`, `#907`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClockSkewHint {
    pub expected_raw: String,
    pub actual_raw: String,
    /// `actual_seconds - expected_seconds`.
    pub delta_seconds: i64,
}

/// Concrete, evidence-backed mismatch diagnosis category (`AR7.11`, `#908`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ChecklistItemKind {
    TrailingWhitespaceOrNewline,
    ClockSkewDetected,
    BodyMinificationMismatch,
    HeaderCaseMismatch,
    UrlEncodingMismatch,
    OutputEncodingMismatch,
    HmacKeyBase64Mismatch,
}

/// Single diagnostic checklist item emitted only when backed by observed evidence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChecklistItem {
    pub kind: ChecklistItemKind,
    pub title: String,
    pub evidence: String,
}

/// Complete, secret-free verification report for a request signature (`#887`, `#888`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VerificationReport {
    pub verdict: VerificationVerdict,
    pub mode: String,
    pub computed_signature: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_signature: Option<String>,
    pub computed_signing_string: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_signing_string: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub string_diff: Option<CharDiff>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature_diff: Option<CharDiff>,
    #[serde(default)]
    pub component_diffs: Vec<ComponentDiffRow>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clock_skew: Option<ClockSkewHint>,
    #[serde(default)]
    pub checklist: Vec<ChecklistItem>,
}
