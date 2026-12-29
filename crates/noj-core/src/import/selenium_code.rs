//! Best-effort Selenium WebDriver code importers for Python and Java (#460 Step 4).
use std::collections::HashMap;

use serde_json::{json, Map, Value};

use crate::testcase::{ActionKind, Locator, Step, Target, Test};

use super::{
    is_secret_like_name, make_placeholder_id, slugify_name, warn_unrunnable, ImportReport,
    UnmappedItem,
};

fn unquote(s: &str) -> String {
    let t = s.trim();
    if t.len() >= 2
        && ((t.starts_with('\'') && t.ends_with('\'')) || (t.starts_with('"') && t.ends_with('"')))
    {
        return t[1..t.len() - 1].to_owned();
    }
    t.to_owned()
}

fn split_args(raw: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    let mut escape = false;
    for ch in raw.chars() {
        if escape {
            cur.push(ch);
            escape = false;
            continue;
        }
        match quote {
            Some(q) => {
                if ch == '\\' {
                    escape = true;
                } else if ch == q {
                    quote = None;
                }
                cur.push(ch);
            }
            None => match ch {
                '\'' | '"' => {
                    quote = Some(ch);
                    cur.push(ch);
                }
                '(' | '[' | '{' => {
                    depth += 1;
                    cur.push(ch);
                }
                ')' | ']' | '}' => {
                    depth -= 1;
                    cur.push(ch);
                }
                ',' if depth == 0 => {
                    out.push(cur.trim().to_owned());
                    cur.clear();
                }
                _ => cur.push(ch),
            },
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur.trim().to_owned());
    }
    out
}

fn find_matching_paren(s: &str) -> Option<usize> {
    let mut depth = 1i32;
    let mut quote: Option<char> = None;
    let mut escape = false;
    for (idx, ch) in s.char_indices() {
        if escape {
            escape = false;
            continue;
        }
        match quote {
            Some(q) => {
                if ch == '\\' {
                    escape = true;
                } else if ch == q {
                    quote = None;
                }
            }
            None => match ch {
                '\'' | '"' => quote = Some(ch),
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(idx);
                    }
                }
                _ => {}
            },
        }
    }
    None
}

fn opts(pairs: &[(&str, Value)]) -> Option<Map<String, Value>> {
    let mut m = Map::new();
    for (k, v) in pairs {
        m.insert((*k).to_owned(), v.clone());
    }
    Some(m)
}

fn by_to_target(by_kind: &str, raw_val: &str) -> Option<Target> {
    let val = unquote(raw_val);
    if val.is_empty() {
        return None;
    }
    let mut extra = Map::new();
    let loc = match by_kind.trim().to_ascii_lowercase().as_str() {
        "id" => {
            extra.insert("value".into(), Value::String(format!("#{val}")));
            Locator {
                kind: "css".into(),
                extra,
            }
        }
        "name" => {
            extra.insert(
                "value".into(),
                Value::String(format!("[name=\"{}\"]", val.replace('"', "\\\""))),
            );
            Locator {
                kind: "css".into(),
                extra,
            }
        }
        "css_selector" | "cssselector" => {
            extra.insert("value".into(), Value::String(val));
            Locator {
                kind: "css".into(),
                extra,
            }
        }
        "class_name" | "classname" => {
            extra.insert("value".into(), Value::String(format!(".{val}")));
            Locator {
                kind: "css".into(),
                extra,
            }
        }
        "tag_name" | "tagname" => {
            extra.insert("value".into(), Value::String(val));
            Locator {
                kind: "css".into(),
                extra,
            }
        }
        "xpath" => {
            extra.insert("value".into(), Value::String(val));
            Locator {
                kind: "xpath".into(),
                extra,
            }
        }
        "link_text" | "linktext" | "partial_link_text" | "partiallinktext" => {
            extra.insert("role".into(), Value::String("link".into()));
            extra.insert("name".into(), Value::String(val));
            Locator {
                kind: "role".into(),
                extra,
            }
        }
        _ => return None,
    };
    Some(Target {
        element: None,
        locators: Some(vec![loc]),
        extra: Default::default(),
    })
}

fn target_selector_hint(target: &Option<Target>) -> String {
    target
        .as_ref()
        .and_then(|t| t.locators.as_ref())
        .and_then(|l| l.first())
        .and_then(|loc| {
            loc.extra
                .get("value")
                .or_else(|| loc.extra.get("name"))
                .or_else(|| loc.extra.get("text"))
                .and_then(Value::as_str)
        })
        .unwrap_or("")
        .to_owned()
}

