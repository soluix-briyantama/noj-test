//! Excel `.xlsx` data-driven test input parser (#462).
use std::collections::{BTreeMap, BTreeSet};
use std::io::Cursor;
use std::path::PathBuf;

use calamine::{Data, Reader, Xlsx};
use noj_core::{DataError, DataRow};

use crate::error::StoreError;

pub const MAX_XLSX_BYTES: usize = 10 * 1024 * 1024;
pub const MAX_XLSX_ROWS: usize = 10_000;
pub const MAX_XLSX_COLS: usize = 256;

const EXACT_INT_FLOAT_LIMIT: f64 = 9_007_199_254_740_992.0; // 2^53

fn infer_label(values: &BTreeMap<String, String>) -> Option<String> {
    for key in ["label", "scenario", "name"] {
        if let Some(v) = values.get(key) {
            let trimmed = v.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_owned());
            }
        }
    }
    None
}

fn format_cell(cell: &Data) -> Result<String, StoreError> {
    match cell {
        Data::String(s) => Ok(s.clone()),
        Data::Int(i) => Ok(i.to_string()),
        Data::Float(f) => {
            if f.is_finite() && f.fract() == 0.0 && f.abs() < EXACT_INT_FLOAT_LIMIT {
                Ok((*f as i64).to_string())
            } else {
                Ok(f.to_string())
            }
        }
        Data::Bool(b) => Ok(if *b { "true" } else { "false" }.to_owned()),
        Data::DateTime(dt) => {
            if let Some(naive) = dt.as_datetime() {
                let raw = naive.to_string();
                let (date_part, time_part) = raw.split_once(' ').unwrap_or((&raw, ""));
                let time_secs = time_part.split('.').next().unwrap_or(time_part);
                if time_secs.is_empty() || time_secs == "00:00:00" {
                    Ok(date_part.to_owned())
                } else {
                    Ok(format!("{date_part}T{time_secs}"))
                }
            } else {
                Ok(dt.as_f64().to_string())
            }
        }
        Data::DateTimeIso(s) => {
            let trimmed = s.trim();
            Ok(trimmed
                .strip_suffix("T00:00:00")
                .or_else(|| trimmed.strip_suffix("T00:00:00Z"))
                .unwrap_or(trimmed)
                .to_owned())
        }
        Data::DurationIso(s) => Ok(s.clone()),
        Data::Empty => Ok(String::new()),
        Data::Error(e) => Err(StoreError::Corrupt {
            path: PathBuf::from("<xlsx>"),
            message: format!("xlsx cell error: {e}"),
        }),
    }
}

