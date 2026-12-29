//! 7-dimension (1,152-variant) Hamming-distance-ordered signature probing engine
//! (`AR7.7`, `AR7.8`, `AR7.9`, `#897`, `#898`, `#899`, `#900`).

use std::collections::BTreeMap;
use std::ops::ControlFlow;

use serde::{Deserialize, Serialize};

use crate::api::signing::builder::{CustomSignatureBuilder, SigningSecretInput};
use crate::api::signing::model::{
    ComponentSource, HmacKeyEncoding, SignatureAlgorithm, SignatureEncoding, SignatureProfileSpec,
    TimestampConfig, TimestampFormat, TrailingNewline, TransformStep, UrlEncodeMode,
};
use crate::api::signing::sources::SigningRequestContext;
use crate::api::signing::timestamp_nonce::format_timestamp;
use crate::api::verification::compare::constant_time_eq;

/// Default upper bound on variant attempts per probe run (`AR7.7`).
pub const DEFAULT_PROBE_ATTEMPT_LIMIT: usize = 1200;

/// Dimension 1: Timestamp formatting variants (4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TimestampVariant {
    UnixSeconds,
    UnixMillis,
    Iso8601Utc,
    Iso8601Plus0700,
}

impl TimestampVariant {
    pub const ALL: [Self; 4] = [
        Self::UnixSeconds,
        Self::UnixMillis,
        Self::Iso8601Utc,
        Self::Iso8601Plus0700,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::UnixSeconds => "UnixSeconds",
            Self::UnixMillis => "UnixMillis",
            Self::Iso8601Utc => "Iso8601Utc",
            Self::Iso8601Plus0700 => "Iso8601Plus0700",
        }
    }

    pub fn to_timestamp_config(self) -> TimestampConfig {
        match self {
            Self::UnixSeconds => TimestampConfig {
                format: TimestampFormat::UnixSeconds,
                tz_offset_minutes: 0,
            },
            Self::UnixMillis => TimestampConfig {
                format: TimestampFormat::UnixMillis,
                tz_offset_minutes: 0,
            },
            Self::Iso8601Utc => TimestampConfig {
                format: TimestampFormat::Iso8601Utc,
                tz_offset_minutes: 0,
            },
            Self::Iso8601Plus0700 => TimestampConfig {
                format: TimestampFormat::Iso8601Offset,
                tz_offset_minutes: 420,
            },
        }
    }
}

/// Dimension 2: Request body canonicalization variants (2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BodyVariant {
    Raw,
    JsonMinified,
}

impl BodyVariant {
    pub const ALL: [Self; 2] = [Self::Raw, Self::JsonMinified];

    pub fn label(self) -> &'static str {
        match self {
            Self::Raw => "Raw",
            Self::JsonMinified => "JsonMinified",
        }
    }
}

/// Dimension 3: Output signature encoding variants (4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EncodingVariant {
    HexLower,
    HexUpper,
    Base64,
    Base64Url,
}

impl EncodingVariant {
    pub const ALL: [Self; 4] = [
        Self::HexLower,
        Self::HexUpper,
        Self::Base64,
        Self::Base64Url,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::HexLower => "HexLower",
            Self::HexUpper => "HexUpper",
            Self::Base64 => "Base64",
            Self::Base64Url => "Base64Url",
        }
    }

    pub fn from_encoding(enc: SignatureEncoding) -> Self {
        match enc {
            SignatureEncoding::HexLower => Self::HexLower,
            SignatureEncoding::HexUpper => Self::HexUpper,
            SignatureEncoding::Base64 => Self::Base64,
            SignatureEncoding::Base64Url => Self::Base64Url,
        }
    }

    pub fn to_encoding(self) -> SignatureEncoding {
        match self {
            Self::HexLower => SignatureEncoding::HexLower,
            Self::HexUpper => SignatureEncoding::HexUpper,
            Self::Base64 => SignatureEncoding::Base64,
            Self::Base64Url => SignatureEncoding::Base64Url,
        }
    }
}

/// Dimension 4: Canonical signing string trailing newline variants (3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TrailingNewlineVariant {
    None,
    Lf,
    CrLf,
}

impl TrailingNewlineVariant {
    pub const ALL: [Self; 3] = [Self::None, Self::Lf, Self::CrLf];

