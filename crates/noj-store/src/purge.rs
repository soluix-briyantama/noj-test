//! Delete all local application and workspace state data (#689).

use std::fs;
use std::io;
use std::path::Path;

use crate::api_db::WORKSPACE_DB_FILE;
use crate::atomic::TEMP_SUFFIX;
use crate::secrets_vault::VAULT_FILE_NAME;
use crate::StoreError;

const WORKSPACE_LOCK_FILE: &str = "workspace.lock";

const KNOWN_APP_SETTINGS_FILES: &[&str] = &[
    "app-settings.json",
    "recent-workspaces.json",
    "workspace-trust.json",
];

/// Summary of files, directories, and bytes removed by `purge_all_local_data`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PurgeSummary {
    pub files_removed: usize,
    pub dirs_removed: usize,
    pub bytes_freed: u64,
}

/// Removes SQLite DB/WAL/SHM, spool directories, encrypted vault files, logs, and settings files
/// under `app_data_dir` and (when provided) `workspace_state_dir`.
pub fn purge_all_local_data(
    app_data_dir: &Path,
    workspace_state_dir: Option<&Path>,
) -> Result<PurgeSummary, StoreError> {
    let mut summary = PurgeSummary::default();

    if app_data_dir.is_dir() {
        purge_directory_artifacts(app_data_dir, &mut summary)?;
        for name in KNOWN_APP_SETTINGS_FILES {
            remove_file_if_exists(&app_data_dir.join(name), &mut summary)?;
        }
    }

    if let Some(ws_dir) = workspace_state_dir {
        if ws_dir.is_dir() {
            purge_directory_artifacts(ws_dir, &mut summary)?;
            remove_file_if_exists(&ws_dir.join(WORKSPACE_LOCK_FILE), &mut summary)?;
        }
    }

    Ok(summary)
}

fn purge_directory_artifacts(dir: &Path, summary: &mut PurgeSummary) -> Result<(), StoreError> {
    // SQLite DB + WAL/SHM sidecars
    for suffix in ["", "-wal", "-shm"] {
        let name = format!("{WORKSPACE_DB_FILE}{suffix}");
        remove_file_if_exists(&dir.join(name), summary)?;
    }

    // Encrypted vault file
    remove_file_if_exists(&dir.join(VAULT_FILE_NAME), summary)?;

    // Spool and logs directories
    for subdir in ["spool", "logs"] {
        remove_dir_recursive_if_exists(&dir.join(subdir), summary)?;
    }

    // Stray log, settings JSON, encrypted vault, and stale temp files in the directory root
    for entry in fs::read_dir(dir).map_err(|e| StoreError::io(dir, e))? {
        let entry = entry.map_err(|e| StoreError::io(dir, e))?;
        let path = entry.path();
        let meta = match entry.metadata() {
            Ok(m) => m,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(StoreError::io(&path, e)),
        };
        if !meta.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.ends_with(".log")
            || name.ends_with(".enc.json")
            || name.ends_with(".settings.json")
            || name.ends_with(TEMP_SUFFIX)
        {
            remove_file_if_exists(&path, summary)?;
        }
    }
    Ok(())
}

fn remove_file_if_exists(path: &Path, summary: &mut PurgeSummary) -> Result<(), StoreError> {
    let meta = match fs::metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(StoreError::io(path, e)),
    };
    if !meta.is_file() {
        return Ok(());
    }
    let len = meta.len();
    match fs::remove_file(path) {
        Ok(()) => {
            summary.files_removed += 1;
            summary.bytes_freed = summary.bytes_freed.saturating_add(len);
            Ok(())
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(StoreError::io(path, e)),
    }
}

fn remove_dir_recursive_if_exists(
    dir: &Path,
    summary: &mut PurgeSummary,
) -> Result<(), StoreError> {
    if !dir.is_dir() {
        return Ok(());
    }
    for entry in fs::read_dir(dir).map_err(|e| StoreError::io(dir, e))? {
        let entry = entry.map_err(|e| StoreError::io(dir, e))?;
        let path = entry.path();
        let ft = entry.file_type().map_err(|e| StoreError::io(&path, e))?;
        if ft.is_dir() {
            remove_dir_recursive_if_exists(&path, summary)?;
        } else if ft.is_file() {
            remove_file_if_exists(&path, summary)?;
        }
    }
    fs::remove_dir(dir).map_err(|e| StoreError::io(dir, e))?;
    summary.dirs_removed += 1;
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn purges_all_local_data_and_reports_counts() {
        let app_dir = tempfile::tempdir().unwrap();
        let ws_state = tempfile::tempdir().unwrap();

        fs::create_dir_all(app_dir.path().join("spool")).unwrap();
        fs::create_dir_all(app_dir.path().join("logs")).unwrap();
        fs::write(app_dir.path().join("noj-test.db"), b"dbdata").unwrap();
        fs::write(app_dir.path().join("noj-test.db-wal"), b"wal").unwrap();
        fs::write(app_dir.path().join("noj-test.db-shm"), b"shm").unwrap();
        fs::write(app_dir.path().join(VAULT_FILE_NAME), b"vault").unwrap();
        fs::write(app_dir.path().join("app-settings.json"), b"{}").unwrap();
        fs::write(app_dir.path().join("recent-workspaces.json"), b"[]").unwrap();
        fs::write(app_dir.path().join("spool/resp.bin"), b"1234567890").unwrap();
        fs::write(app_dir.path().join("logs/app.log"), b"logline").unwrap();

        fs::create_dir_all(ws_state.path().join("spool")).unwrap();
        fs::write(ws_state.path().join("noj-test.db"), b"wsdb").unwrap();
        fs::write(ws_state.path().join("spool/ws.bin"), b"wsbin").unwrap();
        fs::write(ws_state.path().join(WORKSPACE_LOCK_FILE), b"lock").unwrap();

        let summary = purge_all_local_data(app_dir.path(), Some(ws_state.path())).unwrap();
        assert_eq!(summary.files_removed, 11);
        assert_eq!(summary.dirs_removed, 3);
        assert_eq!(
            summary.bytes_freed,
            6 + 3 + 3 + 5 + 2 + 2 + 10 + 7 + 4 + 5 + 4
        );

        assert!(!app_dir.path().join("noj-test.db").exists());
        assert!(!app_dir.path().join("spool").exists());
        assert!(!app_dir.path().join("logs").exists());
        assert!(!app_dir.path().join(VAULT_FILE_NAME).exists());
        assert!(!app_dir.path().join("app-settings.json").exists());
        assert!(!ws_state.path().join("noj-test.db").exists());
        assert!(!ws_state.path().join("spool").exists());
    }

    #[test]
    fn missing_directories_succeed_with_zero_counts() {
        let dir = tempfile::tempdir().unwrap();
        let summary = purge_all_local_data(&dir.path().join("nonexistent"), None).unwrap();
        assert_eq!(summary, PurgeSummary::default());
    }
}
