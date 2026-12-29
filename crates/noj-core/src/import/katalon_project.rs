//! Katalon Studio project folder importer (#460 Step 1):
//! parses `.rs` Object Repository XML, `.glbl` Profiles, `.ts` Test Suites,
//! `.tc`/`.groovy` Test Cases, and `Data Files/*.{csv,xlsx,json}`.
use std::collections::{BTreeMap, HashMap, HashSet};

use quick_xml::escape::unescape;
use quick_xml::events::Event;
use quick_xml::{Reader, XmlVersion};
use serde_json::{Map, Value};

use crate::element::{ElementEntry, ElementRefKey};
use crate::environment::EnvironmentFile;
use crate::suite::SuiteFile;
use crate::testcase::Locator;

use super::katalon::parse_katalon_script_with_objects;
use super::{is_secret_like_name, make_placeholder_id, slugify_name, ImportError, ImportReport};

fn slugify_segment(raw: &str, fallback: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for c in raw.trim().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    let trimmed = out.trim_end_matches('-');
    if trimmed.is_empty() {
        fallback.to_owned()
    } else {
        trimmed.chars().take(64).collect()
    }
}

fn unquote_groovy_literal(raw: &str) -> String {
    let t = raw.trim();
    if t.len() >= 2
        && ((t.starts_with('\'') && t.ends_with('\'')) || (t.starts_with('"') && t.ends_with('"')))
    {
        t[1..t.len() - 1].to_owned()
    } else {
        t.to_owned()
    }
}

fn read_text_event(e: &quick_xml::events::BytesText<'_>) -> Result<String, ImportError> {
    let raw = e.xml_content(XmlVersion::default());
    unescape(raw.as_ref())
        .map(|c| c.into_owned())
        .map_err(|err| ImportError::Parse(err.to_string()))
}

