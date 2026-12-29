//! Lossless JSONPath over `JsonNode` CST and pure-Rust XPath subset evaluator (#542, #543).

use crate::api::json_cst::JsonNode;

// ---------------------------------------------------------------------------
// JSONPath over lossless JsonNode CST
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
enum JsonPathStep {
    Field(String),
    Index(isize),
    Wildcard,
    RecursiveField(String),
    RecursiveWildcard,
}

/// Evaluates a JSONPath subset (`$`, `.field`, `['field']`, `[0]`, `[*]`, `..field`)
/// directly over a lossless `JsonNode` CST so numeric tokens are never rounded to `f64`.
pub fn eval_jsonpath_cst(root: &JsonNode, expr: &str) -> Result<Vec<JsonNode>, String> {
    let steps = parse_jsonpath(expr.trim())?;
    let mut current: Vec<&JsonNode> = vec![root];

    for step in steps {
        let mut next: Vec<&JsonNode> = Vec::new();
        match step {
            JsonPathStep::Field(name) => {
                for node in &current {
                    if let JsonNode::Object(entries) = node {
                        for (k, v) in entries {
                            if k == &name {
                                next.push(v);
                            }
                        }
                    }
                }
            }
            JsonPathStep::Index(idx) => {
                for node in &current {
                    if let JsonNode::Array(items) = node {
                        let resolved = if idx < 0 {
                            items.len().checked_sub(idx.unsigned_abs())
                        } else {
                            usize::try_from(idx).ok()
                        };
                        if let Some(item) = resolved.and_then(|i| items.get(i)) {
                            next.push(item);
                        }
                    }
                }
            }
            JsonPathStep::Wildcard => {
                for node in &current {
                    match node {
                        JsonNode::Array(items) => next.extend(items.iter()),
                        JsonNode::Object(entries) => next.extend(entries.iter().map(|(_, v)| v)),
                        _ => {}
                    }
                }
            }
            JsonPathStep::RecursiveField(name) => {
                for node in &current {
                    collect_recursive_field(node, &name, &mut next);
                }
            }
            JsonPathStep::RecursiveWildcard => {
                for node in &current {
                    collect_recursive_all(node, &mut next);
                }
            }
        }
        current = next;
    }

    Ok(current.into_iter().cloned().collect())
}

fn collect_recursive_field<'a>(node: &'a JsonNode, name: &str, out: &mut Vec<&'a JsonNode>) {
    match node {
        JsonNode::Object(entries) => {
            for (k, v) in entries {
                if k == name {
                    out.push(v);
                }
                collect_recursive_field(v, name, out);
            }
        }
        JsonNode::Array(items) => {
            for item in items {
                collect_recursive_field(item, name, out);
            }
        }
        _ => {}
    }
}

fn collect_recursive_all<'a>(node: &'a JsonNode, out: &mut Vec<&'a JsonNode>) {
    match node {
        JsonNode::Object(entries) => {
            for (_, v) in entries {
                out.push(v);
                collect_recursive_all(v, out);
            }
        }
        JsonNode::Array(items) => {
            for item in items {
                out.push(item);
                collect_recursive_all(item, out);
            }
        }
        _ => {}
    }
}

