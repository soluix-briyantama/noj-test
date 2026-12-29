//! Pure-Rust XML and YAML response pretty-printers (#548).

#[derive(Debug, Clone, PartialEq, Eq)]
enum XmlToken<'a> {
    Processing(&'a str),
    Comment(&'a str),
    Cdata(&'a str),
    Doctype(&'a str),
    Open(&'a str),
    Close(&'a str),
    SelfClose(&'a str),
    Text(&'a str),
}

/// Pretty-prints an XML document with `indent` spaces per nesting level.
/// Keeps simple `<tag>text</tag>` pairs on a single line.
pub fn pretty_print_xml(input: &str, indent: usize) -> String {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    let tokens = tokenize_xml(trimmed);
    let mut out = String::with_capacity(trimmed.len() + 32);
    let mut depth: usize = 0;
    let mut i = 0;

    while i < tokens.len() {
        match tokens[i] {
            XmlToken::Processing(raw)
            | XmlToken::Comment(raw)
            | XmlToken::Cdata(raw)
            | XmlToken::Doctype(raw)
            | XmlToken::SelfClose(raw) => {
                push_indent(&mut out, depth * indent);
                out.push_str(raw);
                out.push('\n');
                i += 1;
            }
            XmlToken::Open(open_raw) => {
                // Inline `<tag>text</tag>` when immediately followed by text + close tag.
                if let (Some(XmlToken::Text(text)), Some(XmlToken::Close(close_raw))) =
                    (tokens.get(i + 1), tokens.get(i + 2))
                {
                    push_indent(&mut out, depth * indent);
                    out.push_str(open_raw);
                    out.push_str(text);
                    out.push_str(close_raw);
                    out.push('\n');
                    i += 3;
                } else if let Some(XmlToken::Close(close_raw)) = tokens.get(i + 1) {
                    push_indent(&mut out, depth * indent);
                    out.push_str(open_raw);
                    out.push_str(close_raw);
                    out.push('\n');
                    i += 2;
                } else {
                    push_indent(&mut out, depth * indent);
                    out.push_str(open_raw);
                    out.push('\n');
                    depth += 1;
                    i += 1;
                }
            }
            XmlToken::Close(close_raw) => {
                depth = depth.saturating_sub(1);
                push_indent(&mut out, depth * indent);
                out.push_str(close_raw);
                out.push('\n');
                i += 1;
            }
            XmlToken::Text(text) => {
                push_indent(&mut out, depth * indent);
                out.push_str(text);
                out.push('\n');
                i += 1;
            }
        }
    }

    if out.ends_with('\n') {
        out.pop();
    }
    out
}

fn push_indent(out: &mut String, spaces: usize) {
    for _ in 0..spaces {
        out.push(' ');
    }
}

fn tokenize_xml(src: &str) -> Vec<XmlToken<'_>> {
    let bytes = src.as_bytes();
    let mut pos = 0;
    let mut tokens = Vec::new();

    while pos < bytes.len() {
        if bytes[pos] == b'<' {
            if src[pos..].starts_with("<!--") {
                let end = src[pos + 4..]
                    .find("-->")
                    .map_or(bytes.len(), |i| pos + 4 + i + 3);
                tokens.push(XmlToken::Comment(&src[pos..end]));
                pos = end;
            } else if src[pos..].starts_with("<![CDATA[") {
                let end = src[pos + 9..]
                    .find("]]>")
                    .map_or(bytes.len(), |i| pos + 9 + i + 3);
                tokens.push(XmlToken::Cdata(&src[pos..end]));
                pos = end;
            } else if src[pos..].starts_with("<?") {
                let end = src[pos + 2..]
                    .find("?>")
                    .map_or(bytes.len(), |i| pos + 2 + i + 2);
                tokens.push(XmlToken::Processing(&src[pos..end]));
                pos = end;
            } else if src[pos..].starts_with("<!") {
                let end = src[pos + 2..]
                    .find('>')
                    .map_or(bytes.len(), |i| pos + 2 + i + 1);
                tokens.push(XmlToken::Doctype(&src[pos..end]));
                pos = end;
            } else if src[pos..].starts_with("</") {
                let end = src[pos + 2..]
                    .find('>')
                    .map_or(bytes.len(), |i| pos + 2 + i + 1);
                tokens.push(XmlToken::Close(&src[pos..end]));
                pos = end;
            } else {
                let end = find_tag_end(src, pos);
                let slice = &src[pos..end];
                if slice.ends_with("/>") {
                    tokens.push(XmlToken::SelfClose(slice));
                } else {
                    tokens.push(XmlToken::Open(slice));
                }
                pos = end;
            }
        } else {
            let next_lt = src[pos..].find('<').map_or(bytes.len(), |i| pos + i);
            let text = src[pos..next_lt].trim();
            if !text.is_empty() {
                tokens.push(XmlToken::Text(text));
            }
            pos = next_lt;
        }
    }

    tokens
}

fn find_tag_end(src: &str, start: usize) -> usize {
    let bytes = src.as_bytes();
    let mut pos = start + 1;
    let mut quote: Option<u8> = None;
    while pos < bytes.len() {
        let b = bytes[pos];
        if let Some(q) = quote {
            if b == q {
                quote = None;
            }
        } else if b == b'"' || b == b'\'' {
            quote = Some(b);
        } else if b == b'>' {
            return pos + 1;
        }
        pos += 1;
    }
    bytes.len()
}

/// Pure-Rust YAML pretty-printer / normalizer:
/// - Normalizes CRLF to LF and leading tabs to 2 spaces
/// - Strips trailing whitespace per line and leading/trailing blank lines
/// - Collapses repeated blank lines to a single blank line
/// - Ensures a single space after unquoted mapping colons (`key:val` -> `key: val`) outside block scalars
pub fn pretty_print_yaml(input: &str) -> String {
    let normalized = input.replace("\r\n", "\n").replace('\r', "\n");
    let mut lines: Vec<String> = Vec::new();
    let mut prev_blank = false;
    let mut block_scalar_indent: Option<usize> = None;

    for raw_line in normalized.split('\n') {
        let expanded = expand_leading_tabs(raw_line);
        let trimmed_end = expanded.trim_end();

        if trimmed_end.is_empty() {
            if !lines.is_empty() && !prev_blank {
                lines.push(String::new());
                prev_blank = true;
            }
            continue;
        }
        prev_blank = false;

        let indent = trimmed_end.bytes().take_while(|&b| b == b' ').count();
        if let Some(min_indent) = block_scalar_indent {
            if indent > min_indent {
                lines.push(trimmed_end.to_owned());
                continue;
            }
            block_scalar_indent = None;
        }

        let formatted = normalize_yaml_mapping_line(trimmed_end);
        let content = formatted.trim_start();
        if !content.starts_with('#') && (content.ends_with(": |") || content.ends_with(": >")) {
            block_scalar_indent = Some(indent);
        }
        lines.push(formatted);
    }

    while lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }

    lines.join("\n")
}

fn expand_leading_tabs(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut leading = true;
    for ch in line.chars() {
        if leading && ch == '\t' {
            out.push_str("  ");
        } else {
            leading = false;
            out.push(ch);
        }
    }
    out
}

fn normalize_yaml_mapping_line(line: &str) -> String {
    let trimmed = line.trim_start();
    if trimmed.starts_with('#') || trimmed == "---" || trimmed == "..." {
        return line.to_owned();
    }
    let bytes = line.as_bytes();
    let mut quote: Option<u8> = None;
    for (idx, &b) in bytes.iter().enumerate() {
        if let Some(q) = quote {
            if b == q {
                quote = None;
            }
            continue;
        }
        if b == b'"' || b == b'\'' {
            quote = Some(b);
            continue;
        }
        if b == b'#' {
            break;
        }
        if b == b':' {
            let next = bytes.get(idx + 1).copied();
            // Do not split URLs like `https://...` or already-spaced colons.
            if let Some(nb) = next {
                if nb != b' ' && nb != b'/' {
                    let mut out = String::with_capacity(line.len() + 1);
                    out.push_str(&line[..=idx]);
                    out.push(' ');
                    out.push_str(&line[idx + 1..]);
                    return out;
                }
            }
            break;
        }
    }
    line.to_owned()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn pretty_prints_xml_with_inline_leaf_text() {
        let xml =
            r#"<?xml version="1.0"?><root><item id="1"><name>Alpha</name><empty/></item></root>"#;
        let expected = "\
<?xml version=\"1.0\"?>
<root>
  <item id=\"1\">
    <name>Alpha</name>
    <empty/>
  </item>
</root>";
        assert_eq!(pretty_print_xml(xml, 2), expected);
    }

    #[test]
    fn pretty_prints_yaml_normalizing_tabs_and_colons() {
        let yaml = "\nname:nodra\r\n\turl: https://example.com\r\n\r\n\r\nitems:\r\n\t- one   \n\n";
        let expected = "name: nodra\n  url: https://example.com\n\nitems:\n  - one";
        assert_eq!(pretty_print_yaml(yaml), expected);
    }
}
