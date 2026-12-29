#![allow(clippy::unwrap_used, clippy::expect_used)]
use std::collections::BTreeMap;
use std::fs::File;
use std::io::Write;
use std::sync::Arc;

use std::path::PathBuf;

use noj_core::import::{parse_selenium_java, parse_selenium_python, parse_side_json};
use noj_core::{Clock, WorkspaceId};
use noj_store::archive::{
    detect_import_conflicts, export_workspace_side_file, read_katalon_project_folder,
    write_katalon_export_folder,
};
use noj_store::{
    commit_import_report, detect_conflicts, export_workspace_zip, import_workspace_zip,
    preview_workspace_zip, read_element_file, read_environment, Deps, OpenWorkspace, StdFileSystem,
};
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

struct FixedClock;
impl Clock for FixedClock {
    fn now_utc_millis(&self) -> i64 {
        1_700_000_000_000
    }
}

#[test]
fn workspace_zip_excludes_noj_test_dir_and_enforces_conflict_confirmation() {
    let dir1 = tempfile::tempdir().unwrap();
    let deps = Deps {
        fs: Arc::new(StdFileSystem),
        clock: Arc::new(FixedClock),
    };
    let ws1 = OpenWorkspace::create(
        dir1.path(),
        "Export WS",
        WorkspaceId::parse("01ARZ3NDEKTSV4RRFFQ69G5FAV").unwrap(),
        deps.clone(),
    )
    .unwrap();
    std::fs::write(
        ws1.canonical_root().join("tests/demo.yml"),
        "schemaVersion: 1\nname: Demo\n",
    )
    .unwrap();
    std::fs::write(
        ws1.canonical_root().join(".noj-test/secret-marker.txt"),
        "private",
    )
    .unwrap();

    let zip_path = dir1.path().join("export.zip");
    let exp = export_workspace_zip(ws1.workspace_root(), &zip_path).unwrap();
    assert!(exp.file_count >= 2);

    // Import into second workspace with an existing conflicting tests/demo.yml.
    let dir2 = tempfile::tempdir().unwrap();
    let ws2 = OpenWorkspace::create(
        dir2.path(),
        "Import WS",
        WorkspaceId::parse("01ARZ3NDEKTSV4RRFFQ69G5FAW").unwrap(),
        deps,
    )
    .unwrap();
    std::fs::write(ws2.canonical_root().join("tests/demo.yml"), "EXISTING").unwrap();

    let preview = preview_workspace_zip(ws2.workspace_root(), &zip_path).unwrap();
    assert!(!preview.files.iter().any(|f| f.starts_with(".noj-test/")));
    assert!(preview.conflicts.contains(&"tests/demo.yml".to_owned()));

    // Without overwrite approval, tests/demo.yml is skipped and preserved.
    let res1 = import_workspace_zip(
        &StdFileSystem,
        ws2.workspace_root(),
        &zip_path,
        &BTreeMap::new(),
    )
    .unwrap();
    assert!(res1.skipped.contains(&"tests/demo.yml".to_owned()));
    assert_eq!(
        std::fs::read_to_string(ws2.canonical_root().join("tests/demo.yml")).unwrap(),
        "EXISTING"
    );

    // With explicit overwrite approval, tests/demo.yml is updated.
    let mut ov = BTreeMap::new();
    ov.insert("tests/demo.yml".into(), true);
    let res2 = import_workspace_zip(&StdFileSystem, ws2.workspace_root(), &zip_path, &ov).unwrap();
    assert!(res2.written.contains(&"tests/demo.yml".to_owned()));
    assert!(
        std::fs::read_to_string(ws2.canonical_root().join("tests/demo.yml"))
            .unwrap()
            .contains("name: Demo")
    );
}

#[test]
fn preview_workspace_zip_rejects_zip_slip_and_noj_test_entries() {
    let dir = tempfile::tempdir().unwrap();
    let deps = Deps {
        fs: Arc::new(StdFileSystem),
        clock: Arc::new(FixedClock),
    };
    let ws = OpenWorkspace::create(
        dir.path(),
        "Safe WS",
        WorkspaceId::parse("01ARZ3NDEKTSV4RRFFQ69G5FAX").unwrap(),
        deps,
    )
    .unwrap();

    let evil_zip = dir.path().join("evil.zip");
    {
        let f = File::create(&evil_zip).unwrap();
        let mut z = ZipWriter::new(f);
        z.start_file(
            "../escape.yml",
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored),
        )
        .unwrap();
        z.write_all(b"bad").unwrap();
        z.finish().unwrap();
    }
    assert!(preview_workspace_zip(ws.workspace_root(), &evil_zip).is_err());

    let state_zip = dir.path().join("state.zip");
    {
        let f = File::create(&state_zip).unwrap();
        let mut z = ZipWriter::new(f);
        z.start_file(
            ".noj-test/noj-test.db",
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored),
        )
        .unwrap();
        z.write_all(b"db").unwrap();
        z.finish().unwrap();
    }
    assert!(preview_workspace_zip(ws.workspace_root(), &state_zip).is_err());
}

