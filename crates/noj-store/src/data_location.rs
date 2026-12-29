//! Data directory relocation and orphan spool cleanup (#687).

use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime};

use crate::registry::hash_bytes;
use crate::StoreError;

/// Summary returned after copying and verifying a data directory relocation.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RelocationSummary {
    pub files_copied: usize,
    pub bytes_copied: u64,
    pub verified: bool,
}

/// Summary returned after sweeping orphan spool files.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SpoolSweepSummary {
    pub files_removed: usize,
    pub bytes_freed: u64,
}

/// Copies all files recursively from `from` to `to` and verifies every copied file's content hash.
pub fn relocate_data_dir(from: &Path, to: &Path) -> Result<RelocationSummary, StoreError> {
    if !from.is_dir() {
        return Err(StoreError::InvalidArgument(format!(
            "source data directory does not exist or is not a directory: {}",
            from.display()
        )));
    }
    let canon_from = fs::canonicalize(from).map_err(|e| StoreError::io(from, e))?;
    fs::create_dir_all(to).map_err(|e| StoreError::io(to, e))?;
    let canon_to = fs::canonicalize(to).map_err(|e| StoreError::io(to, e))?;
    if canon_from == canon_to || canon_to.starts_with(&canon_from) {
        return Err(StoreError::InvalidArgument(
            "destination directory must not be identical to or inside source directory".into(),
        ));
    }

    let mut summary = RelocationSummary {
        files_copied: 0,
        bytes_copied: 0,
        verified: false,
    };
    copy_and_verify_dir(&canon_from, &canon_to, &mut summary)?;
    summary.verified = true;
    Ok(summary)
}

fn copy_and_verify_dir(
    src_dir: &Path,
    dst_dir: &Path,
    summary: &mut RelocationSummary,
) -> Result<(), StoreError> {
    fs::create_dir_all(dst_dir).map_err(|e| StoreError::io(dst_dir, e))?;
    for entry in fs::read_dir(src_dir).map_err(|e| StoreError::io(src_dir, e))? {
        let entry = entry.map_err(|e| StoreError::io(src_dir, e))?;
        let file_type = entry
            .file_type()
            .map_err(|e| StoreError::io(entry.path(), e))?;
        let src_path = entry.path();
        let dst_path = dst_dir.join(entry.file_name());
        if file_type.is_dir() {
            copy_and_verify_dir(&src_path, &dst_path, summary)?;
        } else if file_type.is_file() {
            let src_bytes = fs::read(&src_path).map_err(|e| StoreError::io(&src_path, e))?;
            fs::write(&dst_path, &src_bytes).map_err(|e| StoreError::io(&dst_path, e))?;
            let dst_bytes = fs::read(&dst_path).map_err(|e| StoreError::io(&dst_path, e))?;
            if src_bytes.len() != dst_bytes.len()
                || hash_bytes(&src_bytes) != hash_bytes(&dst_bytes)
            {
                return Err(StoreError::Corrupt {
                    path: dst_path,
                    message: "relocated file verification failed (hash mismatch)".into(),
                });
            }
            summary.files_copied += 1;
            summary.bytes_copied = summary.bytes_copied.saturating_add(src_bytes.len() as u64);
        }
    }
    Ok(())
}

/// Sweeps orphan spool files under `spool_dir`.
/// When `max_age` is `None`, all regular files in `spool_dir` are removed.
/// When `max_age` is `Some(limit)`, only files whose modified time is at least `limit` old are removed.
pub fn sweep_orphan_spools(
    spool_dir: &Path,
    max_age: Option<Duration>,
) -> Result<SpoolSweepSummary, StoreError> {
    let mut summary = SpoolSweepSummary::default();
    if !spool_dir.is_dir() {
        return Ok(summary);
    }
    let now = SystemTime::now();
    for entry in fs::read_dir(spool_dir).map_err(|e| StoreError::io(spool_dir, e))? {
        let entry = entry.map_err(|e| StoreError::io(spool_dir, e))?;
        let path = entry.path();
        let meta = entry.metadata().map_err(|e| StoreError::io(&path, e))?;
        if !meta.is_file() {
            continue;
        }
        let should_remove = match max_age {
            None => true,
            Some(limit) => meta
                .modified()
                .ok()
                .and_then(|mtime| now.duration_since(mtime).ok())
                .is_some_and(|age| age >= limit),
        };
        if should_remove {
            let len = meta.len();
            fs::remove_file(&path).map_err(|e| StoreError::io(&path, e))?;
            summary.files_removed += 1;
            summary.bytes_freed = summary.bytes_freed.saturating_add(len);
        }
    }
    Ok(summary)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn relocates_and_verifies_nested_files() {
        let src = tempfile::tempdir().unwrap();
        let dst = tempfile::tempdir().unwrap();
        let nested = src.path().join("spool");
        fs::create_dir_all(&nested).unwrap();
        fs::write(src.path().join("app-settings.json"), b"{\"a\":1}").unwrap();
        fs::write(nested.join("ex1.bin"), b"0123456789").unwrap();

        let summary = relocate_data_dir(src.path(), dst.path()).unwrap();
        assert!(summary.verified);
        assert_eq!(summary.files_copied, 2);
        assert_eq!(summary.bytes_copied, 17);
        assert_eq!(
            fs::read(dst.path().join("app-settings.json")).unwrap(),
            b"{\"a\":1}"
        );
        assert_eq!(
            fs::read(dst.path().join("spool/ex1.bin")).unwrap(),
            b"0123456789"
        );
    }

    #[test]
    fn rejects_self_or_nested_destination() {
        let src = tempfile::tempdir().unwrap();
        assert!(relocate_data_dir(src.path(), src.path()).is_err());
        assert!(relocate_data_dir(src.path(), &src.path().join("child")).is_err());
    }

    #[test]
    fn sweeps_all_or_aged_orphan_spools() {
        let dir = tempfile::tempdir().unwrap();
        let spool = dir.path().join("spool");
        fs::create_dir_all(&spool).unwrap();
        fs::write(spool.join("a.bin"), b"hello").unwrap();
        fs::write(spool.join("b.bin"), b"world!").unwrap();

        // Huge max_age removes nothing
        let none = sweep_orphan_spools(&spool, Some(Duration::from_secs(3600))).unwrap();
        assert_eq!(none.files_removed, 0);
        assert_eq!(none.bytes_freed, 0);

        // Zero max_age / None removes all
        let all = sweep_orphan_spools(&spool, None).unwrap();
        assert_eq!(all.files_removed, 2);
        assert_eq!(all.bytes_freed, 11);
        assert_eq!(fs::read_dir(&spool).unwrap().count(), 0);
    }
}
