//! Lossless JSON CST, byte-range patch engine, undo stack, search, and lenient normalizer (#536, E28).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use serde::{Deserialize, Serialize};

/// Default depth threshold above which `parse_json_cst_spanned` emits `RawFallback` nodes.
pub const DEFAULT_VFE_DEPTH_LIMIT: usize = 100;

/// Hard syntax nesting depth limit enforced by all CST parsers.
pub const MAX_NESTING_DEPTH: usize = 256;

/// Maximum number of undo/redo snapshots retained by `CstUndoStack`.
pub const MAX_CST_UNDO_STEPS: usize = 100;

/// Half-open UTF-8 byte span `[start, end)` within a source JSON string.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ByteSpan {
    pub start: usize,
    pub end: usize,
}

/// 1-based line and UTF-8 character column position within a source string.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct LineCol {
    pub line: usize,
    pub column: usize,
}

/// Converts a byte offset within `input` to a 1-based `(line, column)` pair.
pub fn offset_to_line_col(input: &str, offset: usize) -> LineCol {
    let clamped = offset.min(input.len());
    let mut line = 1usize;
    let mut column = 1usize;
    for (idx, ch) in input.char_indices() {
        if idx >= clamped {
            break;
        }
        if ch == '\n' {
            line += 1;
            column = 1;
        } else {
            column += 1;
        }
    }
    LineCol { line, column }
}

/// Lossless JSON value node preserving raw numeric lexemes, placeholders, and object key order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JsonNode {
    Null,
    Bool(bool),
    Number { raw: String },
    String { raw: String, decoded: String },
    Placeholder { raw: String, name: String },
    RawFallback { raw: String, depth: usize },
    Array(Vec<JsonNode>),
    Object(Vec<(String, JsonNode)>),
}

/// Parsed JSON CST along with non-fatal duplicate-key warnings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JsonCst {
    pub root: JsonNode,
    pub duplicate_keys: Vec<String>,
}

/// Syntax error returned by `parse_json_cst` and `parse_json_cst_spanned`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[error("JSON syntax error at line {line}, column {column} (byte {offset}): {message}")]
pub struct JsonCstError {
    pub offset: usize,
    pub line: usize,
    pub column: usize,
    pub message: String,
}

/// Unambiguous CST path segment addressing object entries by position so duplicate keys stay distinct.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum CstPathSegment {
    ObjectEntry { index: usize, key: String },
    ArrayIndex(usize),
}

/// Sequence of `CstPathSegment`s from the document root to a target node.
pub type CstPath = Vec<CstPathSegment>;

/// Spanned JSON object entry with exact source spans for the entry, key, and value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SpannedObjectEntry {
    pub entry_span: ByteSpan,
    pub key_span: ByteSpan,
    pub raw_key: String,
    pub decoded_key: String,
    pub value: SpannedNode,
}

/// Value kind stored inside a `SpannedNode`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum SpannedKind {
    Null,
    Bool(bool),
    Number { raw: String },
    String { raw: String, decoded: String },
    Placeholder { raw: String, name: String },
    RawFallback { raw: String, depth: usize },
    Array { items: Vec<SpannedNode> },
    Object { entries: Vec<SpannedObjectEntry> },
}

/// Lossless JSON CST node paired with its exact source byte span.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SpannedNode {
    pub span: ByteSpan,
    pub kind: SpannedKind,
}

/// Parsed spanned JSON CST.
///
/// `duplicate_paths` contains the `CstPath` of every object entry whose `decoded_key`
/// occurs more than once within its parent object (all occurrences, in document order).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct JsonCstSpanned {
    pub root: SpannedNode,
    pub duplicate_paths: Vec<CstPath>,
}

/// Logical JSON field type used by type-change operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum CstFieldType {
    String,
    Number,
    Boolean,
    Null,
    Object,
    Array,
    Placeholder,
}

/// Value payload supplied to CST patch operations.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum CstValueInput {
    Null,
    Bool(bool),
    Number { raw: String },
    String { decoded: String },
    Placeholder { raw: String },
    EmptyObject,
    EmptyArray,
}

/// Structural or value patch applied to a JSON document via byte-range splicing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum CstPatchOp {
    SetValue {
        path: CstPath,
        value: CstValueInput,
    },
    RenameKey {
        path: CstPath,
        new_key: String,
    },
    InsertObjectEntry {
        parent: CstPath,
        index: usize,
        key: String,
        value: CstValueInput,
    },
    InsertArrayItem {
        parent: CstPath,
        index: usize,
        value: CstValueInput,
    },
    DeleteEntry {
        path: CstPath,
    },
    MoveEntry {
        parent: CstPath,
        from_index: usize,
        to_index: usize,
    },
    ChangeType {
        path: CstPath,
        target_type: CstFieldType,
        confirmed_lossy: bool,
    },
}

/// Classification of a requested field type conversion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum TypeChangeCheck {
    Safe {
        preview: CstValueInput,
    },
    Lossy {
        reason: String,
        fallback: CstValueInput,
    },
}

/// Error returned by `apply_cst_patch`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum JsonCstPatchError {
    #[error("lossy type change requires confirmation: {reason}")]
    LossyTypeChange { reason: String },
    #[error("invalid CST path: {0}")]
    InvalidPath(String),
    #[error("invalid JSON number literal: {0}")]
    InvalidNumber(String),
    #[error("invalid placeholder token: {0}")]
    InvalidPlaceholder(String),
    #[error("index {index} out of bounds for length {len}")]
    IndexOutOfBounds { index: usize, len: usize },
    #[error(transparent)]
    Parse(#[from] JsonCstError),
}

/// Result of applying a `CstPatchOp` to a JSON source string.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct CstPatchOutcome {
    pub source: String,
    pub duplicate_paths: Vec<CstPath>,
}

/// Result of stripping comments and trailing commas from lenient JSON input.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct LenientJsonResult {
    pub normalized: String,
    pub stripped_comments: usize,
    pub stripped_trailing_commas: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct CstUndoEntry {
    label: String,
    before: String,
    after: String,
}

/// Bounded undo/redo stack of CST document snapshots (capped at `MAX_CST_UNDO_STEPS`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CstUndoStack {
    entries: Vec<CstUndoEntry>,
    cursor: usize,
}

impl CstUndoStack {
    /// Creates an empty undo stack.
    pub fn new() -> Self {
        Self::default()
    }

    /// Records a new edit snapshot, clearing any redo history and enforcing `MAX_CST_UNDO_STEPS`.
    pub fn apply(
        &mut self,
        label: impl Into<String>,
        before: impl Into<String>,
        after: impl Into<String>,
    ) {
        self.entries.truncate(self.cursor);
        self.entries.push(CstUndoEntry {
            label: label.into(),
            before: before.into(),
            after: after.into(),
        });
        if self.entries.len() > MAX_CST_UNDO_STEPS {
            let overflow = self.entries.len() - MAX_CST_UNDO_STEPS;
            self.entries.drain(0..overflow);
        }
        self.cursor = self.entries.len();
    }

    /// Steps backward one snapshot and returns the `before` document text.
    pub fn undo(&mut self) -> Option<&str> {
        if self.cursor == 0 {
            return None;
        }
        self.cursor -= 1;
        Some(self.entries[self.cursor].before.as_str())
    }

    /// Steps forward one snapshot and returns the `after` document text.
    pub fn redo(&mut self) -> Option<&str> {
        if self.cursor >= self.entries.len() {
            return None;
        }
        let after = self.entries[self.cursor].after.as_str();
        self.cursor += 1;
        Some(after)
    }

