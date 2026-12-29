//! Import & export engines: Selenium IDE `.side`, best-effort Katalon scripts,
//! and lossy Playwright TS / Selenium Python snippet export (E11).
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::element::ElementEntry;
use crate::testcase::{Locator, Test};

pub mod katalon;
pub mod side;
pub mod snippet;

pub use katalon::{parse_katalon_script, KATALON_SUPPORTED_COMMANDS};
pub use side::parse_side_json;
pub use snippet::{export_playwright_ts, export_selenium_py};

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ImportError {
    #[error("failed to parse import payload: {0}")]
    Parse(String),
    #[error("import payload has no tests")]
    Empty,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct UnmappedItem {
    pub test_name: String,
    pub index: u32,
    pub command: String,
    pub target: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ImportReport {
    /// `(suggested_rel_path, Test)` pairs (e.g. `tests/login.yml`).
    pub tests: Vec<(String, Test)>,
    pub elements: BTreeMap<String, ElementEntry>,
    pub unmapped: Vec<UnmappedItem>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SkippedStep {
    pub step_id: String,
    pub action: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SnippetExport {
    pub language: String,
    pub code: String,
    pub lossy: bool,
    pub skipped_steps: Vec<SkippedStep>,
}

/// Selector or expression of a `css`/`xpath` locator. The key is `value`; `selector` and
/// `expression` are what older imports and heals wrote.
pub fn locator_value(loc: &Locator) -> Option<&str> {
    ["value", "selector", "expression"]
        .iter()
        .find_map(|k| loc.extra.get(*k)?.as_str())
}

pub(crate) fn slugify_name(name: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for c in name.trim().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    let trimmed = out.trim_end_matches('-');
    let slug: String = if trimmed.is_empty() {
        "imported-test".to_owned()
    } else {
        trimmed.chars().take(48).collect()
    };
    // Windows device names are refused by the store (noj-store path.rs `is_reserved`).
    let reserved = matches!(slug.as_str(), "con" | "prn" | "aux" | "nul")
        || (slug.len() == 4
            && (slug.starts_with("com") || slug.starts_with("lpt"))
            && matches!(slug.as_bytes()[3], b'1'..=b'9'));
    if reserved {
        format!("{slug}-test")
    } else {
        slug
    }
}

pub(crate) fn warn_unrunnable(test: &Test, warnings: &mut Vec<String>) {
    if test.steps.is_empty() {
        warnings.push(format!("Test '{}' has no importable steps.", test.name));
    }
    for s in test
        .steps
        .iter()
        .filter(|s| s.needs_target() && s.target.is_none())
    {
        warnings.push(format!(
            "Test '{}', step {}: missing target; fill it in before running.",
            test.name, s.id
        ));
    }
}