    pub fn label(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Lf => "Lf",
            Self::CrLf => "CrLf",
        }
    }

    pub fn from_trailing(tn: TrailingNewline) -> Self {
        match tn {
            TrailingNewline::None => Self::None,
            TrailingNewline::Lf => Self::Lf,
            TrailingNewline::CrLf => Self::CrLf,
        }
    }

    pub fn to_trailing(self) -> TrailingNewline {
        match self {
            Self::None => TrailingNewline::None,
            Self::Lf => TrailingNewline::Lf,
            Self::CrLf => TrailingNewline::CrLf,
        }
    }
}

/// Dimension 5: Header component casing variants (2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HeaderCaseVariant {
    AsIs,
    Lowercase,
}

impl HeaderCaseVariant {
    pub const ALL: [Self; 2] = [Self::AsIs, Self::Lowercase];

    pub fn label(self) -> &'static str {
        match self {
            Self::AsIs => "AsIs",
            Self::Lowercase => "Lowercase",
        }
    }
}

/// Dimension 6: URL/query percent-encoding variants (3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum UrlEncodeVariant {
    AsIs,
    Rfc3986,
    FormPlus,
}

impl UrlEncodeVariant {
    pub const ALL: [Self; 3] = [Self::AsIs, Self::Rfc3986, Self::FormPlus];

    pub fn label(self) -> &'static str {
        match self {
            Self::AsIs => "AsIs",
            Self::Rfc3986 => "Rfc3986",
            Self::FormPlus => "FormPlus",
        }
    }
}

/// Dimension 7: HMAC key decoding variants (2; skipped for non-HMAC profiles).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HmacKeyVariant {
    PlainText,
    Base64Decoded,
}

impl HmacKeyVariant {
    pub const ALL: [Self; 2] = [Self::PlainText, Self::Base64Decoded];

    pub fn label(self) -> &'static str {
        match self {
            Self::PlainText => "PlainText",
            Self::Base64Decoded => "Base64Decoded",
        }
    }

    pub fn from_key_encoding(enc: HmacKeyEncoding) -> Self {
        match enc {
            HmacKeyEncoding::PlainText => Self::PlainText,
            HmacKeyEncoding::Base64Decoded => Self::Base64Decoded,
        }
    }

    pub fn to_key_encoding(self) -> HmacKeyEncoding {
        match self {
            Self::PlainText => HmacKeyEncoding::PlainText,
            Self::Base64Decoded => HmacKeyEncoding::Base64Decoded,
        }
    }
}

/// Complete 7-dimension coordinate in the `AR7.7` variation matrix.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProbeVariant {
    pub timestamp: TimestampVariant,
    pub body: BodyVariant,
    pub encoding: EncodingVariant,
    pub trailing_newline: TrailingNewlineVariant,
    pub header_case: HeaderCaseVariant,
    pub url_encode: UrlEncodeVariant,
    pub hmac_key: HmacKeyVariant,
}