/// Parses an `.xlsx` workbook from raw bytes into `DataRow`s.
pub fn parse_xlsx_bytes(bytes: &[u8], sheet: Option<&str>) -> Result<Vec<DataRow>, StoreError> {
    if bytes.len() > MAX_XLSX_BYTES {
        return Err(StoreError::InvalidArgument(format!(
            "xlsx file exceeds maximum size of {MAX_XLSX_BYTES} bytes (got {} bytes)",
            bytes.len()
        )));
    }

    let mut workbook: Xlsx<_> = Xlsx::new(Cursor::new(bytes)).map_err(|e| StoreError::Corrupt {
        path: PathBuf::from("<xlsx>"),
        message: format!("failed to open xlsx workbook: {e}"),
    })?;

    let sheet_names = workbook.sheet_names();
    let target_sheet = match sheet {
        Some(requested) => {
            if !sheet_names.iter().any(|name| name == requested) {
                return Err(StoreError::InvalidArgument(format!(
                    "sheet '{requested}' not found; available sheets: {}",
                    sheet_names.join(", ")
                )));
            }
            requested.to_owned()
        }
        None => sheet_names
            .first()
            .cloned()
            .ok_or_else(|| StoreError::InvalidArgument(DataError::Empty.to_string()))?,
    };

    let range = workbook
        .worksheet_range(&target_sheet)
        .map_err(|e| StoreError::Corrupt {
            path: PathBuf::from("<xlsx>"),
            message: format!("failed to read sheet '{target_sheet}': {e}"),
        })?;

    let mut row_iter = range.rows();
    let Some(header_row) = row_iter.next() else {
        return Err(StoreError::InvalidArgument(DataError::Empty.to_string()));
    };

    if header_row.len() > MAX_XLSX_COLS {
        return Err(StoreError::InvalidArgument(format!(
            "xlsx sheet '{target_sheet}' exceeds maximum of {MAX_XLSX_COLS} columns (got {})",
            header_row.len()
        )));
    }

    let mut headers = Vec::with_capacity(header_row.len());
    let mut seen = BTreeSet::new();
    for cell in header_row {
        let name = format_cell(cell)?.trim().to_owned();
        if name.is_empty() {
            return Err(StoreError::InvalidArgument(
                DataError::InvalidHeader("blank column name in header".to_owned()).to_string(),
            ));
        }
        if !seen.insert(name.clone()) {
            return Err(StoreError::InvalidArgument(
                DataError::DuplicateHeader(name).to_string(),
            ));
        }
        headers.push(name);
    }

    if headers.is_empty() {
        return Err(StoreError::InvalidArgument(DataError::Empty.to_string()));
    }

    let mut rows = Vec::new();
    for raw_row in row_iter {
        let mut formatted = Vec::with_capacity(headers.len());
        for col_idx in 0..headers.len() {
            let val = match raw_row.get(col_idx) {
                Some(cell) => format_cell(cell)?,
                None => String::new(),
            };
            formatted.push(val);
        }

        if formatted.iter().all(|v| v.trim().is_empty()) {
            continue;
        }

        if rows.len() >= MAX_XLSX_ROWS {
            return Err(StoreError::InvalidArgument(format!(
                "xlsx sheet '{target_sheet}' exceeds maximum of {MAX_XLSX_ROWS} data rows"
            )));
        }

        let mut values = BTreeMap::new();
        for (col_name, val) in headers.iter().zip(formatted) {
            values.insert(col_name.clone(), val);
        }
        let label = infer_label(&values);
        rows.push(DataRow {
            index: (rows.len() + 1) as u32,
            label,
            values,
        });
    }

    if rows.is_empty() {
        return Err(StoreError::InvalidArgument(DataError::Empty.to_string()));
    }

    Ok(rows)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;
    use zip::{CompressionMethod, ZipWriter};

    fn col_letters(mut col: usize) -> String {
        let mut out = String::new();
        loop {
            let rem = col % 26;
            out.push((b'A' + rem as u8) as char);
            if col < 26 {
                break;
            }
            col = col / 26 - 1;
        }
        out.chars().rev().collect()
    }

    fn xml_escape(s: &str) -> String {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
    }

    /// Builds a minimal valid in-memory `.xlsx` (stored ZIP) for unit tests.
    ///
    /// Cell kinds:
    /// - `"s"`: inline string
    /// - `"n"`: numeric
    /// - `"b"`: boolean (`"1"` or `"0"`)
    /// - `"d"`: Excel serial date (style 1 -> numFmtId 14 `mm-dd-yy`)
    /// - `"dt"`: Excel serial datetime (style 2 -> numFmtId 22 `m/d/yy h:mm`)
    /// - `"iso"`: ISO date cell (`t="d"`)
    /// - `"e"`: error cell (`t="e"`, e.g. `#DIV/0!`)
    /// - `""`: empty cell
    pub(crate) type CellSpec<'a> = (&'a str, &'a str);
    pub(crate) type SheetSpec<'a> = (&'a str, &'a [&'a [CellSpec<'a>]]);

    pub(crate) fn build_xlsx_fixture(sheets: &[SheetSpec<'_>]) -> Vec<u8> {
        let mut buf = Cursor::new(Vec::new());
        let mut zip = ZipWriter::new(&mut buf);
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);

        let mut content_types = String::from(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>
  <Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/>"#,
        );
        for i in 1..=sheets.len() {
            content_types.push_str(&format!(
                r#"
  <Override PartName="/xl/worksheets/sheet{i}.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>"#
            ));
        }
        content_types.push_str("\n</Types>");

        zip.start_file("[Content_Types].xml", opts).unwrap();
        zip.write_all(content_types.as_bytes()).unwrap();

        let root_rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/>
</Relationships>"#;
        zip.start_file("_rels/.rels", opts).unwrap();
        zip.write_all(root_rels.as_bytes()).unwrap();

        let mut wb_xml = String::from(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
  <sheets>"#,
        );
        let mut wb_rels = String::from(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rIdStyles" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>"#,
        );
        for (idx, (name, _)) in sheets.iter().enumerate() {
            let n = idx + 1;
            wb_xml.push_str(&format!(
                r#"
    <sheet name="{}" sheetId="{n}" r:id="rId{n}"/>"#,
                xml_escape(name)
            ));
            wb_rels.push_str(&format!(
                r#"
  <Relationship Id="rId{n}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet{n}.xml"/>"#
            ));
        }
        wb_xml.push_str("\n  </sheets>\n</workbook>");
        wb_rels.push_str("\n</Relationships>");

        zip.start_file("xl/workbook.xml", opts).unwrap();
        zip.write_all(wb_xml.as_bytes()).unwrap();

        zip.start_file("xl/_rels/workbook.xml.rels", opts).unwrap();
        zip.write_all(wb_rels.as_bytes()).unwrap();

        // Style 0 = General, Style 1 = numFmtId 14 (date), Style 2 = numFmtId 22 (datetime).
        let styles_xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
  <cellXfs count="3">
    <xf numFmtId="0"/>
    <xf numFmtId="14" applyNumberFormat="1"/>
    <xf numFmtId="22" applyNumberFormat="1"/>
  </cellXfs>
</styleSheet>"#;
        zip.start_file("xl/styles.xml", opts).unwrap();
        zip.write_all(styles_xml.as_bytes()).unwrap();

        for (idx, (_, rows)) in sheets.iter().enumerate() {
            let n = idx + 1;
            let mut sheet_xml = String::from(
                r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
  <sheetData>"#,
            );
            for (r_idx, row) in rows.iter().enumerate() {
                let r_num = r_idx + 1;
                sheet_xml.push_str(&format!("\n    <row r=\"{r_num}\">"));
                for (c_idx, (kind, val)) in row.iter().enumerate() {
                    let cell_ref = format!("{}{}", col_letters(c_idx), r_num);
                    match *kind {
                        "s" => sheet_xml.push_str(&format!(
                            r#"<c r="{cell_ref}" t="inlineStr"><is><t>{}</t></is></c>"#,
                            xml_escape(val)
                        )),
                        "n" => sheet_xml.push_str(&format!(
                            r#"<c r="{cell_ref}"><v>{}</v></c>"#,
                            xml_escape(val)
                        )),
                        "b" => sheet_xml.push_str(&format!(
                            r#"<c r="{cell_ref}" t="b"><v>{}</v></c>"#,
                            xml_escape(val)
                        )),
                        "d" => sheet_xml.push_str(&format!(
                            r#"<c r="{cell_ref}" s="1"><v>{}</v></c>"#,
                            xml_escape(val)
                        )),
                        "dt" => sheet_xml.push_str(&format!(
                            r#"<c r="{cell_ref}" s="2"><v>{}</v></c>"#,
                            xml_escape(val)
                        )),
                        "iso" => sheet_xml.push_str(&format!(
                            r#"<c r="{cell_ref}" t="d"><v>{}</v></c>"#,
                            xml_escape(val)
                        )),
                        "e" => sheet_xml.push_str(&format!(
                            r#"<c r="{cell_ref}" t="e"><v>{}</v></c>"#,
                            xml_escape(val)
                        )),
                        _ => sheet_xml.push_str(&format!(r#"<c r="{cell_ref}"/>"#)),
                    }
                }
                sheet_xml.push_str("</row>");
            }
            sheet_xml.push_str("\n  </sheetData>\n</worksheet>");
            zip.start_file(format!("xl/worksheets/sheet{n}.xml"), opts)
                .unwrap();
            zip.write_all(sheet_xml.as_bytes()).unwrap();
        }

        zip.finish().unwrap();
        buf.into_inner()
    }

    #[test]
    fn parses_multi_sheet_and_missing_sheet_lists_available() {
        let bytes = build_xlsx_fixture(&[
            (
                "Users",
                &[
                    &[("s", "label"), ("s", "email")],
                    &[("s", "admin"), ("s", "a@example.com")],
                ],
            ),
            (
                "Scenarios",
                &[
                    &[("s", "scenario"), ("s", "role")],
                    &[("s", "guest-flow"), ("s", "guest")],
                ],
            ),
        ]);

        let default_rows = parse_xlsx_bytes(&bytes, None).unwrap();
        assert_eq!(default_rows.len(), 1);
        assert_eq!(default_rows[0].label.as_deref(), Some("admin"));
        assert_eq!(
            default_rows[0].values.get("email").map(String::as_str),
            Some("a@example.com")
        );

        let named_rows = parse_xlsx_bytes(&bytes, Some("Scenarios")).unwrap();
        assert_eq!(named_rows.len(), 1);
        assert_eq!(named_rows[0].label.as_deref(), Some("guest-flow"));
        assert_eq!(
            named_rows[0].values.get("role").map(String::as_str),
            Some("guest")
        );

        let err = parse_xlsx_bytes(&bytes, Some("Missing")).unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("Missing"), "missing sheet name in: {msg}");
        assert!(
            msg.contains("Users") && msg.contains("Scenarios"),
            "available sheets missing in: {msg}"
        );
    }

    #[test]
    fn formats_strings_numbers_booleans_dates_and_trailing_empty_rows() {
        // Excel serial 46385 = 2026-12-29 (1900 date system); 46385.604166666664 = 2026-12-29T14:30:00.
        let bytes = build_xlsx_fixture(&[(
            "Types",
            &[
                &[
                    ("s", "name"),
                    ("s", "zip"),
                    ("s", "big_id"),
                    ("s", "int_float"),
                    ("s", "frac"),
                    ("s", "flag_t"),
                    ("s", "flag_f"),
                    ("s", "date_only"),
                    ("s", "date_time"),
                    ("s", "iso_date"),
                ],
                &[
                    ("s", "row-one"),
                    ("s", "00123"),
                    ("s", "9007199254740993"),
                    ("n", "42.0"),
                    ("n", "3.14"),
                    ("b", "1"),
                    ("b", "0"),
                    ("d", "46385"),
                    ("dt", "46385.604166666664"),
                    ("iso", "2026-12-29T00:00:00"),
                ],
                &[
                    ("", ""),
                    ("", ""),
                    ("", ""),
                    ("", ""),
                    ("", ""),
                    ("", ""),
                    ("", ""),
                    ("", ""),
                    ("", ""),
                    ("", ""),
                ],
            ],
        )]);

        let rows = parse_xlsx_bytes(&bytes, None).unwrap();
        assert_eq!(rows.len(), 1);
        let row = &rows[0];
        assert_eq!(row.index, 1);
        assert_eq!(row.label.as_deref(), Some("row-one"));
        assert_eq!(row.values["zip"], "00123");
        assert_eq!(row.values["big_id"], "9007199254740993");
        assert_eq!(row.values["int_float"], "42");
        assert_eq!(row.values["frac"], "3.14");
        assert_eq!(row.values["flag_t"], "true");
        assert_eq!(row.values["flag_f"], "false");
        assert_eq!(row.values["date_only"], "2026-12-29");
        assert_eq!(row.values["date_time"], "2026-12-29T14:30:00");
        assert_eq!(row.values["iso_date"], "2026-12-29");
    }

    #[test]
    fn rejects_duplicate_and_empty_headers_and_cell_errors() {
        let dup_bytes = build_xlsx_fixture(&[(
            "Dup",
            &[&[("s", "user"), ("s", "user")], &[("s", "a"), ("s", "b")]],
        )]);
        let err = parse_xlsx_bytes(&dup_bytes, None).unwrap_err();
        assert!(
            err.to_string().contains("duplicate header"),
            "unexpected error: {err}"
        );

        let blank_bytes = build_xlsx_fixture(&[(
            "Blank",
            &[&[("s", "user"), ("", "")], &[("s", "a"), ("s", "b")]],
        )]);
        let err = parse_xlsx_bytes(&blank_bytes, None).unwrap_err();
        assert!(
            err.to_string().contains("invalid header"),
            "unexpected error: {err}"
        );

        let cell_err_bytes =
            build_xlsx_fixture(&[("Err", &[&[("s", "val")], &[("e", "#DIV/0!")]])]);
        let err = parse_xlsx_bytes(&cell_err_bytes, None).unwrap_err();
        assert!(
            matches!(err, StoreError::Corrupt { .. }),
            "expected Corrupt, got: {err}"
        );
    }

    #[test]
    fn rejects_oversize_file_before_zip_parse() {
        let oversized = vec![0u8; MAX_XLSX_BYTES + 1];
        let err = parse_xlsx_bytes(&oversized, None).unwrap_err();
        assert!(
            matches!(err, StoreError::InvalidArgument(_)),
            "expected InvalidArgument, got: {err}"
        );
        assert!(
            err.to_string().contains("exceeds maximum size"),
            "unexpected error: {err}"
        );
    }
}