    /// Returns true if an undo step is available.
    pub fn can_undo(&self) -> bool {
        self.cursor > 0
    }

    /// Returns true if a redo step is available.
    pub fn can_redo(&self) -> bool {
        self.cursor < self.entries.len()
    }

    /// Returns the total number of retained snapshots.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns true when no snapshots are retained.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Clears all undo and redo history.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.cursor = 0;
    }

    /// Returns the label of the next entry that `undo()` would revert, if any.
    pub fn undo_label(&self) -> Option<&str> {
        self.cursor
            .checked_sub(1)
            .and_then(|idx| self.entries.get(idx))
            .map(|e| e.label.as_str())
    }
}

/// Parses a JSON document into a lossless `JsonCst`.
pub fn parse_json_cst(input: &str) -> Result<JsonCst, JsonCstError> {
    let mut parser = Parser::new(input, MAX_NESTING_DEPTH + 1);
    parser.skip_ws();
    let root_spanned = parser.parse_spanned_value(0)?;
    parser.skip_ws();
    if parser.pos < parser.bytes.len() {
        return Err(parser.err("unexpected trailing content"));
    }
    Ok(JsonCst {
        root: spanned_to_node(root_spanned),
        duplicate_keys: parser.duplicate_keys,
    })
}

/// Parses a JSON document into a lossless `JsonCstSpanned` using `DEFAULT_VFE_DEPTH_LIMIT`.
pub fn parse_json_cst_spanned(input: &str) -> Result<JsonCstSpanned, JsonCstError> {
    parse_json_cst_with_limit(input, DEFAULT_VFE_DEPTH_LIMIT)
}

/// Parses a JSON document into a lossless `JsonCstSpanned`, emitting `RawFallback` nodes
/// for containers nested beyond `vfe_depth_limit` while enforcing `MAX_NESTING_DEPTH`.
pub fn parse_json_cst_with_limit(
    input: &str,
    vfe_depth_limit: usize,
) -> Result<JsonCstSpanned, JsonCstError> {
    let mut parser = Parser::new(input, vfe_depth_limit);
    parser.skip_ws();
    let root = parser.parse_spanned_value(0)?;
    parser.skip_ws();
    if parser.pos < parser.bytes.len() {
        return Err(parser.err("unexpected trailing content"));
    }
    let mut duplicate_paths = Vec::new();
    let mut path = Vec::new();
    collect_duplicate_paths(&root, &mut path, &mut duplicate_paths);
    Ok(JsonCstSpanned {
        root,
        duplicate_paths,
    })
}

/// Prints a `JsonCstSpanned` losslessly relative to its original `src` buffer.
pub fn print_spanned_cst(src: &str, doc: &JsonCstSpanned) -> String {
    if doc.root.span.start <= doc.root.span.end && doc.root.span.end <= src.len() {
        src.to_owned()
    } else {
        let mut out = String::new();
        write_spanned_compact(&doc.root, &mut out);
        out
    }
}

/// Emits single-line compact JSON preserving raw numeric lexemes, duplicate keys in order,
/// raw string escape sequences, and unquoted `{{placeholder}}` tokens verbatim.
pub fn minify_json_cst(input: &str) -> Result<String, JsonCstError> {
    let doc = parse_json_cst_with_limit(input, MAX_NESTING_DEPTH + 1)?;
    let mut out = String::with_capacity(input.len());
    write_spanned_compact(&doc.root, &mut out);
    Ok(out)
}

/// Pretty-prints a `JsonNode` preserving raw number and placeholder tokens verbatim.
/// When `indent == 0`, emits compact single-line JSON.
pub fn pretty_print_cst(node: &JsonNode, indent: usize) -> String {
    let mut out = String::new();
    write_node(node, indent, 0, &mut out);
    out
}

/// Checks whether changing `node` to `target` preserves its data or is lossy.
pub fn check_type_change_loss(node: &JsonNode, target: CstFieldType) -> TypeChangeCheck {
    match node {
        JsonNode::Null => check_type_change_fields(CstFieldType::Null, None, None, false, target),
        JsonNode::Bool(b) => check_type_change_fields(
            CstFieldType::Boolean,
            Some(if *b { "true" } else { "false" }),
            None,
            false,
            target,
        ),
        JsonNode::Number { raw } => {
            check_type_change_fields(CstFieldType::Number, Some(raw), None, false, target)
        }
        JsonNode::String { raw, decoded } => check_type_change_fields(
            CstFieldType::String,
            Some(raw),
            Some(decoded),
            false,
            target,
        ),
        JsonNode::Placeholder { raw, .. } => {
            check_type_change_fields(CstFieldType::Placeholder, Some(raw), None, false, target)
        }
        JsonNode::RawFallback { .. } => TypeChangeCheck::Lossy {
            reason: "converting deeply nested raw JSON discards its contents".to_owned(),
            fallback: default_value_for_type(target),
        },
        JsonNode::Array(items) => {
            check_type_change_fields(CstFieldType::Array, None, None, !items.is_empty(), target)
        }
        JsonNode::Object(entries) => check_type_change_fields(
            CstFieldType::Object,
            None,
            None,
            !entries.is_empty(),
            target,
        ),
    }
}

/// Checks whether changing a `SpannedKind` to `target` preserves its data or is lossy.
pub fn check_spanned_type_change_loss(kind: &SpannedKind, target: CstFieldType) -> TypeChangeCheck {
    match kind {
        SpannedKind::Null => {
            check_type_change_fields(CstFieldType::Null, None, None, false, target)
        }
        SpannedKind::Bool(b) => check_type_change_fields(
            CstFieldType::Boolean,
            Some(if *b { "true" } else { "false" }),
            None,
            false,
            target,
        ),
        SpannedKind::Number { raw } => {
            check_type_change_fields(CstFieldType::Number, Some(raw), None, false, target)
        }
        SpannedKind::String { raw, decoded } => check_type_change_fields(
            CstFieldType::String,
            Some(raw),
            Some(decoded),
            false,
            target,
        ),
        SpannedKind::Placeholder { raw, .. } => {
            check_type_change_fields(CstFieldType::Placeholder, Some(raw), None, false, target)
        }
        SpannedKind::RawFallback { .. } => TypeChangeCheck::Lossy {
            reason: "converting deeply nested raw JSON discards its contents".to_owned(),
            fallback: default_value_for_type(target),
        },
        SpannedKind::Array { items } => {
            check_type_change_fields(CstFieldType::Array, None, None, !items.is_empty(), target)
        }
        SpannedKind::Object { entries } => check_type_change_fields(
            CstFieldType::Object,
            None,
            None,
            !entries.is_empty(),
            target,
        ),
    }
}

