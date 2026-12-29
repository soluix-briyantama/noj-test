//! Workspace zip export/import and per-file conflict confirmation (E11-S04, E11-S05).
use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;

use noj_core::import::{
    export_katalon_project, export_side_json, parse_katalon_project_files, ImportReport,
    SkippedStep,
};
use noj_core::{ElementFile, FileSystem, Test};
use serde::Serialize;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::atomic::atomic_write;
use crate::elements::{read_element_file, save_element, FsElementSource, ELEMENTS_DIR};
use crate::environments::{list_environments, save_environment};
use crate::error::StoreError;
use crate::ids::new_test_id;
use crate::manifest::{read_manifest, ManifestLoad, MANIFEST_FILE};
use crate::path::WorkspaceRoot;
use crate::suites::{list_suites, save_suite};
use crate::test_files::{list_tests, read_test, test_rel, TestLoad};
use crate::yaml::to_yaml;

const EXPORT_DIRS: [&str; 6] = [
    "tests",
    "elements",
    "suites",
    "environments",
    "data",
    "baselines",
];
const MAX_ZIP_FILES: usize = 5_000;
const MAX_ZIP_UNCOMPRESSED_BYTES: u64 = 100 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ZipExportSummary {
    pub out_path: String,
    pub file_count: usize,
    pub total_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ZipPreview {
    pub files: Vec<String>,
    pub conflicts: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ZipImportSummary {
    pub written: Vec<String>,
    pub skipped: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportCommitSummary {
    pub written_tests: Vec<String>,
    pub written_elements: Vec<String>,
    pub written_suites: Vec<String>,
    pub written_environments: Vec<String>,
    pub written_data_files: Vec<String>,
    pub skipped: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MigrationExportSummary {
    pub out_dir: String,
    pub file_count: usize,
    pub skipped_steps: Vec<SkippedStep>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SideExportSummary {
    pub out_path: String,
    pub test_count: usize,
    pub suite_count: usize,
    pub skipped_steps: Vec<SkippedStep>,
    pub warnings: Vec<String>,
}

fn validate_archive_rel(raw: &str) -> Result<String, StoreError> {
    let norm = raw.replace('\\', "/");
    if norm.is_empty()
        || norm.starts_with('/')
        || norm.contains(':')
        || norm.split('/').any(|seg| seg == ".." || seg == ".")
    {
        return Err(StoreError::InvalidPath {
            path: raw.to_owned(),
            reason: "archive entry escapes workspace root",
        });
    }
    if norm == ".noj-test" || norm.starts_with(".noj-test/") {
        return Err(StoreError::InvalidPath {
            path: raw.to_owned(),
            reason: "archive must not contain .noj-test/ state",
        });
    }
    Ok(norm)
}

fn collect_files(root: &Path, dir_rel: &str, out: &mut Vec<String>) -> Result<(), StoreError> {
    let abs = root.join(dir_rel);
    if !abs.is_dir() {
        return Ok(());
    }
    let mut entries: Vec<_> = std::fs::read_dir(&abs)
        .map_err(|e| StoreError::io(abs.clone(), e))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| StoreError::io(abs.clone(), e))?;
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let rel = format!("{dir_rel}/{name}");
        let ft = entry
            .file_type()
            .map_err(|e| StoreError::io(entry.path(), e))?;
        if ft.is_dir() {
            collect_files(root, &rel, out)?;
        } else if ft.is_file() {
            out.push(rel);
        }
    }
    Ok(())
}

/// Exports workspace definitions (`noj-test.workspace.yml` + `tests/`, `elements/`, `suites/`,
/// `environments/`, `data/`, `baselines/`) into a `.zip` archive. Never includes `.noj-test/`
/// or secret values.
pub fn export_workspace_zip(
    root: &WorkspaceRoot,
    out_zip: &Path,
) -> Result<ZipExportSummary, StoreError> {
    let mut rel_files = Vec::new();
    if root.canonical().join(MANIFEST_FILE).is_file() {
        rel_files.push(MANIFEST_FILE.to_owned());
    }
    for dir in EXPORT_DIRS {
        collect_files(root.canonical(), dir, &mut rel_files)?;
    }

    if let Some(parent) = out_zip.parent() {
        std::fs::create_dir_all(parent).map_err(|e| StoreError::io(parent.to_path_buf(), e))?;
    }
    let file = File::create(out_zip).map_err(|e| StoreError::io(out_zip.to_path_buf(), e))?;
    let mut zip = ZipWriter::new(file);
    let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);

    let mut total_bytes = 0u64;
    for rel in &rel_files {
        let wp = root.resolve(rel)?;
        let bytes =
            std::fs::read(wp.abs()).map_err(|e| StoreError::io(wp.abs().to_path_buf(), e))?;
        total_bytes += bytes.len() as u64;
        zip.start_file(rel, opts)
            .map_err(|e| StoreError::InvalidArgument(format!("zip write error: {e}")))?;
        zip.write_all(&bytes)
            .map_err(|e| StoreError::io(out_zip.to_path_buf(), e))?;
    }
    zip.finish()
        .map_err(|e| StoreError::InvalidArgument(format!("zip finish error: {e}")))?;

    Ok(ZipExportSummary {
        out_path: out_zip.to_string_lossy().into_owned(),
        file_count: rel_files.len(),
        total_bytes,
    })
}

/// Returns every relative path in `rel_paths` that already exists on disk under `root`.
pub fn detect_conflicts(root: &WorkspaceRoot, rel_paths: &[String]) -> Vec<String> {
    rel_paths
        .iter()
        .filter(|rel| root.resolve(rel).is_ok_and(|wp| wp.abs().exists()))
        .cloned()
        .collect()
}

/// Validates a workspace `.zip` archive (rejecting zip-slip, `.noj-test/`, >100 MiB, >5,000 files)
/// and returns its file list plus any conflicting paths already on disk.
pub fn preview_workspace_zip(
    root: &WorkspaceRoot,
    zip_path: &Path,
) -> Result<ZipPreview, StoreError> {
    let file = File::open(zip_path).map_err(|e| StoreError::io(zip_path.to_path_buf(), e))?;
    let mut archive = ZipArchive::new(file)
        .map_err(|e| StoreError::InvalidArgument(format!("invalid zip archive: {e}")))?;

    if archive.len() > MAX_ZIP_FILES {
        return Err(StoreError::InvalidArgument(format!(
            "zip archive contains {} entries (max {MAX_ZIP_FILES})",
            archive.len()
        )));
    }

    let mut files = Vec::new();
    let mut total_uncompressed = 0u64;
    for i in 0..archive.len() {
        let entry = archive
            .by_index(i)
            .map_err(|e| StoreError::InvalidArgument(format!("corrupt zip entry: {e}")))?;
        if entry.is_dir() {
            continue;
        }
        let entry_name = entry
            .name()
            .map_err(|e| StoreError::InvalidArgument(format!("invalid zip entry name: {e}")))?;
        let rel = validate_archive_rel(&entry_name)?;
        total_uncompressed = total_uncompressed.saturating_add(entry.size());
        if total_uncompressed > MAX_ZIP_UNCOMPRESSED_BYTES {
            return Err(StoreError::InvalidArgument(
                "zip uncompressed size exceeds 100 MiB limit".into(),
            ));
        }
        files.push(rel);
    }
    let conflicts = detect_conflicts(root, &files);
    Ok(ZipPreview { files, conflicts })
}

/// Imports a validated workspace `.zip` archive, writing non-conflicting files and only those
/// conflicting files explicitly approved in `overwrite`.
pub fn import_workspace_zip(
    fs: &dyn FileSystem,
    root: &WorkspaceRoot,
    zip_path: &Path,
    overwrite: &BTreeMap<String, bool>,
) -> Result<ZipImportSummary, StoreError> {
    let _preview = preview_workspace_zip(root, zip_path)?;
    let file = File::open(zip_path).map_err(|e| StoreError::io(zip_path.to_path_buf(), e))?;
    let mut archive = ZipArchive::new(file)
        .map_err(|e| StoreError::InvalidArgument(format!("invalid zip archive: {e}")))?;

    let mut written = Vec::new();
    let mut skipped = Vec::new();
    let mut total_read = 0u64;

    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| StoreError::InvalidArgument(format!("corrupt zip entry: {e}")))?;
        if entry.is_dir() {
            continue;
        }
        let entry_name = entry
            .name()
            .map_err(|e| StoreError::InvalidArgument(format!("invalid zip entry name: {e}")))?;
        let rel = validate_archive_rel(&entry_name)?;
        let wp = root.resolve(&rel)?;
        if wp.abs().exists() && overwrite.get(&rel).copied() != Some(true) {
            skipped.push(rel);
            continue;
        }
        let mut buf = Vec::new();
        entry
            .read_to_end(&mut buf)
            .map_err(|e| StoreError::io(zip_path.to_path_buf(), e))?;
        total_read = total_read.saturating_add(buf.len() as u64);
        if total_read > MAX_ZIP_UNCOMPRESSED_BYTES {
            return Err(StoreError::InvalidArgument(
                "zip uncompressed bytes exceed 100 MiB limit".into(),
            ));
        }
        atomic_write(fs, wp.abs(), &buf)?;
        written.push(rel);
    }

    Ok(ZipImportSummary { written, skipped })
}

