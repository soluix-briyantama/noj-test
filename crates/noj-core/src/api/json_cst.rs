//! Lossless parse-only JSON CST preserving exact raw number tokens and key order (#536).

use std::collections::BTreeSet;
use std::fmt::Write as _;

const MAX_NESTING_DEPTH: usize = 256;

/// Lossless JSON value node preserving raw numeric lexemes and object key order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JsonNode {
    Null,
    Bool(bool),
    Number { raw: String },
    String { raw: String, decoded: String },
    Array(Vec<JsonNode>),
    Object(Vec<(String, JsonNode)>),
}

/// Parsed JSON CST along with non-fatal duplicate-key warnings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JsonCst {
    pub root: JsonNode,
    pub duplicate_keys: Vec<String>,
}

/// Syntax error returned by `parse_json_cst`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("JSON syntax error at byte {offset}: {message}")]
pub struct JsonCstError {
    pub offset: usize,
    pub message: String,
}

/// Parses a JSON document into a lossless `JsonCst`.
pub fn parse_json_cst(input: &str) -> Result<JsonCst, JsonCstError> {
    let mut parser = Parser {
        src: input,
        bytes: input.as_bytes(),
        pos: 0,
        duplicate_keys: Vec::new(),
    };
    parser.skip_ws();
    let root = parser.parse_value(0)?;
    parser.skip_ws();
    if parser.pos < parser.bytes.len() {
        return Err(parser.err("unexpected trailing content"));
    }
    Ok(JsonCst {
        root,
        duplicate_keys: parser.duplicate_keys,
    })
}

/// Pretty-prints a `JsonNode` preserving raw number tokens verbatim.
/// When `indent == 0`, emits compact single-line JSON.
pub fn pretty_print_cst(node: &JsonNode, indent: usize) -> String {
    let mut out = String::new();
    write_node(node, indent, 0, &mut out);
    out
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

struct Parser<'a> {
    src: &'a str,
    bytes: &'a [u8],
    pos: usize,
    duplicate_keys: Vec<String>,
}

impl<'a> Parser<'a> {
    fn err(&self, message: impl Into<String>) -> JsonCstError {
        JsonCstError {
            offset: self.pos,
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

    fn parse_value(&mut self, depth: usize) -> Result<JsonNode, JsonCstError> {
        if depth > MAX_NESTING_DEPTH {
            return Err(self.err("maximum JSON nesting depth exceeded"));
        }
        self.skip_ws();
        match self.peek() {
            Some(b'n') => self.parse_literal("null", JsonNode::Null),
            Some(b't') => self.parse_literal("true", JsonNode::Bool(true)),
            Some(b'f') => self.parse_literal("false", JsonNode::Bool(false)),
            Some(b'"') => {
                let (raw, decoded) = self.parse_string()?;
                Ok(JsonNode::String { raw, decoded })
            }
            Some(b'[') => self.parse_array(depth + 1),
            Some(b'{') => self.parse_object(depth + 1),
            Some(b'-' | b'0'..=b'9') => self.parse_number(),
            Some(_) => Err(self.err("unexpected token")),
            None => Err(self.err("unexpected end of input")),
        }
    }

    fn parse_literal(&mut self, lit: &str, node: JsonNode) -> Result<JsonNode, JsonCstError> {
        if self.src[self.pos..].starts_with(lit) {
            self.pos += lit.len();
            Ok(node)
        } else {
            Err(self.err(format!("expected '{lit}'")))
        }
    }

    fn parse_number(&mut self) -> Result<JsonNode, JsonCstError> {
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
        Ok(JsonNode::Number {
            raw: self.src[start..self.pos].to_owned(),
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

    fn parse_array(&mut self, depth: usize) -> Result<JsonNode, JsonCstError> {
        self.pos += 1; // '['
        self.skip_ws();
        let mut items = Vec::new();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(JsonNode::Array(items));
        }
        loop {
            items.push(self.parse_value(depth)?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b']') => {
                    self.pos += 1;
                    return Ok(JsonNode::Array(items));
                }
                _ => return Err(self.err("expected ',' or ']' in array")),
            }
        }
    }

    fn parse_object(&mut self, depth: usize) -> Result<JsonNode, JsonCstError> {
        self.pos += 1; // '{'
        self.skip_ws();
        let mut entries = Vec::new();
        let mut seen = BTreeSet::new();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(JsonNode::Object(entries));
        }
        loop {
            self.skip_ws();
            if self.peek() != Some(b'"') {
                return Err(self.err("expected string key in object"));
            }
            let (_raw, key) = self.parse_string()?;
            if !seen.insert(key.clone()) {
                self.duplicate_keys.push(key.clone());
            }
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err(self.err("expected ':' after object key"));
            }
            self.pos += 1;
            let value = self.parse_value(depth)?;
            entries.push((key, value));
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(JsonNode::Object(entries));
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
    fn rejects_invalid_json() {
        assert!(parse_json_cst(r#"{"a": 1,}"#).is_err());
        assert!(parse_json_cst(r#"01"#).is_err());
        assert!(parse_json_cst(r#"{"a": 1} trailing"#).is_err());
    }
}