fn check_type_change_fields(
    current: CstFieldType,
    raw: Option<&str>,
    decoded: Option<&str>,
    has_children: bool,
    target: CstFieldType,
) -> TypeChangeCheck {
    if current == target {
        let preview = match current {
            CstFieldType::Null => CstValueInput::Null,
            CstFieldType::Boolean => CstValueInput::Bool(raw == Some("true")),
            CstFieldType::Number => CstValueInput::Number {
                raw: raw.unwrap_or("0").to_owned(),
            },
            CstFieldType::String => CstValueInput::String {
                decoded: decoded.unwrap_or_default().to_owned(),
            },
            CstFieldType::Placeholder => CstValueInput::Placeholder {
                raw: raw.unwrap_or("{{var}}").to_owned(),
            },
            CstFieldType::Object => CstValueInput::EmptyObject,
            CstFieldType::Array => CstValueInput::EmptyArray,
        };
        return TypeChangeCheck::Safe { preview };
    }

    match (current, target) {
        (CstFieldType::Null, _) => TypeChangeCheck::Safe {
            preview: default_value_for_type(target),
        },
        (CstFieldType::Number, CstFieldType::String) => TypeChangeCheck::Safe {
            preview: CstValueInput::String {
                decoded: raw.unwrap_or("0").to_owned(),
            },
        },
        (CstFieldType::Boolean, CstFieldType::String) => TypeChangeCheck::Safe {
            preview: CstValueInput::String {
                decoded: raw.unwrap_or("false").to_owned(),
            },
        },
        (CstFieldType::Placeholder, CstFieldType::String) => TypeChangeCheck::Safe {
            preview: CstValueInput::String {
                decoded: raw.unwrap_or("{{var}}").to_owned(),
            },
        },
        (CstFieldType::String, CstFieldType::Number) => {
            let trimmed = decoded.unwrap_or_default().trim();
            if is_valid_json_number(trimmed) {
                TypeChangeCheck::Safe {
                    preview: CstValueInput::Number {
                        raw: trimmed.to_owned(),
                    },
                }
            } else {
                TypeChangeCheck::Lossy {
                    reason: format!(
                        "string {:?} is not a valid JSON number",
                        decoded.unwrap_or_default()
                    ),
                    fallback: CstValueInput::Number {
                        raw: "0".to_owned(),
                    },
                }
            }
        }
        (CstFieldType::String, CstFieldType::Boolean) => {
            let trimmed = decoded.unwrap_or_default().trim();
            if trimmed == "true" {
                TypeChangeCheck::Safe {
                    preview: CstValueInput::Bool(true),
                }
            } else if trimmed == "false" {
                TypeChangeCheck::Safe {
                    preview: CstValueInput::Bool(false),
                }
            } else {
                TypeChangeCheck::Lossy {
                    reason: format!(
                        "string {:?} is not a boolean literal",
                        decoded.unwrap_or_default()
                    ),
                    fallback: CstValueInput::Bool(false),
                }
            }
        }
        (CstFieldType::String, CstFieldType::Placeholder) => {
            let trimmed = decoded.unwrap_or_default().trim();
            if parse_placeholder_token(trimmed).is_some() {
                TypeChangeCheck::Safe {
                    preview: CstValueInput::Placeholder {
                        raw: trimmed.to_owned(),
                    },
                }
            } else if is_valid_placeholder_name(trimmed) {
                TypeChangeCheck::Safe {
                    preview: CstValueInput::Placeholder {
                        raw: format!("{{{{{trimmed}}}}}"),
                    },
                }
            } else {
                TypeChangeCheck::Lossy {
                    reason: format!(
                        "string {:?} is not a valid placeholder token",
                        decoded.unwrap_or_default()
                    ),
                    fallback: CstValueInput::Placeholder {
                        raw: "{{var}}".to_owned(),
                    },
                }
            }
        }
        (CstFieldType::String, _) => {
            if decoded.unwrap_or_default().is_empty() {
                TypeChangeCheck::Safe {
                    preview: default_value_for_type(target),
                }
            } else {
                TypeChangeCheck::Lossy {
                    reason: format!("converting non-empty string to {target:?} discards its value"),
                    fallback: default_value_for_type(target),
                }
            }
        }
        (CstFieldType::Object, _) | (CstFieldType::Array, _) => {
            if !has_children {
                TypeChangeCheck::Safe {
                    preview: default_value_for_type(target),
                }
            } else {
                TypeChangeCheck::Lossy {
                    reason: format!(
                        "converting non-empty {current:?} to {target:?} discards its children"
                    ),
                    fallback: default_value_for_type(target),
                }
            }
        }
        (CstFieldType::Number, _) | (CstFieldType::Boolean, _) | (CstFieldType::Placeholder, _) => {
            TypeChangeCheck::Lossy {
                reason: format!("converting {current:?} to {target:?} discards its value"),
                fallback: default_value_for_type(target),
            }
        }
    }
}

fn default_value_for_type(target: CstFieldType) -> CstValueInput {
    match target {
        CstFieldType::String => CstValueInput::String {
            decoded: String::new(),
        },
        CstFieldType::Number => CstValueInput::Number {
            raw: "0".to_owned(),
        },
        CstFieldType::Boolean => CstValueInput::Bool(false),
        CstFieldType::Null => CstValueInput::Null,
        CstFieldType::Object => CstValueInput::EmptyObject,
        CstFieldType::Array => CstValueInput::EmptyArray,
        CstFieldType::Placeholder => CstValueInput::Placeholder {
            raw: "{{var}}".to_owned(),
        },
    }
}

