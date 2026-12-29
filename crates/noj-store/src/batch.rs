//! Multi-file atomic batch writer with rollback on failure.
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::atomic::TEMP_SUFFIX;
use crate::StoreError;

static BATCH_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BatchOp {
    Write { path: PathBuf, bytes: Vec<u8> },
    Delete { path: PathBuf },
}

#[derive(Debug, Default)]
pub struct AtomicBatchWriter {
    ops: Vec<BatchOp>,
}

enum StagedOp {
    Write { target: PathBuf, temp: PathBuf },
    Delete { target: PathBuf },
}

struct AppliedOp {
    target: PathBuf,
    backup: Option<PathBuf>,
}

fn temp_sibling(target: &Path, tag: &str) -> Result<PathBuf, StoreError> {
    let name = target
        .file_name()
        .ok_or_else(|| StoreError::InvalidArgument("batch target has no file name".into()))?
        .to_string_lossy();
    let n = BATCH_COUNTER.fetch_add(1, Ordering::Relaxed);
    Ok(target.with_file_name(format!(
        ".{name}.{tag}.{}-{n}{TEMP_SUFFIX}",
        std::process::id()
    )))
}

fn write_synced(path: &Path, bytes: &[u8]) -> Result<(), StoreError> {
    let mut f = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| StoreError::io(path, e))?;
    f.write_all(bytes).map_err(|e| StoreError::io(path, e))?;
    f.sync_all().map_err(|e| StoreError::io(path, e))?;
    Ok(())
}

impl AtomicBatchWriter {
    pub fn new() -> Self {
        Self { ops: Vec::new() }
    }

    pub fn push(&mut self, op: BatchOp) -> &mut Self {
        self.ops.push(op);
        self
    }

    pub fn write(&mut self, path: impl Into<PathBuf>, bytes: Vec<u8>) -> &mut Self {
        self.ops.push(BatchOp::Write {
            path: path.into(),
            bytes,
        });
        self
    }

    pub fn delete(&mut self, path: impl Into<PathBuf>) -> &mut Self {
        self.ops.push(BatchOp::Delete { path: path.into() });
        self
    }

    /// Stages all writes to temp files, backs up existing targets, applies renames/deletes,
    /// and rolls back every already-applied operation if any step fails.
    pub fn commit(self) -> Result<(), StoreError> {
        if self.ops.is_empty() {
            return Ok(());
        }

        // Phase 1: Stage all writes to sibling temp files.
        let mut staged = Vec::with_capacity(self.ops.len());
        let mut staged_temps = Vec::new();
        for op in self.ops {
            match op {
                BatchOp::Write { path, bytes } => {
                    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
                        if let Err(e) = fs::create_dir_all(parent) {
                            cleanup_files(&staged_temps);
                            return Err(StoreError::io(parent, e));
                        }
                    }
                    let temp = match temp_sibling(&path, "stage") {
                        Ok(t) => t,
                        Err(e) => {
                            cleanup_files(&staged_temps);
                            return Err(e);
                        }
                    };
                    if let Err(e) = write_synced(&temp, &bytes) {
                        let _ = fs::remove_file(&temp);
                        cleanup_files(&staged_temps);
                        return Err(e);
                    }
                    staged_temps.push(temp.clone());
                    staged.push(StagedOp::Write { target: path, temp });
                }
                BatchOp::Delete { path } => {
                    staged.push(StagedOp::Delete { target: path });
                }
            }
        }

        // Phase 2: Apply ops, backing up existing files before mutating them.
        let mut applied: Vec<AppliedOp> = Vec::with_capacity(staged.len());
        let mut remaining_temps: Vec<PathBuf> = Vec::new();

        let mut staged_iter = staged.into_iter();
        while let Some(op) = staged_iter.next() {
            let res = match op {
                StagedOp::Write { target, temp } => apply_write(&target, &temp, &mut applied)
                    .inspect_err(|_| {
                        remaining_temps.push(temp);
                    }),
                StagedOp::Delete { target } => apply_delete(&target, &mut applied),
            };
            if let Err(err) = res {
                // Collect unapplied staged temp files for cleanup.
                for rest in staged_iter {
                    if let StagedOp::Write { temp, .. } = rest {
                        remaining_temps.push(temp);
                    }
                }
                rollback(applied);
                cleanup_files(&remaining_temps);
                return Err(err);
            }
        }