impl ProbeVariant {
    /// Derives the baseline `ProbeVariant` coordinate from a `SignatureProfileSpec`.
    pub fn from_spec(spec: &SignatureProfileSpec) -> Self {
        let timestamp = match spec.timestamp.format {
            TimestampFormat::UnixSeconds => TimestampVariant::UnixSeconds,
            TimestampFormat::UnixMillis => TimestampVariant::UnixMillis,
            TimestampFormat::Iso8601Utc => TimestampVariant::Iso8601Utc,
            TimestampFormat::Iso8601Offset => TimestampVariant::Iso8601Plus0700,
        };

        let body = if spec.components.iter().any(|c| {
            matches!(c.source, ComponentSource::BodyJsonMinified)
                || (matches!(c.source, ComponentSource::BodyRaw)
                    && c.transforms
                        .iter()
                        .any(|t| matches!(t, TransformStep::JsonMinify)))
        }) {
            BodyVariant::JsonMinified
        } else {
            BodyVariant::Raw
        };

        let encoding = EncodingVariant::from_encoding(spec.output_encoding);
        let trailing_newline = TrailingNewlineVariant::from_trailing(spec.trailing_newline);

        let header_case = if spec.components.iter().any(|c| {
            matches!(c.source, ComponentSource::Header { .. })
                && c.transforms
                    .iter()
                    .any(|t| matches!(t, TransformStep::Lowercase))
        }) {
            HeaderCaseVariant::Lowercase
        } else {
            HeaderCaseVariant::AsIs
        };

        let url_encode = spec
            .components
            .iter()
            .filter(|c| {
                matches!(
                    c.source,
                    ComponentSource::Path | ComponentSource::PathAndQuery | ComponentSource::Query
                )
            })
            .flat_map(|c| c.transforms.iter())
            .find_map(|t| match t {
                TransformStep::UrlEncode {
                    mode: UrlEncodeMode::Rfc3986,
                } => Some(UrlEncodeVariant::Rfc3986),
                TransformStep::UrlEncode {
                    mode: UrlEncodeMode::FormPlus,
                } => Some(UrlEncodeVariant::FormPlus),
                _ => None,
            })
            .unwrap_or(UrlEncodeVariant::AsIs);

        let hmac_key = match &spec.algorithm {
            SignatureAlgorithm::Hmac { key_encoding, .. } => {
                HmacKeyVariant::from_key_encoding(*key_encoding)
            }
            SignatureAlgorithm::Custom {
                secret_ref: Some(_),
                key_encoding,
                ..
            } => HmacKeyVariant::from_key_encoding(*key_encoding),
            SignatureAlgorithm::RsaPkcs1v15 { .. }
            | SignatureAlgorithm::Custom {
                secret_ref: None, ..
            } => HmacKeyVariant::PlainText,
        };

        Self {
            timestamp,
            body,
            encoding,
            trailing_newline,
            header_case,
            url_encode,
            hmac_key,
        }
    }

    /// Computes Hamming distance (0..=7) between `self` and `other`.
    pub fn hamming_distance(&self, other: &Self, include_hmac_key_variants: bool) -> u8 {
        let mut d = 0u8;
        if self.timestamp != other.timestamp {
            d += 1;
        }
        if self.body != other.body {
            d += 1;
        }
        if self.encoding != other.encoding {
            d += 1;
        }
        if self.trailing_newline != other.trailing_newline {
            d += 1;
        }
        if self.header_case != other.header_case {
            d += 1;
        }
        if self.url_encode != other.url_encode {
            d += 1;
        }
        if include_hmac_key_variants && self.hmac_key != other.hmac_key {
            d += 1;
        }
        d
    }

    /// Returns secret-free dimension deltas where `self` differs from `baseline`.
    pub fn deltas_from(
        &self,
        baseline: &Self,
        include_hmac_key_variants: bool,
    ) -> Vec<DimensionDelta> {
        let mut deltas = Vec::new();
        if self.timestamp != baseline.timestamp {
            deltas.push(DimensionDelta {
                dimension: "TimestampFormat".to_owned(),
                baseline: baseline.timestamp.label().to_owned(),
                matched: self.timestamp.label().to_owned(),
            });
        }
        if self.body != baseline.body {
            deltas.push(DimensionDelta {
                dimension: "BodyFormat".to_owned(),
                baseline: baseline.body.label().to_owned(),
                matched: self.body.label().to_owned(),
            });
        }
        if self.encoding != baseline.encoding {
            deltas.push(DimensionDelta {
                dimension: "OutputEncoding".to_owned(),
                baseline: baseline.encoding.label().to_owned(),
                matched: self.encoding.label().to_owned(),
            });
        }
        if self.trailing_newline != baseline.trailing_newline {
            deltas.push(DimensionDelta {
                dimension: "TrailingNewline".to_owned(),
                baseline: baseline.trailing_newline.label().to_owned(),
                matched: self.trailing_newline.label().to_owned(),
            });
        }
        if self.header_case != baseline.header_case {
            deltas.push(DimensionDelta {
                dimension: "HeaderCase".to_owned(),
                baseline: baseline.header_case.label().to_owned(),
                matched: self.header_case.label().to_owned(),
            });
        }
        if self.url_encode != baseline.url_encode {
            deltas.push(DimensionDelta {
                dimension: "UrlEncoding".to_owned(),
                baseline: baseline.url_encode.label().to_owned(),
                matched: self.url_encode.label().to_owned(),
            });
        }
        if include_hmac_key_variants && self.hmac_key != baseline.hmac_key {
            deltas.push(DimensionDelta {
                dimension: "HmacKeyEncoding".to_owned(),
                baseline: baseline.hmac_key.label().to_owned(),
                matched: self.hmac_key.label().to_owned(),
            });
        }
        deltas
    }
}

