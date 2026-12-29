//! AD5 six-level API variable resolver, per-send dynamic memoization,
//! protected-environment matching, and response extraction (#552, #553, #567, #631, #649, #707, #708).

use std::collections::{BTreeMap, BTreeSet};

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::api::schema::{ExtractionRule, ExtractionSource};
use crate::time::format_utc_millis;

/// Formats `utc_millis` as an ISO-8601 timestamp with a numeric timezone offset
/// (e.g. `2026-10-13T10:00:00+07:00`). `offset_minutes` is clamped to `-1439..=1439`.
pub fn format_offset_millis(utc_millis: i64, offset_minutes: i32) -> String {
    let clamped = offset_minutes.clamp(-1439, 1439);
    let local_ms = utc_millis
        .saturating_add(i64::from(clamped) * 60_000)
        .max(0);
    let days = local_ms / 86_400_000;
    let rem = local_ms % 86_400_000;
    // civil-from-days (H. Hinnant)
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    let sign = if clamped < 0 { '-' } else { '+' };
    let abs_min = clamped.unsigned_abs();
    let oh = abs_min / 60;
    let om = abs_min % 60;
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}{sign}{oh:02}:{om:02}",
        rem / 3_600_000,
        rem / 60_000 % 60,
        rem / 1000 % 60,
    )
}

/// Provenance level of a resolved API variable (AD5 precedence).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum VarOrigin {
    Local,
    Environment,
    Folder(String),
    Collection,
    Global,
    Dynamic,
}

/// Resolved variable value paired with its AD5 origin and secret flag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedVar {
    pub value: String,
    pub origin: VarOrigin,
    pub is_secret: bool,
}

/// Six-level AD5 variable scope (highest precedence wins):
/// 1. `local` (runtime / per-send)
/// 2. `environment` (`env_secrets` > `env_current` > `env_initial`)
/// 3. `folders` (nearest folder first to root folder last)
/// 4. `collection`
/// 5. `global`
/// 6. `dynamic` (`$guid`, `$uuid`, `$timestamp`, `$isoTimestamp`, `$randomInt`, `$randomEmail`, `$randomAlphaNumeric`)
#[derive(Debug, Clone, Default)]
pub struct ApiVarScope {
    pub local: BTreeMap<String, String>,
    pub env_secrets: BTreeMap<String, String>,
    pub env_current: BTreeMap<String, String>,
    pub env_initial: BTreeMap<String, String>,
    /// Nearest parent folder first, outermost folder last.
    pub folders: Vec<(String, BTreeMap<String, String>)>,
    pub collection: BTreeMap<String, String>,
    pub global: BTreeMap<String, String>,
}

impl ApiVarScope {
    /// Resolves `name` through all 6 AD5 precedence levels.
    pub fn resolve(&self, name: &str, dyn_ctx: &mut MemoizedDynamicCtx) -> Option<ResolvedVar> {
        if let Some(v) = self.local.get(name) {
            return Some(ResolvedVar {
                value: v.clone(),
                origin: VarOrigin::Local,
                is_secret: false,
            });
        }
        if let Some(v) = self.env_secrets.get(name) {
            return Some(ResolvedVar {
                value: v.clone(),
                origin: VarOrigin::Environment,
                is_secret: true,
            });
        }
        if let Some(v) = self.env_current.get(name) {
            return Some(ResolvedVar {
                value: v.clone(),
                origin: VarOrigin::Environment,
                is_secret: false,
            });
        }
        if let Some(v) = self.env_initial.get(name) {
            return Some(ResolvedVar {
                value: v.clone(),
                origin: VarOrigin::Environment,
                is_secret: false,
            });
        }
        for (folder_name, vars) in &self.folders {
            if let Some(v) = vars.get(name) {
                return Some(ResolvedVar {
                    value: v.clone(),
                    origin: VarOrigin::Folder(folder_name.clone()),
                    is_secret: false,
                });
            }
        }
        if let Some(v) = self.collection.get(name) {
            return Some(ResolvedVar {
                value: v.clone(),
                origin: VarOrigin::Collection,
                is_secret: false,
            });
        }
        if let Some(v) = self.global.get(name) {
            return Some(ResolvedVar {
                value: v.clone(),
                origin: VarOrigin::Global,
                is_secret: false,
            });
        }
        if name.starts_with('$') {
            if let Some(v) = dyn_ctx.resolve(name) {
                return Some(ResolvedVar {
                    value: v,
                    origin: VarOrigin::Dynamic,
                    is_secret: false,
                });
            }
        }
        None
    }
}

