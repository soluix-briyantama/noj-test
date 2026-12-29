//! Whole-workspace backup and forward schema migration registry.
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::state_dir::{ensure_state_dir, STATE_DIR};
use crate::{StdFileSystem, StoreError, WorkspaceRoot};

pub const BACKUPS_DIR: &str = "backups";
const EXCLUDED_TOP_DIRS: [&str; 2] = [STATE_DIR, ".git"];
static BACKUP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn sanitize_label(label: &str) -> String {
    let clean: String = label
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    let trimmed = clean.trim_matches('-');
    if trimmed.is_empty() {
        "backup".to_owned()
    } else {
        trimmed.to_owned()
    }
}

fn now_unix_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

fn copy_tree(src: &Path, dst: &Path, is_root: bool) -> Result<(), StoreError> {
    fs::create_dir_all(dst).map_err(|e| StoreError::io(dst, e))?;
    let entries = fs::read_dir(src).map_err(|e| StoreError::io(src, e))?;
    for entry in entries {
        let entry = entry.map_err(|e| StoreError::io(src, e))?;
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if is_root && EXCLUDED_TOP_DIRS.contains(&name_str.as_ref()) {
            continue;
        }
        let src_path = entry.path();
        let dst_path = dst.join(&name);
        let ft = entry
            .file_type()
            .map_err(|e| StoreError::io(&src_path, e))?;
        if ft.is_dir() {
            copy_tree(&src_path, &dst_path, false)?;
        } else if ft.is_file() {
            fs::copy(&src_path, &dst_path).map_err(|e| StoreError::io(&dst_path, e))?;
        }
    }
    Ok(())
}

/// Copies all workspace source/YAML files (excluding `.noj-test/` and `.git/`) into
/// `.noj-test/backups/<label>-<timestamp>/` and returns the backup directory path.
pub fn backup_workspace(root: &WorkspaceRoot, label: &str) -> Result<PathBuf, StoreError> {
    let state_dir = ensure_state_dir(&StdFileSystem, root)?;
    let backups_root = state_dir.join(BACKUPS_DIR);
    fs::create_dir_all(&backups_root).map_err(|e| StoreError::io(&backups_root, e))?;

    let safe_label = sanitize_label(label);
    let ts = now_unix_ms();
    let seq = BACKUP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let backup_dir = backups_root.join(format!("{safe_label}-{ts}-{seq}"));
    copy_tree(root.canonical(), &backup_dir, true)?;
    Ok(backup_dir)
}

#[derive(Debug, Clone, Copy)]
pub struct SchemaMigration {
    pub from_version: u32,
    pub to_version: u32,
    pub name: &'static str,
    pub apply: fn(&Path) -> Result<(), StoreError>,
}

#[derive(Debug, Default)]
pub struct MigrationRegistry {
    migrations: Vec<SchemaMigration>,
}

impl MigrationRegistry {
    pub fn new() -> Self {
        Self {
            migrations: Vec::new(),
        }
    }

    pub fn register(&mut self, migration: SchemaMigration) -> &mut Self {
        self.migrations.push(migration);
        self
    }