fn sanitize_send_keys(
    var_hint: &str,
    target: &Option<Target>,
    raw_arg: &str,
    line_no: usize,
    warnings: &mut Vec<String>,
) -> String {
    let trimmed = raw_arg.trim();
    let is_literal = (trimmed.starts_with('\'') && trimmed.ends_with('\''))
        || (trimmed.starts_with('"') && trimmed.ends_with('"'));
    let sel_hint = target_selector_hint(target);
    if is_literal && (is_secret_like_name(var_hint) || is_secret_like_name(&sel_hint)) {
        warnings.push(format!(
            "Line {line_no}: password-like send_keys literal replaced with {{{{password}}}}."
        ));
        "{{password}}".to_owned()
    } else {
        unquote(trimmed)
    }
}

fn make_step(
    step_num: &mut usize,
    action: ActionKind,
    target: Option<Target>,
    value: Option<String>,
    options: Option<Map<String, Value>>,
) -> Step {
    *step_num += 1;
    Step {
        id: format!("s{}", *step_num),
        action,
        target,
        value,
        options,
        enabled: true,
        optional: false,
        when: None,
        extra: Default::default(),
    }
}

fn parse_py_by_pair(args_str: &str) -> Option<Target> {
    let inner = args_str
        .trim()
        .trim_start_matches('(')
        .trim_end_matches(')');
    let args = split_args(inner);
    if args.len() < 2 {
        return None;
    }
    let by_kind = args[0].trim().strip_prefix("By.").unwrap_or(args[0].trim());
    by_to_target(by_kind, &args[1])
}

fn parse_java_by_call(expr: &str) -> Option<Target> {
    let rest = expr.trim().strip_prefix("By.")?;
    let (kind, after) = rest.split_once('(')?;
    let end = find_matching_paren(after)?;
    by_to_target(kind, &after[..end])
}

fn parse_py_find_element(expr: &str) -> Option<(Target, &str)> {
    let pos = expr.find("find_element(")?;
    let after = &expr[pos + "find_element(".len()..];
    let end = find_matching_paren(after)?;
    let target = parse_py_by_pair(&after[..end])?;
    Some((target, &after[end + 1..]))
}

fn parse_java_find_element(expr: &str) -> Option<(Target, &str)> {
    let pos = expr.find("findElement(")?;
    let after = &expr[pos + "findElement(".len()..];
    let end = find_matching_paren(after)?;
    let target = parse_java_by_call(&after[..end])?;
    Some((target, &after[end + 1..]))
}