/// Enumerates all applicable variants (`1,152` for HMAC profiles, `576` for non-HMAC profiles)
/// strictly sorted by Hamming distance (`0..=7`) from `baseline` with deterministic ordinal tie-break.
pub fn enumerate_variants_by_hamming(
    baseline: &ProbeVariant,
    include_hmac_key_variants: bool,
) -> Vec<(u8, ProbeVariant)> {
    let hmac_variants: &[HmacKeyVariant] = if include_hmac_key_variants {
        &HmacKeyVariant::ALL
    } else {
        &[HmacKeyVariant::PlainText]
    };

    let capacity = TimestampVariant::ALL.len()
        * BodyVariant::ALL.len()
        * EncodingVariant::ALL.len()
        * TrailingNewlineVariant::ALL.len()
        * HeaderCaseVariant::ALL.len()
        * UrlEncodeVariant::ALL.len()
        * hmac_variants.len();

    let mut out = Vec::with_capacity(capacity);
    for &timestamp in &TimestampVariant::ALL {
        for &body in &BodyVariant::ALL {
            for &encoding in &EncodingVariant::ALL {
                for &trailing_newline in &TrailingNewlineVariant::ALL {
                    for &header_case in &HeaderCaseVariant::ALL {
                        for &url_encode in &UrlEncodeVariant::ALL {
                            for &hmac_key in hmac_variants {
                                let candidate = ProbeVariant {
                                    timestamp,
                                    body,
                                    encoding,
                                    trailing_newline,
                                    header_case,
                                    url_encode,
                                    hmac_key,
                                };
                                let dist =
                                    candidate.hamming_distance(baseline, include_hmac_key_variants);
                                out.push((dist, candidate));
                            }
                        }
                    }
                }
            }
        }
    }

    // Rust's `sort_by_key` is a stable sort, preserving deterministic dimension ordinal tie-breaks.
    out.sort_by_key(|(dist, _)| *dist);
    out
}

/// Secret-free description of a single dimension where a matched variant differs from baseline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DimensionDelta {
    pub dimension: String,
    pub baseline: String,
    pub matched: String,
}

/// Single probe hit naming only Hamming distance and differing dimensions (zero secret bytes).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProbeMatch {
    pub distance: u8,
    pub differing_dimensions: Vec<DimensionDelta>,
}

/// Bounded probe execution summary (`#900`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProbeReport {
    pub attempted: usize,
    pub total_applicable: usize,
    pub limit: usize,
    pub limit_reached: bool,
    pub cancelled: bool,
    pub matches: Vec<ProbeMatch>,
}

/// Immutable request & secret context passed to `run_bounded_probe`.
#[derive(Debug, Clone, Copy)]
pub struct ProbeInputs<'a> {
    pub spec: &'a SignatureProfileSpec,
    pub method: &'a str,
    pub path: &'a str,
    pub query: &'a str,
    pub headers: &'a [(String, String)],
    pub body: &'a str,
    pub utc_millis: i64,
    pub nonce: &'a str,
    pub variables: &'a BTreeMap<String, String>,
    pub extracted: &'a BTreeMap<String, String>,
    pub secret: SigningSecretInput<'a>,
    pub expected_signature: &'a str,
}