    pub fn find_next(&self, from_version: u32) -> Option<&SchemaMigration> {
        self.migrations
            .iter()
            .find(|m| m.from_version == from_version && m.to_version > from_version)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MigrationOutcome {
    UpToDate,
    Migrated {
        from: u32,
        to: u32,
        backup_dir: PathBuf,
    },
    NewerReadOnly {
        found: u32,
        supported: u32,
    },
}

/// Runs registered forward workspace migrations from `current_version` to `target_version`.
/// Takes a full workspace backup before applying any migration. When `current_version > target_version`,
/// returns `MigrationOutcome::NewerReadOnly` without modifying any file or creating a backup.
pub fn run_forward_migrations(
    root: &WorkspaceRoot,
    current_version: u32,
    target_version: u32,
    registry: &MigrationRegistry,
) -> Result<MigrationOutcome, StoreError> {
    if current_version > target_version {
        return Ok(MigrationOutcome::NewerReadOnly {
            found: current_version,
            supported: target_version,
        });
    }
    if current_version == target_version {
        return Ok(MigrationOutcome::UpToDate);
    }

    // Plan the full chain before creating a backup or mutating anything.
    let mut plan = Vec::new();
    let mut ver = current_version;
    while ver < target_version {
        let Some(step) = registry.find_next(ver) else {
            return Err(StoreError::InvalidArgument(format!(
                "no workspace migration registered from version {ver} toward {target_version}"
            )));
        };
        if step.to_version > target_version {
            return Err(StoreError::InvalidArgument(format!(
                "migration '{}' overshoots target version {target_version} (to {})",
                step.name, step.to_version
            )));
        }
        plan.push(*step);
        ver = step.to_version;
    }

    let backup_dir = backup_workspace(
        root,
        &format!("migrate-v{current_version}-v{target_version}"),
    )?;
    for step in plan {
        (step.apply)(root.canonical())?;
    }

    Ok(MigrationOutcome::Migrated {
        from: current_version,
        to: target_version,
        backup_dir,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn m_1_to_2(root: &Path) -> Result<(), StoreError> {
        let p = root.join("v2.marker");
        fs::write(&p, b"v2").map_err(|e| StoreError::io(&p, e))
    }

    fn m_2_to_3(root: &Path) -> Result<(), StoreError> {
        let p = root.join("v3.marker");
        fs::write(&p, b"v3").map_err(|e| StoreError::io(&p, e))
    }

    #[test]
    fn backup_copies_workspace_excluding_state_and_git() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("collections/users")).unwrap();
        fs::write(
            dir.path().join("collections/users/get.yml"),
            b"method: GET\n",
        )
        .unwrap();
        fs::create_dir_all(dir.path().join(".git")).unwrap();
        fs::write(dir.path().join(".git/HEAD"), b"ref: refs/heads/main\n").unwrap();
        fs::create_dir_all(dir.path().join(".noj-test")).unwrap();
        fs::write(dir.path().join(".noj-test/noj-test.db"), b"db").unwrap();

        let root = WorkspaceRoot::open(dir.path()).unwrap();
        let backup = backup_workspace(&root, "pre-upgrade").unwrap();

        assert!(backup.starts_with(root.canonical().join(".noj-test/backups")));
        assert_eq!(
            fs::read(backup.join("collections/users/get.yml")).unwrap(),
            b"method: GET\n"
        );
        assert!(!backup.join(".git").exists());
        assert!(!backup.join(".noj-test").exists());
    }

    #[test]
    fn forward_migrations_run_in_order_and_newer_is_read_only() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("manifest.yml"), b"v: 1\n").unwrap();
        let root = WorkspaceRoot::open(dir.path()).unwrap();

        let mut reg = MigrationRegistry::new();
        reg.register(SchemaMigration {
            from_version: 1,
            to_version: 2,
            name: "v1-to-v2",
            apply: m_1_to_2,
        })
        .register(SchemaMigration {
            from_version: 2,
            to_version: 3,
            name: "v2-to-v3",
            apply: m_2_to_3,
        });

        // Newer version -> read-only, zero files touched, no backup created
        let outcome = run_forward_migrations(&root, 5, 3, &reg).unwrap();
        assert_eq!(
            outcome,
            MigrationOutcome::NewerReadOnly {
                found: 5,
                supported: 3
            }
        );
        assert!(!dir.path().join(".noj-test/backups").exists());
        assert!(!dir.path().join("v2.marker").exists());

        // Same version -> UpToDate
        assert_eq!(
            run_forward_migrations(&root, 3, 3, &reg).unwrap(),
            MigrationOutcome::UpToDate
        );

        // Forward migration 1 -> 3 creates backup and applies both steps
        let outcome = run_forward_migrations(&root, 1, 3, &reg).unwrap();
        match outcome {
            MigrationOutcome::Migrated {
                from,
                to,
                backup_dir,
            } => {
                assert_eq!((from, to), (1, 3));
                assert_eq!(
                    fs::read(backup_dir.join("manifest.yml")).unwrap(),
                    b"v: 1\n"
                );
                assert!(!backup_dir.join("v2.marker").exists());
            }
            other => panic!("expected Migrated, got {other:?}"),
        }
        assert!(dir.path().join("v2.marker").is_file());
        assert!(dir.path().join("v3.marker").is_file());
    }
}