/// Applies a single `CstPatchOp` via byte-range splicing on `src`, preserving all untouched bytes.
pub fn apply_cst_patch(src: &str, op: &CstPatchOp) -> Result<CstPatchOutcome, JsonCstPatchError> {
    let doc = parse_json_cst_spanned(src)?;
    let new_source = match op {
        CstPatchOp::SetValue { path, value } => {
            let formatted = format_value_input(value)?;
            let target = resolve_node(&doc.root, path)?;
            splice_span(src, target.span, &formatted)
        }
        CstPatchOp::RenameKey { path, new_key } => {
            let (parent_path, last) = split_last_segment(path)?;
            let CstPathSegment::ObjectEntry { index, key } = last else {
                return Err(JsonCstPatchError::InvalidPath(
                    "RenameKey target must be an ObjectEntry".to_owned(),
                ));
            };
            let parent = resolve_node(&doc.root, parent_path)?;
            let entry = resolve_object_entry(parent, *index, key)?;
            let mut formatted_key = String::new();
            write_escaped_string(new_key, &mut formatted_key);
            splice_span(src, entry.key_span, &formatted_key)
        }
        CstPatchOp::InsertObjectEntry {
            parent,
            index,
            key,
            value,
        } => {
            let formatted_val = format_value_input(value)?;
            let parent_node = resolve_node(&doc.root, parent)?;
            let SpannedKind::Object { entries } = &parent_node.kind else {
                return Err(JsonCstPatchError::InvalidPath(
                    "InsertObjectEntry parent must be an object".to_owned(),
                ));
            };
            if *index > entries.len() {
                return Err(JsonCstPatchError::IndexOutOfBounds {
                    index: *index,
                    len: entries.len(),
                });
            }
            let colon_sep = infer_colon_sep(src, entries);
            let mut new_entry = String::new();
            write_escaped_string(key, &mut new_entry);
            new_entry.push_str(colon_sep);
            new_entry.push_str(&formatted_val);
            let spans: Vec<ByteSpan> = entries.iter().map(|e| e.entry_span).collect();
            insert_into_container(src, parent_node.span, &spans, *index, &new_entry)
        }
        CstPatchOp::InsertArrayItem {
            parent,
            index,
            value,
        } => {
            let formatted_val = format_value_input(value)?;
            let parent_node = resolve_node(&doc.root, parent)?;
            let SpannedKind::Array { items } = &parent_node.kind else {
                return Err(JsonCstPatchError::InvalidPath(
                    "InsertArrayItem parent must be an array".to_owned(),
                ));
            };
            if *index > items.len() {
                return Err(JsonCstPatchError::IndexOutOfBounds {
                    index: *index,
                    len: items.len(),
                });
            }
            let spans: Vec<ByteSpan> = items.iter().map(|i| i.span).collect();
            insert_into_container(src, parent_node.span, &spans, *index, &formatted_val)
        }
        CstPatchOp::DeleteEntry { path } => {
            let (parent_path, last) = split_last_segment(path)?;
            let parent_node = resolve_node(&doc.root, parent_path)?;
            let (spans, target_index) = match (&parent_node.kind, last) {
                (SpannedKind::Object { entries }, CstPathSegment::ObjectEntry { index, key }) => {
                    let _ = resolve_object_entry(parent_node, *index, key)?;
                    (
                        entries.iter().map(|e| e.entry_span).collect::<Vec<_>>(),
                        *index,
                    )
                }
                (SpannedKind::Array { items }, CstPathSegment::ArrayIndex(index)) => {
                    if *index >= items.len() {
                        return Err(JsonCstPatchError::IndexOutOfBounds {
                            index: *index,
                            len: items.len(),
                        });
                    }
                    (items.iter().map(|i| i.span).collect::<Vec<_>>(), *index)
                }
                _ => {
                    return Err(JsonCstPatchError::InvalidPath(
                        "DeleteEntry segment does not match parent container kind".to_owned(),
                    ));
                }
            };
            delete_from_container(src, parent_node.span, &spans, target_index)
        }
        CstPatchOp::MoveEntry {
            parent,
            from_index,
            to_index,
        } => {
            let parent_node = resolve_node(&doc.root, parent)?;
            let spans: Vec<ByteSpan> = match &parent_node.kind {
                SpannedKind::Object { entries } => entries.iter().map(|e| e.entry_span).collect(),
                SpannedKind::Array { items } => items.iter().map(|i| i.span).collect(),
                _ => {
                    return Err(JsonCstPatchError::InvalidPath(
                        "MoveEntry parent must be an object or array".to_owned(),
                    ));
                }
            };
            if *from_index >= spans.len() {
                return Err(JsonCstPatchError::IndexOutOfBounds {
                    index: *from_index,
                    len: spans.len(),
                });
            }
            if *to_index >= spans.len() {
                return Err(JsonCstPatchError::IndexOutOfBounds {
                    index: *to_index,
                    len: spans.len(),
                });
            }
            if from_index == to_index {
                return Ok(CstPatchOutcome {
                    source: src.to_owned(),
                    duplicate_paths: doc.duplicate_paths,
                });
            }
            let mut raw_slices: Vec<&str> = spans.iter().map(|s| &src[s.start..s.end]).collect();
            let moved = raw_slices.remove(*from_index);
            raw_slices.insert(*to_index, moved);
            let mut out = String::with_capacity(src.len());
            let mut cursor = 0;
            for (slot, slice) in spans.iter().zip(raw_slices.iter()) {
                out.push_str(&src[cursor..slot.start]);
                out.push_str(slice);
                cursor = slot.end;
            }
            out.push_str(&src[cursor..]);
            out
        }
        CstPatchOp::ChangeType {
            path,
            target_type,
            confirmed_lossy,
        } => {
            let target = resolve_node(&doc.root, path)?;
            if spanned_kind_field_type(&target.kind) == Some(*target_type) {
                return Ok(CstPatchOutcome {
                    source: src.to_owned(),
                    duplicate_paths: doc.duplicate_paths,
                });
            }
            let next_val = match check_spanned_type_change_loss(&target.kind, *target_type) {
                TypeChangeCheck::Safe { preview } => preview,
                TypeChangeCheck::Lossy { reason, fallback } => {
                    if *confirmed_lossy {
                        fallback
                    } else {
                        return Err(JsonCstPatchError::LossyTypeChange { reason });
                    }
                }
            };
            let formatted = format_value_input(&next_val)?;
            splice_span(src, target.span, &formatted)
        }
    };

    let reparsed = parse_json_cst_spanned(&new_source)?;
    Ok(CstPatchOutcome {
        source: new_source,
        duplicate_paths: reparsed.duplicate_paths,
    })
}

/// Searches a JSON document case-insensitively across object keys and leaf raw/decoded values.
pub fn search_json_cst(input: &str, query: &str) -> Result<Vec<CstPath>, JsonCstError> {
    let doc = parse_json_cst_spanned(input)?;
    if query.is_empty() {
        return Ok(Vec::new());
    }
    let needle = query.to_lowercase();
    let mut matches = Vec::new();
    let mut path = Vec::new();
    search_node(&doc.root, &needle, &mut path, &mut matches, true);
    Ok(matches)
}

/// Strips `//` line comments, `/* ... */` block comments outside strings, and trailing commas
/// before `}` / `]`, then validates the normalized JSON with `parse_json_cst`.
pub fn normalize_lenient_json(input: &str) -> Result<LenientJsonResult, JsonCstError> {
    let bytes = input.as_bytes();
    let mut no_comments = String::with_capacity(input.len());
    let mut stripped_comments = 0usize;
    let mut i = 0usize;

    while i < bytes.len() {
        match bytes[i] {
            b'"' => {
                let start = i;
                i += 1;
                while i < bytes.len() {
                    if bytes[i] == b'\\' {
                        i = (i + 2).min(bytes.len());
                    } else if bytes[i] == b'"' {
                        i += 1;
                        break;
                    } else {
                        i += 1;
                    }
                }
                no_comments.push_str(&input[start..i]);
            }
            b'/' if i + 1 < bytes.len() && bytes[i + 1] == b'/' => {
                stripped_comments += 1;
                i += 2;
                while i < bytes.len() && bytes[i] != b'\n' && bytes[i] != b'\r' {
                    i += 1;
                }
            }
            b'/' if i + 1 < bytes.len() && bytes[i + 1] == b'*' => {
                let comment_start = i;
                stripped_comments += 1;
                i += 2;
                let mut closed = false;
                while i + 1 < bytes.len() {
                    if bytes[i] == b'*' && bytes[i + 1] == b'/' {
                        i += 2;
                        closed = true;
                        break;
                    }
                    i += 1;
                }
                if !closed {
                    let lc = offset_to_line_col(input, comment_start);
                    return Err(JsonCstError {
                        offset: comment_start,
                        line: lc.line,
                        column: lc.column,
                        message: "unterminated block comment".to_owned(),
                    });
                }
            }
            _ => {
                let ch = input[i..].chars().next().unwrap_or('\0');
                no_comments.push(ch);
                i += ch.len_utf8();
            }
        }
    }

    let cbytes = no_comments.as_bytes();
    let mut normalized = String::with_capacity(no_comments.len());
    let mut stripped_trailing_commas = 0usize;
    let mut j = 0usize;

    while j < cbytes.len() {
        match cbytes[j] {
            b'"' => {
                let start = j;
                j += 1;
                while j < cbytes.len() {
                    if cbytes[j] == b'\\' {
                        j = (j + 2).min(cbytes.len());
                    } else if cbytes[j] == b'"' {
                        j += 1;
                        break;
                    } else {
                        j += 1;
                    }
                }
                normalized.push_str(&no_comments[start..j]);
            }
            b',' => {
                let mut look = j + 1;
                while look < cbytes.len() && matches!(cbytes[look], b' ' | b'\t' | b'\r' | b'\n') {
                    look += 1;
                }
                if look < cbytes.len() && matches!(cbytes[look], b'}' | b']') {
                    stripped_trailing_commas += 1;
                    j += 1;
                } else {
                    normalized.push(',');
                    j += 1;
                }
            }
            _ => {
                let ch = no_comments[j..].chars().next().unwrap_or('\0');
                normalized.push(ch);
                j += ch.len_utf8();
            }
        }
    }

    let _ = parse_json_cst(&normalized)?;
    Ok(LenientJsonResult {
        normalized,
        stripped_comments,
        stripped_trailing_commas,
    })
}