fn element_file_rel_for_key(key: &str) -> String {
    let file_stem = key.split_once('.').map(|(f, _)| f).unwrap_or(key);
    format!("{ELEMENTS_DIR}/{file_stem}.yml")
}

fn data_file_rel(raw_name: &str) -> Result<String, StoreError> {
    let norm = raw_name.replace('\\', "/");
    let candidate = if norm.starts_with("data/") {
        norm
    } else {
        format!("data/{norm}")
    };
    validate_archive_rel(&candidate)
}

/// Collects every target workspace-relative path an `ImportReport` would write:
/// `tests/<slug>.yml`, `elements/<file>.yml`, `suites/<name>.yml`,
/// `environments/<name>.yml`, and `data/<file>`.
pub fn collect_import_paths(report: &ImportReport) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    let mut push_unique = |rel: String| {
        if seen.insert(rel.clone()) {
            out.push(rel);
        }
    };

    for (rel, _) in &report.tests {
        push_unique(rel.clone());
    }
    for key in report.elements.keys() {
        push_unique(element_file_rel_for_key(key));
    }
    for (name, suite) in &report.suites {
        let suite_name = if suite.name.is_empty() {
            name.as_str()
        } else {
            suite.name.as_str()
        };
        push_unique(format!("suites/{suite_name}.yml"));
    }
    for (name, env) in &report.environments {
        let env_name = if env.name.is_empty() {
            name.as_str()
        } else {
            env.name.as_str()
        };
        push_unique(format!("environments/{env_name}.yml"));
    }
    for raw_name in report.data_files.keys() {
        if let Ok(rel) = data_file_rel(raw_name) {
            push_unique(rel);
        }
    }
    out
}

