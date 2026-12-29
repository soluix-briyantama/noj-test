//! Selenium IDE `.side` JSON importer & exporter (E11-S01, #460 Step 3).
use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use crate::ports::ElementSource;
use crate::suite::SuiteFile;
use crate::testcase::{ActionKind, Locator, Step, Target, Test};

use super::{
    locator_value, make_placeholder_id, slugify_name, ImportError, ImportReport, SkippedStep,
    UnmappedItem,
};

#[derive(Deserialize)]
struct SideFile {
    #[serde(default)]
    url: String,
    #[serde(default)]
    tests: Vec<SideTest>,
    #[serde(default)]
    suites: Vec<SideSuite>,
}

#[derive(Deserialize)]
struct SideTest {
    #[serde(default)]
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    commands: Vec<SideCommand>,
}

#[derive(Deserialize)]
struct SideSuite {
    #[serde(default)]
    name: String,
    #[serde(default)]
    tests: Vec<String>,
}

#[derive(Deserialize)]
struct SideCommand {
    #[serde(default)]
    command: String,
    #[serde(default)]
    target: String,
    #[serde(default)]
    value: String,
}

fn parse_side_target(raw: &str) -> Option<Target> {
    let t = raw.trim();
    if t.is_empty() {
        return None;
    }
    let loc = if let Some(id) = t.strip_prefix("id=") {
        let mut extra = Map::new();
        extra.insert("value".into(), Value::String(format!("#{id}")));
        Locator {
            kind: "css".into(),
            extra,
        }
    } else if let Some(css) = t.strip_prefix("css=") {
        let mut extra = Map::new();
        extra.insert("value".into(), Value::String(css.to_owned()));
        Locator {
            kind: "css".into(),
            extra,
        }
    } else if let Some(xp) = t.strip_prefix("xpath=") {
        let mut extra = Map::new();
        extra.insert("value".into(), Value::String(xp.to_owned()));
        Locator {
            kind: "xpath".into(),
            extra,
        }
    } else if let Some(link) = t.strip_prefix("linkText=") {
        let mut extra = Map::new();
        extra.insert("role".into(), Value::String("link".into()));
        extra.insert("name".into(), Value::String(link.to_owned()));
        extra.insert("exact".into(), Value::Bool(true));
        Locator {
            kind: "role".into(),
            extra,
        }
    } else if let Some(name) = t.strip_prefix("name=") {
        let mut extra = Map::new();
        extra.insert(
            "value".into(),
            Value::String(format!("[name=\"{}\"]", name.replace('"', "\\\""))),
        );
        Locator {
            kind: "css".into(),
            extra,
        }
    } else if t.starts_with("//") || t.starts_with(".//") {
        let mut extra = Map::new();
        extra.insert("value".into(), Value::String(t.to_owned()));
        Locator {
            kind: "xpath".into(),
            extra,
        }
    } else {
        let mut extra = Map::new();
        extra.insert("value".into(), Value::String(t.to_owned()));
        Locator {
            kind: "css".into(),
            extra,
        }
    };
    Some(Target {
        element: None,
        locators: Some(vec![loc]),
        extra: Default::default(),
    })
}

fn opts(pairs: &[(&str, Value)]) -> Option<Map<String, Value>> {
    let mut m = Map::new();
    for (k, v) in pairs {
        m.insert((*k).to_owned(), v.clone());
    }
    Some(m)
}

fn resolve_url(base: &str, target: &str) -> String {
    if target.starts_with("http://") || target.starts_with("https://") || base.is_empty() {
        target.to_owned()
    } else {
        format!(
            "{}/{}",
            base.trim_end_matches('/'),
            target.trim_start_matches('/')
        )
    }
}