#[test]
fn side_import_commit_checks_conflicts_before_overwriting() {
    let dir = tempfile::tempdir().unwrap();
    let deps = Deps {
        fs: Arc::new(StdFileSystem),
        clock: Arc::new(FixedClock),
    };
    let ws = OpenWorkspace::create(
        dir.path(),
        "Side WS",
        WorkspaceId::parse("01ARZ3NDEKTSV4RRFFQ69G5FAY").unwrap(),
        deps,
    )
    .unwrap();
    let side = r#"{"url":"https://demo.local","tests":[{"name":"Checkout","commands":[{"command":"open","target":"/cart","value":""}]}]}"#;
    let rep = parse_side_json(side).unwrap();
    let rels: Vec<String> = rep.tests.iter().map(|(p, _)| p.clone()).collect();
    assert!(detect_conflicts(ws.workspace_root(), &rels).is_empty());

    let c1 =
        commit_import_report(&StdFileSystem, ws.workspace_root(), &rep, &BTreeMap::new()).unwrap();
    assert_eq!(c1.written_tests, vec!["tests/checkout.yml"]);

    assert_eq!(
        detect_conflicts(ws.workspace_root(), &rels),
        vec!["tests/checkout.yml"]
    );
    let c2 =
        commit_import_report(&StdFileSystem, ws.workspace_root(), &rep, &BTreeMap::new()).unwrap();
    assert_eq!(c2.skipped, vec!["tests/checkout.yml"]);
}