fn apply_variant_to_spec(
    base_spec: &SignatureProfileSpec,
    baseline: &ProbeVariant,
    variant: &ProbeVariant,
    utc_millis: i64,
) -> (SignatureProfileSpec, String) {
    let mut spec = base_spec.clone();
    spec.output_encoding = variant.encoding.to_encoding();
    spec.trailing_newline = variant.trailing_newline.to_trailing();

    if variant.timestamp != baseline.timestamp {
        spec.timestamp = variant.timestamp.to_timestamp_config();
    }
    let timestamp_str = format_timestamp(utc_millis, &spec.timestamp);

    match &mut spec.algorithm {
        SignatureAlgorithm::Hmac { key_encoding, .. } => {
            *key_encoding = variant.hmac_key.to_key_encoding();
        }
        SignatureAlgorithm::Custom {
            secret_ref: Some(_),
            key_encoding,
            ..
        } => {
            *key_encoding = variant.hmac_key.to_key_encoding();
        }
        SignatureAlgorithm::RsaPkcs1v15 { .. }
        | SignatureAlgorithm::Custom {
            secret_ref: None, ..
        } => {}
    }

    for comp in &mut spec.components {
        if variant.body != baseline.body {
            match variant.body {
                BodyVariant::JsonMinified => {
                    if matches!(comp.source, ComponentSource::BodyRaw)
                        && !comp
                            .transforms
                            .iter()
                            .any(|t| matches!(t, TransformStep::JsonMinify))
                    {
                        comp.source = ComponentSource::BodyJsonMinified;
                    }
                }
                BodyVariant::Raw => {
                    if matches!(comp.source, ComponentSource::BodyJsonMinified) {
                        comp.source = ComponentSource::BodyRaw;
                    }
                    if matches!(comp.source, ComponentSource::BodyRaw) {
                        comp.transforms
                            .retain(|t| !matches!(t, TransformStep::JsonMinify));
                    }
                }
            }
        }

        if variant.header_case != baseline.header_case
            && matches!(comp.source, ComponentSource::Header { .. })
        {
            match variant.header_case {
                HeaderCaseVariant::Lowercase => {
                    if !comp
                        .transforms
                        .iter()
                        .any(|t| matches!(t, TransformStep::Lowercase))
                    {
                        comp.transforms.push(TransformStep::Lowercase);
                    }
                }
                HeaderCaseVariant::AsIs => {
                    comp.transforms
                        .retain(|t| !matches!(t, TransformStep::Lowercase));
                }
            }
        }

        if variant.url_encode != baseline.url_encode
            && matches!(
                comp.source,
                ComponentSource::Path | ComponentSource::PathAndQuery | ComponentSource::Query
            )
        {
            match variant.url_encode {
                UrlEncodeVariant::AsIs => {
                    comp.transforms
                        .retain(|t| !matches!(t, TransformStep::UrlEncode { .. }));
                }
                UrlEncodeVariant::Rfc3986 | UrlEncodeVariant::FormPlus => {
                    let target_mode = if variant.url_encode == UrlEncodeVariant::Rfc3986 {
                        UrlEncodeMode::Rfc3986
                    } else {
                        UrlEncodeMode::FormPlus
                    };
                    let mut replaced = false;
                    for step in &mut comp.transforms {
                        if let TransformStep::UrlEncode { mode } = step {
                            *mode = target_mode;
                            replaced = true;
                        }
                    }
                    if !replaced {
                        comp.transforms
                            .push(TransformStep::UrlEncode { mode: target_mode });
                    }
                }
            }
        }

        if variant.timestamp != baseline.timestamp {
            for step in &mut comp.transforms {
                if let TransformStep::FormatTimestamp {
                    format,
                    tz_offset_minutes,
                } = step
                {
                    *format = spec.timestamp.format;
                    *tz_offset_minutes = spec.timestamp.tz_offset_minutes;
                }
            }
        }
    }

    (spec, timestamp_str)
}

