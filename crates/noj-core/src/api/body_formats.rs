//! Request body format registry, encoders, and workspace file-ref normalization
//! (#523, #524, #528, #563, #564, #565).

use std::collections::BTreeMap;

use thiserror::Error;

use crate::api::schema::{FormField, RequestBodySpec};

/// Default deterministic multipart boundary used when none is provided.
pub const DEFAULT_MULTIPART_BOUNDARY: &str = "----NodraBoundary7MA4YWxkTrZu0gW";

/// Encoded request body bytes paired with the format's default `Content-Type`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncodedBody {
    pub bytes: Vec<u8>,
    pub default_content_type: Option<String>,
}

/// Result of normalizing a body file reference against a workspace root (#563).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileRefResolution {
    pub normalized_path: String,
    pub not_portable: bool,
}

/// Normalizes a file reference path relative to `workspace_root_posix` (#563).
///
/// - Relative paths staying inside the workspace are normalized to `/`-separated
///   form with `not_portable: false`.
/// - Absolute paths inside the workspace are relativized to `/`-separated form
///   with `not_portable: false`.
/// - Paths outside the workspace (absolute or escaping via `..`) are normalized
///   to `/`-separated form and flagged with `not_portable: true`.
pub fn resolve_workspace_file_ref(
    workspace_root_posix: &str,
    raw_path: &str,
) -> Result<FileRefResolution, String> {
    let trimmed = raw_path.trim();
    if trimmed.is_empty() {
        return Err("file path must not be empty".to_owned());
    }

    let root_norm = normalize_lexical_path(&workspace_root_posix.replace('\\', "/"));
    let raw_slash = trimmed.replace('\\', "/");

    if is_absolute_path(&raw_slash) {
        let abs_norm = normalize_lexical_path(&raw_slash);
        if let Some(rel) = strip_workspace_prefix(&root_norm, &abs_norm) {
            if rel.is_empty() {
                return Err("file path must refer to a file, not the workspace root".to_owned());
            }
            return Ok(FileRefResolution {
                normalized_path: rel,
                not_portable: false,
            });
        }
        return Ok(FileRefResolution {
            normalized_path: abs_norm,
            not_portable: true,
        });
    }

    let rel_norm = normalize_lexical_path(&raw_slash);
    if rel_norm.is_empty() || rel_norm == "." {
        return Err("file path must refer to a file, not the workspace root".to_owned());
    }

    if rel_norm == ".." || rel_norm.starts_with("../") {
        let combined = if root_norm.is_empty() {
            rel_norm
        } else {
            normalize_lexical_path(&format!("{root_norm}/{rel_norm}"))
        };
        return Ok(FileRefResolution {
            normalized_path: combined,
            not_portable: true,
        });
    }

    Ok(FileRefResolution {
        normalized_path: rel_norm,
        not_portable: false,
    })
}

fn is_absolute_path(path: &str) -> bool {
    if path.starts_with('/') {
        return true;
    }
    let bytes = path.as_bytes();
    bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

fn normalize_lexical_path(path: &str) -> String {
    let (prefix, rest) = split_path_prefix(path);
    let is_abs = !prefix.is_empty();
    let mut stack: Vec<&str> = Vec::new();

    for seg in rest.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                if let Some(&last) = stack.last() {
                    if last != ".." {
                        stack.pop();
                        continue;
                    }
                }
                if !is_abs {
                    stack.push("..");
                }
            }
            other => stack.push(other),
        }
    }

    if prefix.is_empty() {
        stack.join("/")
    } else if stack.is_empty() {
        prefix.to_owned()
    } else if prefix.ends_with('/') {
        format!("{prefix}{}", stack.join("/"))
    } else {
        format!("{prefix}/{}", stack.join("/"))
    }
}

fn split_path_prefix(path: &str) -> (&str, &str) {
    let bytes = path.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        let prefix_len = if bytes.get(2) == Some(&b'/') { 3 } else { 2 };
        return (&path[..prefix_len], &path[prefix_len..]);
    }
    if let Some(rest) = path.strip_prefix('/') {
        return ("/", rest);
    }
    ("", path)
}

