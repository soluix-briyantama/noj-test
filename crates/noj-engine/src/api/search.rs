//! Unified Web + API quick-search ranking engine (#743).

/// Category of an indexed workspace item in unified search.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SearchItemKind {
    WebTest,
    WebSuite,
    WebElement,
    ApiCollection,
    ApiRequest,
    ApiEnvironment,
    ApiVariable,
    ApiHistory,
}

/// Single searchable Web or API item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchEntry {
    pub id: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub kind: SearchItemKind,
    pub path_or_ref: String,
}

/// Ranked search hit returned by `unified_search`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchHit {
    pub entry: SearchEntry,
    pub score: u32,
}

fn score_field(field: &str, needle: &str, exact: u32, prefix: u32, substring: u32) -> Option<u32> {
    let lower = field.to_lowercase();
    if lower == needle {
        return Some(exact);
    }
    if lower.starts_with(needle) {
        return Some(prefix);
    }
    lower.find(needle).map(|pos| {
        let penalty = u32::try_from(pos).unwrap_or(u32::MAX).min(99);
        substring.saturating_sub(penalty)
    })
}

fn score_entry(entry: &SearchEntry, needle: &str) -> Option<u32> {
    let mut best = score_field(&entry.title, needle, 1000, 800, 600);
    if let Some(sub) = entry.subtitle.as_deref() {
        if let Some(s) = score_field(sub, needle, 450, 400, 300) {
            best = Some(best.map_or(s, |cur| cur.max(s)));
        }
    }
    if let Some(s) = score_field(&entry.path_or_ref, needle, 250, 200, 100) {
        best = Some(best.map_or(s, |cur| cur.max(s)));
    }
    best
}

/// Searches across Web and API entries, ranking exact match > prefix match > substring match
/// (case-insensitive) and returning up to `limit` hits.
pub fn unified_search(entries: &[SearchEntry], query: &str, limit: usize) -> Vec<SearchHit> {
    let needle = query.trim().to_lowercase();
    if limit == 0 || needle.is_empty() {
        return Vec::new();
    }

    let mut hits: Vec<SearchHit> = entries
        .iter()
        .filter_map(|entry| {
            score_entry(entry, &needle).map(|score| SearchHit {
                entry: entry.clone(),
                score,
            })
        })
        .collect();

    hits.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| a.entry.title.len().cmp(&b.entry.title.len()))
            .then_with(|| {
                a.entry
                    .title
                    .to_lowercase()
                    .cmp(&b.entry.title.to_lowercase())
            })
            .then_with(|| a.entry.id.cmp(&b.entry.id))
    });
    hits.truncate(limit);
    hits
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn entry(
        id: &str,
        title: &str,
        subtitle: Option<&str>,
        kind: SearchItemKind,
        path_or_ref: &str,
    ) -> SearchEntry {
        SearchEntry {
            id: id.into(),
            title: title.into(),
            subtitle: subtitle.map(str::to_owned),
            kind,
            path_or_ref: path_or_ref.into(),
        }
    }

    #[test]
    fn ranks_exact_over_prefix_over_substring_across_web_and_api() {
        let entries = vec![
            entry(
                "sub-web",
                "Check Login Flow",
                Some("Web smoke test"),
                SearchItemKind::WebTest,
                "tests/check_login.yml",
            ),
            entry(
                "prefix-api",
                "Login Request",
                Some("POST /auth/login"),
                SearchItemKind::ApiRequest,
                "api/auth/login.request.yml",
            ),
            entry(
                "exact-suite",
                "login",
                Some("Auth suite"),
                SearchItemKind::WebSuite,
                "suites/login.yml",
            ),
            entry(
                "path-only",
                "Get Token",
                Some("OAuth helper"),
                SearchItemKind::ApiHistory,
                "https://api.example.com/login",
            ),
            entry(
                "unrelated",
                "Checkout Cart",
                Some("Orders"),
                SearchItemKind::ApiCollection,
                "api/orders",
            ),
        ];

        let hits = unified_search(&entries, "LOGIN", 10);
        let ids: Vec<&str> = hits.iter().map(|h| h.entry.id.as_str()).collect();
        assert_eq!(
            ids,
            vec!["exact-suite", "prefix-api", "sub-web", "path-only"]
        );
        assert!(hits[0].score > hits[1].score);
        assert!(hits[1].score > hits[2].score);
        assert!(hits[2].score > hits[3].score);
    }

    #[test]
    fn respects_limit_and_empty_query() {
        let entries = vec![
            entry("1", "Alpha", None, SearchItemKind::WebElement, "el/alpha"),
            entry(
                "2",
                "Alpha Two",
                None,
                SearchItemKind::ApiEnvironment,
                "env/a2",
            ),
            entry(
                "3",
                "My Alpha",
                None,
                SearchItemKind::ApiVariable,
                "var/alpha",
            ),
        ];

        assert!(unified_search(&entries, "   ", 5).is_empty());
        assert!(unified_search(&entries, "alpha", 0).is_empty());

        let limited = unified_search(&entries, "alpha", 2);
        assert_eq!(limited.len(), 2);
        assert_eq!(limited[0].entry.id, "1");
        assert_eq!(limited[1].entry.id, "2");
    }
}