/// Executes a bounded, cancellable probe over the `AR7.7` variation matrix in strictly
/// non-decreasing Hamming-distance order without mutating caller inputs (`#900`).
pub fn run_bounded_probe(
    ctx: &ProbeInputs<'_>,
    limit: usize,
    on_step: &mut dyn FnMut(usize, usize) -> ControlFlow<()>,
) -> ProbeReport {
    let include_hmac_key_variants = matches!(
        ctx.spec.algorithm,
        SignatureAlgorithm::Hmac { .. }
            | SignatureAlgorithm::Custom {
                secret_ref: Some(_),
                ..
            }
    );

    let baseline = ProbeVariant::from_spec(ctx.spec);
    let variants = enumerate_variants_by_hamming(&baseline, include_hmac_key_variants);
    let total_applicable = variants.len();

    let mut attempted = 0usize;
    let mut limit_reached = false;
    let mut cancelled = false;
    let mut matches = Vec::new();

    for (distance, variant) in variants {
        if attempted >= limit {
            limit_reached = attempted < total_applicable;
            break;
        }

        let (candidate_spec, candidate_ts) =
            apply_variant_to_spec(ctx.spec, &baseline, &variant, ctx.utc_millis);
        let req_ctx = SigningRequestContext {
            method: ctx.method,
            path: ctx.path,
            query: ctx.query,
            headers: ctx.headers,
            body: ctx.body,
            timestamp: &candidate_ts,
            nonce: ctx.nonce,
            variables: ctx.variables,
            extracted_fields: ctx.extracted,
        };

        if let Ok(computed) = CustomSignatureBuilder::build(&candidate_spec, &req_ctx, ctx.secret) {
            if constant_time_eq(
                computed.encoded_signature.as_bytes(),
                ctx.expected_signature.as_bytes(),
            ) {
                matches.push(ProbeMatch {
                    distance,
                    differing_dimensions: variant.deltas_from(&baseline, include_hmac_key_variants),
                });
            }
        }

        attempted += 1;
        if on_step(attempted, total_applicable).is_break() {
            cancelled = true;
            break;
        }
    }

    ProbeReport {
        attempted,
        total_applicable,
        limit,
        limit_reached,
        cancelled,
        matches,
    }
}

/// Static documentation entry for one `AR7.7` variation dimension (`#905`, `AR7.9`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VariationDimensionDoc {
    pub name: String,
    pub variants: Vec<String>,
    pub count: usize,
    pub description: String,
}

/// Returns the static 7-dimension `AR7.7` variation matrix documentation for in-app display.
pub fn variation_matrix_docs() -> Vec<VariationDimensionDoc> {
    vec![
        VariationDimensionDoc {
            name: "TimestampFormat".to_owned(),
            variants: TimestampVariant::ALL
                .iter()
                .map(|v| v.label().to_owned())
                .collect(),
            count: TimestampVariant::ALL.len(),
            description: "Unix seconds, Unix milliseconds, ISO-8601 UTC, or ISO-8601 +07:00."
                .to_owned(),
        },
        VariationDimensionDoc {
            name: "BodyFormat".to_owned(),
            variants: BodyVariant::ALL
                .iter()
                .map(|v| v.label().to_owned())
                .collect(),
            count: BodyVariant::ALL.len(),
            description: "Raw request body bytes vs lossless minified JSON.".to_owned(),
        },
        VariationDimensionDoc {
            name: "OutputEncoding".to_owned(),
            variants: EncodingVariant::ALL
                .iter()
                .map(|v| v.label().to_owned())
                .collect(),
            count: EncodingVariant::ALL.len(),
            description: "Lowercase hex, uppercase hex, standard Base64, or URL-safe Base64."
                .to_owned(),
        },
        VariationDimensionDoc {
            name: "TrailingNewline".to_owned(),
            variants: TrailingNewlineVariant::ALL
                .iter()
                .map(|v| v.label().to_owned())
                .collect(),
            count: TrailingNewlineVariant::ALL.len(),
            description: "No trailing newline, LF (\\n), or CRLF (\\r\\n) appended to signing string."
                .to_owned(),
        },
        VariationDimensionDoc {
            name: "HeaderCase".to_owned(),
            variants: HeaderCaseVariant::ALL
                .iter()
                .map(|v| v.label().to_owned())
                .collect(),
            count: HeaderCaseVariant::ALL.len(),
            description: "Header component values as-is vs lowercased.".to_owned(),
        },
        VariationDimensionDoc {
            name: "UrlEncoding".to_owned(),
            variants: UrlEncodeVariant::ALL
                .iter()
                .map(|v| v.label().to_owned())
                .collect(),
            count: UrlEncodeVariant::ALL.len(),
            description: "Path/query as-is, RFC 3986 (%20), or application/x-www-form-urlencoded (+)."
                .to_owned(),
        },
        VariationDimensionDoc {
            name: "HmacKeyEncoding".to_owned(),
            variants: HmacKeyVariant::ALL
                .iter()
                .map(|v| v.label().to_owned())
                .collect(),
            count: HmacKeyVariant::ALL.len(),
            description: "HMAC secret used as raw UTF-8/plain bytes vs Base64-decoded bytes (HMAC profiles only)."
                .to_owned(),
        },
    ]
}