fn spanned_kind_field_type(kind: &SpannedKind) -> Option<CstFieldType> {
    match kind {
        SpannedKind::Null => Some(CstFieldType::Null),
        SpannedKind::Bool(_) => Some(CstFieldType::Boolean),
        SpannedKind::Number { .. } => Some(CstFieldType::Number),
        SpannedKind::String { .. } => Some(CstFieldType::String),
        SpannedKind::Placeholder { .. } => Some(CstFieldType::Placeholder),
        SpannedKind::Array { .. } => Some(CstFieldType::Array),
        SpannedKind::Object { .. } => Some(CstFieldType::Object),
        SpannedKind::RawFallback { .. } => None,
    }
}

fn search_node(
    node: &SpannedNode,
    needle: &str,
    path: &mut CstPath,
    matches: &mut Vec<CstPath>,
    check_self: bool,
) {
    match &node.kind {
        SpannedKind::Object { entries } => {
            for (index, entry) in entries.iter().enumerate() {
                path.push(CstPathSegment::ObjectEntry {
                    index,
                    key: entry.decoded_key.clone(),
                });
                let key_hit = entry.decoded_key.to_lowercase().contains(needle);
                let val_hit = leaf_matches(&entry.value.kind, needle);
                if key_hit || val_hit {
                    matches.push(path.clone());
                }
                if matches!(
                    entry.value.kind,
                    SpannedKind::Object { .. } | SpannedKind::Array { .. }
                ) {
                    search_node(&entry.value, needle, path, matches, false);
                }
                path.pop();
            }
        }
        SpannedKind::Array { items } => {
            for (index, item) in items.iter().enumerate() {
                path.push(CstPathSegment::ArrayIndex(index));
                if leaf_matches(&item.kind, needle) {
                    matches.push(path.clone());
                }
                if matches!(
                    item.kind,
                    SpannedKind::Object { .. } | SpannedKind::Array { .. }
                ) {
                    search_node(item, needle, path, matches, false);
                }
                path.pop();
            }
        }
        _ => {
            if check_self && leaf_matches(&node.kind, needle) {
                matches.push(path.clone());
            }
        }
    }
}

fn leaf_matches(kind: &SpannedKind, needle: &str) -> bool {
    match kind {
        SpannedKind::Null => "null".contains(needle),
        SpannedKind::Bool(true) => "true".contains(needle),
        SpannedKind::Bool(false) => "false".contains(needle),
        SpannedKind::Number { raw } => raw.to_lowercase().contains(needle),
        SpannedKind::String { raw, decoded } => {
            decoded.to_lowercase().contains(needle) || raw.to_lowercase().contains(needle)
        }
        SpannedKind::Placeholder { raw, name } => {
            name.to_lowercase().contains(needle) || raw.to_lowercase().contains(needle)
        }
        SpannedKind::RawFallback { raw, .. } => raw.to_lowercase().contains(needle),
        SpannedKind::Array { .. } | SpannedKind::Object { .. } => false,
    }
}

fn splice_span(src: &str, span: ByteSpan, replacement: &str) -> String {
    let mut out = String::with_capacity(src.len() - (span.end - span.start) + replacement.len());
    out.push_str(&src[..span.start]);
    out.push_str(replacement);
    out.push_str(&src[span.end..]);
    out
}

fn split_last_segment(
    path: &[CstPathSegment],
) -> Result<(&[CstPathSegment], &CstPathSegment), JsonCstPatchError> {
    path.split_last()
        .map(|(last, parent)| (parent, last))
        .ok_or_else(|| JsonCstPatchError::InvalidPath("path cannot be empty".to_owned()))
}

fn resolve_node<'a>(
    root: &'a SpannedNode,
    path: &[CstPathSegment],
) -> Result<&'a SpannedNode, JsonCstPatchError> {
    let mut current = root;
    for seg in path {
        match (seg, &current.kind) {
            (CstPathSegment::ObjectEntry { index, key }, SpannedKind::Object { entries }) => {
                let entry = entries
                    .get(*index)
                    .ok_or(JsonCstPatchError::IndexOutOfBounds {
                        index: *index,
                        len: entries.len(),
                    })?;
                if entry.decoded_key != *key {
                    return Err(JsonCstPatchError::InvalidPath(format!(
                        "expected key {:?} at index {}, found {:?}",
                        key, index, entry.decoded_key
                    )));
                }
                current = &entry.value;
            }
            (CstPathSegment::ArrayIndex(index), SpannedKind::Array { items }) => {
                current = items
                    .get(*index)
                    .ok_or(JsonCstPatchError::IndexOutOfBounds {
                        index: *index,
                        len: items.len(),
                    })?;
            }
            _ => {
                return Err(JsonCstPatchError::InvalidPath(format!(
                    "path segment {seg:?} does not match node kind"
                )));
            }
        }
    }
    Ok(current)
}

fn resolve_object_entry<'a>(
    parent: &'a SpannedNode,
    index: usize,
    key: &str,
) -> Result<&'a SpannedObjectEntry, JsonCstPatchError> {
    let SpannedKind::Object { entries } = &parent.kind else {
        return Err(JsonCstPatchError::InvalidPath(
            "expected object container".to_owned(),
        ));
    };
    let entry = entries
        .get(index)
        .ok_or(JsonCstPatchError::IndexOutOfBounds {
            index,
            len: entries.len(),
        })?;
    if entry.decoded_key != key {
        return Err(JsonCstPatchError::InvalidPath(format!(
            "expected key {:?} at index {}, found {:?}",
            key, index, entry.decoded_key
        )));
    }
    Ok(entry)
}

fn format_value_input(value: &CstValueInput) -> Result<String, JsonCstPatchError> {
    match value {
        CstValueInput::Null => Ok("null".to_owned()),
        CstValueInput::Bool(true) => Ok("true".to_owned()),
        CstValueInput::Bool(false) => Ok("false".to_owned()),
        CstValueInput::Number { raw } => {
            if is_valid_json_number(raw) {
                Ok(raw.clone())
            } else {
                Err(JsonCstPatchError::InvalidNumber(raw.clone()))
            }
        }
        CstValueInput::String { decoded } => {
            let mut out = String::new();
            write_escaped_string(decoded, &mut out);
            Ok(out)
        }
        CstValueInput::Placeholder { raw } => {
            if parse_placeholder_token(raw).is_some() {
                Ok(raw.clone())
            } else {
                Err(JsonCstPatchError::InvalidPlaceholder(raw.clone()))
            }
        }
        CstValueInput::EmptyObject => Ok("{}".to_owned()),
        CstValueInput::EmptyArray => Ok("[]".to_owned()),
    }
}

fn infer_colon_sep<'a>(src: &'a str, entries: &[SpannedObjectEntry]) -> &'a str {
    if let Some(first) = entries.first() {
        let between = &src[first.key_span.end..first.value.span.start];
        if !between.is_empty() && !between.contains('\n') {
            return between;
        }
    }
    if src.contains(": ") {
        ": "
    } else {
        ":"
    }
}

fn infer_comma_sep(src: &str, spans: &[ByteSpan]) -> &'static str {
    if spans.len() >= 2 {
        let between = &src[spans[0].end..spans[1].start];
        if between.contains(' ') {
            return ", ";
        }
        return ",";
    }
    if src.contains(", ") || src.contains(": ") {
        ", "
    } else {
        ","
    }
}

