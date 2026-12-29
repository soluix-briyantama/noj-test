//! Content-Type header precedence resolution (#525).

use crate::api::schema::KeyValueRow;

/// Resolves whether a body format's default `Content-Type` should be applied.
///
/// If any enabled user header matches `Content-Type` case-insensitively,
/// returns `None` so the caller preserves the user's manual header untouched.
/// Otherwise returns `format_default` (when non-empty).
pub fn resolve_content_type(
    headers: &[KeyValueRow],
    format_default: Option<&str>,
) -> Option<String> {
    let has_manual = headers
        .iter()
        .any(|h| h.enabled && h.key.trim().eq_ignore_ascii_case("content-type"));

    if has_manual {
        return None;
    }

    format_default
        .filter(|ct| !ct.trim().is_empty())
        .map(str::to_owned)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn returns_default_when_no_enabled_user_content_type() {
        let mut disabled_ct = KeyValueRow::new("Content-Type", "text/custom");
        disabled_ct.enabled = false;
        let headers = vec![KeyValueRow::new("Accept", "application/json"), disabled_ct];

        assert_eq!(
            resolve_content_type(&headers, Some("application/json")),
            Some("application/json".to_owned())
        );
        assert_eq!(resolve_content_type(&headers, None), None);
    }

    #[test]
    fn suppresses_default_when_enabled_user_header_matches_case_insensitively() {
        let headers = vec![KeyValueRow::new(
            "cOnTeNt-TyPe",
            "application/merge-patch+json",
        )];
        assert_eq!(
            resolve_content_type(&headers, Some("application/json")),
            None
        );
    }
}