fn locator_from_kind_val(kind: &str, val: &str) -> Option<Locator> {
    let val = val.trim();
    if val.is_empty() {
        return None;
    }
    let mut extra = Map::new();
    match kind {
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

/// Flattens `Object Repository/<dirs>/<Name>.rs` into a validated `<file_slug>.<element_slug>` key.
fn flatten_object_rs_key(rel_rs_path: &str) -> Result<ElementRefKey, ImportError> {
    let norm = rel_rs_path
        .trim()
        .replace('\\', "/")
        .trim_start_matches('/')
        .to_owned();
    let stripped = norm
        .strip_prefix("Object Repository/")
        .or_else(|| norm.strip_prefix("object repository/"))
        .unwrap_or(&norm);
    let without_ext = stripped
        .strip_suffix(".rs")
        .or_else(|| stripped.strip_suffix(".RS"))
        .unwrap_or(stripped);
    let parts: Vec<&str> = without_ext
        .split('/')
        .filter(|s| !s.trim().is_empty())
        .collect();
    let (file_raw, elem_raw) = match parts.as_slice() {
        [] => ("katalon".to_owned(), "element".to_owned()),
        [only] => ("katalon".to_owned(), (*only).to_owned()),
        [dirs @ .., last] => (dirs.join("-"), (*last).to_owned()),
    };
    let file_slug = slugify_segment(&file_raw, "katalon");
    let elem_slug = slugify_segment(&elem_raw, "element");
    ElementRefKey::parse(&format!("{file_slug}.{elem_slug}"))
        .map_err(|e| ImportError::Parse(e.to_string()))
}

/// Parses a Katalon Object Repository `.rs` XML file (`<WebElementEntity>`) into a validated
/// `<file_slug>.<element_slug>` key and `ElementEntry` with locators ordered by `<selectorMethod>`.
pub fn parse_katalon_object_rs(
    rel_rs_path: &str,
    xml: &str,
) -> Result<(String, ElementEntry), ImportError> {
    let key = flatten_object_rs_key(rel_rs_path)?;
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);

    let mut stack: Vec<String> = Vec::new();
    let mut description: Option<String> = None;
    let mut selector_method = String::new();

    // selectorCollection entries
    let mut selectors: HashMap<String, String> = HashMap::new();
    let mut cur_entry_key = String::new();
    let mut cur_entry_val = String::new();

    // webElementProperties entries
    let mut props: Vec<(String, String)> = Vec::new();
    let mut prop_selected = false;
    let mut prop_name = String::new();
    let mut prop_val = String::new();

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let tag = e.name().as_ref().to_owned();
                if tag == "entry" {
                    cur_entry_key.clear();
                    cur_entry_val.clear();
                } else if tag == "webElementProperties" {
                    prop_selected = false;
                    prop_name.clear();
                    prop_val.clear();
                }
                stack.push(tag);
            }
            Ok(Event::End(e)) => {
                let tag = e.name().as_ref().to_owned();
                if tag == "entry" && !cur_entry_key.is_empty() && !cur_entry_val.is_empty() {
                    selectors.insert(cur_entry_key.to_ascii_uppercase(), cur_entry_val.clone());
                } else if tag == "webElementProperties"
                    && prop_selected
                    && !prop_name.is_empty()
                    && !prop_val.is_empty()
                {
                    props.push((prop_name.to_ascii_lowercase(), prop_val.clone()));
                }
                stack.pop();
            }
            Ok(Event::Text(e)) => {
                let text = read_text_event(&e)?;
                if text.is_empty() {
                    continue;
                }
                let parent = stack
                    .len()
                    .checked_sub(2)
                    .and_then(|i| stack.get(i))
                    .map(String::as_str);
                let cur = stack.last().map(String::as_str);
                match (parent, cur) {
                    (Some("WebElementEntity"), Some("description")) => {
                        description = Some(text);
                    }
                    (Some("WebElementEntity"), Some("selectorMethod")) => {
                        selector_method = text.to_ascii_uppercase();
                    }
                    (Some("entry"), Some("key")) => cur_entry_key = text,
                    (Some("entry"), Some("value")) => cur_entry_val = text,
                    (Some("webElementProperties"), Some("isSelected")) => {
                        prop_selected = text.eq_ignore_ascii_case("true");
                    }
                    (Some("webElementProperties"), Some("name")) => prop_name = text,
                    (Some("webElementProperties"), Some("value")) => prop_val = text,
                    _ => {}
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(ImportError::Parse(format!("invalid .rs XML: {e}"))),
            _ => {}
        }
    }

    let mut locators = Vec::new();
    let mut seen: HashSet<(String, String)> = HashSet::new();
    let mut push_unique = |loc: Locator| {
        let val = loc
            .extra
            .get("value")
            .or_else(|| loc.extra.get("text"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        if seen.insert((loc.kind.clone(), val)) {
            locators.push(loc);
        }
    };

    let push_collection = |method: &str, push: &mut dyn FnMut(Locator)| {
        if let Some(v) = selectors.get(method) {
            let kind = match method {
                "XPATH" => "xpath",
                "CSS" => "css",
                _ => return,
            };
            if let Some(loc) = locator_from_kind_val(kind, v) {
                push(loc);
            }
        }
    };
    let push_props = |push: &mut dyn FnMut(Locator)| {
        for (name, val) in &props {
            if let Some(loc) = locator_from_kind_val(name, val) {
                push(loc);
            }
        }
    };

    match selector_method.as_str() {
        "XPATH" => {
            push_collection("XPATH", &mut push_unique);
            push_collection("CSS", &mut push_unique);
            push_props(&mut push_unique);
        }
        "BASIC" => {
            push_props(&mut push_unique);
            push_collection("CSS", &mut push_unique);
            push_collection("XPATH", &mut push_unique);
        }
        _ => {
            push_collection("CSS", &mut push_unique);
            push_collection("XPATH", &mut push_unique);
            push_props(&mut push_unique);
        }
    }

    Ok((
        key.full_key(),
        ElementEntry {
            description,
            locators,
            extra: Default::default(),
        },
    ))
}

fn looks_encrypted_value(raw: &str) -> bool {
    let lower = raw.to_ascii_lowercase();
    lower.contains("setencryptedtext")
        || lower.starts_with("enc(")
        || lower.starts_with("encrypted:")
}

/// Parses a Katalon Profile `.glbl` XML file (`<GlobalVariableEntities>`) into an
/// `EnvironmentFile` plus import warnings. Secret-like variables are moved to `env.secrets`
/// (never stored in `env.variables`).
pub fn parse_katalon_profile_glbl(
    stem: &str,
    xml: &str,
) -> Result<(EnvironmentFile, Vec<String>), ImportError> {
    let env_name = slugify_segment(stem, "default");
    let mut env = EnvironmentFile::new(env_name.clone());
    let mut warnings = Vec::new();

    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);
    let mut stack: Vec<String> = Vec::new();
    let mut cur_name = String::new();
    let mut cur_val = String::new();

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let tag = e.name().as_ref().to_owned();
                if tag == "GlobalVariableEntity" {
                    cur_name.clear();
                    cur_val.clear();
                }
                stack.push(tag);
            }
            Ok(Event::End(e)) => {
                let tag = e.name().as_ref().to_owned();
                if tag == "GlobalVariableEntity" && !cur_name.is_empty() {
                    let val = unquote_groovy_literal(&cur_val);
                    if is_secret_like_name(&cur_name) || looks_encrypted_value(&val) {
                        env.secrets.insert(cur_name.clone());
                        warnings.push(format!(
                            "Profile '{env_name}': secret-like variable '{cur_name}' moved to secrets (value omitted)."
                        ));
                    } else if cur_name.eq_ignore_ascii_case("baseurl")
                        || cur_name.eq_ignore_ascii_case("base_url")
                        || cur_name.eq_ignore_ascii_case("url")
                    {
                        env.base_url = Some(val);
                    } else {
                        env.variables.insert(cur_name.clone(), val);
                    }
                }
                stack.pop();
            }
            Ok(Event::Text(e)) => {
                let text = read_text_event(&e)?;
                if text.is_empty() {
                    continue;
                }
                let parent = stack
                    .len()
                    .checked_sub(2)
                    .and_then(|i| stack.get(i))
                    .map(String::as_str);
                let cur = stack.last().map(String::as_str);
                match (parent, cur) {
                    (Some("GlobalVariableEntity"), Some("name")) => cur_name = text,
                    (Some("GlobalVariableEntity"), Some("initValue")) => cur_val = text,
                    _ => {}
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(ImportError::Parse(format!("invalid .glbl XML: {e}"))),
            _ => {}
        }
    }

    Ok((env, warnings))
}