fn strip_workspace_prefix(root_norm: &str, abs_norm: &str) -> Option<String> {
    if root_norm.is_empty() {
        return None;
    }
    let root_trimmed = root_norm.trim_end_matches('/');
    let (root_prefix, root_rest) = split_path_prefix(root_trimmed);
    let (abs_prefix, abs_rest) = split_path_prefix(abs_norm);

    // Match Windows drive prefix case-insensitively, POSIX prefix exactly.
    if !root_prefix.eq_ignore_ascii_case(abs_prefix) {
        return None;
    }

    if root_rest.is_empty() {
        return Some(abs_rest.trim_start_matches('/').to_owned());
    }

    if abs_rest == root_rest {
        return Some(String::new());
    }

    abs_rest
        .strip_prefix(root_rest)
        .and_then(|s| s.strip_prefix('/'))
        .map(str::to_owned)
}

/// Errors produced while encoding a `RequestBodySpec`.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum BodyFormatError {
    #[error("body format mismatch: expected '{expected}', got '{actual}'")]
    FormatMismatch {
        expected: &'static str,
        actual: &'static str,
    },
    #[error("unknown body format '{0}'")]
    UnknownFormat(String),
    #[error("failed to read file '{path}' for multipart field '{field}': {reason}")]
    MultipartFileRead {
        field: String,
        path: String,
        reason: String,
    },
    #[error("failed to read binary body file '{path}': {reason}")]
    BinaryFileRead { path: String, reason: String },
    #[error("invalid multipart boundary: {0}")]
    InvalidBoundary(String),
}

/// Returns the canonical registry identifier for a `RequestBodySpec` variant.
pub fn body_format_id(spec: &RequestBodySpec) -> &'static str {
    match spec {
        RequestBodySpec::None => "none",
        RequestBodySpec::Json { .. } => "json",
        RequestBodySpec::Raw { .. } => "raw",
        RequestBodySpec::UrlEncoded { .. } => "urlEncoded",
        RequestBodySpec::FormData { .. } => "formData",
        RequestBodySpec::Binary { .. } => "binary",
    }
}

/// Pluggable request body encoder contract.
pub trait BodyFormat: Send + Sync {
    fn id(&self) -> &'static str;

    fn encode(
        &self,
        spec: &RequestBodySpec,
        read_file: &dyn Fn(&str) -> Result<Vec<u8>, String>,
    ) -> Result<EncodedBody, BodyFormatError>;
}

/// Empty body format (`RequestBodySpec::None`).
#[derive(Debug, Default, Clone, Copy)]
pub struct NoneBodyFormat;

impl BodyFormat for NoneBodyFormat {
    fn id(&self) -> &'static str {
        "none"
    }

    fn encode(
        &self,
        spec: &RequestBodySpec,
        _read_file: &dyn Fn(&str) -> Result<Vec<u8>, String>,
    ) -> Result<EncodedBody, BodyFormatError> {
        let RequestBodySpec::None = spec else {
            return Err(BodyFormatError::FormatMismatch {
                expected: self.id(),
                actual: body_format_id(spec),
            });
        };
        Ok(EncodedBody {
            bytes: Vec::new(),
            default_content_type: None,
        })
    }
}

/// Lossless JSON body format (`RequestBodySpec::Json`).
///
/// Emits `raw.as_bytes()` verbatim with zero parsing or re-serialization so
/// BOMs, CRLF, tabs, duplicate keys, trailing zeroes (`1.00`), and >53-bit
/// integers (`9007199254740993`) are preserved byte-for-byte.
#[derive(Debug, Default, Clone, Copy)]
pub struct JsonBodyFormat;

impl BodyFormat for JsonBodyFormat {
    fn id(&self) -> &'static str {
        "json"
    }

    fn encode(
        &self,
        spec: &RequestBodySpec,
        _read_file: &dyn Fn(&str) -> Result<Vec<u8>, String>,
    ) -> Result<EncodedBody, BodyFormatError> {
        let RequestBodySpec::Json { raw } = spec else {
            return Err(BodyFormatError::FormatMismatch {
                expected: self.id(),
                actual: body_format_id(spec),
            });
        };
        Ok(EncodedBody {
            bytes: raw.as_bytes().to_vec(),
            default_content_type: Some("application/json".to_owned()),
        })
    }
}

