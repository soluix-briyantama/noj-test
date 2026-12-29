//! Bounded local redacted app/crash log ring file (`<app_data_dir>/logs/app.log`, #688).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use noj_core::api::secrets::SecretScanner;
use noj_core::{format_utc_millis, Clock, ErrorCode};
use noj_store::SystemClock;

use crate::dto::{AppLogEntryDto, IpcError};

/// Maximum number of log entries retained in the ring file.
pub const MAX_LOG_LINES: usize = 500;

/// Maximum byte size of the ring file (512 KiB).
pub const MAX_LOG_BYTES: usize = 512 * 1024;

/// Maximum byte length of a single log message before truncation.
const MAX_MESSAGE_BYTES: usize = 16 * 1024;

/// Replacement token for redacted secrets in local logs.
const REDACTED: &str = "[REDACTED]";

const AUTH_HEADER_PREFIXES: &[&str] = &[
    "authorization:",
    "proxy-authorization:",
    "x-api-key:",
    "x-auth-token:",
    "cookie:",
    "set-cookie:",
];

const AUTH_SCHEMES: &[&str] = &["bearer ", "basic ", "token "];

const STANDALONE_SCHEMES: &[&str] = &["bearer ", "basic "];

/// Redacts detected secrets and authorization/token credentials from `input`
/// so plaintext secrets never enter the local log file.
pub fn redact_log_text(input: &str) -> String {
    let after_scanner = redact_with_scanner(input);
    redact_auth_and_tokens(&after_scanner)
}

fn redact_with_scanner(input: &str) -> String {
    let findings = SecretScanner.scan_text(input);
    if findings.is_empty() {
        return input.to_owned();
    }

    let mut merged: Vec<(usize, usize)> = Vec::with_capacity(findings.len());
    for f in findings {
        let start = f.byte_range.start;
        let end = f.byte_range.end;
        if let Some(last) = merged.last_mut() {
            if start <= last.1 {
                last.1 = last.1.max(end);
                continue;
            }
        }
        merged.push((start, end));
    }

    let mut out = String::with_capacity(input.len());
    let mut cursor = 0;
    for (start, end) in merged {
        if start >= cursor
            && end <= input.len()
            && input.is_char_boundary(start)
            && input.is_char_boundary(end)
        {
            out.push_str(&input[cursor..start]);
            out.push_str(REDACTED);
            cursor = end;
        }
    }
    out.push_str(&input[cursor..]);
    out
}

fn is_word_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'-'
}

fn starts_with_ignore_ascii_case(haystack: &str, needle: &str) -> bool {
    haystack
        .get(..needle.len())
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case(needle))
}