/// Parses a Selenium IDE `.side` JSON document into noj-test tests and suites, reporting every unmapped command.
pub fn parse_side_json(src: &str) -> Result<ImportReport, ImportError> {
    let side: SideFile =
        serde_json::from_str(src).map_err(|e| ImportError::Parse(e.to_string()))?;
    if side.tests.is_empty() {
        return Err(ImportError::Empty);
    }

    let mut report = ImportReport::default();
    let mut side_id_to_rel: BTreeMap<String, String> = BTreeMap::new();
    for (t_idx, st) in side.tests.into_iter().enumerate() {
        let side_test_id = st.id;
        let name = if st.name.trim().is_empty() {
            format!("Imported Test {}", t_idx + 1)
        } else {
            st.name.trim().to_owned()
        };
        let mut test = Test::new(make_placeholder_id(t_idx)?, name.clone());
        let mut step_num = 0usize;

        for (c_idx, cmd) in st.commands.into_iter().enumerate() {
            let c = cmd.command.trim();
            if c.is_empty() || c.starts_with("//") {
                continue;
            }
            let next_id = |n: &mut usize| {
                *n += 1;
                format!("s{}", *n)
            };
            let mapped: Option<Step> = match c {
                "open" => Some(Step {
                    id: next_id(&mut step_num),
                    action: ActionKind::Navigate,
                    target: None,
                    value: Some(resolve_url(&side.url, cmd.target.trim())),
                    options: None,
                    enabled: true,
                    optional: false,
                    when: None,
                    extra: Default::default(),
                }),
                "click" | "clickAt" => Some(Step {
                    id: next_id(&mut step_num),
                    action: ActionKind::Click,
                    target: parse_side_target(&cmd.target),
                    value: None,
                    options: None,
                    enabled: true,
                    optional: false,
                    when: None,
                    extra: Default::default(),
                }),
                "doubleClick" | "doubleClickAt" => Some(Step {
                    id: next_id(&mut step_num),
                    action: ActionKind::DoubleClick,
                    target: parse_side_target(&cmd.target),
                    value: None,
                    options: None,
                    enabled: true,
                    optional: false,
                    when: None,
                    extra: Default::default(),
                }),
                "mouseOver" => Some(Step {
                    id: next_id(&mut step_num),
                    action: ActionKind::Hover,
                    target: parse_side_target(&cmd.target),
                    value: None,
                    options: None,
                    enabled: true,
                    optional: false,
                    when: None,
                    extra: Default::default(),
                }),
                "type" => Some(Step {
                    id: next_id(&mut step_num),
                    action: ActionKind::Type,
                    target: parse_side_target(&cmd.target),
                    value: Some(cmd.value),
                    options: Some(serde_json::Map::from_iter([("clear".into(), true.into())])),
                    enabled: true,
                    optional: false,
                    when: None,
                    extra: Default::default(),
                }),
                "sendKeys" => Some(Step {
                    id: next_id(&mut step_num),
                    action: ActionKind::PressKey,
                    target: parse_side_target(&cmd.target),
                    value: Some(
                        cmd.value
                            .replace("${KEY_ENTER}", "Enter")
                            .replace("${KEY_TAB}", "Tab")
                            .replace("${KEY_ESC}", "Escape"),
                    ),
                    options: None,
                    enabled: true,
                    optional: false,
                    when: None,
                    extra: Default::default(),
                }),
                "select" => Some(Step {
                    id: next_id(&mut step_num),
                    action: ActionKind::SelectOption,
                    target: parse_side_target(&cmd.target),
                    value: Some(
                        cmd.value
                            .strip_prefix("label=")
                            .or_else(|| cmd.value.strip_prefix("value="))
                            .unwrap_or(&cmd.value)
                            .to_owned(),
                    ),
                    options: None,
                    enabled: true,
                    optional: false,
                    when: None,
                    extra: Default::default(),
                }),
                "check" => Some(Step {
                    id: next_id(&mut step_num),
                    action: ActionKind::Check,
                    target: parse_side_target(&cmd.target),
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
                    target: parse_side_target(&cmd.target),
                    value: None,
                    options: None,
                    enabled: true,
                    optional: false,
                    when: None,
                    extra: Default::default(),
                }),
                "assertText" | "verifyText" => Some(Step {
                    id: next_id(&mut step_num),
                    action: ActionKind::Assert,
                    target: parse_side_target(&cmd.target),
                    value: Some(cmd.value),
                    options: opts(&[("check", json!("textEquals"))]),
                    enabled: true,
                    optional: false,
                    when: None,
                    extra: Default::default(),
                }),
                "assertValue" | "verifyValue" => Some(Step {
                    id: next_id(&mut step_num),
                    action: ActionKind::Assert,
                    target: parse_side_target(&cmd.target),
                    value: Some(cmd.value),
                    options: opts(&[("check", json!("valueEquals"))]),
                    enabled: true,
                    optional: false,
                    when: None,
                    extra: Default::default(),
                }),
                "assertTitle" | "verifyTitle" => Some(Step {
                    id: next_id(&mut step_num),
                    action: ActionKind::Assert,
                    target: None,
                    value: Some(cmd.target.clone()),
                    options: opts(&[("check", json!("titleEquals"))]),
                    enabled: true,
                    optional: false,
                    when: None,
                    extra: Default::default(),
                }),
                "assertElementPresent" | "verifyElementPresent" => Some(Step {
                    id: next_id(&mut step_num),
                    action: ActionKind::Assert,
                    target: parse_side_target(&cmd.target),
                    value: None,
                    options: opts(&[("check", json!("exists"))]),
                    enabled: true,
                    optional: false,
                    when: None,
                    extra: Default::default(),
                }),
                "assertElementNotPresent" | "verifyElementNotPresent" => Some(Step {
                    id: next_id(&mut step_num),
                    action: ActionKind::Assert,
                    target: parse_side_target(&cmd.target),
                    value: None,
                    options: opts(&[("check", json!("notExists"))]),
                    enabled: true,
                    optional: false,
                    when: None,
                    extra: Default::default(),
                }),
                "waitForElementVisible" | "waitForElementPresent" => Some(Step {
                    id: next_id(&mut step_num),
                    action: ActionKind::WaitFor,
                    target: parse_side_target(&cmd.target),
                    value: None,
                    options: opts(&[("kind", json!("element"))]),
                    enabled: true,
                    optional: false,
                    when: None,
                    extra: Default::default(),
                }),
                "pause" => Some(Step {
                    id: next_id(&mut step_num),
                    action: ActionKind::WaitFor,
                    target: None,
                    value: Some(cmd.target.clone()),
                    options: opts(&[("kind", json!("time"))]),
                    enabled: true,
                    optional: false,
                    when: None,
                    extra: Default::default(),
                }),
                "storeText" | "storeValue" => Some(Step {
                    id: next_id(&mut step_num),
                    action: ActionKind::StoreValue,
                    target: parse_side_target(&cmd.target),
                    value: Some(cmd.value),
                    options: opts(&[(
                        "from",
                        json!(if c == "storeValue" { "value" } else { "text" }),
                    )]),
                    enabled: true,
                    optional: false,
                    when: None,
                    extra: Default::default(),
                }),
                "selectFrame" => Some(Step {
                    id: next_id(&mut step_num),
                    action: ActionKind::SwitchFrame,
                    target: None,
                    value: Some(cmd.target.clone()),
                    options: None,
                    enabled: true,
                    optional: false,
                    when: None,
                    extra: Default::default(),
                }),
                "selectWindow" => Some(Step {
                    id: next_id(&mut step_num),
                    action: ActionKind::SwitchTab,
                    target: None,
                    value: Some(cmd.target.clone()),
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
                    test_name: name.clone(),
                    index: c_idx as u32,
                    command: c.to_owned(),
                    target: cmd.target,
                    reason: format!("Selenium IDE command '{c}' has no automatic mapping"),
                }),
            }
        }

        let stem = slugify_name(&name);
        let mut rel = format!("tests/{stem}.yml");
        let mut n = 2;
        while report.tests.iter().any(|(r, _)| *r == rel) {
            rel = format!("tests/{stem}-{n}.yml");
            n += 1;
        }
        super::warn_unrunnable(&test, &mut report.warnings);
        if !side_test_id.trim().is_empty() {
            let no_yml = rel.strip_suffix(".yml").unwrap_or(&rel).to_owned();
            side_id_to_rel.insert(side_test_id, no_yml);
        }
        report.tests.push((rel, test));
    }

    for (s_idx, ss) in side.suites.into_iter().enumerate() {
        let raw_name = if ss.name.trim().is_empty() {
            format!("imported-suite-{}", s_idx + 1)
        } else {
            ss.name.trim().to_owned()
        };
        let suite_slug = slugify_name(&raw_name);
        let mut suite = SuiteFile::new(suite_slug.clone());
        let mut seen = HashSet::new();
        for tid in ss.tests {
            if let Some(rel) = side_id_to_rel.get(&tid) {
                if seen.insert(rel.clone()) {
                    suite.tests.push(rel.clone());
                }
            }
        }
        if !suite.tests.is_empty() {
            let mut key = suite_slug.clone();
            let mut n = 2;
            while report.suites.contains_key(&key) {
                key = format!("{suite_slug}-{n}");
                n += 1;
            }
            suite.name = key.clone();
            report.suites.insert(key, suite);
        }
    }

    Ok(report)
}