/// Returns every target workspace path in `report` that already exists on disk under `root`.
pub fn detect_import_conflicts(root: &WorkspaceRoot, report: &ImportReport) -> Vec<String> {
    let rels = collect_import_paths(report);
    detect_conflicts(root, &rels)
}

/// Commits an `ImportReport` (`.side`, Katalon, or Selenium code) to disk, respecting
/// per-file overwrite approval across tests, elements, suites, environments, and data files.
pub fn commit_import_report(
    fs: &dyn FileSystem,
    root: &WorkspaceRoot,
    report: &ImportReport,
    overwrite: &BTreeMap<String, bool>,
) -> Result<ImportCommitSummary, StoreError> {
    let mut written_tests = Vec::new();
    let mut written_elements = Vec::new();
    let mut written_suites = Vec::new();
    let mut written_environments = Vec::new();
    let mut written_data_files = Vec::new();
    let mut skipped = Vec::new();

    for (rel, test) in &report.tests {
        let wp = root.resolve(rel)?;
        if wp.abs().exists() && overwrite.get(rel).copied() != Some(true) {
            skipped.push(rel.clone());
            continue;
        }
        let mut fresh = test.clone();
        fresh.id = new_test_id()?;
        let yaml = to_yaml(&fresh).map_err(|e| StoreError::InvalidArgument(e.to_string()))?;
        atomic_write(fs, wp.abs(), yaml.as_bytes())?;
        written_tests.push(rel.clone());
    }

    // Snapshot existing element files before saving so multiple elements targeting the same
    // new `elements/<file>.yml` are all written without treating the second entry as a conflict.
    let existing_elem_files: BTreeSet<String> = report
        .elements
        .keys()
        .map(|k| element_file_rel_for_key(k))
        .filter(|rel| root.resolve(rel).is_ok_and(|wp| wp.abs().exists()))
        .collect();
    let mut skipped_elem_files = BTreeSet::new();

    for (key, entry) in &report.elements {
        let rel = element_file_rel_for_key(key);
        if existing_elem_files.contains(&rel) && overwrite.get(&rel).copied() != Some(true) {
            if skipped_elem_files.insert(rel.clone()) {
                skipped.push(rel);
            }
            continue;
        }
        save_element(fs, root, key, entry.clone())?;
        written_elements.push(key.clone());
    }

    for (name, suite) in &report.suites {
        let suite_name = if suite.name.is_empty() {
            name.as_str()
        } else {
            suite.name.as_str()
        };
        let rel = format!("suites/{suite_name}.yml");
        let wp = root.resolve(&rel)?;
        if wp.abs().exists() && overwrite.get(&rel).copied() != Some(true) {
            skipped.push(rel);
            continue;
        }
        let mut to_save = suite.clone();
        if to_save.name.is_empty() {
            to_save.name = suite_name.to_owned();
        }
        save_suite(root, fs, &to_save)?;
        written_suites.push(rel);
    }

    for (name, env) in &report.environments {
        let env_name = if env.name.is_empty() {
            name.as_str()
        } else {
            env.name.as_str()
        };
        let rel = format!("environments/{env_name}.yml");
        let wp = root.resolve(&rel)?;
        if wp.abs().exists() && overwrite.get(&rel).copied() != Some(true) {
            skipped.push(rel);
            continue;
        }
        let mut to_save = env.clone();
        if to_save.name.is_empty() {
            to_save.name = env_name.to_owned();
        }
        save_environment(root, fs, &to_save)?;
        written_environments.push(rel);
    }

    for (raw_name, bytes) in &report.data_files {
        let rel = data_file_rel(raw_name)?;
        let wp = root.resolve(&rel)?;
        if wp.abs().exists() && overwrite.get(&rel).copied() != Some(true) {
            skipped.push(rel);
            continue;
        }
        atomic_write(fs, wp.abs(), bytes)?;
        written_data_files.push(rel);
    }

    Ok(ImportCommitSummary {
        written_tests,
        written_elements,
        written_suites,
        written_environments,
        written_data_files,
        skipped,
    })
}

