//! Deterministic signing component transforms (`#834`, `#835`, `#836`).

use base64::engine::general_purpose::{STANDARD as BASE64_STANDARD, URL_SAFE_NO_PAD};
use base64::Engine;
use thiserror::Error;

use crate::api::json_cst::minify_json_cst;
use crate::api::signing::model::{HashAlgo, TimestampFormat, TransformStep, UrlEncodeMode};
use crate::api::signing::signers::compute_hash;
use crate::api::vars::format_offset_millis;
use crate::time::format_utc_millis;

/// Error returned when a signing component transform fails (`E-SIG-005`).
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum TransformError {
    #[error("jsonMinify transform failed: {0}")]
    InvalidJson(String),
    #[error("hexDecode transform failed: {0}")]
    InvalidHex(String),
    #[error("formatTimestamp transform failed: {0}")]
    InvalidTimestamp(String),
    #[error("transform input is not valid UTF-8")]
    InvalidUtf8,
}

#[derive(Debug, Clone)]
enum TransformValue {
    Text(String),
    Bytes(Vec<u8>),
}

impl TransformValue {
    fn into_text(self) -> Result<String, TransformError> {
        match self {
            Self::Text(s) => Ok(s),
            Self::Bytes(b) => String::from_utf8(b).map_err(|_| TransformError::InvalidUtf8),
        }
    }

    fn as_bytes(&self) -> &[u8] {
        match self {
            Self::Text(s) => s.as_bytes(),
            Self::Bytes(b) => b.as_slice(),
        }
    }

    fn into_final_string(self) -> String {
        match self {
            Self::Text(s) => s,
            Self::Bytes(b) => hex_encode(&b, false),
        }
    }
}

pub(crate) fn hex_encode(bytes: &[u8], uppercase: bool) -> String {
    const LOWER: &[u8; 16] = b"0123456789abcdef";
    const UPPER: &[u8; 16] = b"0123456789ABCDEF";
    let table = if uppercase { UPPER } else { LOWER };
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(char::from(table[usize::from(b >> 4)]));
        out.push(char::from(table[usize::from(b & 0x0f)]));
    }
    out
}

pub(crate) fn hex_decode(input: &str) -> Result<Vec<u8>, TransformError> {
    let trimmed = input.trim();
    if !trimmed.len().is_multiple_of(2) {
        return Err(TransformError::InvalidHex(
            "odd number of hex characters".to_owned(),
        ));
    }
    let mut out = Vec::with_capacity(trimmed.len() / 2);
    let bytes = trimmed.as_bytes();
    for pair in bytes.as_chunks::<2>().0 {
        let hi = from_hex_digit(pair[0])?;
        let lo = from_hex_digit(pair[1])?;
        out.push((hi << 4) | lo);
    }
    Ok(out)
}

fn from_hex_digit(b: u8) -> Result<u8, TransformError> {
    match b {
        b'0'..=b'9' => Ok(b - b'0'),
        b'a'..=b'f' => Ok(b - b'a' + 10),
        b'A'..=b'F' => Ok(b - b'A' + 10),
        _ => Err(TransformError::InvalidHex(format!(
            "invalid hex byte 0x{b:02x}"
        ))),
    }
}

fn url_encode(bytes: &[u8], mode: UrlEncodeMode) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(bytes.len());
    for &b in bytes {
        let unreserved = b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~');
        if unreserved {
            out.push(char::from(b));
        } else if b == b' ' && mode == UrlEncodeMode::FormPlus {
            out.push('+');
        } else {
            out.push('%');
            out.push(char::from(HEX[usize::from(b >> 4)]));
            out.push(char::from(HEX[usize::from(b & 0x0f)]));
        }
    }
    out
}

fn parse_epoch_millis(raw: &str) -> Result<i64, TransformError> {
    let s = raw.trim();
    if let Ok(num) = s.parse::<i64>() {
        // Treat <= 10-digit values as epoch seconds, larger as epoch milliseconds.
        if (-9_999_999_999..=9_999_999_999).contains(&num) {
            return Ok(num.saturating_mul(1000));
        }
        return Ok(num);
    }
    parse_iso8601_to_millis(s)
        .ok_or_else(|| TransformError::InvalidTimestamp(format!("cannot parse timestamp '{s}'")))
}

