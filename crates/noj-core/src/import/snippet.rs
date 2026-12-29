//! Lossy snippet exporters for Playwright TypeScript and Selenium Python (E11-S03).
use serde_json::Value;

use crate::ports::ElementSource;
use crate::testcase::{ActionKind, Locator, Step, StepWhen, Test};

use super::{locator_value, SkippedStep, SnippetExport};

fn first_locator(step: &Step, elements: &dyn ElementSource) -> Option<Locator> {
    let t = step.target.as_ref()?;
    if let Some(locs) = t.locators.as_ref().filter(|l| !l.is_empty()) {
        return Some(locs[0].clone());
    }
    t.element
        .as_deref()
        .and_then(|k| elements.locators(k))
        .and_then(|l| l.into_iter().next())
}

fn s(v: &Locator, k: &str) -> String {
    v.extra
        .get(k)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn js_str(raw: &str) -> String {
    serde_json::to_string(raw).unwrap_or_else(|_| "\"\"".into())
}

fn pw_locator(loc: &Locator) -> String {
    match loc.kind.as_str() {
        "testid" => format!("page.getByTestId({})", js_str(&s(loc, "value"))),
        "role" => {
            let role = s(loc, "role");
            let name = s(loc, "name");
            if name.is_empty() {
                format!("page.getByRole({})", js_str(&role))
            } else {
                format!(
                    "page.getByRole({}, {{ name: {} }})",
                    js_str(&role),
                    js_str(&name)
                )
            }
        }
        "label" => format!("page.getByLabel({})", js_str(&s(loc, "text"))),
        "placeholder" => format!("page.getByPlaceholder({})", js_str(&s(loc, "text"))),
        "text" => format!("page.getByText({})", js_str(&s(loc, "text"))),
        "xpath" => format!(
            "page.locator({})",
            js_str(&format!("xpath={}", locator_value(loc).unwrap_or_default()))
        ),
        _ => format!(
            "page.locator({})",
            js_str(locator_value(loc).unwrap_or_default())
        ),
    }
}

fn py_by_and_selector(loc: &Locator) -> (&'static str, String) {
    match loc.kind.as_str() {
        "testid" => (
            "By.CSS_SELECTOR",
            js_str(&format!("[data-testid=\"{}\"]", s(loc, "value"))),
        ),
        "xpath" => ("By.XPATH", js_str(locator_value(loc).unwrap_or_default())),
        _ => {
            let sel = locator_value(loc)
                .or_else(|| {
                    loc.extra
                        .get("text")
                        .or_else(|| loc.extra.get("name"))
                        .and_then(Value::as_str)
                })
                .unwrap_or("*");
            ("By.CSS_SELECTOR", js_str(sel))
        }
    }
}

fn py_locator(loc: &Locator) -> String {
    let (by, sel) = py_by_and_selector(loc);
    format!("driver.find_element({by}, {sel})")
}

fn pw_element_locator(el: &str, elements: &dyn ElementSource) -> String {
    match elements.locators(el).and_then(|l| l.into_iter().next()) {
        Some(loc) => pw_locator(&loc),
        None => format!("page.locator({})", js_str(el)),
    }
}

fn py_element_tuple(el: &str, elements: &dyn ElementSource) -> String {
    match elements.locators(el).and_then(|l| l.into_iter().next()) {
        Some(loc) => {
            let (by, sel) = py_by_and_selector(&loc);
            format!("({by}, {sel})")
        }
        None => format!("(By.CSS_SELECTOR, {})", js_str(el)),
    }
}

fn format_secs(ms: u32) -> String {
    if ms.is_multiple_of(1000) {
        (ms / 1000).to_string()
    } else {
        let s = format!("{:.3}", f64::from(ms) / 1000.0);
        s.trim_end_matches('0').trim_end_matches('.').to_owned()
    }
}

/// Exports a noj-test test to a standalone, lossy Playwright TypeScript snippet.
pub fn export_playwright_ts(test: &Test, elements: &dyn ElementSource) -> SnippetExport {
    let mut lines = vec![
        "// LOSSY EXPORT from noj-test — review locators, secrets, and skipped steps before running."
            .to_owned(),
        "import { test, expect } from '@playwright/test';".to_owned(),
        String::new(),
        format!("test({}, async ({{ page }}) => {{", js_str(&test.name)),
    ];
    let mut skipped = Vec::new();

    for step in test.steps.iter().filter(|st| st.enabled) {
        let val = step.value.as_deref().unwrap_or("");
        let loc = first_locator(step, elements);
        let opt_ms = step.optional.then(|| {
            step.option_u32("timeoutMs")
                .unwrap_or(2_000)
                .clamp(1, 60_000)
        });
        let opt_arg = opt_ms
            .map(|ms| format!("{{ timeout: {ms} }}"))
            .unwrap_or_default();
        let opt_extra = opt_ms
            .map(|ms| format!(", {{ timeout: {ms} }}"))
            .unwrap_or_default();

        let stmt: Option<String> = match step.action {
            ActionKind::Navigate => Some(format!("await page.goto({}{});", js_str(val), opt_extra)),
            ActionKind::Click => {
                loc.map(|l| format!("await {}.click({});", pw_locator(&l), opt_arg))
            }
            ActionKind::DoubleClick => {
                loc.map(|l| format!("await {}.dblclick({});", pw_locator(&l), opt_arg))
            }
            ActionKind::RightClick => loc.map(|l| match opt_ms {
                Some(ms) => format!(
                    "await {}.click({{ button: 'right', timeout: {ms} }});",
                    pw_locator(&l)
                ),
                None => format!("await {}.click({{ button: 'right' }});", pw_locator(&l)),
            }),
            ActionKind::Hover => {
                loc.map(|l| format!("await {}.hover({});", pw_locator(&l), opt_arg))
            }
            ActionKind::Type => loc.map(|l| {
                format!(
                    "await {}.fill({}{});",
                    pw_locator(&l),
                    js_str(val),
                    opt_extra
                )
            }),
            ActionKind::Clear => {
                loc.map(|l| format!("await {}.clear({});", pw_locator(&l), opt_arg))
            }
            ActionKind::SelectOption => loc.map(|l| {
                format!(
                    "await {}.selectOption({}{});",
                    pw_locator(&l),
                    js_str(val),
                    opt_extra
                )
            }),
            ActionKind::Check => {
                loc.map(|l| format!("await {}.check({});", pw_locator(&l), opt_arg))
            }
            ActionKind::Uncheck => {
                loc.map(|l| format!("await {}.uncheck({});", pw_locator(&l), opt_arg))
            }
            ActionKind::PressKey => Some(format!("await page.keyboard.press({});", js_str(val))),
            ActionKind::ScrollTo => loc.map(|l| {
                format!(
                    "await {}.scrollIntoViewIfNeeded({});",
                    pw_locator(&l),
                    opt_arg
                )
            }),
            ActionKind::UploadFile => loc.map(|l| {
                format!(
                    "await {}.setInputFiles({}{});",
                    pw_locator(&l),
                    js_str(val),
                    opt_extra
                )
            }),
            ActionKind::Assert => {
                let check = step.option_str("check").unwrap_or("visible");
                match check {
                    "urlEquals" => Some(format!("await expect(page).toHaveURL({});", js_str(val))),
                    "titleEquals" => {
                        Some(format!("await expect(page).toHaveTitle({});", js_str(val)))
                    }
                    "textEquals" => loc.map(|l| {
                        format!(
                            "await expect({}).toHaveText({});",
                            pw_locator(&l),
                            js_str(val)
                        )
                    }),
                    "textContains" => loc.map(|l| {
                        format!(
                            "await expect({}).toContainText({});",
                            pw_locator(&l),
                            js_str(val)
                        )
                    }),
                    "visible" | "exists" => {
                        loc.map(|l| format!("await expect({}).toBeVisible();", pw_locator(&l)))
                    }
                    other => {
                        skipped.push(SkippedStep {
                            step_id: step.id.clone(),
                            action: format!("assert:{other}"),
                            reason: "Assertion check requires manual Playwright translation".into(),
                        });
                        Some(format!(
                            "// TODO: translate assert ({other}) for step {}",
                            step.id
                        ))
                    }
                }
            }
            ActionKind::Screenshot => {
                Some("await page.screenshot({ path: 'screenshot.png' });".into())
            }
            ActionKind::Widget | ActionKind::Script | ActionKind::Pause => {
                skipped.push(SkippedStep {
                    step_id: step.id.clone(),
                    action: step.action.name().to_owned(),
                    reason: format!(
                        "Action '{}' is noj-test-specific and skipped in snippet export",
                        step.action.name()
                    ),
                });
                Some(format!("// SKIPPED ({}): {}", step.id, step.action.name()))
            }
            other => {
                skipped.push(SkippedStep {
                    step_id: step.id.clone(),
                    action: other.name().to_owned(),
                    reason: "Step requires manual translation".into(),
                });
                Some(format!("// TODO ({}): {}", step.id, other.name()))
            }
        };

        let Some(stmt) = stmt else { continue };
        let mut block = if step.optional {
            vec![
                "try {".to_owned(),
                format!("  {stmt}"),
                "} catch {}".to_owned(),
            ]
        } else {
            vec![stmt]
        };

        if let Some(when) = &step.when {
            let cond = match when {
                StepWhen::Visible { visible, timeout } => {
                    let ms = timeout.unwrap_or(2_000).clamp(1, 60_000);
                    format!(
                        "await {}.waitFor({{ state: 'visible', timeout: {ms} }}).then(() => true, () => false)",
                        pw_element_locator(visible, elements)
                    )
                }
                StepWhen::Exists { exists, timeout } => {
                    let ms = timeout.unwrap_or(2_000).clamp(1, 60_000);
                    format!(
                        "await {}.waitFor({{ state: 'attached', timeout: {ms} }}).then(() => true, () => false)",
                        pw_element_locator(exists, elements)
                    )
                }
                StepWhen::Variable { variable, equals } => {
                    format!("vars[{}] === {}", js_str(variable), js_str(equals))
                }
            };
            let mut wrapped = Vec::with_capacity(block.len() + 2);
            wrapped.push(format!("if ({cond}) {{"));
            for line in block {
                wrapped.push(format!("  {line}"));
            }
            wrapped.push("}".to_owned());
            block = wrapped;
        }

        for line in block {
            lines.push(format!("  {line}"));
        }
    }
    lines.push("});".to_owned());

    SnippetExport {
        language: "playwright-ts".into(),
        code: lines.join("\n"),
        lossy: true,
        skipped_steps: skipped,
    }
}

/// Exports a noj-test test to a standalone, lossy Selenium Python snippet.
pub fn export_selenium_py(test: &Test, elements: &dyn ElementSource) -> SnippetExport {
    let needs_wait = test.steps.iter().any(|st| {
        st.enabled
            && matches!(
                st.when,
                Some(StepWhen::Visible { .. } | StepWhen::Exists { .. })
            )
    });
    let mut lines = vec![
        "# LOSSY EXPORT from noj-test — review locators, secrets, and skipped steps before running."
            .to_owned(),
        "from selenium import webdriver".to_owned(),
        "from selenium.webdriver.common.by import By".to_owned(),
    ];
    if needs_wait {
        lines.push("from selenium.webdriver.support.ui import WebDriverWait".to_owned());
        lines.push("from selenium.webdriver.support import expected_conditions as EC".to_owned());
        lines.push("from selenium.common.exceptions import TimeoutException".to_owned());
    }
    lines.push(String::new());
    lines.push("driver = webdriver.Chrome()".to_owned());
    lines.push("try:".to_owned());
    let mut skipped = Vec::new();

    for step in test.steps.iter().filter(|st| st.enabled) {
        let val = step.value.as_deref().unwrap_or("");
        let loc = first_locator(step, elements);
        let stmt: Option<String> = match step.action {
            ActionKind::Navigate => Some(format!("driver.get({})", js_str(val))),
            ActionKind::Click => loc.map(|l| format!("{}.click()", py_locator(&l))),
            ActionKind::Type => {
                loc.map(|l| format!("{}.send_keys({})", py_locator(&l), js_str(val)))
            }
            ActionKind::Clear => loc.map(|l| format!("{}.clear()", py_locator(&l))),
            ActionKind::Assert => {
                let check = step.option_str("check").unwrap_or("visible");
                match check {
                    "urlEquals" => Some(format!("assert driver.current_url == {}", js_str(val))),
                    "titleEquals" => Some(format!("assert driver.title == {}", js_str(val))),
                    "textEquals" => {
                        loc.map(|l| format!("assert {}.text == {}", py_locator(&l), js_str(val)))
                    }
                    other => {
                        skipped.push(SkippedStep {
                            step_id: step.id.clone(),
                            action: format!("assert:{other}"),
                            reason: "Assertion check requires manual Selenium translation".into(),
                        });
                        Some(format!(
                            "# TODO: translate assert ({other}) for step {}",
                            step.id
                        ))
                    }
                }
            }
            ActionKind::Screenshot => Some("driver.save_screenshot('screenshot.png')".into()),
            ActionKind::Widget | ActionKind::Script | ActionKind::Pause => {
                skipped.push(SkippedStep {
                    step_id: step.id.clone(),
                    action: step.action.name().to_owned(),
                    reason: format!(
                        "Action '{}' is noj-test-specific and skipped in snippet export",
                        step.action.name()
                    ),
                });
                Some(format!("# SKIPPED ({}): {}", step.id, step.action.name()))
            }
            other => {
                skipped.push(SkippedStep {
                    step_id: step.id.clone(),
                    action: other.name().to_owned(),
                    reason: "Step requires manual translation".into(),
                });
                Some(format!("# TODO ({}): {}", step.id, other.name()))
            }
        };

        let Some(stmt) = stmt else { continue };
        let mut block = if step.optional {
            vec![
                "try:".to_owned(),
                format!("    {stmt}"),
                "except Exception:".to_owned(),
                "    pass".to_owned(),
            ]
        } else {
            vec![stmt]
        };

        if let Some(when) = &step.when {
            block = match when {
                StepWhen::Visible { visible, timeout } => {
                    let secs = format_secs(timeout.unwrap_or(2_000).clamp(1, 60_000));
                    let tup = py_element_tuple(visible, elements);
                    let mut w = vec![
                        "try:".to_owned(),
                        format!(
                            "    WebDriverWait(driver, {secs}).until(EC.visibility_of_element_located({tup}))"
                        ),
                    ];
                    for line in block {
                        w.push(format!("    {line}"));
                    }
                    w.push("except TimeoutException:".to_owned());
                    w.push("    pass".to_owned());
                    w
                }
                StepWhen::Exists { exists, timeout } => {
                    let secs = format_secs(timeout.unwrap_or(2_000).clamp(1, 60_000));
                    let tup = py_element_tuple(exists, elements);
                    let mut w = vec![
                        "try:".to_owned(),
                        format!(
                            "    WebDriverWait(driver, {secs}).until(EC.presence_of_element_located({tup}))"
                        ),
                    ];
                    for line in block {
                        w.push(format!("    {line}"));
                    }
                    w.push("except TimeoutException:".to_owned());
                    w.push("    pass".to_owned());
                    w
                }
                StepWhen::Variable { variable, equals } => {
                    let mut w = vec![format!(
                        "if vars.get({}) == {}:",
                        js_str(variable),
                        js_str(equals)
                    )];
                    for line in block {
                        w.push(format!("    {line}"));
                    }
                    w
                }
            };
        }

        for line in block {
            lines.push(format!("    {line}"));
        }
    }
    lines.push("finally:".to_owned());
    lines.push("    driver.quit()".to_owned());

    SnippetExport {
        language: "selenium-py".into(),
        code: lines.join("\n"),
        lossy: true,
        skipped_steps: skipped,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::TestId;
    use crate::testcase::Target;

    struct NoEl;
    impl ElementSource for NoEl {
        fn locators(&self, _: &str) -> Option<Vec<Locator>> {
            None
        }
    }

    #[test]
    fn exports_lossy_playwright_and_selenium_with_skipped_steps() {
        let mut t = Test::new(
            TestId::parse("01ARZ3NDEKTSV4RRFFQ69G5FAV").unwrap(),
            "Demo".into(),
        );
        let mut extra = serde_json::Map::new();
        extra.insert("value".into(), Value::String("submit-btn".into()));
        t.steps = vec![
            Step {
                id: "s1".into(),
                action: ActionKind::Navigate,
                target: None,
                value: Some("https://demo.local".into()),
                options: None,
                enabled: true,
                optional: false,
                when: None,
                extra: Default::default(),
            },
            Step {
                id: "s2".into(),
                action: ActionKind::Click,
                target: Some(Target {
                    element: None,
                    locators: Some(vec![Locator {
                        kind: "testid".into(),
                        extra,
                    }]),
                    extra: Default::default(),
                }),
                value: None,
                options: None,
                enabled: true,
                optional: false,
                when: None,
                extra: Default::default(),
            },
            Step {
                id: "s3".into(),
                action: ActionKind::Pause,
                target: None,
                value: Some("Solve captcha".into()),
                options: None,
                enabled: true,
                optional: false,
                when: None,
                extra: Default::default(),
            },
        ];
        let pw = export_playwright_ts(&t, &NoEl);
        assert!(pw.lossy);
        assert!(pw.code.contains("LOSSY EXPORT"));
        assert!(pw.code.contains("page.getByTestId(\"submit-btn\").click()"));
        assert_eq!(pw.skipped_steps.len(), 1);
        assert_eq!(pw.skipped_steps[0].step_id, "s3");

        let py = export_selenium_py(&t, &NoEl);
        assert!(py.lossy);
        assert!(py.code.contains("LOSSY EXPORT"));
        assert!(py.code.contains("driver.get(\"https://demo.local\")"));
        assert_eq!(py.skipped_steps.len(), 1);
    }

    #[test]
    fn exports_when_and_optional_blocks_for_playwright_and_selenium() {
        struct OneEl;
        impl ElementSource for OneEl {
            fn locators(&self, k: &str) -> Option<Vec<Locator>> {
                if k == "cookieModal" {
                    Some(vec![Locator::css(".cookie-modal")])
                } else {
                    None
                }
            }
        }
        let mut t = Test::new(
            TestId::parse("01ARZ3NDEKTSV4RRFFQ69G5FAV").unwrap(),
            "Conditional".into(),
        );
        t.steps = vec![
            Step {
                id: "s1".into(),
                action: ActionKind::Click,
                target: Some(Target {
                    element: None,
                    locators: Some(vec![Locator::css(".accept")]),
                    extra: Default::default(),
                }),
                value: None,
                options: None,
                enabled: true,
                optional: true,
                when: Some(StepWhen::Visible {
                    visible: "cookieModal".into(),
                    timeout: Some(500),
                }),
                extra: Default::default(),
            },
            Step {
                id: "s2".into(),
                action: ActionKind::Navigate,
                target: None,
                value: Some("https://vip.local".into()),
                options: None,
                enabled: true,
                optional: false,
                when: Some(StepWhen::Variable {
                    variable: "tier".into(),
                    equals: "VIP".into(),
                }),
                extra: Default::default(),
            },
        ];

        let pw = export_playwright_ts(&t, &OneEl);
        assert!(pw
            .code
            .contains("waitFor({ state: 'visible', timeout: 500 }).then(() => true, () => false)"));
        assert!(pw.code.contains("try {"));
        assert!(pw.code.contains("click({ timeout: 2000 })"));
        assert!(pw.code.contains("vars[\"tier\"] === \"VIP\""));

        let py = export_selenium_py(&t, &OneEl);
        assert!(py.code.contains("WebDriverWait(driver, 0.5).until(EC.visibility_of_element_located((By.CSS_SELECTOR, \".cookie-modal\")))"));
        assert!(py.code.contains("except TimeoutException:"));
        assert!(py.code.contains("if vars.get(\"tier\") == \"VIP\":"));
    }
}