fn infer_line_indent(src: &str, pos: usize) -> &str {
    let prefix = &src[..pos];
    let line_start = prefix.rfind('\n').map_or(0, |idx| idx + 1);
    let indent = &src[line_start..pos];
    if indent.bytes().all(|b| b == b' ' || b == b'\t') {
        indent
    } else {
        ""
    }
}

fn insert_into_container(
    src: &str,
    container_span: ByteSpan,
    spans: &[ByteSpan],
    index: usize,
    new_item: &str,
) -> String {
    if spans.is_empty() {
        let inner = ByteSpan {
            start: container_span.start + 1,
            end: container_span.end - 1,
        };
        return splice_span(src, inner, new_item);
    }

    let multiline = src[container_span.start..container_span.end].contains('\n');
    if multiline {
        let nl = if src.contains("\r\n") { "\r\n" } else { "\n" };
        let child_indent = infer_line_indent(src, spans[0].start);
        if index == spans.len() {
            let pos = spans[spans.len() - 1].end;
            let inserted = format!(",{nl}{child_indent}{new_item}");
            splice_span(
                src,
                ByteSpan {
                    start: pos,
                    end: pos,
                },
                &inserted,
            )
        } else {
            let pos = spans[index].start;
            let inserted = format!("{new_item},{nl}{child_indent}");
            splice_span(
                src,
                ByteSpan {
                    start: pos,
                    end: pos,
                },
                &inserted,
            )
        }
    } else {
        let comma_sep = infer_comma_sep(src, spans);
        if index == spans.len() {
            let pos = spans[spans.len() - 1].end;
            let inserted = format!("{comma_sep}{new_item}");
            splice_span(
                src,
                ByteSpan {
                    start: pos,
                    end: pos,
                },
                &inserted,
            )
        } else {
            let pos = spans[index].start;
            let inserted = format!("{new_item}{comma_sep}");
            splice_span(
                src,
                ByteSpan {
                    start: pos,
                    end: pos,
                },
                &inserted,
            )
        }
    }
}

fn delete_from_container(
    src: &str,
    container_span: ByteSpan,
    spans: &[ByteSpan],
    target_index: usize,
) -> String {
    if spans.len() == 1 {
        let inner = ByteSpan {
            start: container_span.start + 1,
            end: container_span.end - 1,
        };
        return splice_span(src, inner, "");
    }
    if target_index + 1 < spans.len() {
        let remove = ByteSpan {
            start: spans[target_index].start,
            end: spans[target_index + 1].start,
        };
        splice_span(src, remove, "")
    } else {
        let remove = ByteSpan {
            start: spans[target_index - 1].end,
            end: spans[target_index].end,
        };
        splice_span(src, remove, "")
    }
}

fn collect_duplicate_paths(node: &SpannedNode, path: &mut CstPath, out: &mut Vec<CstPath>) {
    match &node.kind {
        SpannedKind::Object { entries } => {
            let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
            for entry in entries {
                *counts.entry(entry.decoded_key.as_str()).or_insert(0) += 1;
            }
            for (index, entry) in entries.iter().enumerate() {
                path.push(CstPathSegment::ObjectEntry {
                    index,
                    key: entry.decoded_key.clone(),
                });
                if counts.get(entry.decoded_key.as_str()).copied().unwrap_or(0) > 1 {
                    out.push(path.clone());
                }
                collect_duplicate_paths(&entry.value, path, out);
                path.pop();
            }
        }
        SpannedKind::Array { items } => {
            for (index, item) in items.iter().enumerate() {
                path.push(CstPathSegment::ArrayIndex(index));
                collect_duplicate_paths(item, path, out);
                path.pop();
            }
        }
        _ => {}
    }
}

fn spanned_to_node(node: SpannedNode) -> JsonNode {
    match node.kind {
        SpannedKind::Null => JsonNode::Null,
        SpannedKind::Bool(b) => JsonNode::Bool(b),
        SpannedKind::Number { raw } => JsonNode::Number { raw },
        SpannedKind::String { raw, decoded } => JsonNode::String { raw, decoded },
        SpannedKind::Placeholder { raw, name } => JsonNode::Placeholder { raw, name },
        SpannedKind::RawFallback { raw, depth } => JsonNode::RawFallback { raw, depth },
        SpannedKind::Array { items } => {
            JsonNode::Array(items.into_iter().map(spanned_to_node).collect())
        }
        SpannedKind::Object { entries } => JsonNode::Object(
            entries
                .into_iter()
                .map(|e| (e.decoded_key, spanned_to_node(e.value)))
                .collect(),
        ),
    }
}

fn write_spanned_compact(node: &SpannedNode, out: &mut String) {
    match &node.kind {
        SpannedKind::Null => out.push_str("null"),
        SpannedKind::Bool(true) => out.push_str("true"),
        SpannedKind::Bool(false) => out.push_str("false"),
        SpannedKind::Number { raw } => out.push_str(raw),
        SpannedKind::String { raw, decoded } => {
            if raw.len() >= 2 && raw.starts_with('"') && raw.ends_with('"') {
                out.push_str(raw);
            } else {
                write_escaped_string(decoded, out);
            }
        }
        SpannedKind::Placeholder { raw, .. } | SpannedKind::RawFallback { raw, .. } => {
            out.push_str(raw);
        }
        SpannedKind::Array { items } => {
            out.push('[');
            for (idx, item) in items.iter().enumerate() {
                if idx > 0 {
                    out.push(',');
                }
                write_spanned_compact(item, out);
            }
            out.push(']');
        }
        SpannedKind::Object { entries } => {
            out.push('{');
            for (idx, entry) in entries.iter().enumerate() {
                if idx > 0 {
                    out.push(',');
                }
                if entry.raw_key.len() >= 2
                    && entry.raw_key.starts_with('"')
                    && entry.raw_key.ends_with('"')
                {
                    out.push_str(&entry.raw_key);
                } else {
                    write_escaped_string(&entry.decoded_key, out);
                }
                out.push(':');
                write_spanned_compact(&entry.value, out);
            }
            out.push('}');
        }
    }
}

fn write_node(node: &JsonNode, indent: usize, depth: usize, out: &mut String) {
    match node {
        JsonNode::Null => out.push_str("null"),
        JsonNode::Bool(true) => out.push_str("true"),
        JsonNode::Bool(false) => out.push_str("false"),
        JsonNode::Number { raw } => out.push_str(raw),
        JsonNode::String { raw, decoded } => {
            if raw.len() >= 2 && raw.starts_with('"') && raw.ends_with('"') {
                out.push_str(raw);
            } else {
                write_escaped_string(decoded, out);
            }
        }
        JsonNode::Placeholder { raw, .. } | JsonNode::RawFallback { raw, .. } => {
            out.push_str(raw);
        }
        JsonNode::Array(items) => {
            if items.is_empty() {
                out.push_str("[]");
                return;
            }
            out.push('[');
            if indent > 0 {
                out.push('\n');
            }
            for (idx, item) in items.iter().enumerate() {
                if indent > 0 {
                    push_spaces(out, indent * (depth + 1));
                }
                write_node(item, indent, depth + 1, out);
                if idx + 1 < items.len() {
                    out.push(',');
                }
                if indent > 0 {
                    out.push('\n');
                }
            }
            if indent > 0 {
                push_spaces(out, indent * depth);
            }
            out.push(']');
        }
        JsonNode::Object(entries) => {
            if entries.is_empty() {
                out.push_str("{}");
                return;
            }
            out.push('{');
            if indent > 0 {
                out.push('\n');
            }
            for (idx, (key, val)) in entries.iter().enumerate() {
                if indent > 0 {
                    push_spaces(out, indent * (depth + 1));
                }
                write_escaped_string(key, out);
                if indent > 0 {
                    out.push_str(": ");
                } else {
                    out.push(':');
                }
                write_node(val, indent, depth + 1, out);
                if idx + 1 < entries.len() {
                    out.push(',');
                }
                if indent > 0 {
                    out.push('\n');
                }
            }
            if indent > 0 {
                push_spaces(out, indent * depth);
            }
            out.push('}');
        }
    }
}