fn is_katalon_import_file(rel: &str) -> bool {
    if rel.starts_with("Data Files/") {
        return true;
    }
    let lower = rel.to_ascii_lowercase();
    lower.ends_with(".rs")
        || lower.ends_with(".glbl")
        || lower.ends_with(".tc")
        || lower.ends_with(".groovy")
        || lower.ends_with(".ts")
}

fn walk_katalon_dir(
    fs: &dyn FileSystem,
    base: &Path,
    prefix: &str,
    out: &mut BTreeMap<String, Vec<u8>>,
    total_bytes: &mut u64,
) -> Result<(), StoreError> {
    let cur = if prefix.is_empty() {
        base.to_path_buf()
    } else {
        base.join(prefix)
    };
    let mut entries = fs
        .read_dir(&cur)
        .map_err(|e| StoreError::io(cur.clone(), e))?;
    entries.sort_by(|a, b| a.name.cmp(&b.name));

    for entry in entries {
        if entry.name.starts_with('.') {
            continue;
        }
        let rel = if prefix.is_empty() {
            entry.name.clone()
        } else {
            format!("{prefix}/{}", entry.name)
        };
        if entry.is_dir {
            if matches!(
                entry.name.as_str(),
                "bin" | "Libs" | "Reports" | "node_modules" | "target"
            ) {
                continue;
            }
            walk_katalon_dir(fs, base, &rel, out, total_bytes)?;
        } else if is_katalon_import_file(&rel) {
            if out.len() >= MAX_ZIP_FILES {
                return Err(StoreError::InvalidArgument(format!(
                    "Katalon project exceeds {MAX_ZIP_FILES} importable files"
                )));
            }
            let abs = base.join(&rel);
            let bytes = fs.read(&abs).map_err(|e| StoreError::io(abs, e))?;
            *total_bytes = total_bytes.saturating_add(bytes.len() as u64);
            if *total_bytes > MAX_ZIP_UNCOMPRESSED_BYTES {
                return Err(StoreError::InvalidArgument(
                    "Katalon project exceeds 100 MiB import limit".into(),
                ));
            }
            out.insert(rel, bytes);
        }
    }
    Ok(())
}