/// Deterministic, per-send memoized dynamic variable generator.
/// Within a single send, repeating `{{$uuid}}` returns the same value;
/// a fresh `MemoizedDynamicCtx` with a new seed produces new values.
#[derive(Debug, Clone)]
pub struct MemoizedDynamicCtx {
    now_utc_millis: i64,
    seed: u64,
    counter: u64,
    memo: BTreeMap<String, String>,
}

const ALPHANUM: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";

impl MemoizedDynamicCtx {
    pub fn new(now_utc_millis: i64, seed: u64) -> Self {
        Self {
            now_utc_millis,
            seed,
            counter: 0,
            memo: BTreeMap::new(),
        }
    }

    fn next_u64(&mut self) -> u64 {
        let mut z = self
            .seed
            .wrapping_add(self.counter.wrapping_mul(0x9e37_79b9_7f4a_7c15));
        self.counter = self.counter.wrapping_add(1);
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// Returns the UTC epoch timestamp in milliseconds bound to this send context.
    pub fn now_utc_millis(&self) -> i64 {
        self.now_utc_millis
    }

    pub fn resolve(&mut self, name: &str) -> Option<String> {
        let canonical = if name == "$guid" { "$uuid" } else { name };
        if let Some(cached) = self.memo.get(canonical) {
            return Some(cached.clone());
        }

        let generated = match canonical {
            "$uuid" => {
                let hi = self.next_u64();
                let lo = self.next_u64();
                let mut bytes = [0u8; 16];
                bytes[..8].copy_from_slice(&hi.to_be_bytes());
                bytes[8..].copy_from_slice(&lo.to_be_bytes());
                bytes[6] = (bytes[6] & 0x0f) | 0x40;
                bytes[8] = (bytes[8] & 0x3f) | 0x80;
                format!(
                    "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
                    bytes[0], bytes[1], bytes[2], bytes[3],
                    bytes[4], bytes[5],
                    bytes[6], bytes[7],
                    bytes[8], bytes[9],
                    bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15]
                )
            }
            "$timestamp" => (self.now_utc_millis / 1000).to_string(),
            "$isoTimestamp" => format_utc_millis(self.now_utc_millis),
            // Defaults to +07:00 (WIB / Bank Indonesia SNAP v1.0/v1.1 default).
            "$isoOffsetTimestamp" => format_offset_millis(self.now_utc_millis, 7 * 60),
            "$nonce" => {
                let ts_mix = self.now_utc_millis as u64;
                let hi = self.next_u64() ^ ts_mix.rotate_left(17);
                let lo = self.next_u64() ^ ts_mix.wrapping_mul(0x9e37_79b9_7f4a_7c15);
                format!("{hi:016x}{lo:016x}")
            }
            "$randomInt" => (self.next_u64() % 1_000_000).to_string(),
            "$randomEmail" => {
                let hex = self.next_u64() & 0xffff_ffff;
                format!("user_{hex:08x}@example.test")
            }
            "$randomAlphaNumeric" => {
                let mut s = String::with_capacity(16);
                for _ in 0..16 {
                    let idx = (self.next_u64() as usize) % ALPHANUM.len();
                    s.push(char::from(ALPHANUM[idx]));
                }
                s
            }
            _ => return None,
        };

        self.memo.insert(canonical.to_owned(), generated.clone());
        Some(generated)
    }
}

/// Output of rendering a `{{var}}` template string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateResolution {
    pub rendered: String,
    pub unresolved: Vec<String>,
    pub used_secrets: Vec<String>,
}