/// Parses `YYYY-MM-DDTHH:MM:SS(.fff)?(Z|±HH:MM)` into UTC epoch milliseconds.
pub(crate) fn parse_iso8601_to_millis(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if b.len() < 20 || b[4] != b'-' || b[7] != b'-' || (b[10] != b'T' && b[10] != b't') {
        return None;
    }
    if b[13] != b':' || b[16] != b':' {
        return None;
    }
    let y: i64 = s[0..4].parse().ok()?;
    let m: u32 = s[5..7].parse().ok()?;
    let d: u32 = s[8..10].parse().ok()?;
    let hh: i64 = s[11..13].parse().ok()?;
    let mm: i64 = s[14..16].parse().ok()?;
    let ss: i64 = s[17..19].parse().ok()?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) || hh > 23 || mm > 59 || ss > 59 {
        return None;
    }
    let mut rest = &s[19..];
    let mut millis: i64 = 0;
    if let Some(after_dot) = rest.strip_prefix('.') {
        let frac_len = after_dot.bytes().take_while(u8::is_ascii_digit).count();
        if frac_len == 0 {
            return None;
        }
        let frac = &after_dot[..frac_len];
        let padded = match frac.len() {
            1 => format!("{frac}00"),
            2 => format!("{frac}0"),
            _ => frac[..3].to_owned(),
        };
        millis = padded.parse().ok()?;
        rest = &after_dot[frac_len..];
    }
    let offset_minutes: i64 = if rest == "Z" || rest == "z" {
        0
    } else if rest.len() == 6 && (rest.starts_with('+') || rest.starts_with('-')) {
        let sign: i64 = if rest.starts_with('-') { -1 } else { 1 };
        if rest.as_bytes()[3] != b':' {
            return None;
        }
        let oh: i64 = rest[1..3].parse().ok()?;
        let om: i64 = rest[4..6].parse().ok()?;
        if oh > 23 || om > 59 {
            return None;
        }
        sign * (oh * 60 + om)
    } else {
        return None;
    };

    // Days from civil date (H. Hinnant)
    let y_adj = y - i64::from(m <= 2);
    let era = y_adj.div_euclid(400);
    let yoe = (y_adj - era * 400) as u64;
    let m_u64 = u64::from(m);
    let d_u64 = u64::from(d);
    let doy = (153 * (if m_u64 > 2 { m_u64 - 3 } else { m_u64 + 9 }) + 2) / 5 + d_u64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe as i64 - 719_468;

    let local_ms = days
        .checked_mul(86_400_000)?
        .checked_add(hh * 3_600_000 + mm * 60_000 + ss * 1000 + millis)?;
    local_ms.checked_sub(offset_minutes * 60_000)
}

fn format_ts_value(utc_millis: i64, format: TimestampFormat, tz_offset_minutes: i32) -> String {
    match format {
        TimestampFormat::UnixSeconds => (utc_millis / 1000).to_string(),
        TimestampFormat::UnixMillis => utc_millis.to_string(),
        TimestampFormat::Iso8601Utc => format_utc_millis(utc_millis),
        TimestampFormat::Iso8601Offset => format_offset_millis(utc_millis, tz_offset_minutes),
    }
}

fn apply_one(val: TransformValue, step: &TransformStep) -> Result<TransformValue, TransformError> {
    match step {
        TransformStep::Trim => Ok(TransformValue::Text(val.into_text()?.trim().to_owned())),
        TransformStep::Lowercase => Ok(TransformValue::Text(val.into_text()?.to_lowercase())),
        TransformStep::Uppercase => Ok(TransformValue::Text(val.into_text()?.to_uppercase())),
        TransformStep::JsonMinify => {
            let text = val.into_text()?;
            let minified =
                minify_json_cst(&text).map_err(|e| TransformError::InvalidJson(e.to_string()))?;
            Ok(TransformValue::Text(minified))
        }
        TransformStep::Hash { algo } => {
            let digest = compute_hash(*algo, val.as_bytes());
            Ok(TransformValue::Bytes(digest))
        }
        TransformStep::HexEncode { uppercase } => {
            Ok(TransformValue::Text(hex_encode(val.as_bytes(), *uppercase)))
        }
        TransformStep::HexDecode => {
            let text = val.into_text()?;
            let bytes = hex_decode(&text)?;
            Ok(TransformValue::Bytes(bytes))
        }
        TransformStep::Base64Encode => {
            Ok(TransformValue::Text(BASE64_STANDARD.encode(val.as_bytes())))
        }
        TransformStep::Base64UrlEncode => {
            Ok(TransformValue::Text(URL_SAFE_NO_PAD.encode(val.as_bytes())))
        }
        TransformStep::UrlEncode { mode } => {
            Ok(TransformValue::Text(url_encode(val.as_bytes(), *mode)))
        }
        TransformStep::SortLines => {
            let text = val.into_text()?;
            let mut lines: Vec<&str> = text
                .split('\n')
                .map(|l| l.strip_suffix('\r').unwrap_or(l))
                .collect();
            lines.sort_unstable();
            Ok(TransformValue::Text(lines.join("\n")))
        }
        TransformStep::SortQueryParams => {
            let text = val.into_text()?;
            let mut pairs: Vec<(&str, Option<&str>)> = text
                .split('&')
                .filter(|s| !s.is_empty())
                .map(|part| match part.split_once('=') {
                    Some((k, v)) => (k, Some(v)),
                    None => (part, None),
                })
                .collect();
            pairs.sort_unstable_by(|a, b| a.0.cmp(b.0).then_with(|| a.1.cmp(&b.1)));
            let joined = pairs
                .into_iter()
                .map(|(k, v)| match v {
                    Some(val) => format!("{k}={val}"),
                    None => k.to_owned(),
                })
                .collect::<Vec<_>>()
                .join("&");
            Ok(TransformValue::Text(joined))
        }
        TransformStep::FormatTimestamp {
            format,
            tz_offset_minutes,
        } => {
            let text = val.into_text()?;
            let ms = parse_epoch_millis(&text)?;
            Ok(TransformValue::Text(format_ts_value(
                ms,
                *format,
                *tz_offset_minutes,
            )))
        }
        TransformStep::Join { separator } => {
            let text = val.into_text()?;
            let joined = text
                .split('\n')
                .map(|l| l.strip_suffix('\r').unwrap_or(l))
                .collect::<Vec<_>>()
                .join(separator);
            Ok(TransformValue::Text(joined))
        }
    }
}

