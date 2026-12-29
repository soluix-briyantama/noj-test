//! Recorder draft persistence in SQLite (`recorder_drafts`, E05-S06).
use std::path::Path;

use noj_core::testcase::{ActionKind, Step};
use rusqlite::{params, Connection, OptionalExtension};

use crate::error::StoreError;

#[derive(Debug, Clone, PartialEq)]
pub struct RecorderDraft {
    pub id: String,
    pub created_at: String,
    pub start_url: String,
    pub steps: Vec<Step>,
}

/// Copies recorded uploads that live outside the workspace into `data/uploads/` and stores
/// workspace-relative paths, the only ones replay accepts. `root` must be canonical.
pub(crate) fn import_uploads(root: &Path, steps: &mut [Step]) {
    for step in steps
        .iter_mut()
        .filter(|s| s.action == ActionKind::UploadFile)
    {
        if let Some(value) = &step.value {
            let files: Vec<String> = value.split('|').map(|f| import_upload(root, f)).collect();
            step.value = Some(files.join("|"));
        }
    }
}

/// Relative paths are unchanged; a file that cannot be copied keeps only its name.
fn import_upload(root: &Path, file: &str) -> String {
    let src = Path::new(file);
    if !src.is_absolute() {
        return file.to_owned();
    }
    let name = src
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    if let Ok(canonical) = std::fs::canonicalize(src) {
        if let Ok(inside) = canonical.strip_prefix(root) {
            return inside.to_string_lossy().replace('\\', "/");
        }
    }
    copy_upload(&root.join("data").join("uploads"), src, &name)
        .map_or(name, |dest| format!("data/uploads/{dest}"))
}

/// Copies `src` to the first of `name`, `stem-2.ext`, ... that is free or already holds its bytes.
fn copy_upload(dir: &Path, src: &Path, name: &str) -> std::io::Result<String> {
    let bytes = std::fs::read(src)?;
    std::fs::create_dir_all(dir)?;
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => name.split_at(i),
        _ => (name, ""),
    };
    let mut dest = name.to_owned();
    let mut n = 1u32;
    loop {
        let path = dir.join(&dest);
        if !path.exists() {
            std::fs::write(path, &bytes)?;
            return Ok(dest);
        }
        if std::fs::read(path)? == bytes {
            return Ok(dest);
        }
        n += 1;
        dest = format!("{stem}-{n}{ext}");
    }
}

pub fn save_draft(conn: &Connection, draft: &RecorderDraft) -> Result<(), StoreError> {
    let steps_json = serde_json::to_string(&draft.steps)
        .map_err(|e| StoreError::InvalidArgument(format!("serialize draft steps: {e}")))?;
    conn.execute(
        "INSERT OR REPLACE INTO recorder_drafts (id, created_at, start_url, steps_json)
         VALUES (?1, ?2, ?3, ?4)",
        params![draft.id, draft.created_at, draft.start_url, steps_json],
    )
    .map_err(|e| StoreError::HistoryUnavailable {
        reason: e.to_string(),
    })?;
    Ok(())
}

pub fn list_drafts(conn: &Connection) -> Result<Vec<RecorderDraft>, StoreError> {
    let mut stmt = conn
        .prepare(
            "SELECT id, created_at, start_url, steps_json
             FROM recorder_drafts
             ORDER BY created_at DESC",
        )
        .map_err(|e| StoreError::HistoryUnavailable {
            reason: e.to_string(),
        })?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        })
        .map_err(|e| StoreError::HistoryUnavailable {
            reason: e.to_string(),
        })?;
    let mut out = Vec::new();
    for row in rows {
        let (id, created_at, start_url, steps_json) =
            row.map_err(|e| StoreError::HistoryUnavailable {
                reason: e.to_string(),
            })?;
        let steps: Vec<Step> = serde_json::from_str(&steps_json).unwrap_or_default();
        out.push(RecorderDraft {
            id,
            created_at,
            start_url,
            steps,
        });
    }
    Ok(out)
}

pub fn get_draft(conn: &Connection, id: &str) -> Result<Option<RecorderDraft>, StoreError> {
    let row = conn
        .query_row(
            "SELECT id, created_at, start_url, steps_json
             FROM recorder_drafts
             WHERE id = ?1",
            params![id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                ))
            },
        )
        .optional()
        .map_err(|e| StoreError::HistoryUnavailable {
            reason: e.to_string(),
        })?;
    Ok(
        row.map(|(id, created_at, start_url, steps_json)| RecorderDraft {
            id,
            created_at,
            start_url,
            steps: serde_json::from_str(&steps_json).unwrap_or_default(),
        }),
    )
}

pub fn delete_draft(conn: &Connection, id: &str) -> Result<(), StoreError> {
    conn.execute("DELETE FROM recorder_drafts WHERE id = ?1", params![id])
        .map_err(|e| StoreError::HistoryUnavailable {
            reason: e.to_string(),
        })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::migrations::{apply, MIGRATIONS};

    #[test]
    fn upload_outside_workspace_is_copied_into_data_uploads() {
        let ws = tempfile::tempdir().unwrap();
        let other = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(ws.path()).unwrap();
        let src = other.path().join("up ü.txt");
        let import = || {
            let mut steps = vec![Step {
                id: "s1".into(),
                action: ActionKind::UploadFile,
                target: None,
                value: Some(src.to_string_lossy().into_owned()),
                options: None,
                enabled: true,
                optional: false,
                when: None,
                extra: Default::default(),
            }];
            import_uploads(&root, &mut steps);
            steps.pop().unwrap().value.unwrap()
        };
        std::fs::write(&src, "one").unwrap();
        assert_eq!(import(), "data/uploads/up ü.txt");
        assert_eq!(
            std::fs::read(root.join("data/uploads/up ü.txt")).unwrap(),
            b"one"
        );
        std::fs::write(&src, "two").unwrap();
        assert_eq!(import(), "data/uploads/up ü-2.txt");
    }

    #[test]
    fn roundtrips_recorder_drafts_in_sqlite() {
        let mut conn = Connection::open_in_memory().unwrap();
        let v = apply(&mut conn, MIGRATIONS).unwrap();
        assert!(v >= 3);

        let draft = RecorderDraft {
            id: "draft_1".into(),
            created_at: "2026-12-20T08:00:00.000Z".into(),
            start_url: "https://tujupan.vercel.app/admin/login".into(),
            steps: vec![Step {
                id: "s1".into(),
                action: ActionKind::Navigate,
                target: None,
                value: Some("https://tujupan.vercel.app/admin/login".into()),
                options: None,
                enabled: true,
                optional: false,
                when: None,
                extra: Default::default(),
            }],
        };
        save_draft(&conn, &draft).unwrap();
        assert_eq!(list_drafts(&conn).unwrap().len(), 1);
        assert_eq!(get_draft(&conn, "draft_1").unwrap(), Some(draft));
        delete_draft(&conn, "draft_1").unwrap();
        assert!(list_drafts(&conn).unwrap().is_empty());
    }
}