fn parse_jsonpath(expr: &str) -> Result<Vec<JsonPathStep>, String> {
    if expr.is_empty() {
        return Err("JSONPath expression is empty".to_owned());
    }
    let bytes = expr.as_bytes();
    if bytes[0] != b'$' {
        return Err("JSONPath expression must start with '$'".to_owned());
    }
    let mut pos = 1;
    let mut steps = Vec::new();

    while pos < bytes.len() {
        if expr[pos..].starts_with("..") {
            pos += 2;
            if pos >= bytes.len() {
                return Err("expected field or '*' after '..'".to_owned());
            }
            if bytes[pos] == b'*' {
                pos += 1;
                steps.push(JsonPathStep::RecursiveWildcard);
            } else if bytes[pos] == b'[' {
                let (key, next_pos) = parse_bracket_quoted(expr, pos)?;
                pos = next_pos;
                steps.push(JsonPathStep::RecursiveField(key));
            } else {
                let (ident, next_pos) = parse_ident(expr, pos)?;
                pos = next_pos;
                steps.push(JsonPathStep::RecursiveField(ident));
            }
        } else if bytes[pos] == b'.' {
            pos += 1;
            if pos >= bytes.len() {
                return Err("expected field or '*' after '.'".to_owned());
            }
            if bytes[pos] == b'*' {
                pos += 1;
                steps.push(JsonPathStep::Wildcard);
            } else {
                let (ident, next_pos) = parse_ident(expr, pos)?;
                pos = next_pos;
                steps.push(JsonPathStep::Field(ident));
            }
        } else if bytes[pos] == b'[' {
            let (step, next_pos) = parse_bracket(expr, pos)?;
            pos = next_pos;
            steps.push(step);
        } else {
            return Err(format!(
                "unexpected character '{}' at byte {pos}",
                &expr[pos..pos + 1]
            ));
        }
    }

    Ok(steps)
}

fn parse_ident(expr: &str, start: usize) -> Result<(String, usize), String> {
    let mut pos = start;
    for (idx, ch) in expr[start..].char_indices() {
        if matches!(ch, '.' | '[' | ']') {
            break;
        }
        pos = start + idx + ch.len_utf8();
    }
    if pos == start {
        return Err(format!("expected identifier at byte {start}"));
    }
    Ok((expr[start..pos].to_owned(), pos))
}

fn parse_bracket(expr: &str, start: usize) -> Result<(JsonPathStep, usize), String> {
    let bytes = expr.as_bytes();
    let mut pos = start + 1; // skip '['
    while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
        pos += 1;
    }
    if pos >= bytes.len() {
        return Err("unclosed '[' in JSONPath".to_owned());
    }
    if bytes[pos] == b'*' {
        pos += 1;
        while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
            pos += 1;
        }
        if bytes.get(pos) != Some(&b']') {
            return Err("expected ']' after '*'".to_owned());
        }
        return Ok((JsonPathStep::Wildcard, pos + 1));
    }
    if matches!(bytes[pos], b'\'' | b'"') {
        let (key, next_pos) = parse_bracket_quoted(expr, start)?;
        return Ok((JsonPathStep::Field(key), next_pos));
    }
    let num_start = pos;
    while pos < bytes.len() && bytes[pos] != b']' {
        pos += 1;
    }
    if pos >= bytes.len() {
        return Err("unclosed '[' in JSONPath".to_owned());
    }
    let raw = expr[num_start..pos].trim();
    let idx = raw
        .parse::<isize>()
        .map_err(|_| format!("invalid array index '{raw}'"))?;
    Ok((JsonPathStep::Index(idx), pos + 1))
}

fn parse_bracket_quoted(expr: &str, start: usize) -> Result<(String, usize), String> {
    let bytes = expr.as_bytes();
    let mut pos = start + 1;
    while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
        pos += 1;
    }
    let quote = *bytes
        .get(pos)
        .filter(|&&b| b == b'\'' || b == b'"')
        .ok_or_else(|| "expected quoted key inside '[...]'".to_owned())?;
    pos += 1;
    let mut out = String::new();
    while pos < bytes.len() {
        let b = bytes[pos];
        if b == b'\\' {
            pos += 1;
            let esc = expr[pos..]
                .chars()
                .next()
                .ok_or_else(|| "unterminated escape in JSONPath key".to_owned())?;
            out.push(esc);
            pos += esc.len_utf8();
        } else if b == quote {
            pos += 1;
            while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
                pos += 1;
            }
            if bytes.get(pos) != Some(&b']') {
                return Err("expected ']' after quoted key".to_owned());
            }
            return Ok((out, pos + 1));
        } else {
            let ch = expr[pos..]
                .chars()
                .next()
                .ok_or_else(|| "unterminated string in JSONPath".to_owned())?;
            out.push(ch);
            pos += ch.len_utf8();
        }
    }
    Err("unterminated quoted key in JSONPath".to_owned())
}