/// Raw text body format (`RequestBodySpec::Raw`).
#[derive(Debug, Default, Clone, Copy)]
pub struct RawBodyFormat;

impl BodyFormat for RawBodyFormat {
    fn id(&self) -> &'static str {
        "raw"
    }

    fn encode(
        &self,
        spec: &RequestBodySpec,
        _read_file: &dyn Fn(&str) -> Result<Vec<u8>, String>,
    ) -> Result<EncodedBody, BodyFormatError> {
        let RequestBodySpec::Raw {
            content,
            content_type,
        } = spec
        else {
            return Err(BodyFormatError::FormatMismatch {
                expected: self.id(),
                actual: body_format_id(spec),
            });
        };
        let ct = content_type
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("text/plain")
            .to_owned();
        Ok(EncodedBody {
            bytes: content.as_bytes().to_vec(),
            default_content_type: Some(ct),
        })
    }
}

/// `application/x-www-form-urlencoded` body format (`RequestBodySpec::UrlEncoded`).
#[derive(Debug, Default, Clone, Copy)]
pub struct UrlEncodedBodyFormat;

impl BodyFormat for UrlEncodedBodyFormat {
    fn id(&self) -> &'static str {
        "urlEncoded"
    }

    fn encode(
        &self,
        spec: &RequestBodySpec,
        _read_file: &dyn Fn(&str) -> Result<Vec<u8>, String>,
    ) -> Result<EncodedBody, BodyFormatError> {
        let RequestBodySpec::UrlEncoded { fields } = spec else {
            return Err(BodyFormatError::FormatMismatch {
                expected: self.id(),
                actual: body_format_id(spec),
            });
        };

        let mut encoded = String::new();
        let mut first = true;
        for row in fields {
            if !row.enabled {
                continue;
            }
            if !first {
                encoded.push('&');
            }
            first = false;
            percent_encode_form_component(&row.key, &mut encoded);
            encoded.push('=');
            percent_encode_form_component(&row.value, &mut encoded);
        }

        Ok(EncodedBody {
            bytes: encoded.into_bytes(),
            default_content_type: Some("application/x-www-form-urlencoded".to_owned()),
        })
    }
}

fn percent_encode_form_component(input: &str, out: &mut String) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    for b in input.bytes() {
        match b {
            b' ' => out.push('+'),
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'*' | b'-' | b'.' | b'_' => {
                out.push(b as char);
            }
            _ => {
                out.push('%');
                out.push(HEX[(b >> 4) as usize] as char);
                out.push(HEX[(b & 0x0F) as usize] as char);
            }
        }
    }
}

/// RFC 7578 `multipart/form-data` body format (`RequestBodySpec::FormData`).
#[derive(Debug, Clone)]
pub struct MultipartBodyFormat {
    boundary: String,
}

impl Default for MultipartBodyFormat {
    fn default() -> Self {
        Self {
            boundary: DEFAULT_MULTIPART_BOUNDARY.to_owned(),
        }
    }
}

impl MultipartBodyFormat {
    pub fn with_boundary(boundary: impl Into<String>) -> Self {
        Self {
            boundary: boundary.into(),
        }
    }

    pub fn boundary(&self) -> &str {
        &self.boundary
    }
}

