//! Pure-Rust character-level Myers diff, visible-whitespace rendering,
//! and component-by-component alignment (`#892`, `#893`).

use crate::api::signing::ResolvedComponentValue;
use crate::api::verification::model::{CharDiff, ComponentDiffRow, DiffSpan, DiffSpanKind};

/// Maximum remaining middle length (in Unicode scalar values) for fine-grained Myers diff.
/// Beyond this ceiling, the differing middle region is emitted as a single Removed + Added pair.
const MAX_FINE_DIFF_CHARS: usize = 8_192;

/// Maximum edit distance `D` explored by Myers diff before falling back to coarse middle diff.
const MAX_MYERS_EDIT_DISTANCE: usize = 512;

/// Renders invisible whitespace characters using explicit glyphs:
/// `' '` -> `"·"`, `'\t'` -> `"→\t"`, `'\n'` -> `"↵\n"`, `'\r'` -> `"⏎"`, `'\u{00A0}'` -> `"␣"`.
pub fn format_visible_whitespace(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            ' ' => out.push('·'),
            '\t' => out.push_str("→\t"),
            '\n' => out.push_str("↵\n"),
            '\r' => out.push('⏎'),
            '\u{00A0}' => out.push('␣'),
            other => out.push(other),
        }
    }
    out
}

fn push_span(spans: &mut Vec<DiffSpan>, kind: DiffSpanKind, text: String) {
    if text.is_empty() {
        return;
    }
    if let Some(last) = spans.last_mut() {
        if last.kind == kind {
            last.text.push_str(&text);
            return;
        }
    }
    spans.push(DiffSpan { kind, text });
}

fn push_char_span(spans: &mut Vec<DiffSpan>, kind: DiffSpanKind, ch: char) {
    if let Some(last) = spans.last_mut() {
        if last.kind == kind {
            last.text.push(ch);
            return;
        }
    }
    spans.push(DiffSpan {
        kind,
        text: ch.to_string(),
    });
}

/// Bounded Myers O((N+M)D) shortest edit script over char slices.
/// Returns `None` if edit distance exceeds `MAX_MYERS_EDIT_DISTANCE`.
fn myers_diff_chars(a: &[char], b: &[char]) -> Option<Vec<(DiffSpanKind, char)>> {
    let n = a.len();
    let m = b.len();
    let max_d = (n + m).min(MAX_MYERS_EDIT_DISTANCE);
    let offset = max_d as isize;
    let width = 2 * max_d + 1;

    let mut v = vec![0usize; width];
    let mut trace: Vec<Vec<usize>> = Vec::new();
    let mut found_d: Option<usize> = None;

    'outer: for d in 0..=max_d {
        trace.push(v.clone());
        let d_i = d as isize;
        let mut k = -d_i;
        while k <= d_i {
            let idx = (k + offset) as usize;
            let mut x = if k == -d_i || (k != d_i && v[idx - 1] < v[idx + 1]) {
                v[idx + 1]
            } else {
                v[idx - 1] + 1
            };
            let mut y = (x as isize - k) as usize;
            while x < n && y < m && a[x] == b[y] {
                x += 1;
                y += 1;
            }
            v[idx] = x;
            if x >= n && y >= m {
                found_d = Some(d);
                break 'outer;
            }
            k += 2;
        }
    }

    let final_d = found_d?;
    let mut edits: Vec<(DiffSpanKind, char)> = Vec::with_capacity(n + m);
    let mut x = n;
    let mut y = m;

    for d in (1..=final_d).rev() {
        let prev_v = &trace[d];
        let d_i = d as isize;
        let k = x as isize - y as isize;
        let idx = (k + offset) as usize;

        let prev_k = if k == -d_i || (k != d_i && prev_v[idx - 1] < prev_v[idx + 1]) {
            k + 1
        } else {
            k - 1
        };
        let prev_x = prev_v[(prev_k + offset) as usize];
        let prev_y = (prev_x as isize - prev_k) as usize;

        while x > prev_x && y > prev_y {
            x -= 1;
            y -= 1;
            edits.push((DiffSpanKind::Equal, a[x]));
        }

        if x == prev_x {
            y -= 1;
            edits.push((DiffSpanKind::Added, b[y]));
        } else {
            x -= 1;
            edits.push((DiffSpanKind::Removed, a[x]));
        }
    }

    while x > 0 && y > 0 {
        x -= 1;
        y -= 1;
        edits.push((DiffSpanKind::Equal, a[x]));
    }

    edits.reverse();
    Some(edits)
}