/// Parses a Katalon Test Suite `.ts` XML file (`<TestSuiteEntity>`), mapping
/// `<testCaseLink><testCaseId>Test Cases/...</testCaseId></testCaseLink>` through `test_map`.
pub fn parse_katalon_suite_ts(
    stem: &str,
    xml: &str,
    test_map: &BTreeMap<String, String>,
) -> Result<SuiteFile, ImportError> {
    let suite_name = slugify_segment(stem, "imported-suite");
    let mut suite = SuiteFile::new(suite_name);

    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);
    let mut stack: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                stack.push(e.name().as_ref().to_owned());
            }
            Ok(Event::End(_)) => {
                stack.pop();
            }
            Ok(Event::Text(e)) => {
                let text = read_text_event(&e)?;
                if text.is_empty() {
                    continue;
                }
                let parent = stack
                    .len()
                    .checked_sub(2)
                    .and_then(|i| stack.get(i))
                    .map(String::as_str);
                let cur = stack.last().map(String::as_str);
                if parent == Some("testCaseLink") && cur == Some("testCaseId") {
                    let norm = text.trim().replace('\\', "/");
                    let stripped = norm.strip_prefix("Test Cases/").unwrap_or(&norm);
                    let resolved = test_map
                        .get(&norm)
                        .or_else(|| test_map.get(stripped))
                        .cloned()
                        .unwrap_or_else(|| format!("tests/{}", slugify_name(stripped)));
                    if seen.insert(resolved.clone()) {
                        suite.tests.push(resolved);
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(ImportError::Parse(format!("invalid .ts XML: {e}"))),
            _ => {}
        }
    }

    Ok(suite)
}