#[test]
fn katalon_sample_project_imports_exports_and_round_trips_side() {
    let fixture_dir =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/katalon-sample");
    let report = read_katalon_project_folder(&StdFileSystem, &fixture_dir).unwrap();

    assert_eq!(report.tests.len(), 1);
    assert_eq!(report.elements.len(), 3);
    assert_eq!(report.suites.len(), 1);
    assert_eq!(report.environments.len(), 1);
    assert!(report.data_files.contains_key("users.csv"));

    // Verify elements resolve to real XPath/CSS locators with zero [data-katalon-object] placeholders.
    let dir = tempfile::tempdir().unwrap();
    let deps = Deps {
        fs: Arc::new(StdFileSystem),
        clock: Arc::new(FixedClock),
    };
    let ws = OpenWorkspace::create(
        dir.path(),
        "Katalon Migration WS",
        WorkspaceId::parse("01ARZ3NDEKTSV4RRFFQ69G5FAZ").unwrap(),
        deps,
    )
    .unwrap();

    assert!(detect_import_conflicts(ws.workspace_root(), &report).is_empty());
    let commit = commit_import_report(
        &StdFileSystem,
        ws.workspace_root(),
        &report,
        &BTreeMap::new(),
    )
    .unwrap();
    assert_eq!(commit.written_tests, vec!["tests/login.yml"]);
    assert_eq!(commit.written_elements.len(), 3);
    assert_eq!(commit.written_suites.len(), 1);
    assert_eq!(
        commit.written_environments,
        vec!["environments/default.yml"]
    );
    assert_eq!(commit.written_data_files, vec!["data/users.csv"]);
    assert!(commit.skipped.is_empty());

    let login_yaml = std::fs::read_to_string(ws.canonical_root().join("tests/login.yml")).unwrap();
    assert!(
        !login_yaml.contains("[data-katalon-object"),
        "imported test must use real element refs, not placeholder CSS: {login_yaml}"
    );
    assert!(
        login_yaml.contains("loginpage.btn-login"),
        "expected resolved element key in login.yml: {login_yaml}"
    );

    let elem_file = read_element_file(&StdFileSystem, ws.workspace_root(), "loginpage").unwrap();
    let btn = elem_file
        .elements
        .get("btn-login")
        .expect("btn-login element must exist in elements/login-page.yml");
    let btn_yaml = noj_store::yaml::to_yaml(btn).unwrap();
    assert!(btn_yaml.contains("//button[@data-testid='login-submit']"));
    assert!(btn_yaml.contains("button[data-testid='login-submit']"));

    // Profile passwords become EnvironmentFile.secrets, never plaintext in variables.
    let env = read_environment(ws.workspace_root(), &StdFileSystem, "default").unwrap();
    assert_eq!(env.base_url.as_deref(), Some("https://app.example.test"));
    assert_eq!(
        env.variables.get("demoEmail").map(String::as_str),
        Some("tester@example.test")
    );
    assert!(!env.variables.contains_key("userPassword"));
    assert!(
        env.secrets.iter().any(|s| s == "userPassword"),
        "expected userPassword in env.secrets, got {:?}",
        env.secrets
    );

    // Re-importing without overwrite flags detects and skips all 5 artifact types.
    let conflicts = detect_import_conflicts(ws.workspace_root(), &report);
    assert!(conflicts.contains(&"tests/login.yml".to_owned()));
    assert!(conflicts.contains(&"elements/loginpage.yml".to_owned()));
    assert!(conflicts.iter().any(|c| c.starts_with("suites/")));
    assert!(conflicts.contains(&"environments/default.yml".to_owned()));
    assert!(conflicts.contains(&"data/users.csv".to_owned()));

    let skipped_commit = commit_import_report(
        &StdFileSystem,
        ws.workspace_root(),
        &report,
        &BTreeMap::new(),
    )
    .unwrap();
    assert!(skipped_commit.written_tests.is_empty());
    assert!(skipped_commit.written_elements.is_empty());
    assert!(skipped_commit.written_suites.is_empty());
    assert!(skipped_commit.written_environments.is_empty());
    assert!(skipped_commit.written_data_files.is_empty());
    assert_eq!(skipped_commit.skipped.len(), conflicts.len());

    // Step 2: Export back to a Katalon project folder and re-import.
    let export_dir = tempfile::tempdir().unwrap();
    let kat_exp =
        write_katalon_export_folder(&StdFileSystem, ws.workspace_root(), export_dir.path())
            .unwrap();
    assert!(kat_exp.file_count >= 6);
    assert!(
        export_dir.path().join("Katalon Migration WS.prj").is_file()
            || std::fs::read_dir(export_dir.path())
                .unwrap()
                .filter_map(Result::ok)
                .any(|e| e.file_name().to_string_lossy().ends_with(".prj"))
    );
    let round_trip = read_katalon_project_folder(&StdFileSystem, export_dir.path()).unwrap();
    assert_eq!(round_trip.tests.len(), 1);
    assert_eq!(round_trip.elements.len(), 3);

    // Step 3: Export workspace to Selenium IDE .side v2.0 JSON and re-parse.
    let side_file = export_dir.path().join("workspace.side");
    let side_exp =
        export_workspace_side_file(&StdFileSystem, ws.workspace_root(), &side_file).unwrap();
    assert_eq!(side_exp.test_count, 1);
    assert_eq!(side_exp.suite_count, 1);
    let side_json = std::fs::read_to_string(&side_file).unwrap();
    let side_val: serde_json::Value = serde_json::from_str(&side_json).unwrap();
    assert_eq!(side_val["version"], "2.0");
    let side_rep = parse_side_json(&side_json).unwrap();
    assert_eq!(side_rep.tests.len(), 1);
    assert_eq!(side_rep.suites.len(), 1);
}

#[test]
fn selenium_python_and_java_import_reports_unmapped_file_lines() {
    let py_src = r#"from selenium import webdriver
from selenium.webdriver.common.by import By

driver.get("https://app.example.test/login")
driver.find_element(By.CSS_SELECTOR, "input[name='email']").send_keys("a@b.test")
custom_helper_call(driver)
driver.find_element(By.ID, "submit").click()
"#;
    let py_rep = parse_selenium_python("login_py", py_src);
    assert_eq!(py_rep.tests.len(), 1);
    assert!(
        py_rep
            .unmapped
            .iter()
            .any(|u| u.index == 6 && u.target == "login_py:6"),
        "expected 1-based file:line in unmapped, got {:?}",
        py_rep.unmapped
    );

    let java_src = r#"import org.openqa.selenium.By;
driver.get("https://app.example.test/login");
driver.findElement(By.id("submit")).click();
someCustomJavaHelper();
"#;
    let java_rep = parse_selenium_java("LoginJava", java_src);
    assert_eq!(java_rep.tests.len(), 1);
    assert!(
        java_rep
            .unmapped
            .iter()
            .any(|u| u.index == 4 && u.target == "LoginJava:4"),
        "expected 1-based file:line in unmapped, got {:?}",
        java_rep.unmapped
    );
}
