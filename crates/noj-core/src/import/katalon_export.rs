//! Katalon Studio project exporter (#460 Step 2):
//! emits `.prj`, `Object Repository/*.rs`, `Test Cases/*.tc`, `Scripts/*/Script1.groovy`,
//! `Test Suites/*.ts`, and `Profiles/*.glbl` (never emitting secret values).
use std::collections::BTreeMap;

use serde_json::Value;

use crate::element::ElementFile;
use crate::environment::EnvironmentFile;
use crate::suite::SuiteFile;
use crate::testcase::{ActionKind, Locator, Step, Test};

use super::{
    is_secret_like_name, locator_value, slugify_name, MigrationExportReport, SkippedStep,
    VirtualProjectFile,
};

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn groovy_quote(s: &str) -> String {
    let escaped = s
        .replace('\\', "\\\\")
        .replace('\'', "\\'")
        .replace('\n', "\\n")
        .replace('\r', "\\r");
    format!("'{escaped}'")
}

fn has_secret_placeholder(val: &str) -> bool {
    let mut rest = val;
    while let Some(start) = rest.find("{{") {
        let after = &rest[start + 2..];
        let Some(end) = after.find("}}") else {
            break;
        };
        let var = after[..end].trim();
        if is_secret_like_name(var) {
            return true;
        }
        rest = &after[end + 2..];
    }
    false
}

fn locator_to_rs_entry(loc: &Locator) -> Option<(&'static str, String)> {
    match loc.kind.as_str() {
        "xpath" => locator_value(loc).map(|v| ("XPATH", v.to_owned())),
        "css" => locator_value(loc).map(|v| ("CSS", v.to_owned())),
        "testid" => loc.extra.get("value").and_then(Value::as_str).map(|v| {
            (
                "CSS",
                format!("[data-testid=\"{}\"]", v.replace('"', "\\\"")),
            )
        }),
        "placeholder" => loc.extra.get("text").and_then(Value::as_str).map(|v| {
            (
                "CSS",
                format!("[placeholder=\"{}\"]", v.replace('"', "\\\"")),
            )
        }),
        "text" => loc.extra.get("text").and_then(Value::as_str).map(|v| {
            (
                "XPATH",
                format!("//*[normalize-space(text())='{}']", v.replace('\'', "\\'")),
            )
        }),
        _ => locator_value(loc).map(|v| ("CSS", v.to_owned())),
    }
}