impl BodyFormat for MultipartBodyFormat {
    fn id(&self) -> &'static str {
        "formData"
    }

    fn encode(
        &self,
        spec: &RequestBodySpec,
        read_file: &dyn Fn(&str) -> Result<Vec<u8>, String>,
    ) -> Result<EncodedBody, BodyFormatError> {
        let RequestBodySpec::FormData { fields } = spec else {
            return Err(BodyFormatError::FormatMismatch {
                expected: self.id(),
                actual: body_format_id(spec),
            });
        };

        validate_multipart_boundary(&self.boundary)?;

        let mut bytes = Vec::new();
        for field in fields {
            match field {
                FormField::Text {
                    key,
                    value,
                    enabled,
                    ..
                } => {
                    if !*enabled {
                        continue;
                    }
                    let escaped_name = escape_disposition_param(key);
                    bytes.extend_from_slice(b"--");
                    bytes.extend_from_slice(self.boundary.as_bytes());
                    bytes.extend_from_slice(b"\r\nContent-Disposition: form-data; name=\"");
                    bytes.extend_from_slice(escaped_name.as_bytes());
                    bytes.extend_from_slice(b"\"\r\n\r\n");
                    bytes.extend_from_slice(value.as_bytes());
                    bytes.extend_from_slice(b"\r\n");
                }
                FormField::File {
                    key,
                    path,
                    content_type,
                    enabled,
                    ..
                } => {
                    if !*enabled {
                        continue;
                    }
                    let file_bytes =
                        read_file(path).map_err(|reason| BodyFormatError::MultipartFileRead {
                            field: key.clone(),
                            path: path.clone(),
                            reason,
                        })?;
                    let escaped_name = escape_disposition_param(key);
                    let filename = extract_filename(path);
                    let escaped_filename = escape_disposition_param(filename);
                    let part_ct = content_type
                        .as_deref()
                        .filter(|s| !s.trim().is_empty())
                        .unwrap_or("application/octet-stream");

                    bytes.extend_from_slice(b"--");
                    bytes.extend_from_slice(self.boundary.as_bytes());
                    bytes.extend_from_slice(b"\r\nContent-Disposition: form-data; name=\"");
                    bytes.extend_from_slice(escaped_name.as_bytes());
                    bytes.extend_from_slice(b"\"; filename=\"");
                    bytes.extend_from_slice(escaped_filename.as_bytes());
                    bytes.extend_from_slice(b"\"\r\nContent-Type: ");
                    bytes.extend_from_slice(part_ct.as_bytes());
                    bytes.extend_from_slice(b"\r\n\r\n");
                    bytes.extend_from_slice(&file_bytes);
                    bytes.extend_from_slice(b"\r\n");
                }
            }
        }

        bytes.extend_from_slice(b"--");
        bytes.extend_from_slice(self.boundary.as_bytes());
        bytes.extend_from_slice(b"--\r\n");

        Ok(EncodedBody {
            bytes,
            default_content_type: Some(format!("multipart/form-data; boundary={}", self.boundary)),
        })
    }
}

fn validate_multipart_boundary(boundary: &str) -> Result<(), BodyFormatError> {
    if boundary.is_empty() || boundary.len() > 70 {
        return Err(BodyFormatError::InvalidBoundary(
            "boundary must be 1..=70 ASCII bytes".to_owned(),
        ));
    }
    if boundary
        .bytes()
        .any(|b| !(0x20..=0x7E).contains(&b) || b == b'"' || b == b'\\')
    {
        return Err(BodyFormatError::InvalidBoundary(
            "boundary contains forbidden characters".to_owned(),
        ));
    }
    Ok(())
}

fn escape_disposition_param(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("%22"),
            '\r' => out.push_str("%0D"),
            '\n' => out.push_str("%0A"),
            other => out.push(other),
        }
    }
    out
}

fn extract_filename(path: &str) -> &str {
    path.rsplit(['/', '\\'])
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or(path)
}

/// Binary file body format (`RequestBodySpec::Binary`).
#[derive(Debug, Default, Clone, Copy)]
pub struct BinaryBodyFormat;

impl BodyFormat for BinaryBodyFormat {
    fn id(&self) -> &'static str {
        "binary"
    }

    fn encode(
        &self,
        spec: &RequestBodySpec,
        read_file: &dyn Fn(&str) -> Result<Vec<u8>, String>,
    ) -> Result<EncodedBody, BodyFormatError> {
        let RequestBodySpec::Binary {
            file_path,
            content_type,
        } = spec
        else {
            return Err(BodyFormatError::FormatMismatch {
                expected: self.id(),
                actual: body_format_id(spec),
            });
        };

        let bytes = read_file(file_path).map_err(|reason| BodyFormatError::BinaryFileRead {
            path: file_path.clone(),
            reason,
        })?;
        let ct = content_type
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("application/octet-stream")
            .to_owned();

        Ok(EncodedBody {
            bytes,
            default_content_type: Some(ct),
        })
    }
}

/// Registry dispatching `RequestBodySpec` variants to their `BodyFormat` encoders.
pub struct BodyFormatRegistry {
    formats: BTreeMap<&'static str, Box<dyn BodyFormat>>,
}

