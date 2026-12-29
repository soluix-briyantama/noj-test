//! Workspace-confined CSV/JSON/XLSX data file loader (E08-S06, #462).
use noj_core::{parse_csv, parse_json_rows, DataRow, FileSystem};

use crate::error::StoreError;
use crate::path::WorkspaceRoot;
use crate::xlsx::parse_xlsx_bytes;

pub fn load_data_file(
    root: &WorkspaceRoot,
    fs: &dyn FileSystem,
    rel_path: &str,
) -> Result<Vec<DataRow>, StoreError> {
    let (file_rel, sheet) = match rel_path.split_once('#') {
        Some((path, s)) if !s.is_empty() => (path, Some(s)),
        Some((path, _)) => (path, None),
        None => (rel_path, None),
    };
    let wp = root.resolve(file_rel)?;
    let abs = wp.abs().to_path_buf();
    let bytes = fs.read(&abs).map_err(|e| StoreError::io(&abs, e))?;
    let lower = wp.rel().to_ascii_lowercase();
    if lower.ends_with(".xlsx") {
        return parse_xlsx_bytes(&bytes, sheet).map_err(|e| match e {
            StoreError::Corrupt { message, .. } => StoreError::Corrupt { path: abs, message },
            other => other,
        });
    }
    let text = String::from_utf8(bytes).map_err(|_| StoreError::Corrupt {
        path: abs.clone(),
        message: "data file is not valid UTF-8".into(),
    })?;
    if lower.ends_with(".csv") {
        parse_csv(&text).map_err(|e| StoreError::InvalidArgument(e.to_string()))
    } else if lower.ends_with(".json") {
        parse_json_rows(&text).map_err(|e| StoreError::InvalidArgument(e.to_string()))
    } else {
        Err(StoreError::InvalidArgument(format!(
            "unsupported data file extension '{}'; expected .csv, .json, or .xlsx",
            wp.rel()
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fs::StdFileSystem;
    use crate::xlsx::tests::build_xlsx_fixture;

    #[test]
    fn load_data_file_reads_xlsx_and_sheet_suffix() {
        let tmp = tempfile::tempdir().unwrap();
        let root = WorkspaceRoot::open(tmp.path()).unwrap();
        std::fs::create_dir_all(tmp.path().join("data")).unwrap();

        let bytes = build_xlsx_fixture(&[
            (
                "First",
                &[
                    &[("s", "name"), ("s", "code")],
                    &[("s", "alpha"), ("s", "00123")],
                ],
            ),
            (
                "Scenarios",
                &[
                    &[("s", "scenario"), ("s", "id")],
                    &[("s", "login-ok"), ("s", "9007199254740993")],
                ],
            ),
        ]);
        std::fs::write(tmp.path().join("data/uat.xlsx"), bytes).unwrap();

        let fs = StdFileSystem;
        let first = load_data_file(&root, &fs, "data/uat.xlsx").unwrap();
        assert_eq!(first.len(), 1);
        assert_eq!(first[0].label.as_deref(), Some("alpha"));
        assert_eq!(
            first[0].values.get("code").map(String::as_str),
            Some("00123")
        );

        let second = load_data_file(&root, &fs, "data/uat.xlsx#Scenarios").unwrap();
        assert_eq!(second.len(), 1);
        assert_eq!(second[0].label.as_deref(), Some("login-ok"));
        assert_eq!(
            second[0].values.get("id").map(String::as_str),
            Some("9007199254740993")
        );

        let trailing_hash = load_data_file(&root, &fs, "data/uat.xlsx#").unwrap();
        assert_eq!(trailing_hash.len(), 1);
        assert_eq!(trailing_hash[0].label.as_deref(), Some("alpha"));
    }

    #[test]
    fn load_data_file_rejects_unsupported_extension() {
        let tmp = tempfile::tempdir().unwrap();
        let root = WorkspaceRoot::open(tmp.path()).unwrap();
        std::fs::write(tmp.path().join("rows.txt"), b"a,b\n1,2\n").unwrap();

        let err = load_data_file(&root, &StdFileSystem, "rows.txt").unwrap_err();
        assert!(
            err.to_string().contains("expected .csv, .json, or .xlsx"),
            "unexpected error: {err}"
        );
    }
}