/// Walks a Katalon Studio project folder (`.rs`, `.glbl`, `.tc`, `.groovy`, `.ts`, `Data Files/*`)
/// using forward-slash relative paths and parses it into an `ImportReport`.
pub fn read_katalon_project_folder(
    fs: &dyn FileSystem,
    dir: &Path,
) -> Result<ImportReport, StoreError> {
    if !fs.is_dir(dir) {
        return Err(StoreError::InvalidArgument(format!(
            "Katalon project path '{}' is not a directory",
            dir.display()
        )));
    }
    let mut files = BTreeMap::new();
    let mut total_bytes = 0u64;
    walk_katalon_dir(fs, dir, "", &mut files, &mut total_bytes)?;
    parse_katalon_project_files(&files).map_err(|e| StoreError::InvalidArgument(e.to_string()))
}

fn load_workspace_project_name(fs: &dyn FileSystem, root: &WorkspaceRoot) -> String {
    match read_manifest(fs, root) {
        Ok((ManifestLoad::Current(ws), _)) if !ws.name.trim().is_empty() => ws.name,
        _ => "noj-test-workspace".to_owned(),
    }
}

type LoadedExportTests = (Vec<(String, Test)>, Vec<String>);

fn load_workspace_tests_for_export(
    fs: &dyn FileSystem,
    root: &WorkspaceRoot,
) -> Result<LoadedExportTests, StoreError> {
    let summaries = list_tests(fs, root)?;
    let mut tests = Vec::with_capacity(summaries.len());
    let mut warnings = Vec::new();
    for s in summaries {
        let rel = test_rel(&s.path)?;
        let (loaded, _, _) = read_test(fs, root, &s.path)?;
        match loaded {
            TestLoad::Current(test) => tests.push((rel, *test)),
            TestLoad::Newer { .. } => warnings.push(format!(
                "Skipped newer-schema read-only test '{rel}' during export."
            )),
        }
    }
    Ok((tests, warnings))
}

