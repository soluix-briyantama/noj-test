//! Bidirectional URL <-> query parameter table synchronization (#765).

use crate::api::schema::KeyValueRow;

/// Parses the query string of `url` into `KeyValueRow` entries, preserving
/// parameter order, duplicate keys, valueless keys (`?flag`), and `{{...}}`
/// template tokens verbatim.
pub fn parse_query_params(url: &str) -> Vec<KeyValueRow> {
    let before_fragment = match url.find('#') {
        Some(pos) => &url[..pos],
        None => url,
    };

    let Some((_, query)) = before_fragment.split_once('?') else {
        return Vec::new();
    };
    if query.is_empty() {
        return Vec::new();
    }

    let mut rows = Vec::new();
    for pair in query.split('&') {
        if pair.is_empty() {
            continue;
        }
        match pair.split_once('=') {
            Some((k, v)) => rows.push(KeyValueRow::new(k, v)),
            None => rows.push(KeyValueRow::new(pair, "")),
        }
    }
    rows
}

/// Rebuilds the query string of `url` from enabled `rows` (skipping disabled
/// rows), preserving order, duplicate keys, valueless keys, `{{...}}` tokens,
/// and any `#fragment` without re-normalizing the base/path bytes.
pub fn sync_query_params_to_url(url: &str, rows: &[KeyValueRow]) -> String {
    let (before_fragment, fragment) = match url.find('#') {
        Some(pos) => (&url[..pos], &url[pos..]),
        None => (url, ""),
    };

    let base = match before_fragment.find('?') {
        Some(pos) => &before_fragment[..pos],
        None => before_fragment,
    };

    let mut out = String::with_capacity(url.len());
    out.push_str(base);

    let mut wrote_any = false;
    for row in rows {
        if !row.enabled || (row.key.is_empty() && row.value.is_empty()) {
            continue;
        }
        out.push(if wrote_any { '&' } else { '?' });
        wrote_any = true;
        out.push_str(&row.key);
        if !row.value.is_empty() {
            out.push('=');
            out.push_str(&row.value);
        }
    }

    out.push_str(fragment);
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn parses_order_duplicates_valueless_and_templates() {
        let url = "https://api.example.com/v1/items?tag=a&flag&tag=b&q={{searchTerm}}#results";
        let rows = parse_query_params(url);
        assert_eq!(
            rows,
            vec![
                KeyValueRow::new("tag", "a"),
                KeyValueRow::new("flag", ""),
                KeyValueRow::new("tag", "b"),
                KeyValueRow::new("q", "{{searchTerm}}"),
            ]
        );
    }

    #[test]
    fn syncs_enabled_rows_preserving_raw_path_and_fragment() {
        let url = "https://api.example.com/a%2Fb/../raw?old=1#frag-1";
        let mut disabled = KeyValueRow::new("skip", "yes");
        disabled.enabled = false;
        let rows = vec![
            KeyValueRow::new("tag", "a"),
            disabled,
            KeyValueRow::new("flag", ""),
            KeyValueRow::new("tag", "b"),
            KeyValueRow::new("token", "{{tok}}"),
        ];

        assert_eq!(
            sync_query_params_to_url(url, &rows),
            "https://api.example.com/a%2Fb/../raw?tag=a&flag&tag=b&token={{tok}}#frag-1"
        );
    }

    #[test]
    fn omits_question_mark_when_all_rows_disabled_or_empty() {
        let mut disabled = KeyValueRow::new("a", "1");
        disabled.enabled = false;
        assert_eq!(
            sync_query_params_to_url("https://x.test/p?a=1#h", &[disabled]),
            "https://x.test/p#h"
        );
        assert!(parse_query_params("https://x.test/p#h").is_empty());
        assert!(parse_query_params("https://x.test/p?#h").is_empty());
    }
}
