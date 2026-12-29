//! Best-effort Katalon Groovy script importer (E11-S02, #460).
use std::collections::{BTreeMap, HashMap};

use serde_json::{json, Map, Value};

use crate::ids::TestId;
use crate::testcase::{ActionKind, Locator, Step, Target, Test};

use super::{slugify_name, ImportReport, UnmappedItem};

/// Documented table of supported Katalon `WebUI.*` keywords (published in `docs/user-guide/import-export.md`).
pub const KATALON_SUPPORTED_COMMANDS: &[(&str, &str)] = &[
    ("navigateToUrl", "navigate"),
    ("click", "click"),
    ("doubleClick", "doubleClick"),
    ("rightClick", "rightClick"),
    ("setText", "type"),
    ("setEncryptedText", "type (with {{secret_placeholder}})"),
    ("selectOptionByLabel", "selectOption"),
    ("selectOptionByValue", "selectOption"),
    ("check", "check"),
    ("uncheck", "uncheck"),
    ("sendKeys", "pressKey"),
    ("verifyElementPresent", "assert (exists)"),
    ("verifyElementNotPresent", "assert (notExists)"),
    ("verifyElementVisible", "assert (visible)"),
    ("verifyElementText", "assert (textEquals)"),
    ("waitForElementVisible", "waitFor (element)"),
    ("delay", "waitFor (time)"),
    ("scrollToElement", "scrollTo"),
    ("uploadFile", "uploadFile"),
    ("switchToFrame", "switchFrame"),
    ("switchToWindowIndex", "switchTab"),
];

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
    for ch in raw.chars() {
        match quote {
            Some(q) => {
                cur.push(ch);
                if ch == q {
                    quote = None;
                }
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

fn normalize_obj_path(raw: &str) -> String {
    raw.trim()
        .replace('\\', "/")
        .trim_start_matches('/')
        .to_owned()
}

fn lookup_obj_key<'a>(obj_path: &str, obj_map: &'a BTreeMap<String, String>) -> Option<&'a String> {
    let norm = normalize_obj_path(obj_path);
    if let Some(k) = obj_map.get(&norm) {
        return Some(k);
    }
    if let Some(stripped) = norm
        .strip_prefix("Object Repository/")
        .or_else(|| norm.strip_prefix("object repository/"))
    {
        if let Some(k) = obj_map.get(stripped) {
            return Some(k);
        }
    } else {
        let prefixed = format!("Object Repository/{norm}");
        if let Some(k) = obj_map.get(&prefixed) {
            return Some(k);
        }
    }
    let lower = norm.to_ascii_lowercase();
    let stripped_lower = lower.strip_prefix("object repository/").unwrap_or(&lower);
    obj_map.iter().find_map(|(k, v)| {
        let kl = k.to_ascii_lowercase();
        let kl_s = kl.strip_prefix("object repository/").unwrap_or(&kl);
        (kl == lower || kl_s == stripped_lower).then_some(v)
    })
}

fn locator_from_property(prop: &str, val: &str) -> Option<Locator> {
    let val = val.trim();
    if val.is_empty() {
        return None;
    }
    let mut extra = Map::new();
    match prop.trim().to_ascii_lowercase().as_str() {
        "xpath" => {
            extra.insert("value".into(), Value::String(val.to_owned()));
            Some(Locator {
                kind: "xpath".into(),
                extra,
            })
        }
        "css" => {
            extra.insert("value".into(), Value::String(val.to_owned()));
            Some(Locator {
                kind: "css".into(),
                extra,
            })
        }
        "id" => {
            extra.insert("value".into(), Value::String(format!("#{val}")));
            Some(Locator {
                kind: "css".into(),
                extra,
            })
        }
        "name" => {
            extra.insert(
                "value".into(),
                Value::String(format!("[name=\"{}\"]", val.replace('"', "\\\""))),
            );
            Some(Locator {
                kind: "css".into(),
                extra,
            })
        }
        "placeholder" => {
            extra.insert("text".into(), Value::String(val.to_owned()));
            Some(Locator {
                kind: "placeholder".into(),
                extra,
            })
        }
        "text" => {
            extra.insert("text".into(), Value::String(val.to_owned()));
            Some(Locator {
                kind: "text".into(),
                extra,
            })
        }
        _ => None,
    }
}

fn extract_add_properties(expr: &str) -> Vec<Locator> {
    let mut out = Vec::new();
    let mut rest = expr;
    while let Some(pos) = rest.find("addProperty(") {
        let after = &rest[pos + "addProperty(".len()..];
        let Some(end) = find_matching_paren(after) else {
            break;
        };
        let args = split_args(&after[..end]);
        if args.len() >= 3 {
            let prop = unquote(&args[0]);
            let val = unquote(&args[2]);
            if let Some(loc) = locator_from_property(&prop, &val) {
                out.push(loc);
            }
        }
        rest = &after[end + 1..];
    }
    out
}

fn find_matching_paren(s: &str) -> Option<usize> {
    let mut depth = 1i32;
    let mut quote: Option<char> = None;
    for (idx, ch) in s.char_indices() {
        match quote {
            Some(q) => {
                if ch == q {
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

fn parse_find_test_object(expr: &str, obj_map: &BTreeMap<String, String>) -> Option<Target> {
    let rest = expr.trim().strip_prefix("findTestObject(")?;
    let inner = rest.strip_suffix(')').unwrap_or(rest);
    let first_arg = split_args(inner).into_iter().next()?;
    let obj = unquote(&first_arg);
    if obj.is_empty() {
        return None;
    }
    if let Some(elem_key) = lookup_obj_key(&obj, obj_map) {
        return Some(Target {
            element: Some(elem_key.clone()),
            locators: None,
            extra: Default::default(),
        });
    }
    let key = obj.replace('/', ".");
    let mut extra = Map::new();
    extra.insert(
        "value".into(),
        Value::String(format!("[data-katalon-object=\"{}\"]", key)),
    );
    Some(Target {
        element: None,
        locators: Some(vec![Locator {
            kind: "css".into(),
            extra,
        }]),
        extra: Default::default(),
    })
}

fn target_from_katalon_arg(
    arg: &str,
    obj_map: &BTreeMap<String, String>,
    locals: &HashMap<String, Target>,
) -> Option<Target> {
    let trimmed = arg.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(t) = parse_find_test_object(trimmed, obj_map) {
        return Some(t);
    }
    if let Some(local) = locals.get(trimmed) {
        if local.is_set() {
            return Some(local.clone());
        }
    }
    let mut extra = Map::new();
    extra.insert("value".into(), Value::String(unquote(trimmed)));
    Some(Target {
        element: None,
        locators: Some(vec![Locator {
            kind: "css".into(),
            extra,
        }]),
        extra: Default::default(),
    })
}

fn try_track_local_object(
    line: &str,
    obj_map: &BTreeMap<String, String>,
    locals: &mut HashMap<String, Target>,
) -> bool {
    let stmt = line.trim_end_matches(';').trim();
    // Case 1: `<var>.addProperty(...)`
    if let Some((lhs, rhs)) = stmt.split_once('.') {
        let var = lhs.trim();
        if !var.is_empty()
            && var.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            && rhs.contains("addProperty(")
        {
            let props = extract_add_properties(rhs);
            if !props.is_empty() {
                let entry = locals.entry(var.to_owned()).or_default();
                entry.locators.get_or_insert_with(Vec::new).extend(props);
                return true;
            }
        }
    }
    // Case 2: `[def | TestObject] <var> = <rhs>`
    let Some((lhs, rhs)) = stmt.split_once('=') else {
        return false;
    };
    if rhs.starts_with('=') || lhs.ends_with('!') || lhs.ends_with('<') || lhs.ends_with('>') {
        return false;
    }
    let lhs_tokens: Vec<&str> = lhs.split_whitespace().collect();
    let var = match lhs_tokens.as_slice() {
        [v] => *v,
        ["def" | "TestObject" | "final", v] => *v,
        ["final", "def" | "TestObject", v] => *v,
        _ => return false,
    };
    if !var.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return false;
    }
    let rhs = rhs.trim();
    if let Some(t) = parse_find_test_object(rhs, obj_map) {
        locals.insert(var.to_owned(), t);
        return true;
    }
    if rhs.contains("new TestObject(") {
        let props = extract_add_properties(rhs);
        let target = Target {
            element: None,
            locators: (!props.is_empty()).then_some(props),
            extra: Default::default(),
        };
        locals.insert(var.to_owned(), target);
        return true;
    }
    false
}

fn detect_control_or_helper(line: &str) -> Option<(&'static str, &'static str)> {
    let kw = line
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .next()
        .unwrap_or("");
    match kw {
        "for" if line.starts_with("for(") || line.starts_with("for ") => {
            Some(("for", "Groovy 'for' loop cannot be imported automatically"))
        }
        "while" if line.starts_with("while(") || line.starts_with("while ") => Some((
            "while",
            "Groovy 'while' loop cannot be imported automatically",
        )),
        "if" if line.starts_with("if(") || line.starts_with("if ") => {
            Some(("if", "Groovy 'if' branch cannot be imported automatically"))
        }
        "try" if line == "try" || line.starts_with("try ") || line.starts_with("try{") => {
            Some(("try", "Groovy 'try' block cannot be imported automatically"))
        }
        "def" | "void" | "static" | "private" | "public"
            if line.contains('(') && !line.contains('=') =>
        {
            Some((
                "helper",
                "Groovy helper method definition cannot be imported automatically",
            ))
        }
        _ => None,
    }
}

fn opts(pairs: &[(&str, Value)]) -> Option<Map<String, Value>> {
    let mut m = Map::new();
    for (k, v) in pairs {
        m.insert((*k).to_owned(), v.clone());
    }
    Some(m)
}

/// Best-effort line-oriented parser for Katalon Groovy test scripts (`WebUI.<keyword>(...)`).
/// Unrecognized `WebUI.*` calls are always recorded in `report.unmapped` rather than dropped.
pub fn parse_katalon_script(name: &str, src: &str) -> ImportReport {
    parse_katalon_script_with_objects(name, src, &BTreeMap::new())
}

/// Parses a Katalon Groovy script while resolving `findTestObject(...)` references against
/// `obj_map` (mapping normalized `Object Repository/...` paths to `<file>.<name>` element keys),
/// tracking local `TestObject` variables, and reporting control-flow/helper blocks with 1-based
/// line numbers.
pub fn parse_katalon_script_with_objects(
    name: &str,
    src: &str,
    obj_map: &BTreeMap<String, String>,
) -> ImportReport {
    let test_name = if name.trim().is_empty() {
        "Katalon Imported Test".to_owned()
    } else {
        name.trim().to_owned()
    };
    let id = TestId::parse("01000000000000000000000001").unwrap_or_else(|_| unreachable!());
    let mut test = Test::new(id, test_name.clone());
    let mut report = ImportReport::default();
    let mut step_num = 0usize;
    let mut locals: HashMap<String, Target> = HashMap::new();

    for (line_idx, raw_line) in src.lines().enumerate() {
        let line = raw_line.trim();
        if line.is_empty()
            || line.starts_with("//")
            || line.starts_with("/*")
            || line.starts_with('*')
            || line.starts_with("import ")
            || line.starts_with("package ")
        {
            continue;
        }
        if try_track_local_object(line, obj_map, &mut locals) {
            continue;
        }
        let Some(after_webui) = line.strip_prefix("WebUI.") else {
            if let Some((cmd, reason)) = detect_control_or_helper(line) {
                let line_no = (line_idx + 1) as u32;
                report.unmapped.push(UnmappedItem {
                    test_name: test_name.clone(),
                    index: line_no,
                    command: cmd.to_owned(),
                    target: format!("{test_name}:{line_no}"),
                    reason: reason.to_owned(),
                });
            }
            continue;
        };
        let call = after_webui.trim_end_matches(';').trim_end();
        let Some((cmd, args_str)) = call.strip_suffix(')').and_then(|c| c.split_once('(')) else {
            let cmd = after_webui.split('(').next().unwrap_or_default().trim();
            report.unmapped.push(UnmappedItem {
                test_name: test_name.clone(),
                index: line_idx as u32,
                command: format!("WebUI.{cmd}"),
                target: String::new(),
                reason: "Incomplete call: no closing ')' at the end of the line".to_owned(),
            });
            continue;
        };
        let cmd = cmd.trim();
        let args = split_args(args_str.trim());
        let arg0 = args.first().map(String::as_str).unwrap_or("");
        let arg1 = args.get(1).map(String::as_str).unwrap_or("");

        let next_id = |n: &mut usize| {
            *n += 1;
            format!("s{}", *n)
        };

        let mapped: Option<Step> = match cmd {
            "navigateToUrl" => Some(Step {
                id: next_id(&mut step_num),
                action: ActionKind::Navigate,
                target: None,
                value: Some(unquote(arg0)),
                options: None,
                enabled: true,
                optional: false,
                when: None,
                extra: Default::default(),
            }),
            "click" => Some(Step {
                id: next_id(&mut step_num),
                action: ActionKind::Click,
                target: target_from_katalon_arg(arg0, obj_map, &locals),
                value: None,
                options: None,
                enabled: true,
                optional: false,
                when: None,
                extra: Default::default(),
            }),
            "doubleClick" => Some(Step {
                id: next_id(&mut step_num),
                action: ActionKind::DoubleClick,
                target: target_from_katalon_arg(arg0, obj_map, &locals),
                value: None,
                options: None,
                enabled: true,
                optional: false,
                when: None,
                extra: Default::default(),
            }),
            "rightClick" => Some(Step {
                id: next_id(&mut step_num),
                action: ActionKind::RightClick,
                target: target_from_katalon_arg(arg0, obj_map, &locals),
                value: None,
                options: None,
                enabled: true,
                optional: false,
                when: None,
                extra: Default::default(),
            }),
            "setText" => Some(Step {
                id: next_id(&mut step_num),
                action: ActionKind::Type,
                target: target_from_katalon_arg(arg0, obj_map, &locals),
                value: Some(unquote(arg1)),
                options: Some(serde_json::Map::from_iter([("clear".into(), true.into())])),
                enabled: true,
                optional: false,
                when: None,
                extra: Default::default(),
            }),
            "setEncryptedText" => {
                report.warnings.push(format!(
                    "Line {}: setEncryptedText replaced with {{{{secret_placeholder}}}} — bind a real secret in noj-test Secrets.",
                    line_idx + 1
                ));
                Some(Step {
                    id: next_id(&mut step_num),
                    action: ActionKind::Type,
                    target: target_from_katalon_arg(arg0, obj_map, &locals),
                    value: Some("{{secret_placeholder}}".into()),
                    options: Some(serde_json::Map::from_iter([("clear".into(), true.into())])),
                    enabled: true,
                    optional: false,
                    when: None,
                    extra: Default::default(),
                })
            }
            "selectOptionByLabel" | "selectOptionByValue" => Some(Step {
                id: next_id(&mut step_num),
                action: ActionKind::SelectOption,
                target: target_from_katalon_arg(arg0, obj_map, &locals),
                value: Some(unquote(arg1)),
                options: None,
                enabled: true,
                optional: false,
                when: None,
                extra: Default::default(),
            }),
            "check" => Some(Step {
                id: next_id(&mut step_num),
                action: ActionKind::Check,
                target: target_from_katalon_arg(arg0, obj_map, &locals),
                value: None,
                options: None,
                enabled: true,
                optional: false,
                when: None,
                extra: Default::default(),
            }),
            "uncheck" => Some(Step {
                id: next_id(&mut step_num),
                action: ActionKind::Uncheck,
                target: target_from_katalon_arg(arg0, obj_map, &locals),
                value: None,
                options: None,
                enabled: true,
                optional: false,
                when: None,
                extra: Default::default(),
            }),
            "sendKeys" => Some(Step {
                id: next_id(&mut step_num),
                action: ActionKind::PressKey,
                target: target_from_katalon_arg(arg0, obj_map, &locals),
                value: Some(unquote(arg1)),
                options: None,
                enabled: true,
                optional: false,
                when: None,
                extra: Default::default(),
            }),
            "verifyElementPresent" => Some(Step {
                id: next_id(&mut step_num),
                action: ActionKind::Assert,
                target: target_from_katalon_arg(arg0, obj_map, &locals),
                value: None,
                options: opts(&[("check", json!("exists"))]),
                enabled: true,
                optional: false,
                when: None,
                extra: Default::default(),
            }),
            "verifyElementNotPresent" => Some(Step {
                id: next_id(&mut step_num),
                action: ActionKind::Assert,
                target: target_from_katalon_arg(arg0, obj_map, &locals),
                value: None,
                options: opts(&[("check", json!("notExists"))]),
                enabled: true,
                optional: false,
                when: None,
                extra: Default::default(),
            }),
            "verifyElementVisible" => Some(Step {
                id: next_id(&mut step_num),
                action: ActionKind::Assert,
                target: target_from_katalon_arg(arg0, obj_map, &locals),
                value: None,
                options: opts(&[("check", json!("visible"))]),
                enabled: true,
                optional: false,
                when: None,
                extra: Default::default(),
            }),
            "verifyElementText" => Some(Step {
                id: next_id(&mut step_num),
                action: ActionKind::Assert,
                target: target_from_katalon_arg(arg0, obj_map, &locals),
                value: Some(unquote(arg1)),
                options: opts(&[("check", json!("textEquals"))]),
                enabled: true,
                optional: false,
                when: None,
                extra: Default::default(),
            }),
            "scrollToElement" => Some(Step {
                id: next_id(&mut step_num),
                action: ActionKind::ScrollTo,
                target: target_from_katalon_arg(arg0, obj_map, &locals),
                value: None,
                options: None,
                enabled: true,
                optional: false,
                when: None,
                extra: Default::default(),
            }),
            "waitForElementVisible" => Some(Step {
                id: next_id(&mut step_num),
                action: ActionKind::WaitFor,
                target: target_from_katalon_arg(arg0, obj_map, &locals),
                value: None,
                options: opts(&[("kind", json!("element"))]),
                enabled: true,
                optional: false,
                when: None,
                extra: Default::default(),
            }),
            "delay" => {
                let secs: u64 = unquote(arg0).parse().unwrap_or(1);
                Some(Step {
                    id: next_id(&mut step_num),
                    action: ActionKind::WaitFor,
                    target: None,
                    value: Some((secs * 1000).to_string()),
                    options: opts(&[("kind", json!("time"))]),
                    enabled: true,
                    optional: false,
                    when: None,
                    extra: Default::default(),
                })
            }
            "uploadFile" => Some(Step {
                id: next_id(&mut step_num),
                action: ActionKind::UploadFile,
                target: target_from_katalon_arg(arg0, obj_map, &locals),
                value: Some(unquote(arg1)),
                options: None,
                enabled: true,
                optional: false,
                when: None,
                extra: Default::default(),
            }),
            "switchToFrame" => Some(Step {
                id: next_id(&mut step_num),
                action: ActionKind::SwitchFrame,
                target: target_from_katalon_arg(arg0, obj_map, &locals),
                value: None,
                options: None,
                enabled: true,
                optional: false,
                when: None,
                extra: Default::default(),
            }),
            "switchToWindowIndex" => Some(Step {
                id: next_id(&mut step_num),
                action: ActionKind::SwitchTab,
                target: None,
                value: Some(unquote(arg0)),
                options: None,
                enabled: true,
                optional: false,
                when: None,
                extra: Default::default(),
            }),
            _ => None,
        };

        match mapped {
            Some(step) => test.steps.push(step),
            None => report.unmapped.push(UnmappedItem {
                test_name: test_name.clone(),
                index: line_idx as u32,
                command: format!("WebUI.{cmd}"),
                target: arg0.to_owned(),
                reason: format!("Katalon keyword 'WebUI.{cmd}' is not in the supported table"),
            }),
        }
    }

    super::warn_unrunnable(&test, &mut report.warnings);
    let rel = format!("tests/{}.yml", slugify_name(&test_name));
    report.tests.push((rel, test));
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_katalon_script_and_reports_unmapped_and_encrypted_secret() {
        let script = r#"
            WebUI.navigateToUrl('https://demo.local/login')
            WebUI.setText(findTestObject('Login/Email'), 'qa@demo.local')
            WebUI.setEncryptedText(findTestObject('Login/Password'), 'encryptedBlob==')
            WebUI.click(findTestObject('Login/Submit'))
            WebUI.verifyElementText(findTestObject('Home/Banner'), 'Welcome')
            WebUI.executeJavaScript('return 1', null)
            WebUI.scrollToElement(findTestObject('Home/Footer'), 10)
        "#;
        let rep = parse_katalon_script("Login Katalon", script);
        assert_eq!(rep.tests.len(), 1);
        assert_eq!(rep.tests[0].1.steps.len(), 6);
        assert_eq!(rep.tests[0].1.steps[5].action, ActionKind::ScrollTo);
        assert_eq!(
            rep.tests[0].1.steps[2].value.as_deref(),
            Some("{{secret_placeholder}}")
        );
        assert_eq!(rep.warnings.len(), 1);
        assert_eq!(rep.unmapped.len(), 1);
        assert_eq!(rep.unmapped[0].command, "WebUI.executeJavaScript");
    }

    #[test]
    fn truncated_and_garbage_input_is_reported() {
        let empty = ["Test 't' has no importable steps."];
        let rep = parse_katalon_script("t", "WebUI.scrollToElement(");
        assert!(rep.tests[0].1.steps.is_empty());
        assert_eq!(rep.unmapped[0].command, "WebUI.scrollToElement");
        assert_eq!(rep.warnings, empty);
        assert_eq!(
            parse_katalon_script("t", "%%% not groovy {{{").warnings,
            empty
        );
        let rep = parse_katalon_script("t", "WebUI.click()");
        assert_eq!(rep.tests[0].1.steps.len(), 1);
        assert_eq!(
            rep.warnings,
            ["Test 't', step s1: missing target; fill it in before running."]
        );
    }

    #[test]
    fn resolves_objects_local_vars_and_reports_control_flow() {
        let mut obj_map = BTreeMap::new();
        obj_map.insert(
            "Object Repository/LoginPage/btn_Login".to_owned(),
            "login-page.btn-login".to_owned(),
        );
        let script = r#"
import com.kms.katalon.core.webui.keyword.WebUiBuiltInKeywords as WebUI
def loginBtn = findTestObject('Object Repository/LoginPage/btn_Login')
TestObject dyn = new TestObject('dyn')
dyn.addProperty('xpath', ConditionType.EQUALS, '//button[@type="submit"]')
WebUI.click(loginBtn)
WebUI.click(dyn)
def helperFn(x) {
    for (int i = 0; i < 3; i++) {
        if (x > 0) {
            try {
                WebUI.click(findTestObject('LoginPage/btn_Login'))
            } catch (Exception e) {}
        }
    }
}
"#;
        let rep = parse_katalon_script_with_objects("Login", script, &obj_map);
        let steps = &rep.tests[0].1.steps;
        assert_eq!(steps.len(), 3);
        assert_eq!(
            steps[0].target.as_ref().and_then(|t| t.element.as_deref()),
            Some("login-page.btn-login")
        );
        let dyn_loc = &steps[1].target.as_ref().unwrap().locators.as_ref().unwrap()[0];
        assert_eq!(dyn_loc.kind, "xpath");
        assert_eq!(
            dyn_loc.extra.get("value").and_then(Value::as_str),
            Some("//button[@type=\"submit\"]")
        );
        assert_eq!(
            steps[2].target.as_ref().and_then(|t| t.element.as_deref()),
            Some("login-page.btn-login")
        );
        let unmapped_cmds: Vec<&str> = rep.unmapped.iter().map(|u| u.command.as_str()).collect();
        assert_eq!(unmapped_cmds, ["helper", "for", "if", "try"]);
        assert!(rep.unmapped.iter().all(|u| u.index >= 1));
    }
}