/// Substitutes `{{name}}` placeholders using `scope` and `dyn_ctx`.
/// Unresolved placeholders are preserved verbatim in `rendered` and reported in `unresolved`.
pub fn substitute_template(
    input: &str,
    scope: &ApiVarScope,
    dyn_ctx: &mut MemoizedDynamicCtx,
) -> TemplateResolution {
    let mut rendered = String::with_capacity(input.len());
    let mut unresolved = Vec::new();
    let mut unresolved_seen = BTreeSet::new();
    let mut used_secrets = Vec::new();
    let mut secrets_seen = BTreeSet::new();

    let mut rest = input;
    while let Some(open) = rest.find("{{") {
        rendered.push_str(&rest[..open]);
        let after_open = &rest[open + 2..];
        let Some(close) = after_open.find("}}") else {
            rendered.push_str(&rest[open..]);
            rest = "";
            break;
        };

        let raw_token = &rest[open..open + 2 + close + 2];
        let name = after_open[..close].trim();
        if name.is_empty() {
            rendered.push_str(raw_token);
        } else if let Some(resolved) = scope.resolve(name, dyn_ctx) {
            if resolved.is_secret && secrets_seen.insert(name.to_owned()) {
                used_secrets.push(name.to_owned());
            }
            rendered.push_str(&resolved.value);
        } else {
            if unresolved_seen.insert(name.to_owned()) {
                unresolved.push(name.to_owned());
            }
            rendered.push_str(raw_token);
        }
        rest = &after_open[close + 2..];
    }
    rendered.push_str(rest);

    TemplateResolution {
        rendered,
        unresolved,
        used_secrets,
    }
}

/// Returns `true` if `env_name` is explicitly marked protected or matches any pattern
/// in `patterns` (case-insensitive exact match or `*` glob wildcard such as `prod*`, `*-prod`).
pub fn is_protected_environment(
    env_name: &str,
    explicit_protected: bool,
    patterns: &[String],
) -> bool {
    if explicit_protected {
        return true;
    }
    let name_lower = env_name.to_ascii_lowercase();
    patterns.iter().any(|pat| {
        let p = pat.trim().to_ascii_lowercase();
        !p.is_empty() && glob_match(&p, &name_lower)
    })
}

