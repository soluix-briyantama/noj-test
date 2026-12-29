//! Windows-safe filename sanitization and case-insensitive collision resolution (#584).

use std::collections::BTreeSet;

/// Maximum safe filename length in characters (leaves ample room under Windows 260-char paths).
pub const MAX_SAFE_FILENAME_LEN: usize = 120;

const RESERVED_DEVICE_NAMES: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Converts an arbitrary user-supplied name into a Windows- and POSIX-safe filename stem:
/// - Replaces forbidden Windows characters (`<>:"/\|?*`) and control characters with `_`
/// - Eliminates `..` path traversal sequences
/// - Trims leading/trailing whitespace and trailing dots
/// - Prefixes Windows reserved device names (`CON`, `PRN`, `AUX`, `NUL`, `COM1..9`, `LPT1..9`)
///   with `_` (case-insensitive, with or without extension)
/// - Caps length at `MAX_SAFE_FILENAME_LEN` characters
/// - Falls back to `"unnamed"` if the result is empty
pub fn safe_filename(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| {
            if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect();

    let mut cleaned = cleaned.trim().trim_end_matches(['.', ' ']).to_owned();
    while cleaned.contains("..") {
        cleaned = cleaned.replace("..", "_");
    }

    let trimmed = cleaned.trim().trim_end_matches(['.', ' ']).trim();
    let mut truncated: String = trimmed.chars().take(MAX_SAFE_FILENAME_LEN).collect();
    while truncated.ends_with(['.', ' ']) {
        truncated.pop();
    }

    if truncated.is_empty() {
        return "unnamed".to_owned();
    }

    let base_before_dot = truncated.split('.').next().unwrap_or(&truncated);
    if is_reserved_device_name(base_before_dot) {
        let mut prefixed = String::with_capacity(truncated.len() + 1);
        prefixed.push('_');
        prefixed.push_str(&truncated);
        if prefixed.chars().count() > MAX_SAFE_FILENAME_LEN {
            prefixed = prefixed.chars().take(MAX_SAFE_FILENAME_LEN).collect();
            while prefixed.ends_with(['.', ' ']) {
                prefixed.pop();
            }
        }
        return prefixed;
    }

    truncated
}

fn is_reserved_device_name(stem: &str) -> bool {
    let upper = stem.to_ascii_uppercase();
    RESERVED_DEVICE_NAMES.contains(&upper.as_str())
}

/// Resolves case-insensitive filename collisions against `existing`:
/// returns `"{stem}.{ext}"`, or `"{stem}-2.{ext}"`, `"{stem}-3.{ext}"`, etc.
/// If `ext` is empty, omits the dot and extension.
pub fn resolve_case_collision(stem: &str, ext: &str, existing: &BTreeSet<String>) -> String {
    let existing_lower: BTreeSet<String> =
        existing.iter().map(|s| s.to_ascii_lowercase()).collect();
    let clean_ext = ext.trim_start_matches('.');

    let format_candidate = |suffix: Option<usize>| -> String {
        match (suffix, clean_ext.is_empty()) {
            (None, true) => stem.to_owned(),
            (None, false) => format!("{stem}.{clean_ext}"),
            (Some(n), true) => format!("{stem}-{n}"),
            (Some(n), false) => format!("{stem}-{n}.{clean_ext}"),
        }
    };

    let first = format_candidate(None);
    if !existing_lower.contains(&first.to_ascii_lowercase()) {
        return first;
    }

    let mut n = 2usize;
    loop {
        let cand = format_candidate(Some(n));
        if !existing_lower.contains(&cand.to_ascii_lowercase()) {
            return cand;
        }
        n += 1;
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn safe_filename_strips_forbidden_and_traversal() {
        assert_eq!(safe_filename("Get User: v1/2?"), "Get User_ v1_2_");
        assert_eq!(safe_filename("..\\..\\etc\\passwd"), "____etc_passwd");
        assert_eq!(safe_filename("a\0b\nc"), "a_b_c");
        assert_eq!(safe_filename("trailing...   "), "trailing");
        assert_eq!(safe_filename("   ...   "), "unnamed");
        assert_eq!(safe_filename(""), "unnamed");
    }

    #[test]
    fn safe_filename_prefixes_reserved_windows_names() {
        assert_eq!(safe_filename("CON"), "_CON");
        assert_eq!(safe_filename("con.yml"), "_con.yml");
        assert_eq!(safe_filename("nul"), "_nul");
        assert_eq!(safe_filename("COM1"), "_COM1");
        assert_eq!(safe_filename("lpt9.txt"), "_lpt9.txt");
        assert_eq!(safe_filename("CONSOLE"), "CONSOLE");
    }

    #[test]
    fn safe_filename_caps_length() {
        let long = "a".repeat(200);
        assert_eq!(safe_filename(&long).chars().count(), MAX_SAFE_FILENAME_LEN);
    }

    #[test]
    fn resolve_case_collision_handles_mixed_case() {
        let existing: BTreeSet<String> = ["Login.yml".to_owned(), "LOGIN-2.YML".to_owned()]
            .into_iter()
            .collect();
        assert_eq!(
            resolve_case_collision("login", "yml", &existing),
            "login-3.yml"
        );
        assert_eq!(
            resolve_case_collision("register", "yml", &existing),
            "register.yml"
        );
        assert_eq!(
            resolve_case_collision("folder", "", &BTreeSet::from(["FOLDER".to_owned()])),
            "folder-2"
        );
    }
}
