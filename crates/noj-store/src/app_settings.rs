//! Application-wide settings, stored as JSON in the app data dir.
//! Only the desktop shell uses this type; the CLI never reads or writes it.
use std::path::{Path, PathBuf};
use std::sync::Arc;

use noj_core::{ActiveModules, FileSystem};
use serde::{Deserialize, Serialize};

use crate::atomic::atomic_write;
use crate::error::StoreError;

const FILE_NAME: &str = "app-settings.json";
const SCHEMA: u32 = 1;
pub const MODULES_MANIFEST_FILE: &str = "modules.json";

/// Resolves installed modules from `<exe_dir>/modules.json`.
/// Missing, unreadable, corrupt, or invalid (`{ web: false, api: false }`) files
/// default to `ActiveModules::default()` (`{ web: true, api: true }`, AR30.4).
pub fn resolve_installed_modules(fs: &dyn FileSystem, exe_dir: Option<&Path>) -> ActiveModules {
    let Some(dir) = exe_dir else {
        return ActiveModules::default();
    };
    let path = dir.join(MODULES_MANIFEST_FILE);
    let Ok(bytes) = fs.read(&path) else {
        return ActiveModules::default();
    };
    match serde_json::from_slice::<ActiveModules>(&bytes) {
        Ok(m) if m.is_valid() => m,
        _ => ActiveModules::default(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    /// SEC-89: update checks are opt-in.
    pub update_check: bool,
    /// User override of installed modules (Option A modular install, E18-S02).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modules_override: Option<ActiveModules>,
    /// Maximum signature variant probe attempts (`1..=10_000`, default `1200`, `#904`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature_probe_attempt_limit: Option<u32>,
}

impl AppSettings {
    pub const DEFAULT_PROBE_ATTEMPT_LIMIT: u32 = 1200;
    pub const MIN_PROBE_ATTEMPT_LIMIT: u32 = 1;
    pub const MAX_PROBE_ATTEMPT_LIMIT: u32 = 10_000;

    pub fn effective_probe_attempt_limit(&self) -> u32 {
        self.signature_probe_attempt_limit
            .unwrap_or(Self::DEFAULT_PROBE_ATTEMPT_LIMIT)
            .clamp(Self::MIN_PROBE_ATTEMPT_LIMIT, Self::MAX_PROBE_ATTEMPT_LIMIT)
    }

    pub fn effective_modules(&self, installed: ActiveModules) -> ActiveModules {
        self.modules_override
            .filter(|m| m.is_valid())
            .unwrap_or(installed)
    }

    pub fn set_modules_override(
        &mut self,
        override_modules: Option<ActiveModules>,
    ) -> Result<(), StoreError> {
        if let Some(m) = override_modules {
            if !m.is_valid() {
                return Err(StoreError::InvalidArgument(
                    "at least one module (web or api) must remain enabled".into(),
                ));
            }
        }
        self.modules_override = override_modules;
        Ok(())
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SettingsFile {
    schema_version: u32,
    settings: AppSettings,
}

pub struct AppSettingsStore {
    fs: Arc<dyn FileSystem>,
    file: PathBuf,
}

impl AppSettingsStore {
    pub fn new(fs: Arc<dyn FileSystem>, dir: &Path) -> Self {
        Self {
            fs,
            file: dir.join(FILE_NAME),
        }
    }

    /// Missing, unparsable or other-version file reads as default.
    fn load(&self) -> Result<AppSettings, StoreError> {
        let bytes = match self.fs.read(&self.file) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(AppSettings::default()),
            Err(e) => return Err(StoreError::io(&self.file, e)),
        };
        Ok(match serde_json::from_slice::<SettingsFile>(&bytes) {
            Ok(f) if f.schema_version == SCHEMA => f.settings,
            _ => AppSettings::default(),
        })
    }

    fn save(&self, settings: AppSettings) -> Result<(), StoreError> {
        let mut text = serde_json::to_string_pretty(&SettingsFile {
            schema_version: SCHEMA,
            settings,
        })
        .map_err(|e| StoreError::InvalidArgument(e.to_string()))?;
        text.push('\n');
        if let Some(dir) = self.file.parent() {
            self.fs
                .create_dir_all(dir)
                .map_err(|e| StoreError::io(dir, e))?;
        }
        atomic_write(self.fs.as_ref(), &self.file, text.as_bytes())
    }

    pub fn get(&self) -> Result<AppSettings, StoreError> {
        self.load()
    }

    pub fn set_update_check(&self, enabled: bool) -> Result<(), StoreError> {
        let mut settings = self.load()?;
        settings.update_check = enabled;
        self.save(settings)
    }

    pub fn set_modules_override(
        &self,
        override_modules: Option<ActiveModules>,
    ) -> Result<(), StoreError> {
        let mut settings = self.load()?;
        settings.set_modules_override(override_modules)?;
        self.save(settings)
    }

    pub fn set_signature_probe_attempt_limit(&self, limit: u32) -> Result<u32, StoreError> {
        let clamped = limit.clamp(
            AppSettings::MIN_PROBE_ATTEMPT_LIMIT,
            AppSettings::MAX_PROBE_ATTEMPT_LIMIT,
        );
        let mut settings = self.load()?;
        settings.signature_probe_attempt_limit = Some(clamped);
        self.save(settings)?;
        Ok(clamped)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::StdFileSystem;

    fn setup(dir: &Path) -> AppSettingsStore {
        AppSettingsStore::new(Arc::new(StdFileSystem), &dir.join("app"))
    }

    #[test]
    fn missing_file_reads_as_default_off() {
        let dir = tempfile::tempdir().unwrap();
        let store = setup(dir.path());
        assert!(!store.get().unwrap().update_check);
    }

    #[test]
    fn set_then_get() {
        let dir = tempfile::tempdir().unwrap();
        let store = setup(dir.path());
        store.set_update_check(true).unwrap();
        assert!(store.get().unwrap().update_check);
        store.set_update_check(false).unwrap();
        assert!(!store.get().unwrap().update_check);
    }

    #[test]
    fn corrupt_file_reads_as_default_off() {
        let dir = tempfile::tempdir().unwrap();
        let store = setup(dir.path());
        std::fs::create_dir_all(dir.path().join("app")).unwrap();
        std::fs::write(dir.path().join("app").join(FILE_NAME), b"{nope").unwrap();
        assert!(!store.get().unwrap().update_check);
        store.set_update_check(true).unwrap();
        assert!(store.get().unwrap().update_check);
    }

    #[test]
    fn missing_corrupt_and_invalid_modules_manifest_default_to_all() {
        let dir = tempfile::tempdir().unwrap();
        let fs = StdFileSystem;
        let all = ActiveModules::default();

        assert_eq!(resolve_installed_modules(&fs, None), all);
        assert_eq!(resolve_installed_modules(&fs, Some(dir.path())), all);

        let manifest = dir.path().join(MODULES_MANIFEST_FILE);
        std::fs::write(&manifest, b"{not json").unwrap();
        assert_eq!(resolve_installed_modules(&fs, Some(dir.path())), all);

        std::fs::write(&manifest, br#"{"web":false,"api":false}"#).unwrap();
        assert_eq!(resolve_installed_modules(&fs, Some(dir.path())), all);
    }

    #[test]
    fn valid_modules_manifest_is_resolved() {
        let dir = tempfile::tempdir().unwrap();
        let fs = StdFileSystem;
        let manifest = dir.path().join(MODULES_MANIFEST_FILE);

        std::fs::write(&manifest, br#"{"web":false,"api":true}"#).unwrap();
        assert_eq!(
            resolve_installed_modules(&fs, Some(dir.path())),
            ActiveModules {
                web: false,
                api: true
            }
        );

        std::fs::write(&manifest, br#"{"web":true,"api":false}"#).unwrap();
        assert_eq!(
            resolve_installed_modules(&fs, Some(dir.path())),
            ActiveModules {
                web: true,
                api: false
            }
        );
    }

    #[test]
    fn modules_override_precedence_and_validation() {
        let dir = tempfile::tempdir().unwrap();
        let store = setup(dir.path());
        let installed = ActiveModules {
            web: false,
            api: true,
        };

        // Backward-compatible legacy settings file without modulesOverride
        std::fs::create_dir_all(dir.path().join("app")).unwrap();
        std::fs::write(
            dir.path().join("app").join(FILE_NAME),
            br#"{"schemaVersion":1,"settings":{"updateCheck":true}}"#,
        )
        .unwrap();
        let legacy = store.get().unwrap();
        assert!(legacy.update_check);
        assert_eq!(legacy.modules_override, None);
        assert_eq!(legacy.effective_modules(installed), installed);

        // Reject { web: false, api: false }
        let err = store
            .set_modules_override(Some(ActiveModules {
                web: false,
                api: false,
            }))
            .unwrap_err();
        assert!(matches!(err, StoreError::InvalidArgument(_)));

        // Valid override wins over installed
        let both = ActiveModules {
            web: true,
            api: true,
        };
        store.set_modules_override(Some(both)).unwrap();
        let loaded = store.get().unwrap();
        assert_eq!(loaded.modules_override, Some(both));
        assert_eq!(loaded.effective_modules(installed), both);

        // Clearing override falls back to installed
        store.set_modules_override(None).unwrap();
        let cleared = store.get().unwrap();
        assert_eq!(cleared.modules_override, None);
        assert_eq!(cleared.effective_modules(installed), installed);
    }

    #[test]
    fn signature_probe_attempt_limit_defaults_and_clamps() {
        let dir = tempfile::tempdir().unwrap();
        let store = setup(dir.path());
        assert_eq!(store.get().unwrap().effective_probe_attempt_limit(), 1200);

        assert_eq!(store.set_signature_probe_attempt_limit(0).unwrap(), 1);
        assert_eq!(store.get().unwrap().effective_probe_attempt_limit(), 1);

        assert_eq!(
            store.set_signature_probe_attempt_limit(99_999).unwrap(),
            10_000
        );
        assert_eq!(store.get().unwrap().effective_probe_attempt_limit(), 10_000);

        assert_eq!(store.set_signature_probe_attempt_limit(600).unwrap(), 600);
        assert_eq!(store.get().unwrap().effective_probe_attempt_limit(), 600);
    }
}
