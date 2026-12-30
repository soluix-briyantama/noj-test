//! Self-contained offline HTML, JUnit XML, and JSON report exporters (E07 S04-S05).
pub mod html;
pub mod json;
pub mod junit;
pub mod markdown;

use noj_core::FileSystem;
use std::path::Path;

use crate::atomic::atomic_write;
use crate::error::StoreError;
use crate::history::RunDetail;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportFormat {
    Html,
    Junit,
    Json,
    Markdown,
}

pub(crate) fn escape_markup(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            other => out.push(other),
        }
    }
    out
}

pub fn render_report(detail: &RunDetail, format: ReportFormat) -> String {
    match format {
        ReportFormat::Html => html::render(detail),
        ReportFormat::Junit => junit::render(detail),
        ReportFormat::Json => json::render(detail),
        ReportFormat::Markdown => markdown::render(detail),
    }
}

pub fn export_report(
    detail: &RunDetail,
    format: ReportFormat,
    dest: &Path,
    fs: &dyn FileSystem,
) -> Result<(), StoreError> {
    if let Some(parent) = dest.parent() {
        if !parent.as_os_str().is_empty() {
            fs.create_dir_all(parent)
                .map_err(|e| StoreError::io(parent, e))?;
        }
    }
    let content = render_report(detail, format);
    atomic_write(fs, dest, content.as_bytes())?;
    Ok(())
}