/// Computes a character-level diff between `expected` and `actual`,
/// trimming common prefixes and suffixes before running bounded Myers diff.
pub fn compute_char_diff(expected: &str, actual: &str) -> CharDiff {
    let expected_visible = format_visible_whitespace(expected);
    let actual_visible = format_visible_whitespace(actual);

    if expected == actual {
        let spans = if expected.is_empty() {
            Vec::new()
        } else {
            vec![DiffSpan {
                kind: DiffSpanKind::Equal,
                text: expected.to_owned(),
            }]
        };
        return CharDiff {
            spans,
            expected_visible,
            actual_visible,
            equal: true,
        };
    }

    let a: Vec<char> = expected.chars().collect();
    let b: Vec<char> = actual.chars().collect();

    let mut prefix = 0usize;
    let min_len = a.len().min(b.len());
    while prefix < min_len && a[prefix] == b[prefix] {
        prefix += 1;
    }

    let mut suffix = 0usize;
    let rem_a = a.len() - prefix;
    let rem_b = b.len() - prefix;
    let max_suffix = rem_a.min(rem_b);
    while suffix < max_suffix && a[a.len() - 1 - suffix] == b[b.len() - 1 - suffix] {
        suffix += 1;
    }

    let mid_a = &a[prefix..a.len() - suffix];
    let mid_b = &b[prefix..b.len() - suffix];

    let mut spans = Vec::new();
    if prefix > 0 {
        push_span(
            &mut spans,
            DiffSpanKind::Equal,
            a[..prefix].iter().collect(),
        );
    }

    if mid_a.is_empty() {
        push_span(&mut spans, DiffSpanKind::Added, mid_b.iter().collect());
    } else if mid_b.is_empty() {
        push_span(&mut spans, DiffSpanKind::Removed, mid_a.iter().collect());
    } else if mid_a.len() <= MAX_FINE_DIFF_CHARS && mid_b.len() <= MAX_FINE_DIFF_CHARS {
        // ponytail: bounded Myers edit distance (512) and 8,192-char cap; falls back to coarse
        // middle diff if exceeded so huge payloads never stall the UI thread.
        if let Some(edits) = myers_diff_chars(mid_a, mid_b) {
            for (kind, ch) in edits {
                push_char_span(&mut spans, kind, ch);
            }
        } else {
            push_span(&mut spans, DiffSpanKind::Removed, mid_a.iter().collect());
            push_span(&mut spans, DiffSpanKind::Added, mid_b.iter().collect());
        }
    } else {
        push_span(&mut spans, DiffSpanKind::Removed, mid_a.iter().collect());
        push_span(&mut spans, DiffSpanKind::Added, mid_b.iter().collect());
    }

    if suffix > 0 {
        push_span(
            &mut spans,
            DiffSpanKind::Equal,
            a[a.len() - suffix..].iter().collect(),
        );
    }

    CharDiff {
        spans,
        expected_visible,
        actual_visible,
        equal: false,
    }
}

/// Aligns expected `(label, value)` component pairs against actual resolved signing components,
/// flagging only the first diverging row with `first_diverging = true` (`#893`).
pub fn align_component_diffs(
    expected: &[(String, String)],
    actual: &[ResolvedComponentValue],
) -> Vec<ComponentDiffRow> {
    let total = expected.len().max(actual.len());
    let mut rows = Vec::with_capacity(total);
    let mut seen_divergence = false;

    for index in 0..total {
        let exp_entry = expected.get(index);
        let act_entry = actual.get(index);

        let label = exp_entry
            .map(|(l, _)| l.as_str())
            .filter(|l| !l.is_empty())
            .or_else(|| act_entry.and_then(|a| a.label.as_deref()))
            .filter(|l| !l.is_empty())
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| format!("component[{index}]"));

        let exp_val = exp_entry.map(|(_, v)| v.clone());
        let act_val = act_entry.map(|a| a.transformed_value.clone());
        let equal = exp_val == act_val;

        let diff = if equal {
            None
        } else {
            Some(compute_char_diff(
                exp_val.as_deref().unwrap_or(""),
                act_val.as_deref().unwrap_or(""),
            ))
        };

        let first_diverging = if !equal && !seen_divergence {
            seen_divergence = true;
            true
        } else {
            false
        };

        rows.push(ComponentDiffRow {
            index,
            label,
            expected: exp_val,
            actual: act_val,
            equal,
            diff,
            first_diverging,
        });
    }

    rows
}