fn push_spaces(out: &mut String, count: usize) {
    for _ in 0..count {
        out.push(' ');
    }
}

fn write_escaped_string(s: &str, out: &mut String) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{0008}' => out.push_str("\\b"),
            '\u{000C}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn is_valid_placeholder_name(name: &str) -> bool {
    let rest = name.strip_prefix('$').unwrap_or(name);
    !rest.is_empty()
        && rest
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'))
}

fn parse_placeholder_token(raw: &str) -> Option<&str> {
    let inner = raw.strip_prefix("{{")?.strip_suffix("}}")?;
    let trimmed = inner.trim();
    if is_valid_placeholder_name(trimmed) {
        Some(trimmed)
    } else {
        None
    }
}

fn is_valid_json_number(raw: &str) -> bool {
    if raw.is_empty() {
        return false;
    }
    let mut parser = Parser::new(raw, MAX_NESTING_DEPTH + 1);
    parser.parse_number().is_ok() && parser.pos == parser.bytes.len()
}

struct Parser<'a> {
    src: &'a str,
    bytes: &'a [u8],
    pos: usize,
    vfe_depth_limit: usize,
    duplicate_keys: Vec<String>,
}

impl<'a> Parser<'a> {
    fn new(src: &'a str, vfe_depth_limit: usize) -> Self {
        Self {
            src,
            bytes: src.as_bytes(),
            pos: 0,
            vfe_depth_limit,
            duplicate_keys: Vec::new(),
        }
    }

