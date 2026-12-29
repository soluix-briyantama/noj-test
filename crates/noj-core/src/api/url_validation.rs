//! Request URL validation allowing `{{...}}` variable placeholders (#518).

/// Validates a raw request URL string before variable resolution.
///
/// Allows `{{...}}` variable placeholders anywhere (scheme, host, port, path,
/// query, fragment) while rejecting empty strings, whitespace, control
/// characters, unclosed placeholders, and missing hosts when no leading
/// `{{...}}` placeholder is present.
pub fn validate_request_url(raw: &str) -> Result<(), String> {
    if raw.is_empty() {
        return Err("request URL must not be empty".to_owned());
    }

    for (idx, ch) in raw.char_indices() {
        if ch.is_control() || ch.is_whitespace() {
            return Err(format!(
                "request URL contains forbidden whitespace or control character {:?} at byte {idx}",
                ch
            ));
        }
    }

    validate_template_braces(raw)?;

    // Split off query and fragment to inspect scheme + authority.
    let before_qf = match raw.find(['?', '#']) {
        Some(pos) => &raw[..pos],
        None => raw,
    };

    if let Some((scheme, rest)) = before_qf.split_once("://") {
        validate_scheme(scheme)?;
        let authority = match rest.find('/') {
            Some(pos) => &rest[..pos],
            None => rest,
        };
        validate_authority(authority)?;
        return Ok(());
    }

    // No `://`: allowed when starting with a leading `{{...}}` placeholder
    // (which may expand to scheme + host) or when a non-empty host authority
    // precedes any `/`.
    if before_qf.starts_with("{{") {
        return Ok(());
    }

    if before_qf.is_empty() || before_qf.starts_with(['/', ':']) {
        return Err("request URL is missing a host".to_owned());
    }

    let authority = match before_qf.find('/') {
        Some(pos) => &before_qf[..pos],
        None => before_qf,
    };
    validate_authority(authority)
}

fn validate_template_braces(raw: &str) -> Result<(), String> {
    let bytes = raw.as_bytes();
    let mut i = 0;
    while i + 1 < bytes.len() {
        if bytes[i] == b'{' && bytes[i + 1] == b'{' {
            let start = i + 2;
            let Some(rel_end) = raw[start..].find("}}") else {
                return Err(format!(
                    "unclosed variable placeholder `{{{{` at byte {i} in request URL"
                ));
            };
            if rel_end == 0 {
                return Err(format!(
                    "empty variable placeholder `{{{{}}}}` at byte {i} in request URL"
                ));
            }
            i = start + rel_end + 2;
        } else {
            i += 1;
        }
    }
    Ok(())
}

fn validate_scheme(scheme: &str) -> Result<(), String> {
    if scheme.is_empty() {
        return Err("request URL has an empty scheme before '://'".to_owned());
    }
    if scheme.contains("{{") {
        return Ok(());
    }
    let mut chars = scheme.chars();
    let Some(first) = chars.next() else {
        return Err("request URL has an empty scheme".to_owned());
    };
    if !first.is_ascii_alphabetic() {
        return Err(format!("invalid URL scheme '{scheme}'"));
    }
    if !chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.')) {
        return Err(format!("invalid URL scheme '{scheme}'"));
    }
    Ok(())
}

fn validate_authority(authority: &str) -> Result<(), String> {
    if authority.is_empty() {
        return Err("request URL is missing a host".to_owned());
    }

    // Strip optional userinfo (`user:pass@`).
    let host_port = match authority.rsplit_once('@') {
        Some((_, hp)) => hp,
        None => authority,
    };

    if host_port.is_empty() {
        return Err("request URL is missing a host".to_owned());
    }

    // IPv6 literal `[::1]` or `[::1]:8080`.
    if let Some(after_open) = host_port.strip_prefix('[') {
        let Some((ipv6, rest)) = after_open.split_once(']') else {
            return Err("unclosed IPv6 bracket '[' in request URL host".to_owned());
        };
        if ipv6.is_empty() {
            return Err("request URL has an empty IPv6 host".to_owned());
        }
        if let Some(port) = rest.strip_prefix(':') {
            validate_port(port)?;
        } else if !rest.is_empty() {
            return Err(format!("invalid characters after IPv6 host: '{rest}'"));
        }
        return Ok(());
    }

    // Split optional `:port` (only outside `{{...}}`).
    if let Some(colon_idx) = rfind_colon_outside_braces(host_port) {
        let host = &host_port[..colon_idx];
        let port = &host_port[colon_idx + 1..];
        if host.is_empty() {
            return Err("request URL is missing a host".to_owned());
        }
        validate_port(port)?;
        return Ok(());
    }

    Ok(())
}

fn validate_port(port: &str) -> Result<(), String> {
    if port.is_empty() {
        return Err("request URL has an empty port after ':'".to_owned());
    }
    if port.contains("{{") {
        return Ok(());
    }
    if !port.bytes().all(|b| b.is_ascii_digit()) {
        return Err(format!("invalid port '{port}' in request URL"));
    }
    Ok(())
}

fn rfind_colon_outside_braces(s: &str) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut i = 0;
    let mut last_colon = None;
    while i < bytes.len() {
        if i + 1 < bytes.len() && bytes[i] == b'{' && bytes[i + 1] == b'{' {
            if let Some(rel) = s[i + 2..].find("}}") {
                i = i + 2 + rel + 2;
                continue;
            }
        }
        if bytes[i] == b':' {
            last_colon = Some(i);
        }
        i += 1;
    }
    last_colon
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn accepts_standard_urls_and_template_placeholders() {
        assert!(validate_request_url("https://api.example.com/v1/users").is_ok());
        assert!(validate_request_url("http://localhost:8080/health?ok=1#top").is_ok());
        assert!(validate_request_url("https://[::1]:8443/v1").is_ok());
        assert!(validate_request_url("{{baseUrl}}").is_ok());
        assert!(validate_request_url("{{baseUrl}}/v1/users?limit={{limit}}").is_ok());
        assert!(validate_request_url("{{scheme}}://{{host}}:{{port}}/{{path}}?a={{b}}").is_ok());
        assert!(validate_request_url("https://{{host}}/items/:id").is_ok());
        assert!(validate_request_url("https://api.example.com:{{port}}/users").is_ok());
        assert!(validate_request_url("example.com/api").is_ok());
    }

    #[test]
    fn rejects_empty_whitespace_control_chars_and_missing_host() {
        assert!(validate_request_url("").is_err());
        assert!(validate_request_url("   ").is_err());
        assert!(validate_request_url("https://api.example.com/my users").is_err());
        assert!(validate_request_url("https://api.example.com/users\n").is_err());
        assert!(validate_request_url("https://api.example.com/users\t").is_err());
        assert!(validate_request_url("https://api.example.com/users\x00").is_err());
        assert!(validate_request_url("https://").is_err());
        assert!(validate_request_url("https:///users").is_err());
        assert!(validate_request_url("https://:8080/users").is_err());
        assert!(validate_request_url("https://user@/users").is_err());
        assert!(validate_request_url("{{scheme}}://").is_err());
        assert!(validate_request_url("/relative/path").is_err());
        assert!(validate_request_url("?only=query").is_err());
        assert!(validate_request_url(":8080/path").is_err());
        assert!(validate_request_url("123://example.com").is_err());
        assert!(validate_request_url("https://example.com:abc/path").is_err());
        assert!(validate_request_url("https://example.com/{{unclosed").is_err());
        assert!(validate_request_url("https://example.com/{{}}").is_err());
    }
}