fn parse_tc_name(xml: &str) -> Option<String> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);
    let mut stack: Vec<String> = Vec::new();
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                stack.push(e.name().as_ref().to_owned());
            }
            Ok(Event::End(_)) => {
                stack.pop();
            }
            Ok(Event::Text(e)) => {
                if stack.len() == 2 && stack[0] == "TestCaseEntity" && stack[1] == "name" {
                    if let Ok(t) = read_text_event(&e) {
                        if !t.is_empty() {
                            return Some(t);
                        }
                    }
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    None
}

fn file_stem_of(path: &str) -> &str {
    let file = path.rsplit('/').next().unwrap_or(path);
    file.rsplit_once('.').map(|(s, _)| s).unwrap_or(file)
}

/// Orchestrates importing a complete Katalon Studio project tree (`.rs` -> `.glbl` ->
/// `.tc`/`.groovy` -> `.ts` -> `Data Files/*.{csv,xlsx,json}`).
pub fn parse_katalon_project_files(
    files: &BTreeMap<String, Vec<u8>>,
) -> Result<ImportReport, ImportError> {
    let normalized: BTreeMap<String, &[u8]> = files
        .iter()
        .map(|(k, v)| {
            let norm = k
                .replace('\\', "/")
                .trim_start_matches("./")
                .trim_start_matches('/')
                .to_owned();
            (norm, v.as_slice())
        })
        .collect();

    let mut report = ImportReport::default();
    let mut obj_map: BTreeMap<String, String> = BTreeMap::new();

    // 1. Object Repository/*.rs
    for (path, bytes) in &normalized {
        if path.starts_with("Object Repository/") && path.to_ascii_lowercase().ends_with(".rs") {
            let xml = String::from_utf8_lossy(bytes);
            match parse_katalon_object_rs(path, &xml) {
                Ok((elem_key, entry)) => {
                    let no_ext = &path[..path.len() - 3];
                    obj_map.insert(no_ext.to_owned(), elem_key.clone());
                    if let Some(sub) = no_ext.strip_prefix("Object Repository/") {
                        obj_map.insert(sub.to_owned(), elem_key.clone());
                    }
                    report.elements.insert(elem_key, entry);
                }
                Err(e) => report.warnings.push(format!("Skipped '{path}': {e}")),
            }
        }
    }

    // 2. Profiles/*.glbl
    for (path, bytes) in &normalized {
        if path.starts_with("Profiles/") && path.to_ascii_lowercase().ends_with(".glbl") {
            let xml = String::from_utf8_lossy(bytes);
            let stem = file_stem_of(path);
            match parse_katalon_profile_glbl(stem, &xml) {
                Ok((env, warns)) => {
                    report.environments.insert(env.name.clone(), env);
                    report.warnings.extend(warns);
                }
                Err(e) => report.warnings.push(format!("Skipped '{path}': {e}")),
            }
        }
    }

    // Collect optional Test Cases/*.tc display names keyed by relative path without extension
    let mut tc_names: HashMap<String, String> = HashMap::new();
    for (path, bytes) in &normalized {
        if let Some(rest) = path.strip_prefix("Test Cases/") {
            if rest.to_ascii_lowercase().ends_with(".tc") {
                let rel_no_ext = &rest[..rest.len() - 3];
                let xml = String::from_utf8_lossy(bytes);
                if let Some(name) = parse_tc_name(&xml) {
                    tc_names.insert(rel_no_ext.to_owned(), name);
                }
            }
        }
    }

    // 3. Scripts/<case_path>/<Script>.groovy
    let mut test_map: BTreeMap<String, String> = BTreeMap::new();
    let mut test_idx = 0usize;
    for (path, bytes) in &normalized {
        if let Some(rest) = path.strip_prefix("Scripts/") {
            if !rest.to_ascii_lowercase().ends_with(".groovy") {
                continue;
            }
            let case_rel = rest
                .rsplit_once('/')
                .map(|(dir, _)| dir)
                .unwrap_or_else(|| file_stem_of(rest));
            let display_name = tc_names
                .get(case_rel)
                .cloned()
                .unwrap_or_else(|| case_rel.rsplit('/').next().unwrap_or(case_rel).to_owned());
            let src = String::from_utf8_lossy(bytes);
            let mut single = parse_katalon_script_with_objects(&display_name, &src, &obj_map);
            for (_, mut test) in single.tests.drain(..) {
                test.id = make_placeholder_id(test_idx)?;
                test_idx += 1;
                let stem = slugify_name(&test.name);
                let mut rel = format!("tests/{stem}.yml");
                let mut n = 2;
                while report.tests.iter().any(|(r, _)| *r == rel) {
                    rel = format!("tests/{stem}-{n}.yml");
                    n += 1;
                }
                let no_yml = rel.strip_suffix(".yml").unwrap_or(&rel).to_owned();
                test_map.insert(format!("Test Cases/{case_rel}"), no_yml.clone());
                test_map.insert(case_rel.to_owned(), no_yml);
                report.tests.push((rel, test));
            }
            report.unmapped.extend(single.unmapped);
            report.warnings.extend(single.warnings);
        }
    }

    // 4. Test Suites/*.ts
    for (path, bytes) in &normalized {
        if path.starts_with("Test Suites/") && path.to_ascii_lowercase().ends_with(".ts") {
            let xml = String::from_utf8_lossy(bytes);
            let stem = file_stem_of(path);
            match parse_katalon_suite_ts(stem, &xml, &test_map) {
                Ok(suite) => {
                    report.suites.insert(suite.name.clone(), suite);
                }
                Err(e) => report.warnings.push(format!("Skipped '{path}': {e}")),
            }
        }
    }

    // 5. Data Files/*.{csv,xlsx,json}
    for (path, bytes) in &normalized {
        if let Some(sub) = path.strip_prefix("Data Files/") {
            let lower = sub.to_ascii_lowercase();
            if lower.ends_with(".csv") || lower.ends_with(".xlsx") || lower.ends_with(".json") {
                report.data_files.insert(sub.to_owned(), (*bytes).to_vec());
            }
        }
    }

    if report.tests.is_empty()
        && report.elements.is_empty()
        && report.environments.is_empty()
        && report.suites.is_empty()
        && report.data_files.is_empty()
    {
        return Err(ImportError::Empty);
    }

    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_RS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<WebElementEntity>
   <description>Login submit button</description>
   <name>btn_Login</name>
   <selectorCollection>
      <entry><key>CSS</key><value>button#login</value></entry>
      <entry><key>XPATH</key><value>//button[@id='login']</value></entry>
   </selectorCollection>
   <selectorMethod>XPATH</selectorMethod>
   <webElementProperties>
      <isSelected>true</isSelected>
      <name>id</name>
      <value>login</value>
   </webElementProperties>
   <webElementProperties>
      <isSelected>false</isSelected>
      <name>text</name>
      <value>Ignored</value>
   </webElementProperties>
</WebElementEntity>"#;

    const SAMPLE_GLBL: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<GlobalVariableEntities>
   <GlobalVariableEntity>
      <initValue>'https://app.example.local'</initValue>
      <name>baseUrl</name>
   </GlobalVariableEntity>
   <GlobalVariableEntity>
      <initValue>'qa_user'</initValue>
      <name>username</name>
   </GlobalVariableEntity>
   <GlobalVariableEntity>
      <initValue>'SuperSecret123'</initValue>
      <name>userPassword</name>
   </GlobalVariableEntity>
</GlobalVariableEntities>"#;

    const SAMPLE_TS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<TestSuiteEntity>
   <name>Smoke</name>
   <testCaseLink>
      <testCaseId>Test Cases/Login</testCaseId>
   </testCaseLink>
</TestSuiteEntity>"#;

    #[test]
    fn parses_object_rs_respecting_selector_method_priority() {
        let (key, entry) =
            parse_katalon_object_rs("Object Repository/LoginPage/btn_Login.rs", SAMPLE_RS).unwrap();
        assert_eq!(key, "loginpage.btn-login");
        assert_eq!(entry.description.as_deref(), Some("Login submit button"));
        assert_eq!(entry.locators.len(), 3);
        assert_eq!(entry.locators[0].kind, "xpath");
        assert_eq!(entry.locators[1].kind, "css");
        assert_eq!(
            entry.locators[2].extra.get("value").and_then(Value::as_str),
            Some("#login")
        );
    }

    #[test]
    fn parses_profile_glbl_and_redacts_secrets() {
        let (env, warnings) = parse_katalon_profile_glbl("default", SAMPLE_GLBL).unwrap();
        assert_eq!(env.base_url.as_deref(), Some("https://app.example.local"));
        assert_eq!(
            env.variables.get("username").map(String::as_str),
            Some("qa_user")
        );
        assert!(!env.variables.contains_key("userPassword"));
        assert!(env.secrets.contains("userPassword"));
        assert_eq!(warnings.len(), 1);
    }

    #[test]
    fn parses_full_katalon_project_files() {
        let mut files = BTreeMap::new();
        files.insert(
            "Object Repository/LoginPage/btn_Login.rs".to_owned(),
            SAMPLE_RS.as_bytes().to_vec(),
        );
        files.insert(
            "Profiles/default.glbl".to_owned(),
            SAMPLE_GLBL.as_bytes().to_vec(),
        );
        files.insert(
            "Test Cases/Login.tc".to_owned(),
            b"<TestCaseEntity><name>Login Flow</name></TestCaseEntity>".to_vec(),
        );
        files.insert(
            "Scripts/Login/Script1.groovy".to_owned(),
            b"WebUI.navigateToUrl('https://app.example.local')\nWebUI.click(findTestObject('Object Repository/LoginPage/btn_Login'))\n".to_vec(),
        );
        files.insert(
            "Test Suites/Smoke.ts".to_owned(),
            SAMPLE_TS.as_bytes().to_vec(),
        );
        files.insert(
            "Data Files/users.csv".to_owned(),
            b"email,role\nqa@example.local,admin\n".to_vec(),
        );

        let rep = parse_katalon_project_files(&files).unwrap();
        assert_eq!(rep.elements.len(), 1);
        assert_eq!(rep.environments.len(), 1);
        assert_eq!(rep.tests.len(), 1);
        assert_eq!(rep.tests[0].0, "tests/login-flow.yml");
        assert_eq!(
            rep.tests[0].1.steps[1]
                .target
                .as_ref()
                .and_then(|t| t.element.as_deref()),
            Some("loginpage.btn-login")
        );
        assert_eq!(rep.suites["smoke"].tests, ["tests/login-flow"]);
        assert!(rep.data_files.contains_key("users.csv"));
    }
}