fn glob_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let (mut star_idx, mut match_idx) = (None, 0usize);

    while ti < t.len() {
        if pi < p.len() && p[pi] == t[ti] {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star_idx = Some(pi);
            match_idx = ti;
            pi += 1;
        } else if let Some(si) = star_idx {
            pi = si + 1;
            match_idx += 1;
            ti = match_idx;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

/// Evaluates a script-free post-response extraction rule against status, headers, and body.
pub fn evaluate_extraction(
    rule: &ExtractionRule,
    status: u16,
    headers: &[(String, String)],
    body: &str,
) -> Option<String> {
    if !rule.enabled {
        return None;
    }
    match &rule.source {
        ExtractionSource::Header(name) => {
            if name.eq_ignore_ascii_case(":status") {
                return Some(status.to_string());
            }
            headers
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(name))
                .map(|(_, v)| v.clone())
        }
        ExtractionSource::JsonPath(expr) => {
            let root: Value = serde_json::from_str(body).ok()?;
            eval_simple_jsonpath(&root, expr)
        }
        ExtractionSource::Regex(pattern) => {
            let re = Regex::new(pattern).ok()?;
            let caps = re.captures(body)?;
            caps.get(1)
                .or_else(|| caps.get(0))
                .map(|m| m.as_str().to_owned())
        }
    }
}

fn eval_simple_jsonpath(root: &Value, expr: &str) -> Option<String> {
    let trimmed = expr.trim();
    let mut rest = trimmed.strip_prefix('$')?;
    let mut cur = root;

    while !rest.is_empty() {
        if let Some(after_dot) = rest.strip_prefix('.') {
            let end = after_dot.find(['.', '[']).unwrap_or(after_dot.len());
            let key = &after_dot[..end];
            if key.is_empty() {
                return None;
            }
            cur = cur.get(key)?;
            rest = &after_dot[end..];
        } else {
            let after_bracket = rest.strip_prefix('[')?;
            let close = after_bracket.find(']')?;
            let idx_str = after_bracket[..close].trim();
            if let Ok(idx) = idx_str.parse::<usize>() {
                cur = cur.get(idx)?;
            } else {
                let unquoted = idx_str
                    .strip_prefix('\'')
                    .and_then(|s| s.strip_suffix('\''))
                    .or_else(|| idx_str.strip_prefix('"').and_then(|s| s.strip_suffix('"')))?;
                cur = cur.get(unquoted)?;
            }
            rest = &after_bracket[close + 1..];
        }
    }

    match cur {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        Value::Null | Value::Array(_) | Value::Object(_) => None,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::api::schema::ExtractionTargetScope;

    #[test]
    fn ad5_six_level_precedence() {
        let mut scope = ApiVarScope {
            local: BTreeMap::from([("v".to_owned(), "local".to_owned())]),
            env_secrets: BTreeMap::from([("sec".to_owned(), "s3cr3t".to_owned())]),
            env_current: BTreeMap::from([
                ("v".to_owned(), "env-cur".to_owned()),
                ("e".to_owned(), "env-cur".to_owned()),
            ]),
            env_initial: BTreeMap::from([
                ("e".to_owned(), "env-init".to_owned()),
                ("ei".to_owned(), "env-init".to_owned()),
            ]),
            folders: vec![
                (
                    "Inner".to_owned(),
                    BTreeMap::from([("f".to_owned(), "inner".to_owned())]),
                ),
                (
                    "Outer".to_owned(),
                    BTreeMap::from([
                        ("f".to_owned(), "outer".to_owned()),
                        ("fo".to_owned(), "outer".to_owned()),
                    ]),
                ),
            ],
            collection: BTreeMap::from([
                ("fo".to_owned(), "col".to_owned()),
                ("c".to_owned(), "col".to_owned()),
            ]),
            global: BTreeMap::from([
                ("c".to_owned(), "glob".to_owned()),
                ("g".to_owned(), "glob".to_owned()),
            ]),
        };

        let mut dyn_ctx = MemoizedDynamicCtx::new(1_700_000_000_000, 42);

        assert_eq!(
            scope.resolve("v", &mut dyn_ctx).unwrap().origin,
            VarOrigin::Local
        );
        assert_eq!(scope.resolve("e", &mut dyn_ctx).unwrap().value, "env-cur");
        assert_eq!(scope.resolve("ei", &mut dyn_ctx).unwrap().value, "env-init");
        let sec = scope.resolve("sec", &mut dyn_ctx).unwrap();
        assert!(sec.is_secret);
        assert_eq!(sec.origin, VarOrigin::Environment);

        assert_eq!(
            scope.resolve("f", &mut dyn_ctx).unwrap(),
            ResolvedVar {
                value: "inner".to_owned(),
                origin: VarOrigin::Folder("Inner".to_owned()),
                is_secret: false,
            }
        );
        assert_eq!(
            scope.resolve("fo", &mut dyn_ctx).unwrap().origin,
            VarOrigin::Folder("Outer".to_owned())
        );
        assert_eq!(
            scope.resolve("c", &mut dyn_ctx).unwrap().origin,
            VarOrigin::Collection
        );
        assert_eq!(
            scope.resolve("g", &mut dyn_ctx).unwrap().origin,
            VarOrigin::Global
        );
        assert_eq!(
            scope.resolve("$timestamp", &mut dyn_ctx).unwrap().origin,
            VarOrigin::Dynamic
        );

        // Removing local exposes environment
        scope.local.remove("v");
        assert_eq!(scope.resolve("v", &mut dyn_ctx).unwrap().value, "env-cur");
    }

    #[test]
    fn dynamic_memoization_and_template_substitution() {
        let scope = ApiVarScope {
            env_secrets: BTreeMap::from([("api_key".to_owned(), "secret-val".to_owned())]),
            ..Default::default()
        };
        let mut send1 = MemoizedDynamicCtx::new(1_700_000_000_000, 100);
        let res1 = substitute_template(
            "id={{$uuid}} dup={{$guid}} key={{api_key}} miss={{nope}}",
            &scope,
            &mut send1,
        );
        assert_eq!(res1.unresolved, vec!["nope"]);
        assert_eq!(res1.used_secrets, vec!["api_key"]);
        assert!(res1.rendered.contains("key=secret-val"));
        assert!(res1.rendered.contains("miss={{nope}}"));

        // Extract the two UUIDs and verify they are identical within send1
        let parts: Vec<&str> = res1.rendered.split_whitespace().collect();
        let id1 = parts[0].strip_prefix("id=").unwrap();
        let dup1 = parts[1].strip_prefix("dup=").unwrap();
        assert_eq!(id1, dup1);

        // Fresh send with new seed yields a different UUID
        let mut send2 = MemoizedDynamicCtx::new(1_700_000_000_000, 101);
        let id2 = send2.resolve("$uuid").unwrap();
        assert_ne!(id1, id2);

        // Other dynamic vars produce valid values
        assert_eq!(send2.resolve("$timestamp").unwrap(), "1700000000");
        assert!(send2.resolve("$isoTimestamp").unwrap().ends_with('Z'));
        assert_eq!(send2.resolve("$randomAlphaNumeric").unwrap().len(), 16);
        assert!(send2
            .resolve("$randomEmail")
            .unwrap()
            .ends_with("@example.test"));
    }

    #[test]
    fn protected_environment_matching() {
        let patterns = vec![
            "prod*".to_owned(),
            "*-live".to_owned(),
            "production".to_owned(),
        ];
        assert!(is_protected_environment("prod-us", false, &patterns));
        assert!(is_protected_environment("EU-LIVE", false, &patterns));
        assert!(is_protected_environment("staging", true, &patterns));
        assert!(!is_protected_environment("staging", false, &patterns));
    }

    #[test]
    fn extraction_jsonpath_header_and_regex() {
        let body = r#"{"data":{"token":"tok_abc"},"items":[{"id":42}]}"#;
        let headers = vec![("X-Request-Id".to_owned(), "req-99".to_owned())];

        let r_json = ExtractionRule {
            name: "tok".to_owned(),
            source: ExtractionSource::JsonPath("$.data.token".to_owned()),
            target_scope: ExtractionTargetScope::Local,
            target_var: "token".to_owned(),
            enabled: true,
        };
        assert_eq!(
            evaluate_extraction(&r_json, 200, &headers, body),
            Some("tok_abc".to_owned())
        );

        let r_idx = ExtractionRule {
            name: "id".to_owned(),
            source: ExtractionSource::JsonPath("$.items[0].id".to_owned()),
            target_scope: ExtractionTargetScope::Local,
            target_var: "item_id".to_owned(),
            enabled: true,
        };
        assert_eq!(
            evaluate_extraction(&r_idx, 200, &headers, body),
            Some("42".to_owned())
        );

        let r_hdr = ExtractionRule {
            name: "req".to_owned(),
            source: ExtractionSource::Header("x-request-id".to_owned()),
            target_scope: ExtractionTargetScope::Local,
            target_var: "rid".to_owned(),
            enabled: true,
        };
        assert_eq!(
            evaluate_extraction(&r_hdr, 200, &headers, body),
            Some("req-99".to_owned())
        );

        let r_re = ExtractionRule {
            name: "re".to_owned(),
            source: ExtractionSource::Regex(r#""token":"([^"]+)""#.to_owned()),
            target_scope: ExtractionTargetScope::Local,
            target_var: "re_tok".to_owned(),
            enabled: true,
        };
        assert_eq!(
            evaluate_extraction(&r_re, 200, &headers, body),
            Some("tok_abc".to_owned())
        );
    }
}