/// Applies a single `TransformStep` to `input`.
pub fn apply_transform(input: &str, step: &TransformStep) -> Result<String, TransformError> {
    Ok(apply_one(TransformValue::Text(input.to_owned()), step)?.into_final_string())
}

/// Applies an ordered sequence of `TransformStep`s, keeping intermediate binary digests
/// intact across `Hash -> HexEncode` / `Hash -> Base64Encode` chains.
pub fn apply_transforms(input: &str, steps: &[TransformStep]) -> Result<String, TransformError> {
    let mut current = TransformValue::Text(input.to_owned());
    for step in steps {
        current = apply_one(current, step)?;
    }
    Ok(current.into_final_string())
}

/// Helper to check whether a transform chain includes a cryptographic `Hash` step.
pub fn chain_has_hash(steps: &[TransformStep]) -> bool {
    steps.iter().any(|s| {
        matches!(
            s,
            TransformStep::Hash {
                algo: HashAlgo::Md5
                    | HashAlgo::Sha1
                    | HashAlgo::Sha256
                    | HashAlgo::Sha384
                    | HashAlgo::Sha512
            }
        )
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn json_minify_hash_hex_pipeline_preserves_raw_numbers() {
        let body = "{\n  \"id\": 9007199254740993,\n  \"amount\": 1.00\n}";
        let minified = apply_transform(body, &TransformStep::JsonMinify).unwrap();
        assert_eq!(minified, r#"{"id":9007199254740993,"amount":1.00}"#);

        let hashed = apply_transforms(
            body,
            &[
                TransformStep::JsonMinify,
                TransformStep::Hash {
                    algo: HashAlgo::Sha256,
                },
                TransformStep::HexEncode { uppercase: false },
                TransformStep::Lowercase,
            ],
        )
        .unwrap();
        assert_eq!(hashed.len(), 64);
        assert!(hashed
            .chars()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()));
    }

    #[test]
    fn url_encode_modes_and_sorting_and_timestamp() {
        assert_eq!(
            apply_transform(
                "hello world/a+b",
                &TransformStep::UrlEncode {
                    mode: UrlEncodeMode::Rfc3986
                }
            )
            .unwrap(),
            "hello%20world%2Fa%2Bb"
        );
        assert_eq!(
            apply_transform(
                "hello world",
                &TransformStep::UrlEncode {
                    mode: UrlEncodeMode::FormPlus
                }
            )
            .unwrap(),
            "hello+world"
        );
        assert_eq!(
            apply_transform("b=2&a=3&a=1", &TransformStep::SortQueryParams).unwrap(),
            "a=1&a=3&b=2"
        );
        assert_eq!(
            apply_transform("c\r\na\nb", &TransformStep::SortLines).unwrap(),
            "a\nb\nc"
        );
        assert_eq!(
            apply_transform(
                "a\nb\nc",
                &TransformStep::Join {
                    separator: ":".to_owned()
                }
            )
            .unwrap(),
            "a:b:c"
        );
        assert_eq!(
            apply_transform(
                "2026-10-13T03:00:00Z",
                &TransformStep::FormatTimestamp {
                    format: TimestampFormat::Iso8601Offset,
                    tz_offset_minutes: 420,
                }
            )
            .unwrap(),
            "2026-10-13T10:00:00+07:00"
        );
    }

    #[test]
    fn hex_decode_then_base64_encode() {
        let out = apply_transforms(
            "48656c6c6f",
            &[TransformStep::HexDecode, TransformStep::Base64Encode],
        )
        .unwrap();
        assert_eq!(out, "SGVsbG8=");
    }
}