fn render_object_rs(name: &str, description: Option<&str>, locators: &[Locator]) -> String {
    let mut entries: Vec<(&'static str, String)> = Vec::new();
    let mut seen_xpath = false;
    let mut seen_css = false;
    for loc in locators {
        if let Some((kind, val)) = locator_to_rs_entry(loc) {
            if kind == "XPATH" && !seen_xpath {
                seen_xpath = true;
                entries.push((kind, val));
            } else if kind == "CSS" && !seen_css {
                seen_css = true;
                entries.push((kind, val));
            }
        }
    }
    let method = entries.first().map(|(k, _)| *k).unwrap_or("CSS");
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<WebElementEntity>\n");
    out.push_str(&format!(
        "   <description>{}</description>\n",
        xml_escape(description.unwrap_or(""))
    ));
    out.push_str(&format!("   <name>{}</name>\n", xml_escape(name)));
    out.push_str("   <selectorCollection>\n");
    for (k, v) in &entries {
        out.push_str(&format!(
            "      <entry>\n         <key>{k}</key>\n         <value>{}</value>\n      </entry>\n",
            xml_escape(v)
        ));
    }
    out.push_str("   </selectorCollection>\n");
    out.push_str(&format!("   <selectorMethod>{method}</selectorMethod>\n"));
    out.push_str("   <useRalativeImagePath>false</useRalativeImagePath>\n</WebElementEntity>\n");
    out
}

fn katalon_target_expr(step: &Step) -> Option<String> {
    let target = step.target.as_ref()?;
    if let Some(el) = target.element.as_deref() {
        let path = if let Some((file, name)) = el.split_once('.') {
            format!("Object Repository/{file}/{name}")
        } else {
            format!("Object Repository/{el}")
        };
        return Some(format!("findTestObject({})", groovy_quote(&path)));
    }
    let loc = target.locators.as_ref()?.first()?;
    let (kind, val) = locator_to_rs_entry(loc)?;
    let prop = if kind == "XPATH" { "xpath" } else { "css" };
    Some(format!(
        "new TestObject().addProperty('{prop}', ConditionType.EQUALS, {})",
        groovy_quote(&val)
    ))
}

fn render_groovy_script(
    test: &Test,
    skipped: &mut Vec<SkippedStep>,
    warnings: &mut Vec<String>,
) -> String {
    let mut lines = vec![
        "import static com.kms.katalon.core.testobject.ObjectRepository.findTestObject".to_owned(),
        "import com.kms.katalon.core.testobject.ConditionType".to_owned(),
        "import com.kms.katalon.core.testobject.TestObject".to_owned(),
        "import com.kms.katalon.core.webui.keyword.WebUiBuiltInKeywords as WebUI".to_owned(),
        String::new(),
    ];

    for step in test.steps.iter().filter(|s| s.enabled) {
        let val = step.value.as_deref().unwrap_or("");
        let target = katalon_target_expr(step);
        let stmt: Option<String> = match step.action {
            ActionKind::Navigate => Some(format!("WebUI.navigateToUrl({})", groovy_quote(val))),
            ActionKind::Click => target.map(|t| format!("WebUI.click({t})")),
            ActionKind::DoubleClick => target.map(|t| format!("WebUI.doubleClick({t})")),
            ActionKind::RightClick => target.map(|t| format!("WebUI.rightClick({t})")),
            ActionKind::Hover => target.map(|t| format!("WebUI.mouseOver({t})")),
            ActionKind::Clear => target.map(|t| format!("WebUI.clearText({t})")),
            ActionKind::Type => target.map(|t| {
                if has_secret_placeholder(val) {
                    warnings.push(format!(
                        "Test '{}', step {}: secret placeholder '{}' exported as WebUI.setEncryptedText placeholder.",
                        test.name, step.id, val
                    ));
                    format!(
                        "// TODO: bind Katalon encrypted secret for {val}\nWebUI.setEncryptedText({t}, 'REPLACE_WITH_ENCRYPTED_VALUE')"
                    )
                } else {
                    format!("WebUI.setText({t}, {})", groovy_quote(val))
                }
            }),
            ActionKind::SelectOption => {
                target.map(|t| format!("WebUI.selectOptionByLabel({t}, {}, false)", groovy_quote(val)))
            }
            ActionKind::Check => target.map(|t| format!("WebUI.check({t})")),
            ActionKind::Uncheck => target.map(|t| format!("WebUI.uncheck({t})")),
            ActionKind::PressKey => {
                target.map(|t| format!("WebUI.sendKeys({t}, {})", groovy_quote(val)))
            }
            ActionKind::ScrollTo => target.map(|t| format!("WebUI.scrollToElement({t}, 10)")),
            ActionKind::UploadFile => {
                target.map(|t| format!("WebUI.uploadFile({t}, {})", groovy_quote(val)))
            }
            ActionKind::SwitchFrame => target.map(|t| format!("WebUI.switchToFrame({t}, 10)")),
            ActionKind::SwitchTab => {
                let idx: u32 = val.trim().parse().unwrap_or(0);
                Some(format!("WebUI.switchToWindowIndex({idx})"))
            }
            ActionKind::Screenshot => Some("WebUI.takeScreenshot()".to_owned()),
            ActionKind::WaitFor => match step.option_str("kind") {
                Some("time") => {
                    let ms: u64 = val.trim().parse().unwrap_or(1000);
                    let secs = (ms / 1000).max(1);
                    Some(format!("WebUI.delay({secs})"))
                }
                Some("element") => target.map(|t| format!("WebUI.waitForElementVisible({t}, 10)")),
                _ => None,
            },
            ActionKind::Assert => match step.option_str("check") {
                Some("exists") => target.map(|t| format!("WebUI.verifyElementPresent({t}, 10)")),
                Some("notExists") => {
                    target.map(|t| format!("WebUI.verifyElementNotPresent({t}, 10)"))
                }
                Some("visible") => target.map(|t| format!("WebUI.verifyElementVisible({t})")),
                Some("textEquals") => {
                    target.map(|t| format!("WebUI.verifyElementText({t}, {})", groovy_quote(val)))
                }
                _ => None,
            },
            ActionKind::Script
            | ActionKind::Widget
            | ActionKind::Pause
            | ActionKind::RunTest
            | ActionKind::HandleDialog
            | ActionKind::StoreValue => None,
        };

        match stmt {
            Some(code) => lines.push(code),
            None => {
                let reason = format!(
                    "Action '{}' has no direct Katalon WebUI export mapping",
                    step.action.name()
                );
                lines.push(format!("// SKIPPED step {}: {reason}", step.id));
                skipped.push(SkippedStep {
                    step_id: step.id.clone(),
                    action: step.action.name().to_owned(),
                    reason,
                });
            }
        }
    }

    lines.join("\n") + "\n"
}

fn test_slug_from_rel(rel_path: &str, test: &Test) -> String {
    let trimmed = rel_path
        .replace('\\', "/")
        .trim_start_matches("tests/")
        .trim_end_matches(".yml")
        .to_owned();
    if trimmed.is_empty() {
        slugify_name(&test.name)
    } else {
        trimmed
    }
}

/// Exports workspace tests, elements, suites, and environments into a Katalon Studio project
/// structure (`<name>.prj`, `Object Repository/`, `Test Cases/`, `Scripts/`, `Test Suites/`,
/// and `Profiles/`), never emitting secret values.
pub fn export_katalon_project(
    project_name: &str,
    tests: &[(String, Test)],
    elements: &BTreeMap<String, ElementFile>,
    suites: &[(String, SuiteFile)],
    envs: &[(String, EnvironmentFile)],
) -> MigrationExportReport {
    let mut report = MigrationExportReport::default();
    let safe_project = slugify_name(if project_name.trim().is_empty() {
        "noj-export"
    } else {
        project_name
    });

    // 1. <project>.prj
    let prj_xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<Project>\n   <description>Exported from noj-test</description>\n   <name>{}</name>\n   <migratedVersion>5.9.0</migratedVersion>\n   <type>WEBUI</type>\n</Project>\n",
        xml_escape(project_name.trim())
    );
    report.files.push(VirtualProjectFile {
        rel_path: format!("{safe_project}.prj"),
        contents: prj_xml.into_bytes(),
    });

    // 2. Object Repository/<file>/<name>.rs
    for (file_stem, elem_file) in elements {
        for (elem_name, entry) in &elem_file.elements {
            let xml = render_object_rs(elem_name, entry.description.as_deref(), &entry.locators);
            report.files.push(VirtualProjectFile {
                rel_path: format!("Object Repository/{file_stem}/{elem_name}.rs"),
                contents: xml.into_bytes(),
            });
        }
    }

    // 3. Test Cases/<slug>.tc + Scripts/<slug>/Script1.groovy
    let mut test_path_to_slug: BTreeMap<String, String> = BTreeMap::new();
    for (rel_path, test) in tests {
        let slug = test_slug_from_rel(rel_path, test);
        let no_yml = rel_path
            .replace('\\', "/")
            .trim_end_matches(".yml")
            .to_owned();
        test_path_to_slug.insert(no_yml, slug.clone());
        test_path_to_slug.insert(rel_path.replace('\\', "/"), slug.clone());

        let tc_xml = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<TestCaseEntity>\n   <description></description>\n   <name>{}</name>\n   <testCaseGuid>{}</testCaseGuid>\n</TestCaseEntity>\n",
            xml_escape(&test.name),
            xml_escape(test.id.as_str())
        );
        report.files.push(VirtualProjectFile {
            rel_path: format!("Test Cases/{slug}.tc"),
            contents: tc_xml.into_bytes(),
        });

        let groovy = render_groovy_script(test, &mut report.skipped_steps, &mut report.warnings);
        report.files.push(VirtualProjectFile {
            rel_path: format!("Scripts/{slug}/Script1.groovy"),
            contents: groovy.into_bytes(),
        });
    }

    // 4. Test Suites/<name>.ts
    for (suite_key, suite) in suites {
        let name = if suite.name.trim().is_empty() {
            suite_key.as_str()
        } else {
            suite.name.as_str()
        };
        let mut ts_xml = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<TestSuiteEntity>\n   <name>{}</name>\n",
            xml_escape(name)
        );
        for t in &suite.tests {
            let norm = t.replace('\\', "/");
            let slug = test_path_to_slug.get(&norm).cloned().unwrap_or_else(|| {
                norm.trim_start_matches("tests/")
                    .trim_end_matches(".yml")
                    .to_owned()
            });
            ts_xml.push_str(&format!(
                "   <testCaseLink>\n      <testCaseId>Test Cases/{}</testCaseId>\n   </testCaseLink>\n",
                xml_escape(&slug)
            ));
        }
        ts_xml.push_str("</TestSuiteEntity>\n");
        report.files.push(VirtualProjectFile {
            rel_path: format!("Test Suites/{name}.ts"),
            contents: ts_xml.into_bytes(),
        });
    }

    // 5. Profiles/<name>.glbl (never emit secret values)
    for (env_key, env) in envs {
        let name = if env.name.trim().is_empty() {
            env_key.as_str()
        } else {
            env.name.as_str()
        };
        let mut glbl = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<GlobalVariableEntities>\n   <name>{}</name>\n",
            xml_escape(name)
        );
        if let Some(url) = &env.base_url {
            glbl.push_str(&format!(
                "   <GlobalVariableEntity>\n      <initValue>{}</initValue>\n      <name>baseUrl</name>\n   </GlobalVariableEntity>\n",
                xml_escape(&groovy_quote(url))
            ));
        }
        for (k, v) in &env.variables {
            if is_secret_like_name(k) {
                report.warnings.push(format!(
                    "Profile '{name}': omitted secret-like variable '{k}' value from exported .glbl."
                ));
                glbl.push_str(&format!(
                    "   <GlobalVariableEntity>\n      <description>Secret placeholder</description>\n      <initValue>''</initValue>\n      <name>{}</name>\n   </GlobalVariableEntity>\n",
                    xml_escape(k)
                ));
            } else {
                glbl.push_str(&format!(
                    "   <GlobalVariableEntity>\n      <initValue>{}</initValue>\n      <name>{}</name>\n   </GlobalVariableEntity>\n",
                    xml_escape(&groovy_quote(v)),
                    xml_escape(k)
                ));
            }
        }
        for s in &env.secrets {
            report.warnings.push(format!(
                "Profile '{name}': exported empty placeholder for secret '{s}'."
            ));
            glbl.push_str(&format!(
                "   <GlobalVariableEntity>\n      <description>Secret placeholder — bind value in Katalon</description>\n      <initValue>''</initValue>\n      <name>{}</name>\n   </GlobalVariableEntity>\n",
                xml_escape(s)
            ));
        }
        glbl.push_str("</GlobalVariableEntities>\n");
        report.files.push(VirtualProjectFile {
            rel_path: format!("Profiles/{name}.glbl"),
            contents: glbl.into_bytes(),
        });
    }

    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::element::ElementEntry;
    use crate::ids::TestId;
    use crate::testcase::Target;
    use serde_json::Map;

    #[test]
    fn exports_katalon_project_without_leaking_secrets_and_reports_skipped() {
        let mut elem_file = ElementFile::default();
        let mut loc_extra = Map::new();
        loc_extra.insert("value".into(), Value::String("#login-btn".into()));
        elem_file.elements.insert(
            "btn-login".into(),
            ElementEntry {
                description: Some("Login button".into()),
                locators: vec![Locator {
                    kind: "css".into(),
                    extra: loc_extra,
                }],
                extra: Default::default(),
            },
        );
        let mut elements = BTreeMap::new();
        elements.insert("login-page".into(), elem_file);

        let mut test = Test::new(
            TestId::parse("01000000000000000000000001").unwrap(),
            "Login".into(),
        );
        test.steps.push(Step {
            id: "s1".into(),
            action: ActionKind::Navigate,
            target: None,
            value: Some("https://demo.local".into()),
            options: None,
            enabled: true,
            optional: false,
            when: None,
            extra: Default::default(),
        });
        test.steps.push(Step {
            id: "s2".into(),
            action: ActionKind::Type,
            target: Some(Target {
                element: Some("login-page.btn-login".into()),
                locators: None,
                extra: Default::default(),
            }),
            value: Some("{{user_password}}".into()),
            options: None,
            enabled: true,
            optional: false,
            when: None,
            extra: Default::default(),
        });
        test.steps.push(Step {
            id: "s3".into(),
            action: ActionKind::Script,
            target: None,
            value: Some("return 1;".into()),
            options: None,
            enabled: true,
            optional: false,
            when: None,
            extra: Default::default(),
        });

        let mut suite = SuiteFile::new("smoke".into());
        suite.tests.push("tests/login".into());

        let mut env = EnvironmentFile::new("staging".into());
        env.base_url = Some("https://staging.local".into());
        env.variables
            .insert("apiPassword".into(), "LEAK_ME_NOT".into());
        env.secrets.insert("admin_token".into());

        let rep = export_katalon_project(
            "Demo Proj",
            &[("tests/login.yml".into(), test)],
            &elements,
            &[("smoke".into(), suite)],
            &[("staging".into(), env)],
        );

        let paths: Vec<&str> = rep.files.iter().map(|f| f.rel_path.as_str()).collect();
        assert!(paths.contains(&"demo-proj.prj"));
        assert!(paths.contains(&"Object Repository/login-page/btn-login.rs"));
        assert!(paths.contains(&"Test Cases/login.tc"));
        assert!(paths.contains(&"Scripts/login/Script1.groovy"));
        assert!(paths.contains(&"Test Suites/smoke.ts"));
        assert!(paths.contains(&"Profiles/staging.glbl"));

        let glbl = String::from_utf8(
            rep.files
                .iter()
                .find(|f| f.rel_path == "Profiles/staging.glbl")
                .unwrap()
                .contents
                .clone(),
        )
        .unwrap();
        assert!(!glbl.contains("LEAK_ME_NOT"));

        let groovy = String::from_utf8(
            rep.files
                .iter()
                .find(|f| f.rel_path == "Scripts/login/Script1.groovy")
                .unwrap()
                .contents
                .clone(),
        )
        .unwrap();
        assert!(groovy.contains(
            "WebUI.setEncryptedText(findTestObject('Object Repository/login-page/btn-login')"
        ));
        assert_eq!(rep.skipped_steps.len(), 1);
        assert_eq!(rep.skipped_steps[0].action, "script");
    }
}