#[derive(Serialize)]
struct SideFileOut {
    id: String,
    version: String,
    name: String,
    url: String,
    tests: Vec<SideTestOut>,
    suites: Vec<SideSuiteOut>,
    urls: Vec<String>,
}

#[derive(Serialize)]
struct SideTestOut {
    id: String,
    name: String,
    commands: Vec<SideCommandOut>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SideSuiteOut {
    id: String,
    name: String,
    persist_session: bool,
    parallel: bool,
    timeout: u32,
    tests: Vec<String>,
}

#[derive(Serialize)]
struct SideCommandOut {
    id: String,
    comment: String,
    command: String,
    target: String,
    targets: Vec<[String; 2]>,
    value: String,
}

fn locator_to_side_target(loc: &Locator) -> Option<(String, &'static str)> {
    match loc.kind.as_str() {
        "xpath" => locator_value(loc).map(|v| (format!("xpath={v}"), "xpath:attributes")),
        "css" => {
            let v = locator_value(loc)?;
            if let Some(id) = v.strip_prefix('#') {
                if !id.is_empty()
                    && id
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
                {
                    return Some((format!("id={id}"), "id"));
                }
            }
            Some((format!("css={v}"), "css:finder"))
        }
        "testid" => loc.extra.get("value").and_then(Value::as_str).map(|v| {
            (
                format!("css=[data-testid=\"{}\"]", v.replace('"', "\\\"")),
                "css:finder",
            )
        }),
        "role" => {
            let role = loc.extra.get("role").and_then(Value::as_str).unwrap_or("");
            let name = loc.extra.get("name").and_then(Value::as_str).unwrap_or("");
            if role == "link" && !name.is_empty() {
                Some((format!("linkText={name}"), "linkText"))
            } else if !name.is_empty() {
                Some((
                    format!(
                        "xpath=//*[@role='{}' and normalize-space(.)='{}']",
                        role.replace('\'', "\\'"),
                        name.replace('\'', "\\'")
                    ),
                    "xpath:attributes",
                ))
            } else {
                None
            }
        }
        "placeholder" => loc.extra.get("text").and_then(Value::as_str).map(|v| {
            (
                format!("css=[placeholder=\"{}\"]", v.replace('"', "\\\"")),
                "css:finder",
            )
        }),
        "text" => loc.extra.get("text").and_then(Value::as_str).map(|v| {
            (
                format!(
                    "xpath=//*[normalize-space(text())='{}']",
                    v.replace('\'', "\\'")
                ),
                "xpath:innerText",
            )
        }),
        _ => locator_value(loc).map(|v| (format!("css={v}"), "css:finder")),
    }
}

fn step_side_targets(step: &Step, elements: &dyn ElementSource) -> (String, Vec<[String; 2]>) {
    let Some(t) = step.target.as_ref() else {
        return (String::new(), Vec::new());
    };
    let locs: Vec<Locator> = if let Some(l) = t.locators.as_ref().filter(|l| !l.is_empty()) {
        l.clone()
    } else if let Some(el) = t.element.as_deref() {
        elements.locators(el).unwrap_or_default()
    } else {
        Vec::new()
    };
    let mut targets = Vec::new();
    for loc in &locs {
        if let Some((sel, kind)) = locator_to_side_target(loc) {
            targets.push([sel, kind.to_owned()]);
        }
    }
    let primary = targets.first().map(|t| t[0].clone()).unwrap_or_default();
    (primary, targets)
}

/// Exports noj-test tests and suites to Selenium IDE `.side` v2.0 JSON, reporting lossy or
/// unsupported steps (`widget`, `script`, `captcha-gate`, `optional`, `when`, etc.) in `SkippedStep`.
pub fn export_side_json(
    project_name: &str,
    base_url: &str,
    tests: &[(String, Test)],
    suites: &[(String, SuiteFile)],
    elements: &dyn ElementSource,
) -> Result<(String, Vec<SkippedStep>, Vec<String>), ImportError> {
    if tests.is_empty() {
        return Err(ImportError::Empty);
    }
    let mut skipped_steps = Vec::new();
    let mut warnings = Vec::new();
    let mut out_tests = Vec::new();
    let mut rel_to_side_id: BTreeMap<String, String> = BTreeMap::new();

    for (t_idx, (rel_path, test)) in tests.iter().enumerate() {
        let side_test_id = format!("test-{}", t_idx + 1);
        let norm_rel = rel_path.replace('\\', "/");
        rel_to_side_id.insert(norm_rel.clone(), side_test_id.clone());
        rel_to_side_id.insert(
            norm_rel.trim_end_matches(".yml").to_owned(),
            side_test_id.clone(),
        );

        let mut commands = Vec::new();
        for (c_idx, step) in test.steps.iter().filter(|s| s.enabled).enumerate() {
            if step.optional {
                skipped_steps.push(SkippedStep {
                    step_id: step.id.clone(),
                    action: step.action.name().to_owned(),
                    reason: "Optional step modifier is not supported in Selenium IDE .side"
                        .to_owned(),
                });
                continue;
            }
            if step.when.is_some() {
                skipped_steps.push(SkippedStep {
                    step_id: step.id.clone(),
                    action: step.action.name().to_owned(),
                    reason: "Conditional 'when' guard is not supported in Selenium IDE .side"
                        .to_owned(),
                });
                continue;
            }

            let val = step.value.as_deref().unwrap_or("");
            let (target, targets) = step_side_targets(step, elements);
            let mapped: Option<(&str, String, Vec<[String; 2]>, String)> = match step.action {
                ActionKind::Navigate => {
                    let rel = if !base_url.is_empty() {
                        val.strip_prefix(base_url.trim_end_matches('/'))
                            .map(|s| if s.is_empty() { "/" } else { s })
                            .unwrap_or(val)
                    } else {
                        val
                    };
                    Some(("open", rel.to_owned(), Vec::new(), String::new()))
                }
                ActionKind::Click => Some(("click", target, targets, String::new())),
                ActionKind::DoubleClick => Some(("doubleClick", target, targets, String::new())),
                ActionKind::Hover => Some(("mouseOver", target, targets, String::new())),
                ActionKind::Type => Some(("type", target, targets, val.to_owned())),
                ActionKind::PressKey => {
                    let mapped_key = val
                        .replace("Enter", "${KEY_ENTER}")
                        .replace("Tab", "${KEY_TAB}")
                        .replace("Escape", "${KEY_ESC}");
                    Some(("sendKeys", target, targets, mapped_key))
                }
                ActionKind::SelectOption => {
                    Some(("select", target, targets, format!("label={val}")))
                }
                ActionKind::Check => Some(("check", target, targets, String::new())),
                ActionKind::Uncheck => Some(("uncheck", target, targets, String::new())),
                ActionKind::StoreValue => {
                    let cmd = if step.option_str("from") == Some("value") {
                        "storeValue"
                    } else {
                        "storeText"
                    };
                    Some((cmd, target, targets, val.to_owned()))
                }
                ActionKind::SwitchFrame => {
                    Some(("selectFrame", val.to_owned(), Vec::new(), String::new()))
                }
                ActionKind::SwitchTab => {
                    Some(("selectWindow", val.to_owned(), Vec::new(), String::new()))
                }
                ActionKind::WaitFor => match step.option_str("kind") {
                    Some("element") => {
                        Some(("waitForElementVisible", target, targets, "30000".to_owned()))
                    }
                    Some("time") => Some(("pause", val.to_owned(), Vec::new(), String::new())),
                    _ => None,
                },
                ActionKind::Assert => match step.option_str("check") {
                    Some("textEquals") => Some(("assertText", target, targets, val.to_owned())),
                    Some("valueEquals") => Some(("assertValue", target, targets, val.to_owned())),
                    Some("titleEquals") => {
                        Some(("assertTitle", val.to_owned(), Vec::new(), String::new()))
                    }
                    Some("exists") => {
                        Some(("assertElementPresent", target, targets, String::new()))
                    }
                    Some("notExists") => {
                        Some(("assertElementNotPresent", target, targets, String::new()))
                    }
                    _ => None,
                },
                ActionKind::RightClick
                | ActionKind::Clear
                | ActionKind::ScrollTo
                | ActionKind::UploadFile
                | ActionKind::HandleDialog
                | ActionKind::Screenshot
                | ActionKind::RunTest
                | ActionKind::Pause
                | ActionKind::Widget
                | ActionKind::Script => None,
            };

            match mapped {
                Some((cmd, t, targs, v)) => {
                    commands.push(SideCommandOut {
                        id: format!("cmd-{}-{}", t_idx + 1, c_idx + 1),
                        comment: String::new(),
                        command: cmd.to_owned(),
                        target: t,
                        targets: targs,
                        value: v,
                    });
                }
                None => {
                    let reason = format!(
                        "Action '{}' cannot be represented in Selenium IDE .side",
                        step.action.name()
                    );
                    skipped_steps.push(SkippedStep {
                        step_id: step.id.clone(),
                        action: step.action.name().to_owned(),
                        reason,
                    });
                }
            }
        }

        out_tests.push(SideTestOut {
            id: side_test_id,
            name: test.name.clone(),
            commands,
        });
    }

    let mut out_suites = Vec::new();
    for (s_idx, (suite_key, suite)) in suites.iter().enumerate() {
        let mapped_tests: Vec<String> = suite
            .tests
            .iter()
            .filter_map(|t| {
                let norm = t.replace('\\', "/");
                rel_to_side_id
                    .get(&norm)
                    .or_else(|| rel_to_side_id.get(norm.trim_end_matches(".yml")))
                    .cloned()
            })
            .collect();
        if mapped_tests.is_empty() && !suite.tests.is_empty() {
            warnings.push(format!(
                "Suite '{}' referenced tests not included in export.",
                suite.name
            ));
        }
        out_suites.push(SideSuiteOut {
            id: format!("suite-{}", s_idx + 1),
            name: if suite.name.is_empty() {
                suite_key.clone()
            } else {
                suite.name.clone()
            },
            persist_session: false,
            parallel: false,
            timeout: 300,
            tests: mapped_tests,
        });
    }

    let doc = SideFileOut {
        id: format!("noj-export-{}", slugify_name(project_name)),
        version: "2.0".to_owned(),
        name: if project_name.trim().is_empty() {
            "noj-test export".to_owned()
        } else {
            project_name.trim().to_owned()
        },
        url: base_url.to_owned(),
        tests: out_tests,
        suites: out_suites,
        urls: if base_url.is_empty() {
            Vec::new()
        } else {
            vec![base_url.to_owned()]
        },
    };
    let json_text =
        serde_json::to_string_pretty(&doc).map_err(|e| ImportError::Parse(e.to_string()))?;
    Ok((json_text, skipped_steps, warnings))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dedupes_slugs_and_writes_value_key() {
        let side = r#"{"tests":[
            {"name":"ログイン","commands":[{"command":"click","target":"id=a","value":""}]},
            {"name":"ログアウト","commands":[{"command":"click","target":"xpath=//b","value":""}]}
        ]}"#;
        let rep = parse_side_json(side).unwrap();
        let rels: Vec<&str> = rep.tests.iter().map(|(p, _)| p.as_str()).collect();
        assert_eq!(
            rels,
            ["tests/imported-test.yml", "tests/imported-test-2.yml"]
        );
        for ((_, test), want) in rep.tests.iter().zip(["#a", "//b"]) {
            let target = test.steps[0].target.as_ref().unwrap();
            let loc = &target.locators.as_ref().unwrap()[0];
            assert_eq!(loc.extra.get("value").and_then(Value::as_str), Some(want));
        }
    }

    #[test]
    fn reserved_windows_names_are_renamed() {
        let tests = ["CON", "nul", "Com1", "lpt9", "com0", "console"]
            .map(|n| json!({"name": n, "commands": []}));
        let rep = parse_side_json(&json!({ "tests": tests }).to_string()).unwrap();
        let rels: Vec<&str> = rep.tests.iter().map(|(p, _)| p.as_str()).collect();
        assert_eq!(
            rels,
            [
                "tests/con-test.yml",
                "tests/nul-test.yml",
                "tests/com1-test.yml",
                "tests/lpt9-test.yml",
                "tests/com0.yml",
                "tests/console.yml"
            ]
        );
    }

    #[test]
    fn blank_commands_warn() {
        let rep = parse_side_json(r#"{"tests":[{"name":"a","commands":[{}]}]}"#).unwrap();
        assert_eq!(rep.warnings, ["Test 'a' has no importable steps."]);
    }

    #[test]
    fn parses_side_commands_and_reports_unmapped() {
        let side = r#"{
            "url": "https://demo.local",
            "tests": [{
                "name": "Login Flow",
                "commands": [
                    { "command": "open", "target": "/login", "value": "" },
                    { "command": "type", "target": "id=email", "value": "qa@demo.local" },
                    { "command": "click", "target": "css=button.submit", "value": "" },
                    { "command": "assertText", "target": "xpath=//h1", "value": "Welcome" },
                    { "command": "runScript", "target": "window.foo()", "value": "" }
                ]
            }]
        }"#;
        let rep = parse_side_json(side).unwrap();
        assert_eq!(rep.tests.len(), 1);
        assert_eq!(rep.tests[0].0, "tests/login-flow.yml");
        assert_eq!(rep.tests[0].1.steps.len(), 4);
        assert_eq!(rep.tests[0].1.steps[0].action, ActionKind::Navigate);
        assert_eq!(
            rep.tests[0].1.steps[0].value.as_deref(),
            Some("https://demo.local/login")
        );
        assert_eq!(rep.unmapped.len(), 1);
        assert_eq!(rep.unmapped[0].command, "runScript");
    }

    struct EmptyElements;
    impl ElementSource for EmptyElements {
        fn locators(&self, _element: &str) -> Option<Vec<Locator>> {
            None
        }
    }

    #[test]
    fn round_trips_side_tests_and_suites_and_records_lossy_steps() {
        let side = r#"{
            "url": "https://demo.local",
            "tests": [{
                "id": "t-1",
                "name": "Login Flow",
                "commands": [
                    { "command": "open", "target": "/login", "value": "" },
                    { "command": "type", "target": "id=email", "value": "qa@demo.local" },
                    { "command": "click", "target": "xpath=//button[@type='submit']", "value": "" }
                ]
            }],
            "suites": [{
                "id": "s-1",
                "name": "Smoke Suite",
                "tests": ["t-1"]
            }]
        }"#;
        let rep = parse_side_json(side).unwrap();
        assert_eq!(rep.suites.len(), 1);
        assert_eq!(rep.suites["smoke-suite"].tests, ["tests/login-flow"]);

        let mut tests = rep.tests.clone();
        tests[0].1.steps.push(Step {
            id: "s99".into(),
            action: ActionKind::Script,
            target: None,
            value: Some("return 1".into()),
            options: None,
            enabled: true,
            optional: false,
            when: None,
            extra: Default::default(),
        });
        tests[0].1.steps.push(Step {
            id: "s100".into(),
            action: ActionKind::Click,
            target: parse_side_target("id=opt"),
            value: None,
            options: None,
            enabled: true,
            optional: true,
            when: None,
            extra: Default::default(),
        });

        let suites: Vec<(String, SuiteFile)> = rep.suites.into_iter().collect();
        let (exported, skipped, _warns) = export_side_json(
            "Demo",
            "https://demo.local",
            &tests,
            &suites,
            &EmptyElements,
        )
        .unwrap();
        assert_eq!(skipped.len(), 2);

        let reimported = parse_side_json(&exported).unwrap();
        assert_eq!(reimported.tests.len(), 1);
        assert_eq!(reimported.tests[0].1.steps.len(), 3);
        assert_eq!(reimported.suites["smoke-suite"].tests, ["tests/login-flow"]);
    }
}
