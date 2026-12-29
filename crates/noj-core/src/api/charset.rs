//! Pure-Rust HTTP response charset decoder (#536).

/// Decoded response text along with resolved charset and lossiness indicator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedText {
    pub text: String,
    pub charset: String,
    pub lossy: bool,
}

/// Decodes raw response bytes using optional explicit override, BOM, `Content-Type`
/// `charset=` parameter, or UTF-8 lossy fallback.
pub fn decode_response_text(
    bytes: &[u8],
    content_type: Option<&str>,
    override_charset: Option<&str>,
) -> DecodedText {
    let explicit = override_charset
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(normalize_charset);

    let resolved = if let Some(cs) = explicit {
        cs
    } else if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        "utf-8".to_owned()
    } else if bytes.starts_with(&[0xFF, 0xFE]) {
        "utf-16le".to_owned()
    } else if bytes.starts_with(&[0xFE, 0xFF]) {
        "utf-16be".to_owned()
    } else if let Some(ct_cs) = content_type.and_then(extract_charset_param) {
        normalize_charset(&ct_cs)
    } else {
        "utf-8".to_owned()
    };

    match resolved.as_str() {
        "utf-8" => decode_utf8(bytes),
        "utf-16le" => decode_utf16(bytes, false),
        "utf-16be" => decode_utf16(bytes, true),
        "utf-16" => {
            if bytes.starts_with(&[0xFE, 0xFF]) {
                decode_utf16(bytes, true)
            } else {
                decode_utf16(bytes, false)
            }
        }
        "iso-8859-1" => decode_iso_8859_1(bytes),
        "windows-1252" => decode_windows_1252(bytes),
        _ => decode_utf8(bytes),
    }
}

fn extract_charset_param(content_type: &str) -> Option<String> {
    for part in content_type.split(';').skip(1) {
        let trimmed = part.trim();
        let (key, val) = trimmed.split_once('=')?;
        if key.trim().eq_ignore_ascii_case("charset") {
            let cleaned = val.trim().trim_matches('"').trim_matches('\'').trim();
            if !cleaned.is_empty() {
                return Some(cleaned.to_owned());
            }
        }
    }
    None
}

fn normalize_charset(raw: &str) -> String {
    let lower = raw.trim().to_ascii_lowercase();
    match lower.as_str() {
        "utf8" | "utf-8" | "us-ascii" | "ascii" => "utf-8".to_owned(),
        "utf16le" | "utf-16le" => "utf-16le".to_owned(),
        "utf16be" | "utf-16be" => "utf-16be".to_owned(),
        "utf16" | "utf-16" => "utf-16".to_owned(),
        "iso-8859-1" | "iso8859-1" | "iso_8859-1" | "latin1" | "latin-1" => "iso-8859-1".to_owned(),
        "windows-1252" | "cp1252" | "win-1252" | "x-cp1252" => "windows-1252".to_owned(),
        other => other.to_owned(),
    }
}

fn decode_utf8(bytes: &[u8]) -> DecodedText {
    let body = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    match std::str::from_utf8(body) {
        Ok(s) => DecodedText {
            text: s.to_owned(),
            charset: "utf-8".to_owned(),
            lossy: false,
        },
        Err(_) => DecodedText {
            text: String::from_utf8_lossy(body).into_owned(),
            charset: "utf-8".to_owned(),
            lossy: true,
        },
    }
}

fn decode_utf16(bytes: &[u8], big_endian: bool) -> DecodedText {
    let body = if big_endian {
        bytes.strip_prefix(&[0xFE, 0xFF]).unwrap_or(bytes)
    } else {
        bytes.strip_prefix(&[0xFF, 0xFE]).unwrap_or(bytes)
    };

    let (pairs, remainder) = body.as_chunks::<2>();
    let mut units = Vec::with_capacity(pairs.len());
    for &pair in pairs {
        let u = if big_endian {
            u16::from_be_bytes(pair)
        } else {
            u16::from_le_bytes(pair)
        };
        units.push(u);
    }

    let mut lossy = !remainder.is_empty();
    let mut text = String::with_capacity(units.len());
    for decoded in char::decode_utf16(units) {
        match decoded {
            Ok(ch) => text.push(ch),
            Err(_) => {
                lossy = true;
                text.push('\u{FFFD}');
            }
        }
    }
    if !remainder.is_empty() {
        text.push('\u{FFFD}');
    }

    DecodedText {
        text,
        charset: if big_endian { "utf-16be" } else { "utf-16le" }.to_owned(),
        lossy,
    }
}