fn load_workspace_element_files(
    fs: &dyn FileSystem,
    root: &WorkspaceRoot,
) -> Result<BTreeMap<String, ElementFile>, StoreError> {
    let dir_abs = root.resolve(ELEMENTS_DIR)?.abs().to_path_buf();
    if !fs.is_dir(&dir_abs) {
        return Ok(BTreeMap::new());
    }
    let mut stems: Vec<String> = fs
        .read_dir(&dir_abs)
        .map_err(|e| StoreError::io(&dir_abs, e))?
        .into_iter()
        .filter(|e| !e.is_dir)
        .filter_map(|e| e.name.strip_suffix(".yml").map(str::to_owned))
        .collect();
    stems.sort();
    let mut out = BTreeMap::new();
    for stem in stems {
        let ef = read_element_file(fs, root, &stem)?;
        if !ef.elements.is_empty() {
            out.insert(stem, ef);
        }
    }
    Ok(out)
}

/// Exports workspace tests, elements, suites, and environments into a Katalon Studio project folder
/// under `dest_dir` (never writing secret values).
pub fn write_katalon_export_folder(
    fs: &dyn FileSystem,
    root: &WorkspaceRoot,
    dest_dir: &Path,
) -> Result<MigrationExportSummary, StoreError> {
    let project_name = load_workspace_project_name(fs, root);
    let (tests, mut extra_warnings) = load_workspace_tests_for_export(fs, root)?;
    let elements = load_workspace_element_files(fs, root)?;
    let suites: Vec<_> = list_suites(root, fs)?
        .into_iter()
        .map(|s| (s.name.clone(), s))
        .collect();
    let envs: Vec<_> = list_environments(root, fs)?
        .into_iter()
        .map(|e| (e.name.clone(), e))
        .collect();

    let mut report = export_katalon_project(&project_name, &tests, &elements, &suites, &envs);
    extra_warnings.append(&mut report.warnings);

    fs.create_dir_all(dest_dir)
        .map_err(|e| StoreError::io(dest_dir.to_path_buf(), e))?;
    for vfile in &report.files {
        let rel = validate_archive_rel(&vfile.rel_path)?;
        let out_abs = dest_dir.join(&rel);
        atomic_write(fs, &out_abs, &vfile.contents)?;
    }

    Ok(MigrationExportSummary {
        out_dir: dest_dir.to_string_lossy().into_owned(),
        file_count: report.files.len(),
        skipped_steps: report.skipped_steps,
        warnings: extra_warnings,
    })
}

/// Exports workspace tests, suites, and elements to a Selenium IDE `.side` v2.0 JSON file.
pub fn export_workspace_side_file(
    fs: &dyn FileSystem,
    root: &WorkspaceRoot,
    dest_file: &Path,
) -> Result<SideExportSummary, StoreError> {
    let project_name = load_workspace_project_name(fs, root);
    let (tests, mut extra_warnings) = load_workspace_tests_for_export(fs, root)?;
    let suites: Vec<_> = list_suites(root, fs)?
        .into_iter()
        .map(|s| (s.name.clone(), s))
        .collect();
    let envs = list_environments(root, fs)?;
    let base_url = envs
        .iter()
        .find_map(|e| e.base_url.as_deref().filter(|u| !u.trim().is_empty()))
        .unwrap_or("http://localhost");
    let elements = FsElementSource::load(fs, root)?;

    let (json, skipped_steps, mut warnings) =
        export_side_json(&project_name, base_url, &tests, &suites, &elements)
            .map_err(|e| StoreError::InvalidArgument(e.to_string()))?;
    extra_warnings.append(&mut warnings);

    atomic_write(fs, dest_file, json.as_bytes())?;

    Ok(SideExportSummary {
        out_path: dest_file.to_string_lossy().into_owned(),
        test_count: tests.len(),
        suite_count: suites.len(),
        skipped_steps,
        warnings: extra_warnings,
    })
}