fn is_valid_ident(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn push_unmapped(report: &mut ImportReport, test_name: &str, line_no: usize, line: &str) {
    let cmd = line
        .split(['(', ' '])
        .next()
        .unwrap_or(line)
        .trim()
        .to_owned();
    report.unmapped.push(UnmappedItem {
        test_name: test_name.to_owned(),
        index: line_no as u32,
        command: cmd,
        target: format!("{test_name}:{line_no}"),
        reason: format!("Unrecognized WebDriver statement at line {line_no}"),
    });
}

/// Best-effort line/statement parser for Python Selenium WebDriver scripts.
pub fn parse_selenium_python(name: &str, src: &str) -> ImportReport {
    let test_name = if name.trim().is_empty() {
        "Selenium Python Test".to_owned()
    } else {
        name.trim().to_owned()
    };
    let id = make_placeholder_id(0).unwrap_or_else(|_| unreachable!());
    let mut test = Test::new(id, test_name.clone());
    let mut report = ImportReport::default();
    let mut step_num = 0usize;
    let mut locals: HashMap<String, Target> = HashMap::new();

    for (line_idx, raw_line) in src.lines().enumerate() {
        let line_no = line_idx + 1;
        let line = raw_line.trim();
        if line.is_empty()
            || line.starts_with('#')
            || line.starts_with("import ")
            || line.starts_with("from ")
            || line.starts_with("def ")
            || line.starts_with("class ")
            || line.contains("webdriver.")
            || line == "driver.quit()"
            || line == "driver.close()"
        {
            continue;
        }

        // 1. driver.get(...)
        if let Some(after) = line.strip_prefix("driver.get(") {
            if let Some(end) = find_matching_paren(after) {
                test.steps.push(make_step(
                    &mut step_num,
                    ActionKind::Navigate,
                    None,
                    Some(unquote(&after[..end])),
                    None,
                ));
                continue;
            }
        }

        // 2. time.sleep(...)
        if let Some(after) = line.strip_prefix("time.sleep(") {
            if let Some(end) = find_matching_paren(after) {
                let secs: f64 = after[..end].trim().parse().unwrap_or(1.0);
                let ms = (secs * 1000.0).round().max(0.0) as u64;
                test.steps.push(make_step(
                    &mut step_num,
                    ActionKind::WaitFor,
                    None,
                    Some(ms.to_string()),
                    opts(&[("kind", json!("time"))]),
                ));
                continue;
            }
        }

        // 3. driver.switch_to.frame(...)
        if let Some(after) = line.strip_prefix("driver.switch_to.frame(") {
            if let Some(end) = find_matching_paren(after) {
                let arg = after[..end].trim();
                let target = locals.get(arg).cloned();
                let value = target.is_none().then(|| unquote(arg));
                test.steps.push(make_step(
                    &mut step_num,
                    ActionKind::SwitchFrame,
                    target,
                    value,
                    None,
                ));
                continue;
            }
        }

        // 4. WebDriverWait(...).until(EC.<cond>(...))
        if line.starts_with("WebDriverWait(") && line.contains(".until(") {
            if let Some(pos) = line.find(".until(") {
                let after = &line[pos + ".until(".len()..];
                if let Some(end) = find_matching_paren(after) {
                    let cond = after[..end].trim();
                    let cond_stripped = cond.strip_prefix("EC.").unwrap_or(cond);
                    if let Some(rest) = cond_stripped
                        .strip_prefix("visibility_of_element_located(")
                        .or_else(|| cond_stripped.strip_prefix("presence_of_element_located("))
                    {
                        if let Some(cend) = find_matching_paren(rest) {
                            if let Some(target) = parse_py_by_pair(&rest[..cend]) {
                                test.steps.push(make_step(
                                    &mut step_num,
                                    ActionKind::WaitFor,
                                    Some(target),
                                    None,
                                    opts(&[("kind", json!("element"))]),
                                ));
                                continue;
                            }
                        }
                    } else if let Some(rest) = cond_stripped.strip_prefix("url_contains(") {
                        if let Some(cend) = find_matching_paren(rest) {
                            test.steps.push(make_step(
                                &mut step_num,
                                ActionKind::WaitFor,
                                None,
                                Some(unquote(&rest[..cend])),
                                opts(&[("kind", json!("url"))]),
                            ));
                            continue;
                        }
                    } else if let Some(rest) = cond_stripped.strip_prefix("title_is(") {
                        if let Some(cend) = find_matching_paren(rest) {
                            test.steps.push(make_step(
                                &mut step_num,
                                ActionKind::Assert,
                                None,
                                Some(unquote(&rest[..cend])),
                                opts(&[("check", json!("titleEquals"))]),
                            ));
                            continue;
                        }
                    }
                }
            }
            push_unmapped(&mut report, &test_name, line_no, line);
            continue;
        }

        // 5. Select(<el>).select_by_visible_text / select_by_value
        if let Some(after) = line.strip_prefix("Select(") {
            if let Some(end) = find_matching_paren(after) {
                let el_expr = after[..end].trim();
                let tail = after[end + 1..].trim();
                let target = if let Some((t, _)) = parse_py_find_element(el_expr) {
                    Some(t)
                } else {
                    locals.get(el_expr).cloned()
                };
                if let Some(val_rest) = tail
                    .strip_prefix(".select_by_visible_text(")
                    .or_else(|| tail.strip_prefix(".select_by_value("))
                {
                    if let Some(vend) = find_matching_paren(val_rest) {
                        test.steps.push(make_step(
                            &mut step_num,
                            ActionKind::SelectOption,
                            target,
                            Some(unquote(&val_rest[..vend])),
                            None,
                        ));
                        continue;
                    }
                }
            }
            push_unmapped(&mut report, &test_name, line_no, line);
            continue;
        }

        // 6. ActionChains(driver).double_click(el) / context_click(el)
        if line.starts_with("ActionChains(") {
            if let Some((action, rest)) = line
                .find(".double_click(")
                .map(|p| (ActionKind::DoubleClick, &line[p + ".double_click(".len()..]))
                .or_else(|| {
                    line.find(".context_click(")
                        .map(|p| (ActionKind::RightClick, &line[p + ".context_click(".len()..]))
                })
            {
                if let Some(end) = find_matching_paren(rest) {
                    let arg = rest[..end].trim();
                    let target = locals
                        .get(arg)
                        .cloned()
                        .or_else(|| parse_py_find_element(arg).map(|(t, _)| t));
                    test.steps
                        .push(make_step(&mut step_num, action, target, None, None));
                    continue;
                }
            }
            push_unmapped(&mut report, &test_name, line_no, line);
            continue;
        }

        // 7. assert ...
        if let Some(expr) = line.strip_prefix("assert ") {
            if let Some(step) = parse_py_assert(expr.trim(), &locals, &mut step_num) {
                test.steps.push(step);
                continue;
            }
            push_unmapped(&mut report, &test_name, line_no, line);
            continue;
        }

        // 8. Local variable assignment: el = driver.find_element(...)
        if let Some((lhs, rhs)) = line.split_once('=') {
            if !rhs.starts_with('=') && is_valid_ident(lhs.trim()) {
                if let Some((target, tail)) = parse_py_find_element(rhs.trim()) {
                    if tail.trim().is_empty() {
                        locals.insert(lhs.trim().to_owned(), target);
                        continue;
                    }
                }
            }
        }

        // 9. Chained driver.find_element(...).action(...)
        if let Some((target, tail)) = parse_py_find_element(line) {
            if let Some(step) = parse_element_action(
                "",
                Some(target),
                tail.trim(),
                line_no,
                &mut step_num,
                &mut report.warnings,
            ) {
                test.steps.push(step);
                continue;
            }
            push_unmapped(&mut report, &test_name, line_no, line);
            continue;
        }

        // 10. Local variable action: el.click(), el.send_keys(...), etc.
        if let Some((var, rest)) = line.split_once('.') {
            let var = var.trim();
            if let Some(target) = locals.get(var).cloned() {
                let tail = format!(".{rest}");
                if let Some(step) = parse_element_action(
                    var,
                    Some(target),
                    &tail,
                    line_no,
                    &mut step_num,
                    &mut report.warnings,
                ) {
                    test.steps.push(step);
                    continue;
                }
            }
        }

        push_unmapped(&mut report, &test_name, line_no, line);
    }

    warn_unrunnable(&test, &mut report.warnings);
    let rel = format!("tests/{}.yml", slugify_name(&test_name));
    report.tests.push((rel, test));
    report
}

fn parse_element_action(
    var_hint: &str,
    target: Option<Target>,
    tail: &str,
    line_no: usize,
    step_num: &mut usize,
    warnings: &mut Vec<String>,
) -> Option<Step> {
    let t = tail.trim().trim_end_matches(';').trim();
    if t == ".click()" {
        return Some(make_step(step_num, ActionKind::Click, target, None, None));
    }
    if t == ".double_click()" || t == ".doubleClick()" {
        return Some(make_step(
            step_num,
            ActionKind::DoubleClick,
            target,
            None,
            None,
        ));
    }
    if t == ".context_click()" || t == ".contextClick()" {
        return Some(make_step(
            step_num,
            ActionKind::RightClick,
            target,
            None,
            None,
        ));
    }
    if t == ".clear()" {
        return Some(make_step(step_num, ActionKind::Clear, target, None, None));
    }
    if let Some(after) = t
        .strip_prefix(".send_keys(")
        .or_else(|| t.strip_prefix(".sendKeys("))
    {
        let end = find_matching_paren(after)?;
        let val = sanitize_send_keys(var_hint, &target, &after[..end], line_no, warnings);
        return Some(make_step(
            step_num,
            ActionKind::Type,
            target,
            Some(val),
            None,
        ));
    }
    None
}

fn parse_py_assert(
    expr: &str,
    locals: &HashMap<String, Target>,
    step_num: &mut usize,
) -> Option<Step> {
    if let Some((lhs, rhs)) = expr.split_once(" in ") {
        let lhs = lhs.trim();
        let rhs = rhs.trim();
        if rhs == "driver.title" {
            return Some(make_step(
                step_num,
                ActionKind::Assert,
                None,
                Some(unquote(lhs)),
                opts(&[("check", json!("titleContains"))]),
            ));
        }
        if rhs == "driver.current_url" {
            return Some(make_step(
                step_num,
                ActionKind::Assert,
                None,
                Some(unquote(lhs)),
                opts(&[("check", json!("urlMatches"))]),
            ));
        }
        if let Some(var) = rhs.strip_suffix(".text") {
            let target = locals
                .get(var.trim())
                .cloned()
                .or_else(|| parse_py_find_element(var).map(|(t, _)| t));
            return Some(make_step(
                step_num,
                ActionKind::Assert,
                target,
                Some(unquote(lhs)),
                opts(&[("check", json!("textContains"))]),
            ));
        }
    }
    if let Some((lhs, rhs)) = expr.split_once("==") {
        let lhs = lhs.trim();
        let rhs = rhs.trim();
        if lhs == "driver.title" {
            return Some(make_step(
                step_num,
                ActionKind::Assert,
                None,
                Some(unquote(rhs)),
                opts(&[("check", json!("titleEquals"))]),
            ));
        }
        if lhs == "driver.current_url" {
            return Some(make_step(
                step_num,
                ActionKind::Assert,
                None,
                Some(unquote(rhs)),
                opts(&[("check", json!("urlEquals"))]),
            ));
        }
        if let Some(var) = lhs.strip_suffix(".text") {
            let target = locals
                .get(var.trim())
                .cloned()
                .or_else(|| parse_py_find_element(var).map(|(t, _)| t));
            return Some(make_step(
                step_num,
                ActionKind::Assert,
                target,
                Some(unquote(rhs)),
                opts(&[("check", json!("textEquals"))]),
            ));
        }
    }
    if let Some(var) = expr.strip_suffix(".is_displayed()") {
        let target = locals
            .get(var.trim())
            .cloned()
            .or_else(|| parse_py_find_element(var).map(|(t, _)| t));
        return Some(make_step(
            step_num,
            ActionKind::Assert,
            target,
            None,
            opts(&[("check", json!("visible"))]),
        ));
    }
    None
}

/// Best-effort line/statement parser for Java Selenium WebDriver scripts.
pub fn parse_selenium_java(name: &str, src: &str) -> ImportReport {
    let test_name = if name.trim().is_empty() {
        "Selenium Java Test".to_owned()
    } else {
        name.trim().to_owned()
    };
    let id = make_placeholder_id(0).unwrap_or_else(|_| unreachable!());
    let mut test = Test::new(id, test_name.clone());
    let mut report = ImportReport::default();
    let mut step_num = 0usize;
    let mut locals: HashMap<String, Target> = HashMap::new();

    for (line_idx, raw_line) in src.lines().enumerate() {
        let line_no = line_idx + 1;
        let line = raw_line.trim();
        if line.is_empty()
            || line.starts_with("//")
            || line.starts_with("/*")
            || line.starts_with('*')
            || line.starts_with("package ")
            || line.starts_with("import ")
            || line.starts_with('@')
            || line.starts_with("public class ")
            || line.starts_with("class ")
            || line.starts_with("public void ")
            || line.starts_with("void ")
            || line == "{"
            || line == "}"
            || line.starts_with("WebDriver driver")
            || line == "driver.quit();"
            || line == "driver.close();"
        {
            continue;
        }
        let stmt = line.trim_end_matches(';').trim();

        // 1. driver.get(...)
        if let Some(after) = stmt.strip_prefix("driver.get(") {
            if let Some(end) = find_matching_paren(after) {
                test.steps.push(make_step(
                    &mut step_num,
                    ActionKind::Navigate,
                    None,
                    Some(unquote(&after[..end])),
                    None,
                ));
                continue;
            }
        }

        // 2. Thread.sleep(<ms>)
        if let Some(after) = stmt.strip_prefix("Thread.sleep(") {
            if let Some(end) = find_matching_paren(after) {
                let ms: u64 = after[..end]
                    .trim()
                    .trim_end_matches(['L', 'l'])
                    .parse()
                    .unwrap_or(1000);
                test.steps.push(make_step(
                    &mut step_num,
                    ActionKind::WaitFor,
                    None,
                    Some(ms.to_string()),
                    opts(&[("kind", json!("time"))]),
                ));
                continue;
            }
        }

        // 3. driver.switchTo().frame(...)
        if let Some(after) = stmt.strip_prefix("driver.switchTo().frame(") {
            if let Some(end) = find_matching_paren(after) {
                let arg = after[..end].trim();
                let target = locals.get(arg).cloned();
                let value = target.is_none().then(|| unquote(arg));
                test.steps.push(make_step(
                    &mut step_num,
                    ActionKind::SwitchFrame,
                    target,
                    value,
                    None,
                ));
                continue;
            }
        }

        // 4. new WebDriverWait(...).until(ExpectedConditions.<cond>(...))
        if stmt.contains("WebDriverWait(") && stmt.contains(".until(") {
            if let Some(pos) = stmt.find(".until(") {
                let after = &stmt[pos + ".until(".len()..];
                if let Some(end) = find_matching_paren(after) {
                    let cond = after[..end].trim();
                    let cond_stripped = cond.strip_prefix("ExpectedConditions.").unwrap_or(cond);
                    if let Some(rest) = cond_stripped
                        .strip_prefix("visibilityOfElementLocated(")
                        .or_else(|| cond_stripped.strip_prefix("presenceOfElementLocated("))
                    {
                        if let Some(cend) = find_matching_paren(rest) {
                            if let Some(target) = parse_java_by_call(&rest[..cend]) {
                                test.steps.push(make_step(
                                    &mut step_num,
                                    ActionKind::WaitFor,
                                    Some(target),
                                    None,
                                    opts(&[("kind", json!("element"))]),
                                ));
                                continue;
                            }
                        }
                    } else if let Some(rest) = cond_stripped.strip_prefix("urlContains(") {
                        if let Some(cend) = find_matching_paren(rest) {
                            test.steps.push(make_step(
                                &mut step_num,
                                ActionKind::WaitFor,
                                None,
                                Some(unquote(&rest[..cend])),
                                opts(&[("kind", json!("url"))]),
                            ));
                            continue;
                        }
                    } else if let Some(rest) = cond_stripped.strip_prefix("titleIs(") {
                        if let Some(cend) = find_matching_paren(rest) {
                            test.steps.push(make_step(
                                &mut step_num,
                                ActionKind::Assert,
                                None,
                                Some(unquote(&rest[..cend])),
                                opts(&[("check", json!("titleEquals"))]),
                            ));
                            continue;
                        }
                    }
                }
            }
            push_unmapped(&mut report, &test_name, line_no, line);
            continue;
        }

        // 5. new Select(<el>).selectByVisibleText / selectByValue
        if let Some(after) = stmt
            .strip_prefix("new Select(")
            .or_else(|| stmt.strip_prefix("Select("))
        {
            if let Some(end) = find_matching_paren(after) {
                let el_expr = after[..end].trim();
                let tail = after[end + 1..].trim();
                let target = if let Some((t, _)) = parse_java_find_element(el_expr) {
                    Some(t)
                } else {
                    locals.get(el_expr).cloned()
                };
                if let Some(val_rest) = tail
                    .strip_prefix(".selectByVisibleText(")
                    .or_else(|| tail.strip_prefix(".selectByValue("))
                {
                    if let Some(vend) = find_matching_paren(val_rest) {
                        test.steps.push(make_step(
                            &mut step_num,
                            ActionKind::SelectOption,
                            target,
                            Some(unquote(&val_rest[..vend])),
                            None,
                        ));
                        continue;
                    }
                }
            }
            push_unmapped(&mut report, &test_name, line_no, line);
            continue;
        }

        // 6. new Actions(driver).doubleClick(el) / contextClick(el)
        if stmt.starts_with("new Actions(") {
            if let Some((action, rest)) = stmt
                .find(".doubleClick(")
                .map(|p| (ActionKind::DoubleClick, &stmt[p + ".doubleClick(".len()..]))
                .or_else(|| {
                    stmt.find(".contextClick(")
                        .map(|p| (ActionKind::RightClick, &stmt[p + ".contextClick(".len()..]))
                })
            {
                if let Some(end) = find_matching_paren(rest) {
                    let arg = rest[..end].trim();
                    let target = locals
                        .get(arg)
                        .cloned()
                        .or_else(|| parse_java_find_element(arg).map(|(t, _)| t));
                    test.steps
                        .push(make_step(&mut step_num, action, target, None, None));
                    continue;
                }
            }
            push_unmapped(&mut report, &test_name, line_no, line);
            continue;
        }

        // 7. Assert.assertEquals / Assert.assertTrue / Assertions.assertEquals / Assertions.assertTrue
        if let Some(step) = parse_java_assert(stmt, &locals, &mut step_num) {
            test.steps.push(step);
            continue;
        }

        // 8. Local WebElement assignment: WebElement el = driver.findElement(...)
        if let Some((lhs, rhs)) = stmt.split_once('=') {
            if !rhs.starts_with('=') {
                let tokens: Vec<&str> = lhs.split_whitespace().collect();
                let var = match tokens.as_slice() {
                    [v] | ["WebElement" | "var", v] | ["final", "WebElement" | "var", v] => {
                        Some(*v)
                    }
                    _ => None,
                };
                if let Some(var) = var.filter(|v| is_valid_ident(v)) {
                    if let Some((target, tail)) = parse_java_find_element(rhs.trim()) {
                        if tail.trim().is_empty() {
                            locals.insert(var.to_owned(), target);
                            continue;
                        }
                    }
                }
            }
        }

        // 9. Chained driver.findElement(...).action(...)
        if let Some((target, tail)) = parse_java_find_element(stmt) {
            if let Some(step) = parse_element_action(
                "",
                Some(target),
                tail.trim(),
                line_no,
                &mut step_num,
                &mut report.warnings,
            ) {
                test.steps.push(step);
                continue;
            }
            push_unmapped(&mut report, &test_name, line_no, line);
            continue;
        }

        // 10. Local variable action: el.click(); el.sendKeys(...);
        if let Some((var, rest)) = stmt.split_once('.') {
            let var = var.trim();
            if let Some(target) = locals.get(var).cloned() {
                let tail = format!(".{rest}");
                if let Some(step) = parse_element_action(
                    var,
                    Some(target),
                    &tail,
                    line_no,
                    &mut step_num,
                    &mut report.warnings,
                ) {
                    test.steps.push(step);
                    continue;
                }
            }
        }

        push_unmapped(&mut report, &test_name, line_no, line);
    }

    warn_unrunnable(&test, &mut report.warnings);
    let rel = format!("tests/{}.yml", slugify_name(&test_name));
    report.tests.push((rel, test));
    report
}

fn parse_java_assert(
    stmt: &str,
    locals: &HashMap<String, Target>,
    step_num: &mut usize,
) -> Option<Step> {
    let stripped = stmt
        .strip_prefix("Assert.")
        .or_else(|| stmt.strip_prefix("Assertions."))
        .unwrap_or(stmt);

    if let Some(after) = stripped.strip_prefix("assertEquals(") {
        let end = find_matching_paren(after)?;
        let args = split_args(&after[..end]);
        if args.len() == 2 {
            let (expected, actual) =
                if args[0].contains("driver.") || args[0].contains(".getText()") {
                    (&args[1], &args[0])
                } else {
                    (&args[0], &args[1])
                };
            let actual_t = actual.trim();
            if actual_t == "driver.getTitle()" {
                return Some(make_step(
                    step_num,
                    ActionKind::Assert,
                    None,
                    Some(unquote(expected)),
                    opts(&[("check", json!("titleEquals"))]),
                ));
            }
            if actual_t == "driver.getCurrentUrl()" {
                return Some(make_step(
                    step_num,
                    ActionKind::Assert,
                    None,
                    Some(unquote(expected)),
                    opts(&[("check", json!("urlEquals"))]),
                ));
            }
            if let Some(var) = actual_t.strip_suffix(".getText()") {
                let target = locals
                    .get(var.trim())
                    .cloned()
                    .or_else(|| parse_java_find_element(var).map(|(t, _)| t));
                return Some(make_step(
                    step_num,
                    ActionKind::Assert,
                    target,
                    Some(unquote(expected)),
                    opts(&[("check", json!("textEquals"))]),
                ));
            }
        }
    }

    if let Some(after) = stripped.strip_prefix("assertTrue(") {
        let end = find_matching_paren(after)?;
        let cond = after[..end].trim();
        if let Some(var) = cond.strip_suffix(".isDisplayed()") {
            let target = locals
                .get(var.trim())
                .cloned()
                .or_else(|| parse_java_find_element(var).map(|(t, _)| t));
            return Some(make_step(
                step_num,
                ActionKind::Assert,
                target,
                None,
                opts(&[("check", json!("visible"))]),
            ));
        }
        if let Some(rest) = cond.strip_prefix("driver.getTitle().contains(") {
            let cend = find_matching_paren(rest)?;
            return Some(make_step(
                step_num,
                ActionKind::Assert,
                None,
                Some(unquote(&rest[..cend])),
                opts(&[("check", json!("titleContains"))]),
            ));
        }
        if let Some(rest) = cond.strip_prefix("driver.getCurrentUrl().contains(") {
            let cend = find_matching_paren(rest)?;
            return Some(make_step(
                step_num,
                ActionKind::Assert,
                None,
                Some(unquote(&rest[..cend])),
                opts(&[("check", json!("urlMatches"))]),
            ));
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_python_webdriver_with_password_redaction_and_unmapped_lines() {
        let src = r#"
from selenium.webdriver.common.by import By
driver.get("https://demo.local/login")
pwd_input = driver.find_element(By.ID, "password")
pwd_input.clear()
pwd_input.send_keys("SecretPass123!")
driver.find_element(By.CSS_SELECTOR, "button.submit").click()
Select(driver.find_element(By.NAME, "role")).select_by_visible_text("Admin")
WebDriverWait(driver, 10).until(EC.visibility_of_element_located((By.XPATH, "//h1")))
time.sleep(1.5)
driver.switch_to.frame("main-frame")
assert "Dashboard" in driver.title
driver.execute_script("return 42;")
"#;
        let rep = parse_selenium_python("Login Py", src);
        let steps = &rep.tests[0].1.steps;
        assert_eq!(steps.len(), 9);
        assert_eq!(steps[0].action, ActionKind::Navigate);
        assert_eq!(steps[1].action, ActionKind::Clear);
        assert_eq!(steps[2].action, ActionKind::Type);
        assert_eq!(steps[2].value.as_deref(), Some("{{password}}"));
        assert_eq!(steps[3].action, ActionKind::Click);
        assert_eq!(steps[4].action, ActionKind::SelectOption);
        assert_eq!(steps[5].action, ActionKind::WaitFor);
        assert_eq!(steps[6].value.as_deref(), Some("1500"));
        assert_eq!(steps[7].action, ActionKind::SwitchFrame);
        assert_eq!(steps[8].action, ActionKind::Assert);
        assert_eq!(rep.warnings.len(), 1);
        assert_eq!(rep.unmapped.len(), 1);
        assert_eq!(rep.unmapped[0].index, 13);
        assert_eq!(rep.unmapped[0].target, "Login Py:13");
    }

    #[test]
    fn parses_java_webdriver_with_password_redaction_and_unmapped_lines() {
        let src = r#"
import org.openqa.selenium.By;
public class LoginTest {
    @Test
    public void testLogin() {
        driver.get("https://demo.local/login");
        WebElement passField = driver.findElement(By.id("user_pwd"));
        passField.sendKeys("MySecret99");
        driver.findElement(By.xpath("//button[@id='go']")).click();
        new Select(driver.findElement(By.name("env"))).selectByValue("prod");
        new WebDriverWait(driver, Duration.ofSeconds(10)).until(ExpectedConditions.urlContains("/home"));
        Thread.sleep(500);
        driver.switchTo().frame(0);
        Assert.assertEquals("Home", driver.getTitle());
        Assert.assertTrue(passField.isDisplayed());
        customHelperCall();
    }
}
"#;
        let rep = parse_selenium_java("Login Java", src);
        let steps = &rep.tests[0].1.steps;
        assert_eq!(steps.len(), 9);
        assert_eq!(steps[0].action, ActionKind::Navigate);
        assert_eq!(steps[1].value.as_deref(), Some("{{password}}"));
        assert_eq!(steps[2].action, ActionKind::Click);
        assert_eq!(steps[3].action, ActionKind::SelectOption);
        assert_eq!(steps[4].action, ActionKind::WaitFor);
        assert_eq!(steps[5].value.as_deref(), Some("500"));
        assert_eq!(steps[6].action, ActionKind::SwitchFrame);
        assert_eq!(steps[7].action, ActionKind::Assert);
        assert_eq!(steps[8].action, ActionKind::Assert);
        assert_eq!(rep.warnings.len(), 1);
        assert_eq!(rep.unmapped.len(), 1);
        assert_eq!(rep.unmapped[0].index, 16);
        assert_eq!(rep.unmapped[0].target, "Login Java:16");
    }
}