fn decode_iso_8859_1(bytes: &[u8]) -> DecodedText {
    let text: String = bytes.iter().map(|&b| char::from(b)).collect();
    DecodedText {
        text,
        charset: "iso-8859-1".to_owned(),
        lossy: false,
    }
}

/// WHATWG Windows-1252 mapping for `0x80..=0x9F`.
const WIN1252_HIGH: [char; 32] = [
    '\u{20AC}', '\u{0081}', '\u{201A}', '\u{0192}', '\u{201E}', '\u{2026}', '\u{2020}', '\u{2021}',
    '\u{02C6}', '\u{2030}', '\u{0160}', '\u{2039}', '\u{0152}', '\u{008D}', '\u{017D}', '\u{008F}',
    '\u{0090}', '\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}', '\u{2022}', '\u{2013}', '\u{2014}',
    '\u{02DC}', '\u{2122}', '\u{0161}', '\u{203A}', '\u{0153}', '\u{009D}', '\u{017E}', '\u{0178}',
];

fn decode_windows_1252(bytes: &[u8]) -> DecodedText {
    let text: String = bytes
        .iter()
        .map(|&b| {
            if (0x80..=0x9F).contains(&b) {
                WIN1252_HIGH[usize::from(b - 0x80)]
            } else {
                char::from(b)
            }
        })
        .collect();
    DecodedText {
        text,
        charset: "windows-1252".to_owned(),
        lossy: false,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn strips_utf8_bom() {
        let mut bytes = vec![0xEF, 0xBB, 0xBF];
        bytes.extend_from_slice("hello".as_bytes());
        let d = decode_response_text(&bytes, None, None);
        assert_eq!(d.text, "hello");
        assert_eq!(d.charset, "utf-8");
        assert!(!d.lossy);
    }

    #[test]
    fn decodes_utf16le_and_be_with_bom() {
        let le = [0xFF, 0xFE, b'H', 0x00, b'i', 0x00];
        let d_le = decode_response_text(&le, None, None);
        assert_eq!(d_le.text, "Hi");
        assert_eq!(d_le.charset, "utf-16le");
        assert!(!d_le.lossy);

        let be = [0xFE, 0xFF, 0x00, b'O', 0x00, b'K'];
        let d_be = decode_response_text(&be, None, None);
        assert_eq!(d_be.text, "OK");
        assert_eq!(d_be.charset, "utf-16be");
        assert!(!d_be.lossy);
    }

    #[test]
    fn decodes_windows_1252_and_iso_8859_1() {
        // 0x80 = Euro sign in Windows-1252, 0xE9 = é
        let d_win = decode_response_text(
            &[0x80, 0xE9],
            Some("text/plain; charset=windows-1252"),
            None,
        );
        assert_eq!(d_win.text, "€é");
        assert_eq!(d_win.charset, "windows-1252");
        assert!(!d_win.lossy);

        let d_iso = decode_response_text(&[0xE9], None, Some("ISO-8859-1"));
        assert_eq!(d_iso.text, "é");
        assert_eq!(d_iso.charset, "iso-8859-1");
        assert!(!d_iso.lossy);
    }

    #[test]
    fn falls_back_to_lossy_utf8() {
        let d = decode_response_text(&[b'a', 0xFF, b'b'], None, None);
        assert_eq!(d.text, "a\u{FFFD}b");
        assert_eq!(d.charset, "utf-8");
        assert!(d.lossy);
    }
}
