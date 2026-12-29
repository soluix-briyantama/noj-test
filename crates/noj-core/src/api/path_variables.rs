//! Path-segment variable extraction (`:name`) and RFC 3986 substitution (#519).

use std::collections::BTreeMap;

/// Extracts unique `:name` path segment variables (`:[A-Za-z_][A-Za-z0-9_]*`)
/// from the path portion of `url` in first-seen order.
///
/// Never matches `:port` digits in the authority, query parameters, fragments,
/// or `{{var}}` template placeholders.
pub fn extract_path_variables(url: &str) -> Vec<String> {
    let (_, path, _) = split_url_path(url);
    let mut vars = Vec::new();

    for segment in path.split('/') {
        if let Some(name) = parse_path_var_segment(segment) {
            if !vars.iter().any(|existing: &String| existing == name) {
                vars.push(name.to_owned());
            }
        }
    }

    vars
}

/// Substitutes each `:name` path segment in the path portion of `url` using
/// RFC 3986 path-segment percent-encoding.
///
/// Variables not present in `values` are left untouched. Authority, query
/// string, and fragment bytes are preserved verbatim.
pub fn substitute_path_variables(url: &str, values: &BTreeMap<String, String>) -> String {
    let (prefix, path, suffix) = split_url_path(url);
    if path.is_empty() {
        return url.to_owned();
    }

    let mut out = String::with_capacity(url.len());
    out.push_str(prefix);

    for (idx, segment) in path.split('/').enumerate() {
        if idx > 0 {
            out.push('/');
        }
        if let Some(name) = parse_path_var_segment(segment) {
            if let Some(val) = values.get(name) {
                percent_encode_path_segment(val, &mut out);
                continue;
            }
        }
        out.push_str(segment);
    }

    out.push_str(suffix);
    out
}

/// Splits `url` into `(prefix, path, suffix)` where:
/// - `prefix` is scheme + authority (or empty for path-only URLs),
/// - `path` is the path portion starting with `/` (or empty if no path),
/// - `suffix` is the query and/or fragment starting at the first `?` or `#`.
fn split_url_path(url: &str) -> (&str, &str, &str) {
    let (before_qf, suffix) = match url.find(['?', '#']) {
        Some(pos) => (&url[..pos], &url[pos..]),
        None => (url, ""),
    };

    if let Some(scheme_end) = before_qf.find("://") {
        let after_scheme = scheme_end + 3;
        return match before_qf[after_scheme..].find('/') {
            Some(rel_slash) => {
                let slash = after_scheme + rel_slash;
                (&before_qf[..slash], &before_qf[slash..], suffix)
            }
            None => (before_qf, "", suffix),
        };
    }

    if before_qf.starts_with('/') {
        return ("", before_qf, suffix);
    }

    match before_qf.find('/') {
        Some(slash) => (&before_qf[..slash], &before_qf[slash..], suffix),
        None => (before_qf, "", suffix),
    }
}

fn parse_path_var_segment(segment: &str) -> Option<&str> {
    let name = segment.strip_prefix(':')?;
    let mut bytes = name.bytes();
    let first = bytes.next()?;
    if !(first.is_ascii_alphabetic() || first == b'_') {
        return None;
    }
    if bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        Some(name)
    } else {
        None
    }
}

/// Encodes `input` for safe inclusion in an RFC 3986 path segment.
/// Leaves RFC 3986 unreserved characters (`ALPHA / DIGIT / "-" / "." / "_" / "~"`)
/// untouched and percent-encodes all other UTF-8 bytes with uppercase hex.
fn percent_encode_path_segment(input: &str, out: &mut String) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    for b in input.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0x0F) as usize] as char);
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn extracts_path_variables_only_from_path_portion() {
        let url = "https://api.example.com:8080/orgs/:org_id/users/:userId/items/:org_id?filter=:not_a_var#section/:nope";
        assert_eq!(extract_path_variables(url), vec!["org_id", "userId"]);
    }

    #[test]
    fn ignores_port_template_vars_and_non_identifier_segments() {
        assert!(extract_path_variables("http://localhost:3000").is_empty());
        assert!(extract_path_variables("{{baseUrl}}/{{version}}/items/:123/a:b").is_empty());
        assert_eq!(
            extract_path_variables("{{baseUrl}}/users/:_id2/profile"),
            vec!["_id2"]
        );
    }

    #[test]
    fn substitutes_with_rfc3986_path_segment_encoding() {
        let mut values = BTreeMap::new();
        values.insert("org".to_owned(), "acme/corp 1".to_owned());
        values.insert("id".to_owned(), "café?x#y%z".to_owned());

        let url = "https://example.com:8443/orgs/:org/users/:id/posts/:missing?keep=:org#:id";
        let resolved = substitute_path_variables(url, &values);
        assert_eq!(
            resolved,
            "https://example.com:8443/orgs/acme%2Fcorp%201/users/caf%C3%A9%3Fx%23y%25z/posts/:missing?keep=:org#:id"
        );
    }

    #[test]
    fn preserves_unreserved_characters_unencoded() {
        let mut values = BTreeMap::new();
        values.insert("slug".to_owned(), "A-z_0.9~".to_owned());
        assert_eq!(
            substitute_path_variables("https://x.test/p/:slug", &values),
            "https://x.test/p/A-z_0.9~"
        );
    }
}