fn redact_auth_and_tokens(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;

    while i < bytes.len() {
        let at_boundary = i == 0 || !is_word_byte(bytes[i - 1]);
        let rest = &input[i..];

        if at_boundary {
            if let Some(&prefix) = AUTH_HEADER_PREFIXES
                .iter()
                .find(|&&p| starts_with_ignore_ascii_case(rest, p))
            {
                out.push_str(&rest[..prefix.len()]);
                i += prefix.len();

                while i < bytes.len() && matches!(bytes[i], b' ' | b'\t') {
                    out.push(char::from(bytes[i]));
                    i += 1;
                }

                let after_ws = &input[i..];
                if let Some(&scheme) = AUTH_SCHEMES
                    .iter()
                    .find(|&&s| starts_with_ignore_ascii_case(after_ws, s))
                {
                    out.push_str(&after_ws[..scheme.len()]);
                    i += scheme.len();
                    while i < bytes.len() && matches!(bytes[i], b' ' | b'\t') {
                        out.push(char::from(bytes[i]));
                        i += 1;
                    }
                }

                let val_start = i;
                while i < bytes.len()
                    && !matches!(bytes[i], b'\n' | b'\r' | b'"' | b'\'' | b';' | b',' | b'}')
                {
                    i += 1;
                }
                if i > val_start {
                    out.push_str(REDACTED);
                }
                continue;
            }

            if let Some(&scheme) = STANDALONE_SCHEMES
                .iter()
                .find(|&&s| starts_with_ignore_ascii_case(rest, s))
            {
                out.push_str(&rest[..scheme.len()]);
                i += scheme.len();
                while i < bytes.len() && matches!(bytes[i], b' ' | b'\t') {
                    out.push(char::from(bytes[i]));
                    i += 1;
                }
                let tok_start = i;
                while i < bytes.len()
                    && !matches!(
                        bytes[i],
                        b' ' | b'\t' | b'\n' | b'\r' | b'"' | b'\'' | b';' | b',' | b'}' | b')'
                    )
                {
                    i += 1;
                }
                if i > tok_start {
                    out.push_str(REDACTED);
                }
                continue;
            }
        }

        if let Some(ch) = rest.chars().next() {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }

    out
}

fn truncate_utf8(s: &str, max_bytes: usize) -> &str {
    if s.len() <= max_bytes {
        return s;
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

/// Thread-safe bounded JSONL log file under `<app_data_dir>/logs/app.log`.
pub struct AppLogRing {
    path: PathBuf,
    max_lines: usize,
    max_bytes: usize,
    lock: Mutex<()>,
}

impl AppLogRing {
    /// Creates an `AppLogRing` at `<app_data_dir>/logs/app.log` with default caps.
    pub fn new(app_data_dir: impl AsRef<Path>) -> Self {
        Self::with_limits(
            app_data_dir.as_ref().join("logs").join("app.log"),
            MAX_LOG_LINES,
            MAX_LOG_BYTES,
        )
    }

    /// Creates an `AppLogRing` at an explicit path and custom line/byte limits.
    pub fn with_limits(path: PathBuf, max_lines: usize, max_bytes: usize) -> Self {
        Self {
            path,
            max_lines: max_lines.max(1),
            max_bytes: max_bytes.max(256),
            lock: Mutex::new(()),
        }
    }

    /// Path to the underlying log file.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Appends a redacted log entry to the ring file, enforcing line and byte caps.
    pub fn append(&self, level: &str, source: &str, message: &str) -> Result<(), IpcError> {
        let _guard = self
            .lock
            .lock()
            .map_err(|_| IpcError::new(ErrorCode::Internal, "app log lock poisoned"))?;

        let redacted_msg = redact_log_text(message);
        let entry = AppLogEntryDto {
            timestamp: format_utc_millis(SystemClock.now_utc_millis()),
            level: redact_log_text(level.trim()),
            source: redact_log_text(source.trim()),
            message: truncate_utf8(&redacted_msg, MAX_MESSAGE_BYTES).to_owned(),
        };

        let mut new_line = serde_json::to_string(&entry).map_err(|e| {
            IpcError::new(ErrorCode::Internal, format!("log serialize failed: {e}"))
        })?;
        new_line.push('\n');

        let mut lines: Vec<String> = match fs::read_to_string(&self.path) {
            Ok(content) => content
                .lines()
                .filter(|l| !l.trim().is_empty())
                .map(|l| format!("{l}\n"))
                .collect(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(e) => {
                return Err(IpcError::new(
                    ErrorCode::Io,
                    format!("failed to read log file: {e}"),
                ));
            }
        };

        lines.push(new_line);

        if lines.len() > self.max_lines {
            let excess = lines.len() - self.max_lines;
            lines.drain(..excess);
        }

        let mut total_bytes: usize = lines.iter().map(String::len).sum();
        while total_bytes > self.max_bytes && lines.len() > 1 {
            let removed = lines.remove(0);
            total_bytes = total_bytes.saturating_sub(removed.len());
        }

        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent).map_err(|e| {
                IpcError::new(ErrorCode::Io, format!("failed to create log dir: {e}"))
            })?;
        }

        let mut buf = String::with_capacity(total_bytes);
        for line in &lines {
            buf.push_str(line);
        }
        fs::write(&self.path, buf.as_bytes())
            .map_err(|e| IpcError::new(ErrorCode::Io, format!("failed to write log file: {e}")))?;
        Ok(())
    }

    /// Reads up to `limit` most recent log entries (default 200, max 500) in chronological order.
    pub fn read_recent(&self, limit: Option<u32>) -> Result<Vec<AppLogEntryDto>, IpcError> {
        let _guard = self
            .lock
            .lock()
            .map_err(|_| IpcError::new(ErrorCode::Internal, "app log lock poisoned"))?;

        let cap = usize::try_from(limit.unwrap_or(200).clamp(1, 500)).unwrap_or(200);
        let content = match fs::read_to_string(&self.path) {
            Ok(c) => c,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => {
                return Err(IpcError::new(
                    ErrorCode::Io,
                    format!("failed to read log file: {e}"),
                ));
            }
        };

        let mut entries: Vec<AppLogEntryDto> = content
            .lines()
            .filter_map(|line| serde_json::from_str::<AppLogEntryDto>(line).ok())
            .collect();

        if entries.len() > cap {
            let drop_count = entries.len() - cap;
            entries.drain(..drop_count);
        }
        Ok(entries)
    }

    /// Deletes the local log file if present.
    pub fn clear(&self) -> Result<(), IpcError> {
        let _guard = self
            .lock
            .lock()
            .map_err(|_| IpcError::new(ErrorCode::Internal, "app log lock poisoned"))?;

        match fs::remove_file(&self.path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(IpcError::new(
                ErrorCode::Io,
                format!("failed to clear log file: {e}"),
            )),
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn temp_log_path(name: &str) -> PathBuf {
        let uniq = SystemClock.now_utc_millis();
        std::env::temp_dir()
            .join(format!("noj_log_test_{name}_{}_{uniq}", std::process::id()))
            .join("logs")
            .join("app.log")
    }

    #[test]
    fn redact_log_text_strips_scanner_secrets_and_auth_headers() {
        let raw = "Authorization: Bearer my-opaque-token-999; github=ghp_1234567890abcdef1234567890abcdef1234; password=superSecretValue123";
        let redacted = redact_log_text(raw);
        assert!(!redacted.contains("my-opaque-token-999"));
        assert!(!redacted.contains("ghp_1234567890abcdef1234567890abcdef1234"));
        assert!(!redacted.contains("superSecretValue123"));
        assert!(redacted.contains("Authorization: Bearer [REDACTED]"));

        let standalone = "upstream rejected Bearer top_secret_value_abc";
        let standalone_redacted = redact_log_text(standalone);
        assert!(!standalone_redacted.contains("top_secret_value_abc"));
        assert!(standalone_redacted.contains("Bearer [REDACTED]"));
    }

    #[test]
    fn log_ring_enforces_redaction_line_cap_and_clear() {
        let path = temp_log_path("ring");
        let ring = AppLogRing::with_limits(path.clone(), 3, 64 * 1024);

        for i in 0..5 {
            ring.append(
                "info",
                "http",
                &format!("req {i} Authorization: Basic dXNlcjpwYXNz secret=mySuperSecret{i}"),
            )
            .unwrap();
        }

        let entries = ring.read_recent(Some(10)).unwrap();
        assert_eq!(entries.len(), 3);
        assert!(entries[0].message.contains("req 2"));
        assert!(entries[2].message.contains("req 4"));
        for entry in &entries {
            assert!(!entry.message.contains("dXNlcjpwYXNz"));
            assert!(!entry.message.contains("mySuperSecret"));
        }

        let raw_file = fs::read_to_string(&path).unwrap();
        assert!(!raw_file.contains("dXNlcjpwYXNz"));
        assert!(!raw_file.contains("mySuperSecret"));

        let limited = ring.read_recent(Some(1)).unwrap();
        assert_eq!(limited.len(), 1);
        assert!(limited[0].message.contains("req 4"));

        ring.clear().unwrap();
        assert!(ring.read_recent(None).unwrap().is_empty());

        let _ = fs::remove_dir_all(path.parent().unwrap().parent().unwrap());
    }
}
