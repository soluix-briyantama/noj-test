//! HTTP method catalog and RFC 9110 uppercase token validation (#517).

/// Standard HTTP/1.1 & RFC 9110 methods.
pub const STANDARD_HTTP_METHODS: [&str; 9] = [
    "GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS", "TRACE", "CONNECT",
];

/// Validates and normalizes an HTTP method name.
///
/// Trims surrounding whitespace and accepts any standard or custom RFC 9110
/// uppercase token (`!#$%&'*+-.^_`|~0-9A-Z`). Rejects empty values, lowercase
/// letters, internal whitespace, control characters, and non-token delimiters.
pub fn validate_http_method(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("HTTP method must not be empty".to_owned());
    }

    for (idx, ch) in trimmed.char_indices() {
        if !is_uppercase_rfc9110_tchar(ch) {
            return Err(format!(
                "invalid character {:?} at byte {idx} in HTTP method '{trimmed}'; \
                 expected RFC 9110 uppercase token",
                ch
            ));
        }
    }

    Ok(trimmed.to_owned())
}

fn is_uppercase_rfc9110_tchar(ch: char) -> bool {
    matches!(
        ch,
        'A'..='Z'
            | '0'..='9'
            | '!'
            | '#'
            | '$'
            | '%'
            | '&'
            | '\''
            | '*'
            | '+'
            | '-'
            | '.'
            | '^'
            | '_'
            | '`'
            | '|'
            | '~'
    )
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn accepts_all_standard_methods() {
        for m in STANDARD_HTTP_METHODS {
            assert_eq!(validate_http_method(m).unwrap(), m);
        }
    }

    #[test]
    fn trims_outer_whitespace_and_accepts_custom_rfc9110_tokens() {
        assert_eq!(validate_http_method("  GET  ").unwrap(), "GET");
        assert_eq!(validate_http_method("PROPFIND").unwrap(), "PROPFIND");
        assert_eq!(validate_http_method("M-SEARCH").unwrap(), "M-SEARCH");
        assert_eq!(
            validate_http_method("X_CUSTOM.1+!#$%&'*^`|~").unwrap(),
            "X_CUSTOM.1+!#$%&'*^`|~"
        );
    }

    #[test]
    fn rejects_empty_lowercase_spaces_control_and_delimiters() {
        assert!(validate_http_method("").is_err());
        assert!(validate_http_method("   ").is_err());
        assert!(validate_http_method("get").is_err());
        assert!(validate_http_method("Get").is_err());
        assert!(validate_http_method("GET POST").is_err());
        assert!(validate_http_method("GET\tPOST").is_err());
        assert!(validate_http_method("GET\n").is_ok()); // trimmed outer whitespace
        assert!(validate_http_method("G\x00ET").is_err());
        assert!(validate_http_method("G\r\nET").is_err());
        assert!(validate_http_method("GET/1").is_err());
        assert!(validate_http_method("GET:1").is_err());
        assert!(validate_http_method("GÉT").is_err());
    }
}
