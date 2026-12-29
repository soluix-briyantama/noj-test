//! Per-workspace cross-process write lock (`.noj-test/workspace.lock`).
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::state_dir::{ensure_state_dir, STATE_DIR};
use crate::{StdFileSystem, StoreError, WorkspaceRoot};

pub const WORKSPACE_LOCK_FILE: &str = "workspace.lock";
pub const DEFAULT_LOCK_TTL: Duration = Duration::from_secs(60);

#[derive(Debug)]
pub struct WorkspaceWriteLock {
    path: PathBuf,
}

fn now_unix_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

fn parse_timestamp_ms(contents: &str) -> Option<u128> {
    contents.lines().find_map(|line| {
        line.strip_prefix("timestamp_ms=")
            .and_then(|v| v.trim().parse::<u128>().ok())
    })
}

fn is_stale(lock_path: &Path, ttl: Duration) -> bool {
    if let Ok(contents) = fs::read_to_string(lock_path) {
        if let Some(ts) = parse_timestamp_ms(&contents) {
            return now_unix_ms().saturating_sub(ts) > ttl.as_millis();
        }
    }
    fs::metadata(lock_path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|modified| SystemTime::now().duration_since(modified).ok())
        .is_some_and(|age| age > ttl)
}

fn try_create_lock(lock_path: &Path) -> Result<bool, StoreError> {
    match OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(lock_path)
    {
        Ok(mut f) => {
            let payload = format!(
                "pid={}\ntimestamp_ms={}\n",
                std::process::id(),
                now_unix_ms()
            );
            f.write_all(payload.as_bytes())
                .map_err(|e| StoreError::io(lock_path, e))?;
            f.sync_all().map_err(|e| StoreError::io(lock_path, e))?;
            Ok(true)
        }
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(false),
        Err(e) => Err(StoreError::io(lock_path, e)),
    }
}

impl WorkspaceWriteLock {
    /// Acquires `.noj-test/workspace.lock` using `DEFAULT_LOCK_TTL` (60s) for stale-lock recovery.
    pub fn acquire(root: &WorkspaceRoot) -> Result<Self, StoreError> {
        Self::acquire_with_ttl(root, DEFAULT_LOCK_TTL)
    }

    /// Acquires `.noj-test/workspace.lock`, stealing an existing lock only if older than `ttl`.
    pub fn acquire_with_ttl(root: &WorkspaceRoot, ttl: Duration) -> Result<Self, StoreError> {
        ensure_state_dir(&StdFileSystem, root)?;
        let lock_path = root
            .resolve(&format!("{STATE_DIR}/{WORKSPACE_LOCK_FILE}"))?
            .abs()
            .to_path_buf();

        if try_create_lock(&lock_path)? {
            return Ok(Self { path: lock_path });
        }

        if is_stale(&lock_path, ttl) {
            let _ = fs::remove_file(&lock_path);
            if try_create_lock(&lock_path)? {
                return Ok(Self { path: lock_path });
            }
        }

        Err(StoreError::WorkspaceLocked { path: lock_path })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for WorkspaceWriteLock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn acquire_blocks_second_holder_and_releases_on_drop() {
        let dir = tempfile::tempdir().unwrap();
        let root = WorkspaceRoot::open(dir.path()).unwrap();

        let lock = WorkspaceWriteLock::acquire(&root).unwrap();
        assert!(lock.path().is_file());

        let err = WorkspaceWriteLock::acquire(&root).unwrap_err();
        assert!(matches!(err, StoreError::WorkspaceLocked { .. }));

        let lock_path = lock.path().to_path_buf();
        drop(lock);
        assert!(!lock_path.exists());

        let reacquired = WorkspaceWriteLock::acquire(&root).unwrap();
        assert!(reacquired.path().is_file());
    }

    #[test]
    fn stale_lock_is_stolen_cleanly() {
        let dir = tempfile::tempdir().unwrap();
        let root = WorkspaceRoot::open(dir.path()).unwrap();
        let state = ensure_state_dir(&StdFileSystem, &root).unwrap();
        let lock_path = state.join(WORKSPACE_LOCK_FILE);
        fs::write(&lock_path, "pid=999999\ntimestamp_ms=1\n").unwrap();

        let lock = WorkspaceWriteLock::acquire_with_ttl(&root, Duration::from_secs(10)).unwrap();
        let text = fs::read_to_string(lock.path()).unwrap();
        assert!(text.contains(&format!("pid={}", std::process::id())));
    }
}