// ---------------------------------------------------------------------------
// Pure-Rust XML/HTML tree + XPath subset evaluator
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
enum XmlNode {
    Element(XmlElement),
    Text(String),
}

#[derive(Debug, Clone)]
struct XmlElement {
    tag: String,
    attrs: Vec<(String, String)>,
    children: Vec<XmlNode>,
}

impl XmlElement {
    fn inner_text(&self) -> String {
        let mut out = String::new();
        self.collect_text(&mut out);
        out
    }

    fn direct_text(&self) -> String {
        let mut out = String::new();
        for child in &self.children {
            if let XmlNode::Text(t) = child {
                out.push_str(t);
            }
        }
        out
    }

    fn collect_text(&self, out: &mut String) {
        for child in &self.children {
            match child {
                XmlNode::Text(t) => out.push_str(t),
                XmlNode::Element(el) => el.collect_text(out),
            }
        }
    }

    fn attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum XPathAxis {
    Child,
    Descendant,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum XPathPredicate {
    Index(usize), // 1-based
    AttrEq { name: String, value: String },
    AttrPresent(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum XPathNodeTest {
    Tag(String),
    Any,
    Attr(String),
    Text,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct XPathStep {
    axis: XPathAxis,
    test: XPathNodeTest,
    predicates: Vec<XPathPredicate>,
}

/// Evaluates an XPath subset (`/a/b`, `//tag`, `//tag[@attr='val']`, `/a/b[1]`, `/@attr`, `/text()`)
/// against an XML or HTML document.
pub fn eval_xpath_simple(xml: &str, expr: &str) -> Result<Vec<String>, String> {
    let steps = parse_xpath(expr.trim())?;
    let roots = parse_xml_nodes(xml);

    // Virtual document root wrapping top-level elements.
    let doc = XmlElement {
        tag: String::new(),
        attrs: Vec::new(),
        children: roots,
    };

    let mut current: Vec<&XmlElement> = vec![&doc];
    let last_idx = steps.len().saturating_sub(1);

    for (idx, step) in steps.iter().enumerate() {
        match &step.test {
            XPathNodeTest::Attr(attr_name) => {
                if idx != last_idx {
                    return Err("attribute selector '@attr' must be the final step".to_owned());
                }
                let mut results = Vec::new();
                for el in &current {
                    if step.axis == XPathAxis::Descendant {
                        collect_descendant_attrs(el, attr_name, &mut results);
                    } else if let Some(val) = el.attr(attr_name) {
                        results.push(val.to_owned());
                    }
                }
                return Ok(results);
            }
            XPathNodeTest::Text => {
                if idx != last_idx {
                    return Err("'text()' must be the final step".to_owned());
                }
                let mut results = Vec::new();
                for el in &current {
                    if step.axis == XPathAxis::Descendant {
                        collect_descendant_texts(el, &mut results);
                    } else {
                        let t = el.direct_text();
                        if !t.is_empty() {
                            results.push(t);
                        }
                    }
                }
                return Ok(results);
            }
            XPathNodeTest::Tag(_) | XPathNodeTest::Any => {
                let mut next: Vec<&XmlElement> = Vec::new();
                for el in &current {
                    let mut candidates: Vec<&XmlElement> = Vec::new();
                    match step.axis {
                        XPathAxis::Child => {
                            for child in &el.children {
                                if let XmlNode::Element(c) = child {
                                    if matches_test(c, &step.test) {
                                        candidates.push(c);
                                    }
                                }
                            }
                        }
                        XPathAxis::Descendant => {
                            collect_descendants(el, &step.test, &mut candidates);
                        }
                    }
                    apply_predicates(&mut candidates, &step.predicates);
                    next.extend(candidates);
                }
                current = next;
            }
        }
    }

    Ok(current.into_iter().map(XmlElement::inner_text).collect())
}

fn matches_test(el: &XmlElement, test: &XPathNodeTest) -> bool {
    match test {
        XPathNodeTest::Tag(t) => el.tag == *t,
        XPathNodeTest::Any => true,
        XPathNodeTest::Attr(_) | XPathNodeTest::Text => false,
    }
}

fn collect_descendants<'a>(
    el: &'a XmlElement,
    test: &XPathNodeTest,
    out: &mut Vec<&'a XmlElement>,
) {
    for child in &el.children {
        if let XmlNode::Element(c) = child {
            if matches_test(c, test) {
                out.push(c);
            }
            collect_descendants(c, test, out);
        }
    }
}

fn collect_descendant_attrs(el: &XmlElement, attr_name: &str, out: &mut Vec<String>) {
    for child in &el.children {
        if let XmlNode::Element(c) = child {
            if let Some(val) = c.attr(attr_name) {
                out.push(val.to_owned());
            }
            collect_descendant_attrs(c, attr_name, out);
        }
    }
}

fn collect_descendant_texts(el: &XmlElement, out: &mut Vec<String>) {
    for child in &el.children {
        match child {
            XmlNode::Text(t) if !t.is_empty() => out.push(t.clone()),
            XmlNode::Element(c) => collect_descendant_texts(c, out),
            XmlNode::Text(_) => {}
        }
    }
}

fn apply_predicates(candidates: &mut Vec<&XmlElement>, predicates: &[XPathPredicate]) {
    for pred in predicates {
        match pred {
            XPathPredicate::AttrEq { name, value } => {
                candidates.retain(|el| el.attr(name) == Some(value.as_str()));
            }
            XPathPredicate::AttrPresent(name) => {
                candidates.retain(|el| el.attr(name).is_some());
            }
            XPathPredicate::Index(one_based) => {
                if *one_based == 0 {
                    candidates.clear();
                } else if let Some(el) = candidates.get(*one_based - 1).copied() {
                    candidates.clear();
                    candidates.push(el);
                } else {
                    candidates.clear();
                }
            }
        }
    }
}

fn parse_xpath(expr: &str) -> Result<Vec<XPathStep>, String> {
    if expr.is_empty() {
        return Err("XPath expression is empty".to_owned());
    }
    if !expr.starts_with('/') {
        return Err("XPath expression must start with '/' or '//'".to_owned());
    }

    let bytes = expr.as_bytes();
    let mut pos = 0;
    let mut steps = Vec::new();

    while pos < bytes.len() {
        let axis = if expr[pos..].starts_with("//") {
            pos += 2;
            XPathAxis::Descendant
        } else if bytes[pos] == b'/' {
            pos += 1;
            XPathAxis::Child
        } else {
            return Err(format!("expected '/' at byte {pos}"));
        };

        if pos >= bytes.len() {
            return Err("trailing '/' in XPath expression".to_owned());
        }

        let test_start = pos;
        let test = if bytes[pos] == b'@' {
            pos += 1;
            let name_start = pos;
            while pos < bytes.len() && !matches!(bytes[pos], b'/' | b'[') {
                pos += 1;
            }
            let name = expr[name_start..pos].trim();
            if name.is_empty() {
                return Err("expected attribute name after '@'".to_owned());
            }
            XPathNodeTest::Attr(name.to_owned())
        } else if expr[pos..].starts_with("text()") {
            pos += "text()".len();
            XPathNodeTest::Text
        } else if bytes[pos] == b'*' {
            pos += 1;
            XPathNodeTest::Any
        } else {
            while pos < bytes.len() && !matches!(bytes[pos], b'/' | b'[') {
                pos += 1;
            }
            let tag = expr[test_start..pos].trim();
            if tag.is_empty() {
                return Err(format!("expected tag name at byte {test_start}"));
            }
            XPathNodeTest::Tag(tag.to_owned())
        };

        let mut predicates = Vec::new();
        while pos < bytes.len() && bytes[pos] == b'[' {
            let (pred, next_pos) = parse_xpath_predicate(expr, pos)?;
            predicates.push(pred);
            pos = next_pos;
        }

        steps.push(XPathStep {
            axis,
            test,
            predicates,
        });
    }

    Ok(steps)
}

fn parse_xpath_predicate(expr: &str, start: usize) -> Result<(XPathPredicate, usize), String> {
    let bytes = expr.as_bytes();
    let mut pos = start + 1; // skip '['
    let mut in_quote: Option<u8> = None;
    while pos < bytes.len() {
        let b = bytes[pos];
        if let Some(q) = in_quote {
            if b == q {
                in_quote = None;
            }
        } else if b == b'\'' || b == b'"' {
            in_quote = Some(b);
        } else if b == b']' {
            let inner = expr[start + 1..pos].trim();
            if inner.is_empty() {
                return Err("empty XPath predicate '[]'".to_owned());
            }
            if let Some(rest) = inner.strip_prefix('@') {
                if let Some((attr, rhs)) = rest.split_once('=') {
                    let attr = attr.trim();
                    let rhs = rhs.trim();
                    let val = rhs
                        .strip_prefix('\'')
                        .and_then(|s| s.strip_suffix('\''))
                        .or_else(|| rhs.strip_prefix('"').and_then(|s| s.strip_suffix('"')))
                        .ok_or_else(|| format!("expected quoted value in predicate '[{inner}]'"))?;
                    return Ok((
                        XPathPredicate::AttrEq {
                            name: attr.to_owned(),
                            value: val.to_owned(),
                        },
                        pos + 1,
                    ));
                }
                return Ok((XPathPredicate::AttrPresent(rest.trim().to_owned()), pos + 1));
            }
            let idx = inner
                .parse::<usize>()
                .map_err(|_| format!("unsupported XPath predicate '[{inner}]'"))?;
            return Ok((XPathPredicate::Index(idx), pos + 1));
        }
        pos += 1;
    }
    Err("unclosed '[' in XPath predicate".to_owned())
}

fn is_html_void_tag(tag: &str) -> bool {
    matches!(
        tag.to_ascii_lowercase().as_str(),
        "area"
            | "base"
            | "br"
            | "col"
            | "embed"
            | "hr"
            | "img"
            | "input"
            | "link"
            | "meta"
            | "param"
            | "source"
            | "track"
            | "wbr"
    )
}

fn parse_xml_nodes(src: &str) -> Vec<XmlNode> {
    let mut stack: Vec<XmlElement> = vec![XmlElement {
        tag: String::new(),
        attrs: Vec::new(),
        children: Vec::new(),
    }];
    let bytes = src.as_bytes();
    let mut pos = 0;

    while pos < bytes.len() {
        if bytes[pos] == b'<' {
            if src[pos..].starts_with("<!--") {
                if let Some(end) = src[pos + 4..].find("-->") {
                    pos += 4 + end + 3;
                    continue;
                }
                break;
            }
            if src[pos..].starts_with("<![CDATA[") {
                if let Some(end) = src[pos + 9..].find("]]>") {
                    let text = &src[pos + 9..pos + 9 + end];
                    if let Some(top) = stack.last_mut() {
                        top.children.push(XmlNode::Text(text.to_owned()));
                    }
                    pos += 9 + end + 3;
                    continue;
                }
                break;
            }
            if src[pos..].starts_with("<?") {
                if let Some(end) = src[pos + 2..].find("?>") {
                    pos += 2 + end + 2;
                    continue;
                }
                break;
            }
            if src[pos..].starts_with("<!") {
                if let Some(end) = src[pos + 2..].find('>') {
                    pos += 2 + end + 1;
                    continue;
                }
                break;
            }
            if src[pos..].starts_with("</") {
                if let Some(end) = src[pos + 2..].find('>') {
                    let close_tag = src[pos + 2..pos + 2 + end].trim();
                    // Unwind stack back to matching tag (tolerant for HTML).
                    if let Some(match_idx) = stack
                        .iter()
                        .rposition(|el| !el.tag.is_empty() && el.tag == close_tag)
                    {
                        while stack.len() > match_idx {
                            if let Some(el) = stack.pop() {
                                if let Some(parent) = stack.last_mut() {
                                    parent.children.push(XmlNode::Element(el));
                                }
                            }
                        }
                    }
                    pos += 2 + end + 1;
                    continue;
                }
                break;
            }

            // Opening or self-closing tag.
            if let Some(open) = parse_open_tag(src, pos) {
                pos = open.next_pos;
                let is_void = open.self_closing || is_html_void_tag(&open.tag);
                let el = XmlElement {
                    tag: open.tag,
                    attrs: open.attrs,
                    children: Vec::new(),
                };
                if is_void {
                    if let Some(parent) = stack.last_mut() {
                        parent.children.push(XmlNode::Element(el));
                    }
                } else {
                    stack.push(el);
                }
                continue;
            }
            pos += 1;
        } else {
            let next_lt = src[pos..].find('<').map_or(bytes.len(), |i| pos + i);
            let raw_text = &src[pos..next_lt];
            if !raw_text.is_empty() {
                if let Some(top) = stack.last_mut() {
                    top.children
                        .push(XmlNode::Text(decode_xml_entities(raw_text)));
                }
            }
            pos = next_lt;
        }
    }

    while stack.len() > 1 {
        if let Some(el) = stack.pop() {
            if let Some(parent) = stack.last_mut() {
                parent.children.push(XmlNode::Element(el));
            }
        }
    }

    stack.pop().map_or_else(Vec::new, |root| root.children)
}

struct OpenTag {
    tag: String,
    attrs: Vec<(String, String)>,
    self_closing: bool,
    next_pos: usize,
}

fn parse_open_tag(src: &str, start: usize) -> Option<OpenTag> {
    let bytes = src.as_bytes();
    let mut pos = start + 1; // skip '<'
    let tag_start = pos;
    while pos < bytes.len()
        && !bytes[pos].is_ascii_whitespace()
        && !matches!(bytes[pos], b'>' | b'/')
    {
        pos += 1;
    }
    if pos == tag_start {
        return None;
    }
    let tag = src[tag_start..pos].to_owned();
    let mut attrs = Vec::new();
    let mut self_closing = false;

    while pos < bytes.len() {
        while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
            pos += 1;
        }
        if pos >= bytes.len() {
            break;
        }
        if bytes[pos] == b'/' && bytes.get(pos + 1) == Some(&b'>') {
            self_closing = true;
            pos += 2;
            return Some(OpenTag {
                tag,
                attrs,
                self_closing,
                next_pos: pos,
            });
        }
        if bytes[pos] == b'>' {
            pos += 1;
            return Some(OpenTag {
                tag,
                attrs,
                self_closing,
                next_pos: pos,
            });
        }

        let name_start = pos;
        while pos < bytes.len()
            && !bytes[pos].is_ascii_whitespace()
            && !matches!(bytes[pos], b'=' | b'>' | b'/')
        {
            pos += 1;
        }
        let name = src[name_start..pos].to_owned();
        while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
            pos += 1;
        }
        let value = if bytes.get(pos) == Some(&b'=') {
            pos += 1;
            while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
                pos += 1;
            }
            if matches!(bytes.get(pos), Some(b'"' | b'\'')) {
                let q = bytes[pos];
                pos += 1;
                let v_start = pos;
                while pos < bytes.len() && bytes[pos] != q {
                    pos += 1;
                }
                let val = decode_xml_entities(&src[v_start..pos]);
                if pos < bytes.len() {
                    pos += 1;
                }
                val
            } else {
                let v_start = pos;
                while pos < bytes.len()
                    && !bytes[pos].is_ascii_whitespace()
                    && !matches!(bytes[pos], b'>' | b'/')
                {
                    pos += 1;
                }
                decode_xml_entities(&src[v_start..pos])
            }
        } else {
            String::new()
        };
        if !name.is_empty() {
            attrs.push((name, value));
        }
    }

    None
}

fn decode_xml_entities(input: &str) -> String {
    if !input.contains('&') {
        return input.to_owned();
    }
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        rest = &rest[amp + 1..];
        if let Some(semi) = rest.find(';') {
            let entity = &rest[..semi];
            let decoded = match entity {
                "lt" => Some('<'),
                "gt" => Some('>'),
                "amp" => Some('&'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                s if s.starts_with("#x") || s.starts_with("#X") => u32::from_str_radix(&s[2..], 16)
                    .ok()
                    .and_then(char::from_u32),
                s if s.starts_with('#') => s[1..].parse::<u32>().ok().and_then(char::from_u32),
                _ => None,
            };
            if let Some(ch) = decoded {
                out.push(ch);
                rest = &rest[semi + 1..];
            } else {
                out.push('&');
            }
        } else {
            out.push('&');
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::api::json_cst::parse_json_cst;

    #[test]
    fn jsonpath_preserves_exact_raw_numbers() {
        let cst = parse_json_cst(
            r#"{"items":[{"id":9007199254740993,"price":1.00},{"id":42,"price":2.50}],"nested":{"id":99}}"#,
        )
        .unwrap();

        let big = eval_jsonpath_cst(&cst.root, "$.items[0].id").unwrap();
        assert_eq!(
            big,
            vec![JsonNode::Number {
                raw: "9007199254740993".into()
            }]
        );

        let prices = eval_jsonpath_cst(&cst.root, "$.items[*]['price']").unwrap();
        assert_eq!(
            prices,
            vec![
                JsonNode::Number { raw: "1.00".into() },
                JsonNode::Number { raw: "2.50".into() }
            ]
        );

        let all_ids = eval_jsonpath_cst(&cst.root, "$..id").unwrap();
        assert_eq!(all_ids.len(), 3);
        assert_eq!(
            all_ids[0],
            JsonNode::Number {
                raw: "9007199254740993".into()
            }
        );
    }

    #[test]
    fn xpath_subset_queries_xml() {
        let xml = r#"<?xml version="1.0"?>
        <catalog>
            <book id="b1" lang="en"><title>Rust &amp; Friends</title></book>
            <book id="b2" lang="fr"><title>Bonjour</title></book>
        </catalog>"#;

        assert_eq!(
            eval_xpath_simple(xml, "/catalog/book[1]/title").unwrap(),
            vec!["Rust & Friends"]
        );
        assert_eq!(
            eval_xpath_simple(xml, "//book[@lang='fr']/title/text()").unwrap(),
            vec!["Bonjour"]
        );
        assert_eq!(
            eval_xpath_simple(xml, "//book/@id").unwrap(),
            vec!["b1", "b2"]
        );
        assert_eq!(
            eval_xpath_simple(xml, "//title").unwrap(),
            vec!["Rust & Friends", "Bonjour"]
        );
    }

    #[test]
    fn jsonpath_handles_placeholder_nodes() {
        let cst =
            parse_json_cst(r#"{"req": {{req_id}}, "ts": {{ $timestamp }}, "ok": true}"#).unwrap();
        let req = eval_jsonpath_cst(&cst.root, "$.req").unwrap();
        assert_eq!(
            req,
            vec![JsonNode::Placeholder {
                raw: "{{req_id}}".into(),
                name: "req_id".into(),
            }]
        );
        let all = eval_jsonpath_cst(&cst.root, "$.*").unwrap();
        assert_eq!(all.len(), 3);
        let none = eval_jsonpath_cst(&cst.root, "$.req.nested").unwrap();
        assert!(none.is_empty());
    }

    #[test]
    fn rejects_invalid_queries() {
        let cst = parse_json_cst(r#"{"a":1}"#).unwrap();
        assert!(eval_jsonpath_cst(&cst.root, "a.b").is_err());
        assert!(eval_jsonpath_cst(&cst.root, "$.a[abc]").is_err());

        assert!(eval_xpath_simple("<a/>", "a/b").is_err());
        assert!(eval_xpath_simple("<a/>", "").is_err());
    }
}