    fn err(&self, message: impl Into<String>) -> JsonCstError {
        let lc = offset_to_line_col(self.src, self.pos);
        JsonCstError {
            offset: self.pos,
            line: lc.line,
            column: lc.column,
            message: message.into(),
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn skip_ws(&mut self) {
        while let Some(b) = self.peek() {
            if matches!(b, b' ' | b'\t' | b'\r' | b'\n') {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn parse_spanned_value(&mut self, depth: usize) -> Result<SpannedNode, JsonCstError> {
        if depth > MAX_NESTING_DEPTH {
            return Err(self.err("maximum JSON nesting depth exceeded"));
        }
        self.skip_ws();
        match self.peek() {
            Some(b'n') => self.parse_literal("null", SpannedKind::Null),
            Some(b't') => self.parse_literal("true", SpannedKind::Bool(true)),
            Some(b'f') => self.parse_literal("false", SpannedKind::Bool(false)),
            Some(b'"') => {
                let start = self.pos;
                let (raw, decoded) = self.parse_string()?;
                Ok(SpannedNode {
                    span: ByteSpan {
                        start,
                        end: self.pos,
                    },
                    kind: SpannedKind::String { raw, decoded },
                })
            }
            Some(b'{') if self.src[self.pos..].starts_with("{{") => self.parse_placeholder(),
            Some(b'[' | b'{') if depth >= self.vfe_depth_limit => self.parse_raw_fallback(depth),
            Some(b'[') => self.parse_array(depth + 1),
            Some(b'{') => self.parse_object(depth + 1),
            Some(b'-' | b'0'..=b'9') => self.parse_number(),
            Some(_) => Err(self.err("unexpected token")),
            None => Err(self.err("unexpected end of input")),
        }
    }

    fn parse_literal(&mut self, lit: &str, kind: SpannedKind) -> Result<SpannedNode, JsonCstError> {
        let start = self.pos;
        if self.src[self.pos..].starts_with(lit) {
            self.pos += lit.len();
            Ok(SpannedNode {
                span: ByteSpan {
                    start,
                    end: self.pos,
                },
                kind,
            })
        } else {
            Err(self.err(format!("expected '{lit}'")))
        }
    }

    fn parse_placeholder(&mut self) -> Result<SpannedNode, JsonCstError> {
        let start = self.pos;
        let rest = &self.src[start + 2..];
        let Some(rel_end) = rest.find("}}") else {
            return Err(self.err("unterminated placeholder token"));
        };
        let end = start + 2 + rel_end + 2;
        let raw = &self.src[start..end];
        let Some(name) = parse_placeholder_token(raw) else {
            return Err(self.err("invalid placeholder token"));
        };
        self.pos = end;
        Ok(SpannedNode {
            span: ByteSpan { start, end },
            kind: SpannedKind::Placeholder {
                raw: raw.to_owned(),
                name: name.to_owned(),
            },
        })
    }

    fn parse_raw_fallback(&mut self, depth: usize) -> Result<SpannedNode, JsonCstError> {
        let start = self.pos;
        let mut stack: Vec<u8> = Vec::new();
        while self.pos < self.bytes.len() {
            match self.bytes[self.pos] {
                b'"' => {
                    let _ = self.parse_string()?;
                }
                b'{' if self.src[self.pos..].starts_with("{{") => {
                    let _ = self.parse_placeholder()?;
                }
                b'{' | b'[' => {
                    stack.push(self.bytes[self.pos]);
                    if depth + stack.len() > MAX_NESTING_DEPTH {
                        return Err(self.err("maximum JSON nesting depth exceeded"));
                    }
                    self.pos += 1;
                }
                b'}' => {
                    if stack.pop() != Some(b'{') {
                        return Err(self.err("mismatched '}' in nested JSON"));
                    }
                    self.pos += 1;
                    if stack.is_empty() {
                        return Ok(SpannedNode {
                            span: ByteSpan {
                                start,
                                end: self.pos,
                            },
                            kind: SpannedKind::RawFallback {
                                raw: self.src[start..self.pos].to_owned(),
                                depth,
                            },
                        });
                    }
                }
                b']' => {
                    if stack.pop() != Some(b'[') {
                        return Err(self.err("mismatched ']' in nested JSON"));
                    }
                    self.pos += 1;
                    if stack.is_empty() {
                        return Ok(SpannedNode {
                            span: ByteSpan {
                                start,
                                end: self.pos,
                            },
                            kind: SpannedKind::RawFallback {
                                raw: self.src[start..self.pos].to_owned(),
                                depth,
                            },
                        });
                    }
                }
                _ => {
                    self.pos += 1;
                }
            }
        }
        Err(self.err("unterminated nested JSON container"))
    }

    fn parse_number(&mut self) -> Result<SpannedNode, JsonCstError> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        match self.peek() {
            Some(b'0') => {
                self.pos += 1;
            }
            Some(b'1'..=b'9') => {
                self.pos += 1;
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.pos += 1;
                }
            }
            _ => return Err(self.err("invalid number")),
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(self.err("expected digit after decimal point"));
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(self.err("expected digit in exponent"));
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        Ok(SpannedNode {
            span: ByteSpan {
                start,
                end: self.pos,
            },
            kind: SpannedKind::Number {
                raw: self.src[start..self.pos].to_owned(),
            },
        })
    }

    fn parse_string(&mut self) -> Result<(String, String), JsonCstError> {
        let start = self.pos;
        if self.peek() != Some(b'"') {
            return Err(self.err("expected '\"'"));
        }
        self.pos += 1;
        let mut decoded = String::new();
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b == b'"' {
                self.pos += 1;
                return Ok((self.src[start..self.pos].to_owned(), decoded));
            }
            if b == b'\\' {
                self.pos += 1;
                let esc = self
                    .peek()
                    .ok_or_else(|| self.err("unterminated escape sequence"))?;
                self.pos += 1;
                match esc {
                    b'"' => decoded.push('"'),
                    b'\\' => decoded.push('\\'),
                    b'/' => decoded.push('/'),
                    b'b' => decoded.push('\u{0008}'),
                    b'f' => decoded.push('\u{000C}'),
                    b'n' => decoded.push('\n'),
                    b'r' => decoded.push('\r'),
                    b't' => decoded.push('\t'),
                    b'u' => {
                        let code = self.parse_hex4()?;
                        if (0xD800..=0xDBFF).contains(&code) {
                            if !self.src[self.pos..].starts_with("\\u") {
                                return Err(self.err("unpaired high surrogate"));
                            }
                            self.pos += 2;
                            let low = self.parse_hex4()?;
                            if !(0xDC00..=0xDFFF).contains(&low) {
                                return Err(self.err("invalid low surrogate"));
                            }
                            let cp = 0x10000
                                + (((u32::from(code) - 0xD800) << 10) | (u32::from(low) - 0xDC00));
                            let ch = char::from_u32(cp)
                                .ok_or_else(|| self.err("invalid unicode scalar"))?;
                            decoded.push(ch);
                        } else if (0xDC00..=0xDFFF).contains(&code) {
                            return Err(self.err("unpaired low surrogate"));
                        } else {
                            let ch = char::from_u32(u32::from(code))
                                .ok_or_else(|| self.err("invalid unicode scalar"))?;
                            decoded.push(ch);
                        }
                    }
                    _ => return Err(self.err("invalid escape sequence")),
                }
            } else if b < 0x20 {
                return Err(self.err("unescaped control character in string"));
            } else {
                let tail = &self.src[self.pos..];
                let ch = tail
                    .chars()
                    .next()
                    .ok_or_else(|| self.err("unexpected end of string"))?;
                decoded.push(ch);
                self.pos += ch.len_utf8();
            }
        }
        Err(self.err("unterminated string"))
    }

    fn parse_hex4(&mut self) -> Result<u16, JsonCstError> {
        if self.pos + 4 > self.bytes.len() {
            return Err(self.err("incomplete unicode escape"));
        }
        let hex = &self.src[self.pos..self.pos + 4];
        let val =
            u16::from_str_radix(hex, 16).map_err(|_| self.err("invalid hex in \\u escape"))?;
        self.pos += 4;
        Ok(val)
    }

    fn parse_array(&mut self, depth: usize) -> Result<SpannedNode, JsonCstError> {
        let start = self.pos;
        self.pos += 1; // '['
        self.skip_ws();
        let mut items = Vec::new();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(SpannedNode {
                span: ByteSpan {
                    start,
                    end: self.pos,
                },
                kind: SpannedKind::Array { items },
            });
        }
        loop {
            items.push(self.parse_spanned_value(depth)?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b']') => {
                    self.pos += 1;
                    return Ok(SpannedNode {
                        span: ByteSpan {
                            start,
                            end: self.pos,
                        },
                        kind: SpannedKind::Array { items },
                    });
                }
                _ => return Err(self.err("expected ',' or ']' in array")),
            }
        }
    }

    fn parse_object(&mut self, depth: usize) -> Result<SpannedNode, JsonCstError> {
        let start = self.pos;
        self.pos += 1; // '{'
        self.skip_ws();
        let mut entries = Vec::new();
        let mut seen = BTreeSet::new();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(SpannedNode {
                span: ByteSpan {
                    start,
                    end: self.pos,
                },
                kind: SpannedKind::Object { entries },
            });
        }
        loop {
            self.skip_ws();
            if self.peek() != Some(b'"') {
                return Err(self.err("expected string key in object"));
            }
            let key_start = self.pos;
            let (raw_key, decoded_key) = self.parse_string()?;
            let key_end = self.pos;
            if !seen.insert(decoded_key.clone()) {
                self.duplicate_keys.push(decoded_key.clone());
            }
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err(self.err("expected ':' after object key"));
            }
            self.pos += 1;
            let value = self.parse_spanned_value(depth)?;
            let entry_span = ByteSpan {
                start: key_start,
                end: value.span.end,
            };
            entries.push(SpannedObjectEntry {
                entry_span,
                key_span: ByteSpan {
                    start: key_start,
                    end: key_end,
                },
                raw_key,
                decoded_key,
                value,
            });
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(SpannedNode {
                        span: ByteSpan {
                            start,
                            end: self.pos,
                        },
                        kind: SpannedKind::Object { entries },
                    });
                }
                _ => return Err(self.err("expected ',' or '}' in object")),
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn preserves_raw_numbers_and_key_order() {
        let input = r#"{"z": 1.00, "a": 1e2, "big": 9007199254740993}"#;
        let cst = parse_json_cst(input).unwrap();
        assert!(cst.duplicate_keys.is_empty());

        let JsonNode::Object(entries) = &cst.root else {
            panic!("expected object");
        };
        let keys: Vec<&str> = entries.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(keys, vec!["z", "a", "big"]);
        assert_eq!(entries[0].1, JsonNode::Number { raw: "1.00".into() });
        assert_eq!(entries[1].1, JsonNode::Number { raw: "1e2".into() });
        assert_eq!(
            entries[2].1,
            JsonNode::Number {
                raw: "9007199254740993".into()
            }
        );

        let pretty = pretty_print_cst(&cst.root, 2);
        assert!(pretty.contains("\"z\": 1.00"));
        assert!(pretty.contains("\"a\": 1e2"));
        assert!(pretty.contains("\"big\": 9007199254740993"));
    }

    #[test]
    fn reports_duplicate_keys_non_fatally() {
        let cst = parse_json_cst(r#"{"id": 1, "name": "a", "id": 2}"#).unwrap();
        assert_eq!(cst.duplicate_keys, vec!["id"]);
        let JsonNode::Object(entries) = cst.root else {
            panic!("expected object");
        };
        assert_eq!(entries.len(), 3);
    }

    #[test]
    fn decodes_surrogate_pairs_and_escapes() {
        let cst = parse_json_cst(r#"{"emoji": "\uD83D\uDE00", "nl": "a\nb"}"#).unwrap();
        let JsonNode::Object(entries) = cst.root else {
            panic!("expected object");
        };
        assert_eq!(
            entries[0].1,
            JsonNode::String {
                raw: r#""\uD83D\uDE00""#.into(),
                decoded: "😀".into(),
            }
        );
        assert_eq!(
            entries[1].1,
            JsonNode::String {
                raw: r#""a\nb""#.into(),
                decoded: "a\nb".into(),
            }
        );
    }

    #[test]
    fn rejects_invalid_json_with_line_and_column() {
        let err = parse_json_cst("{\n  \"a\": 1,\n}").unwrap_err();
        assert_eq!(err.line, 3);
        assert_eq!(err.column, 1);
        assert!(parse_json_cst("01").is_err());
        assert!(parse_json_cst(r#"{"a": 1} trailing"#).is_err());
    }

    #[test]
    fn offset_to_line_col_counts_utf8_chars() {
        let s = "a\r\n😀b";
        assert_eq!(offset_to_line_col(s, 0), LineCol { line: 1, column: 1 });
        assert_eq!(offset_to_line_col(s, 3), LineCol { line: 2, column: 1 });
        assert_eq!(offset_to_line_col(s, 7), LineCol { line: 2, column: 2 });
    }
}