impl Default for BodyFormatRegistry {
    fn default() -> Self {
        let mut reg = Self {
            formats: BTreeMap::new(),
        };
        reg.register(Box::new(NoneBodyFormat));
        reg.register(Box::new(JsonBodyFormat));
        reg.register(Box::new(RawBodyFormat));
        reg.register(Box::new(UrlEncodedBodyFormat));
        reg.register(Box::new(MultipartBodyFormat::default()));
        reg.register(Box::new(BinaryBodyFormat));
        reg
    }
}

impl BodyFormatRegistry {
    pub fn register(&mut self, format: Box<dyn BodyFormat>) {
        self.formats.insert(format.id(), format);
    }

    pub fn get(&self, id: &str) -> Option<&dyn BodyFormat> {
        self.formats.get(id).map(Box::as_ref)
    }

    pub fn encode(
        &self,
        spec: &RequestBodySpec,
        read_file: &dyn Fn(&str) -> Result<Vec<u8>, String>,
    ) -> Result<EncodedBody, BodyFormatError> {
        let id = body_format_id(spec);
        let format = self
            .get(id)
            .ok_or_else(|| BodyFormatError::UnknownFormat(id.to_owned()))?;
        format.encode(spec, read_file)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::api::schema::KeyValueRow;

    fn no_files(path: &str) -> Result<Vec<u8>, String> {
        Err(format!("file not found: {path}"))
    }

    #[test]
    fn resolves_workspace_relative_and_non_portable_file_refs() {
        let rel = resolve_workspace_file_ref("/ws/proj", r".\fixtures\img\..\logo.png").unwrap();
        assert_eq!(
            rel,
            FileRefResolution {
                normalized_path: "fixtures/logo.png".to_owned(),
                not_portable: false,
            }
        );

        let inside_abs =
            resolve_workspace_file_ref("/ws/proj", "/ws/proj/fixtures/data.bin").unwrap();
        assert_eq!(
            inside_abs,
            FileRefResolution {
                normalized_path: "fixtures/data.bin".to_owned(),
                not_portable: false,
            }
        );

        let win_inside =
            resolve_workspace_file_ref("C:/Users/dev/ws", r"c:\Users\dev\ws\assets\a.pdf").unwrap();
        assert_eq!(
            win_inside,
            FileRefResolution {
                normalized_path: "assets/a.pdf".to_owned(),
                not_portable: false,
            }
        );

        let outside_abs = resolve_workspace_file_ref("/ws/proj", "/etc/hosts").unwrap();
        assert_eq!(
            outside_abs,
            FileRefResolution {
                normalized_path: "/etc/hosts".to_owned(),
                not_portable: true,
            }
        );

        let escape_rel = resolve_workspace_file_ref("/ws/proj", "../outside.bin").unwrap();
        assert_eq!(
            escape_rel,
            FileRefResolution {
                normalized_path: "/ws/outside.bin".to_owned(),
                not_portable: true,
            }
        );

        assert!(resolve_workspace_file_ref("/ws/proj", "   ").is_err());
    }

    #[test]
    fn encodes_none_and_raw_bodies() {
        let reg = BodyFormatRegistry::default();

        let none = reg.encode(&RequestBodySpec::None, &no_files).unwrap();
        assert!(none.bytes.is_empty());
        assert_eq!(none.default_content_type, None);

        let raw_default = reg
            .encode(
                &RequestBodySpec::Raw {
                    content: "hello".to_owned(),
                    content_type: None,
                },
                &no_files,
            )
            .unwrap();
        assert_eq!(raw_default.bytes, b"hello");
        assert_eq!(
            raw_default.default_content_type.as_deref(),
            Some("text/plain")
        );

        let raw_xml = reg
            .encode(
                &RequestBodySpec::Raw {
                    content: "<ok/>".to_owned(),
                    content_type: Some("application/xml".to_owned()),
                },
                &no_files,
            )
            .unwrap();
        assert_eq!(raw_xml.bytes, b"<ok/>");
        assert_eq!(
            raw_xml.default_content_type.as_deref(),
            Some("application/xml")
        );
    }

    #[test]
    fn encodes_json_body_verbatim_preserving_bom_crlf_tabs_duplicates_and_numbers() {
        let reg = BodyFormatRegistry::default();
        let raw = "\u{FEFF}{\r\n\t\"a\": 1.00,\r\n\t\"a\": 9007199254740993\r\n}";
        let encoded = reg
            .encode(
                &RequestBodySpec::Json {
                    raw: raw.to_owned(),
                },
                &no_files,
            )
            .unwrap();
        assert_eq!(encoded.bytes, raw.as_bytes());
        assert_eq!(
            encoded.default_content_type.as_deref(),
            Some("application/json")
        );
    }

    #[test]
    fn encodes_url_encoded_form_with_plus_spaces_utf8_and_disabled_skip() {
        let reg = BodyFormatRegistry::default();
        let mut disabled = KeyValueRow::new("ignored", "1");
        disabled.enabled = false;
        let spec = RequestBodySpec::UrlEncoded {
            fields: vec![
                KeyValueRow::new("full name", "José Silva"),
                disabled,
                KeyValueRow::new("expr", "a+b=c&d"),
            ],
        };
        let encoded = reg.encode(&spec, &no_files).unwrap();
        assert_eq!(
            String::from_utf8(encoded.bytes).unwrap(),
            "full+name=Jos%C3%A9+Silva&expr=a%2Bb%3Dc%26d"
        );
        assert_eq!(
            encoded.default_content_type.as_deref(),
            Some("application/x-www-form-urlencoded")
        );
    }

    #[test]
    fn encodes_multipart_text_and_file_parts_and_reports_missing_file() {
        let mut reg = BodyFormatRegistry::default();
        reg.register(Box::new(MultipartBodyFormat::with_boundary("TESTBOUND")));

        let spec = RequestBodySpec::FormData {
            fields: vec![
                FormField::Text {
                    key: "note".to_owned(),
                    value: "hello".to_owned(),
                    enabled: true,
                    description: None,
                },
                FormField::Text {
                    key: "disabled".to_owned(),
                    value: "skip".to_owned(),
                    enabled: false,
                    description: None,
                },
                FormField::File {
                    key: "avatar".to_owned(),
                    path: "fixtures/pic.png".to_owned(),
                    content_type: Some("image/png".to_owned()),
                    enabled: true,
                    description: None,
                },
            ],
        };

        let read_ok = |p: &str| -> Result<Vec<u8>, String> {
            if p == "fixtures/pic.png" {
                Ok(vec![0x89, b'P', b'N', b'G'])
            } else {
                Err("not found".to_owned())
            }
        };

        let encoded = reg.encode(&spec, &read_ok).unwrap();
        assert_eq!(
            encoded.default_content_type.as_deref(),
            Some("multipart/form-data; boundary=TESTBOUND")
        );
        let expected: Vec<u8> = [
            b"--TESTBOUND\r\nContent-Disposition: form-data; name=\"note\"\r\n\r\nhello\r\n"
                .as_slice(),
            b"--TESTBOUND\r\nContent-Disposition: form-data; name=\"avatar\"; filename=\"pic.png\"\r\nContent-Type: image/png\r\n\r\n"
                .as_slice(),
            &[0x89, b'P', b'N', b'G'],
            b"\r\n--TESTBOUND--\r\n".as_slice(),
        ]
        .concat();
        assert_eq!(encoded.bytes, expected);

        let err = reg.encode(&spec, &no_files).unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("avatar"), "error should name field: {msg}");
        assert!(
            msg.contains("fixtures/pic.png"),
            "error should name path: {msg}"
        );
    }

    #[test]
    fn encodes_binary_body_and_reports_missing_file() {
        let reg = BodyFormatRegistry::default();
        let spec = RequestBodySpec::Binary {
            file_path: "blobs/payload.bin".to_owned(),
            content_type: None,
        };

        let encoded = reg
            .encode(&spec, &|_| Ok(vec![0xDE, 0xAD, 0xBE, 0xEF]))
            .unwrap();
        assert_eq!(encoded.bytes, vec![0xDE, 0xAD, 0xBE, 0xEF]);
        assert_eq!(
            encoded.default_content_type.as_deref(),
            Some("application/octet-stream")
        );

        let err = reg.encode(&spec, &no_files).unwrap_err();
        let msg = err.to_string();
        assert!(
            msg.contains("blobs/payload.bin"),
            "error should name path: {msg}"
        );
    }
}
