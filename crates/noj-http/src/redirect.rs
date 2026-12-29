//! HTTP redirect policy, method/body transitions, origin header stripping, and relative Location resolution (#501).

use noj_core::api::{EngineRequest, HttpTransportError};

use crate::http1::target::ParsedUrl;

/// Returns true for HTTP redirect status codes that may carry a `Location` header.
pub fn is_redirect_status(status: u16) -> bool {
    matches!(status, 301 | 302 | 303 | 307 | 308)
}

/// Finds the first `Location` header value (case-insensitive) in response headers.
pub fn find_location(headers: &[(String, String)]) -> Option<&str> {
    headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("location"))
        .map(|(_, v)| v.trim())
        .filter(|v| !v.is_empty())
}

/// Resolves a `Location` header (absolute, scheme-relative, root-relative, query-only, or path-relative)
/// against `base`.
pub fn resolve_location(base: &ParsedUrl, location: &str) -> Result<String, HttpTransportError> {
    if location.starts_with("http://") || location.starts_with("https://") {
        return Ok(location.to_owned());
    }
    if location.starts_with("//") {
        return Ok(format!("{}:{location}", base.scheme.as_str()));
    }
    let origin = format!("{}://{}", base.scheme.as_str(), base.authority());
    if location.starts_with('/') {
        return Ok(format!("{origin}{location}"));
    }
    if location.starts_with('?') {
        let base_path = base
            .raw_target
            .split_once('?')
            .map_or(base.raw_target.as_str(), |(p, _)| p);
        return Ok(format!("{origin}{base_path}{location}"));
    }

    // Path-relative reference: merge against base directory and normalize dot segments.
    let base_path = base
        .raw_target
        .split_once('?')
        .map_or(base.raw_target.as_str(), |(p, _)| p);
    let base_dir = match base_path.rfind('/') {
        Some(pos) => &base_path[..=pos],
        None => "/",
    };

    let (rel_path, rel_query) = match location.split_once('?') {
        Some((p, q)) => (p, Some(q)),
        None => (location, None),
    };

    let merged = format!("{base_dir}{rel_path}");
    let normalized = remove_dot_segments(&merged);
    match rel_query {
        Some(q) => Ok(format!("{origin}{normalized}?{q}")),
        None => Ok(format!("{origin}{normalized}")),
    }
}

fn remove_dot_segments(path: &str) -> String {
    let mut segments: Vec<&str> = Vec::new();
    let trailing_slash = path.ends_with('/') || path.ends_with("/.") || path.ends_with("/..");
    for seg in path.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                segments.pop();
            }
            other => segments.push(other),
        }
    }
    let mut out = String::from("/");
    out.push_str(&segments.join("/"));
    if trailing_slash && !out.ends_with('/') {
        out.push('/');
    }
    out
}

/// Mutates `req` in place for a redirect hop and returns the parsed next URL.
///
/// - `301` / `302` / `303`: switches method to `GET`, drops body and body-framing headers.
/// - `307` / `308`: preserves method and body.
/// - Cross-origin (`(scheme, host, port)` changed): strips `Authorization` and `Cookie`.
pub fn apply_redirect(
    req: &mut EngineRequest,
    current_url: &ParsedUrl,
    status: u16,
    location: &str,
) -> Result<ParsedUrl, HttpTransportError> {
    let resolved = resolve_location(current_url, location)?;
    let next_url = ParsedUrl::parse(&resolved)?;

    let cross_origin = current_url.origin() != next_url.origin();
    if cross_origin {
        req.headers.retain(|(k, _)| {
            !k.eq_ignore_ascii_case("authorization")
                && !k.eq_ignore_ascii_case("cookie")
                && !k.eq_ignore_ascii_case("host")
        });
    }

    if matches!(status, 301..=303) {
        req.method = "GET".to_owned();
        req.body.clear();
        req.headers.retain(|(k, _)| {
            !k.eq_ignore_ascii_case("content-length")
                && !k.eq_ignore_ascii_case("content-type")
                && !k.eq_ignore_ascii_case("transfer-encoding")
        });
    }

    req.url = resolved;
    Ok(next_url)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    #[test]
    fn resolves_relative_locations() {
        let base = ParsedUrl::parse("https://example.com:8443/a/b/c?x=1").unwrap();
        assert_eq!(
            resolve_location(&base, "/root?y=2").unwrap(),
            "https://example.com:8443/root?y=2"
        );
        assert_eq!(
            resolve_location(&base, "../d/e").unwrap(),
            "https://example.com:8443/a/d/e"
        );
        assert_eq!(
            resolve_location(&base, "?only=q").unwrap(),
            "https://example.com:8443/a/b/c?only=q"
        );
        assert_eq!(
            resolve_location(&base, "//other.test/p").unwrap(),
            "https://other.test/p"
        );
    }
}