        // Phase 3: Commit succeeded; remove backup files.
        for op in applied {
            if let Some(bak) = op.backup {
                let _ = fs::remove_file(bak);
            }
        }
        Ok(())
    }
}

fn backup_if_file(target: &Path) -> Result<Option<PathBuf>, StoreError> {
    match fs::symlink_metadata(target) {
        Ok(meta) if meta.is_file() => {
            let bak = temp_sibling(target, "bak")?;
            fs::copy(target, &bak).map_err(|e| StoreError::io(&bak, e))?;
            Ok(Some(bak))
        }
        Ok(_) => Ok(None),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(StoreError::io(target, e)),
    }
}

fn apply_write(target: &Path, temp: &Path, applied: &mut Vec<AppliedOp>) -> Result<(), StoreError> {
    let backup = backup_if_file(target)?;
    if let Err(e) = fs::rename(temp, target) {
        if let Some(bak) = backup {
            let _ = fs::remove_file(bak);
        }
        return Err(StoreError::io(target, e));
    }
    applied.push(AppliedOp {
        target: target.to_path_buf(),
        backup,
    });
    Ok(())
}

fn apply_delete(target: &Path, applied: &mut Vec<AppliedOp>) -> Result<(), StoreError> {
    let backup = backup_if_file(target)?;
    match fs::remove_file(target) {
        Ok(()) => {
            applied.push(AppliedOp {
                target: target.to_path_buf(),
                backup,
            });
            Ok(())
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            if let Some(bak) = backup {
                let _ = fs::remove_file(bak);
            }
            Ok(())
        }
        Err(e) => {
            if let Some(bak) = backup {
                let _ = fs::remove_file(bak);
            }
            Err(StoreError::io(target, e))
        }
    }
}

fn rollback(applied: Vec<AppliedOp>) {
    for op in applied.into_iter().rev() {
        match op.backup {
            Some(bak) => {
                let _ = fs::rename(&bak, &op.target);
                let _ = fs::remove_file(&bak);
            }
            None => {
                let _ = fs::remove_file(&op.target);
            }
        }
    }
}

fn cleanup_files(paths: &[PathBuf]) {
    for p in paths {
        let _ = fs::remove_file(p);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn has_temp_files(dir: &Path) -> bool {
        fs::read_dir(dir)
            .unwrap()
            .filter_map(Result::ok)
            .any(|e| e.file_name().to_string_lossy().ends_with(TEMP_SUFFIX))
    }

    #[test]
    fn commit_writes_and_deletes_atomically() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("a.yml");
        let b = dir.path().join("sub/b.yml");
        let c = dir.path().join("c.yml");
        fs::write(&a, b"old-a").unwrap();
        fs::write(&c, b"old-c").unwrap();

        let mut batch = AtomicBatchWriter::new();
        batch
            .write(&a, b"new-a".to_vec())
            .write(&b, b"new-b".to_vec())
            .delete(&c);
        batch.commit().unwrap();

        assert_eq!(fs::read(&a).unwrap(), b"new-a");
        assert_eq!(fs::read(&b).unwrap(), b"new-b");
        assert!(!c.exists());
        assert!(!has_temp_files(dir.path()));
    }

    #[test]
    fn rollback_restores_all_prior_writes_and_deletes_on_failure() {
        let dir = tempfile::tempdir().unwrap();
        let existing = dir.path().join("existing.yml");
        let created = dir.path().join("created.yml");
        let to_delete = dir.path().join("to_delete.yml");
        let blocking_dir = dir.path().join("is_a_dir");

        fs::write(&existing, b"original").unwrap();
        fs::write(&to_delete, b"keep-me").unwrap();
        fs::create_dir(&blocking_dir).unwrap();

        let mut batch = AtomicBatchWriter::new();
        batch
            .write(&existing, b"overwritten".to_vec())
            .write(&created, b"brand-new".to_vec())
            .delete(&to_delete)
            // Renaming a staged file over an existing directory fails on all platforms.
            .write(&blocking_dir, b"cannot-overwrite-dir".to_vec());

        assert!(batch.commit().is_err());

        assert_eq!(fs::read(&existing).unwrap(), b"original");
        assert!(!created.exists());
        assert_eq!(fs::read(&to_delete).unwrap(), b"keep-me");
        assert!(!has_temp_files(dir.path()));
    }
}
