//! Deterministic YAML workspace repository for API collections, folders, and requests
//! (#562, #588, #622, #625, #634, #705).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use noj_core::api::naming::{resolve_case_collision, safe_filename};
use noj_core::api::schema::{ApiCollectionFile, ApiFolderFile, ApiRequestFile, API_SCHEMA_VERSION};
use noj_core::api::secrets::SecretScanner;
use serde::{Deserialize, Serialize};

use crate::atomic::atomic_write;
use crate::error::StoreError;
use crate::fs::StdFileSystem;
use crate::path::WorkspaceRoot;
use crate::yaml::{from_yaml, to_yaml};

pub const COLLECTIONS_DIR: &str = "collections";
pub const COLLECTION_FILE: &str = "collection.yml";
pub const FOLDER_FILE: &str = "folder.yml";
pub const REQUEST_EXT: &str = "request.yml";
pub const REQUEST_SUFFIX: &str = ".request.yml";

const MIN_KNOWN_SECRET_LEN: usize = 4;

/// Serializes an API YAML artifact deterministically and refuses to emit bytes if
/// `SecretScanner` flags a pattern or any `known_secrets` entry (`len >= 4`) appears literally.
pub fn serialize_api_yaml_checked<T: Serialize>(
    rel_path: &str,
    value: &T,
    known_secrets: &[&str],
) -> Result<String, StoreError> {
    let yaml = to_yaml(value)?;

    let findings = SecretScanner.scan_text(&yaml);
    if let Some(first) = findings.first() {
        return Err(StoreError::SecretLeakDetected {
            path: rel_path.to_owned(),
            reason: format!("{} ({})", first.label, first.rule_id),
        });
    }

    for secret in known_secrets {
        if secret.len() >= MIN_KNOWN_SECRET_LEN && yaml.contains(secret) {
            return Err(StoreError::SecretLeakDetected {
                path: rel_path.to_owned(),
                reason: "matches a known secret value".to_owned(),
            });
        }
    }

    Ok(yaml)
}

/// Lightweight metadata for a single API request loaded without parsing bodies/headers/extractions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiRequestMeta {
    pub id: String,
    pub name: String,
    pub method: String,
    pub url: String,
    pub rel_path: String,
}

/// Lightweight metadata for a folder inside a collection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiFolderIndex {
    pub id: String,
    pub name: String,
    pub rel_path: String,
    pub order: Vec<String>,
    pub folders: Vec<ApiFolderIndex>,
    pub requests: Vec<ApiRequestMeta>,
}

impl ApiFolderIndex {
    pub fn total_requests(&self) -> usize {
        self.requests.len() + self.folders.iter().map(Self::total_requests).sum::<usize>()
    }
}

/// Lightweight metadata for a collection under `collections/`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiCollectionIndex {
    pub id: String,
    pub name: String,
    pub rel_path: String,
    pub order: Vec<String>,
    pub folders: Vec<ApiFolderIndex>,
    pub requests: Vec<ApiRequestMeta>,
}

impl ApiCollectionIndex {
    pub fn total_requests(&self) -> usize {
        self.requests.len()
            + self
                .folders
                .iter()
                .map(ApiFolderIndex::total_requests)
                .sum::<usize>()
    }
}

/// Lazy workspace index over `collections/`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ApiWorkspaceIndex {
    pub collections: Vec<ApiCollectionIndex>,
}

impl ApiWorkspaceIndex {
    pub fn total_requests(&self) -> usize {
        self.collections
            .iter()
            .map(ApiCollectionIndex::total_requests)
            .sum()
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RequestHeaderMeta {
    id: String,
    name: String,
    method: String,
    url: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ContainerHeaderMeta {
    id: String,
    name: String,
    #[serde(default)]
    order: Vec<String>,
}

/// Deterministic YAML repository for API collections, folders, and requests.
#[derive(Debug, Default, Clone, Copy)]
pub struct ApiWorkspaceRepo;

impl ApiWorkspaceRepo {
    pub fn new() -> Self {
        Self
    }

    pub fn save_collection(
        &self,
        root: &WorkspaceRoot,
        dir_name: &str,
        col: &ApiCollectionFile,
        known_secrets: &[&str],
    ) -> Result<PathBuf, StoreError> {
        let safe_dir = safe_filename(dir_name);
        let rel = format!("{COLLECTIONS_DIR}/{safe_dir}/{COLLECTION_FILE}");
        write_checked(root, &rel, col, known_secrets)
    }

    pub fn load_collection(
        &self,
        root: &WorkspaceRoot,
        rel_path: &str,
    ) -> Result<ApiCollectionFile, StoreError> {
        let col: ApiCollectionFile = read_yaml(root, rel_path)?;
        check_schema_version(rel_path, col.schema_version)?;
        Ok(col)
    }

    pub fn save_folder(
        &self,
        root: &WorkspaceRoot,
        rel_dir: &str,
        folder: &ApiFolderFile,
        known_secrets: &[&str],
    ) -> Result<PathBuf, StoreError> {
        let dir_wp = root.resolve(rel_dir)?;
        let rel = format!("{}/{FOLDER_FILE}", dir_wp.rel());
        write_checked(root, &rel, folder, known_secrets)
    }

    pub fn load_folder(
        &self,
        root: &WorkspaceRoot,
        rel_path: &str,
    ) -> Result<ApiFolderFile, StoreError> {
        let folder: ApiFolderFile = read_yaml(root, rel_path)?;
        check_schema_version(rel_path, folder.schema_version)?;
        Ok(folder)
    }

    pub fn save_request(
        &self,
        root: &WorkspaceRoot,
        rel_dir: &str,
        slug_hint: &str,
        req: &ApiRequestFile,
        known_secrets: &[&str],
    ) -> Result<PathBuf, StoreError> {
        let dir_wp = root.resolve(rel_dir)?;
        let stem = safe_filename(slug_hint);
        let existing = existing_entry_names(dir_wp.abs())?;
        let filename = resolve_case_collision(&stem, REQUEST_EXT, &existing);
        let rel = format!("{}/{filename}", dir_wp.rel());
        write_checked(root, &rel, req, known_secrets)
    }

    pub fn load_request(
        &self,
        root: &WorkspaceRoot,
        rel_path: &str,
    ) -> Result<ApiRequestFile, StoreError> {
        let req: ApiRequestFile = read_yaml(root, rel_path)?;
        check_schema_version(rel_path, req.schema_version)?;
        Ok(req)
    }

    /// Walks `collections/` and parses only lightweight header fields (`id`, `name`, `method`,
    /// `url`) so startup scales cleanly to 2,000+ requests without allocating bodies or headers.
    pub fn build_lazy_index(root: &WorkspaceRoot) -> Result<ApiWorkspaceIndex, StoreError> {
        let collections_wp = root.resolve(COLLECTIONS_DIR)?;
        if !collections_wp.abs().is_dir() {
            return Ok(ApiWorkspaceIndex::default());
        }

        let mut collections = Vec::new();
        for entry in sorted_dir_entries(collections_wp.abs())? {
            if !entry.is_dir {
                continue;
            }
            let col_dir_rel = format!("{COLLECTIONS_DIR}/{}", entry.name);
            let col_file_abs = entry.abs.join(COLLECTION_FILE);
            if !col_file_abs.is_file() {
                continue;
            }
            let col_file_rel = format!("{col_dir_rel}/{COLLECTION_FILE}");
            let meta: ContainerHeaderMeta = read_yaml_abs(&col_file_abs, &col_file_rel)?;
            let (folders, requests) = index_dir(&entry.abs, &col_dir_rel)?;
            collections.push(ApiCollectionIndex {
                id: meta.id,
                name: meta.name,
                rel_path: col_file_rel,
                order: meta.order,
                folders,
                requests,
            });
        }

        Ok(ApiWorkspaceIndex { collections })
    }
}

fn write_checked<T: Serialize>(
    root: &WorkspaceRoot,
    rel_path: &str,
    value: &T,
    known_secrets: &[&str],
) -> Result<PathBuf, StoreError> {
    let wp = root.resolve(rel_path)?;
    let yaml = serialize_api_yaml_checked(wp.rel(), value, known_secrets)?;
    atomic_write(&StdFileSystem, wp.abs(), yaml.as_bytes())?;
    Ok(wp.abs().to_path_buf())
}

fn read_yaml<T: serde::de::DeserializeOwned>(
    root: &WorkspaceRoot,
    rel_path: &str,
) -> Result<T, StoreError> {
    let wp = root.resolve(rel_path)?;
    read_yaml_abs(wp.abs(), wp.rel())
}

fn read_yaml_abs<T: serde::de::DeserializeOwned>(
    abs: &Path,
    rel_path: &str,
) -> Result<T, StoreError> {
    let text = std::fs::read_to_string(abs).map_err(|e| StoreError::io(abs, e))?;
    from_yaml(rel_path, &text)
}

fn check_schema_version(rel_path: &str, found: u32) -> Result<(), StoreError> {
    if found > API_SCHEMA_VERSION {
        return Err(StoreError::UnsupportedSchemaVersion {
            path: rel_path.to_owned(),
            found,
            supported: API_SCHEMA_VERSION,
        });
    }
    Ok(())
}

fn existing_entry_names(dir: &Path) -> Result<BTreeSet<String>, StoreError> {
    if !dir.is_dir() {
        return Ok(BTreeSet::new());
    }
    let mut names = BTreeSet::new();
    for entry in std::fs::read_dir(dir).map_err(|e| StoreError::io(dir, e))? {
        let entry = entry.map_err(|e| StoreError::io(dir, e))?;
        names.insert(entry.file_name().to_string_lossy().into_owned());
    }
    Ok(names)
}

struct DirEntrySorted {
    name: String,
    abs: PathBuf,
    is_dir: bool,
}

fn sorted_dir_entries(dir: &Path) -> Result<Vec<DirEntrySorted>, StoreError> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).map_err(|e| StoreError::io(dir, e))? {
        let entry = entry.map_err(|e| StoreError::io(dir, e))?;
        let ft = entry.file_type().map_err(|e| StoreError::io(dir, e))?;
        out.push(DirEntrySorted {
            name: entry.file_name().to_string_lossy().into_owned(),
            abs: entry.path(),
            is_dir: ft.is_dir(),
        });
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}

fn index_dir(
    dir_abs: &Path,
    dir_rel: &str,
) -> Result<(Vec<ApiFolderIndex>, Vec<ApiRequestMeta>), StoreError> {
    let mut folders = Vec::new();
    let mut requests = Vec::new();

    for entry in sorted_dir_entries(dir_abs)? {
        if entry.is_dir {
            let sub_rel = format!("{dir_rel}/{}", entry.name);
            let folder_file_abs = entry.abs.join(FOLDER_FILE);
            let (sub_folders, sub_requests) = index_dir(&entry.abs, &sub_rel)?;
            if folder_file_abs.is_file() {
                let folder_file_rel = format!("{sub_rel}/{FOLDER_FILE}");
                let meta: ContainerHeaderMeta = read_yaml_abs(&folder_file_abs, &folder_file_rel)?;
                folders.push(ApiFolderIndex {
                    id: meta.id,
                    name: meta.name,
                    rel_path: folder_file_rel,
                    order: meta.order,
                    folders: sub_folders,
                    requests: sub_requests,
                });
            } else if !sub_folders.is_empty() || !sub_requests.is_empty() {
                folders.push(ApiFolderIndex {
                    id: entry.name.clone(),
                    name: entry.name,
                    rel_path: sub_rel,
                    order: Vec::new(),
                    folders: sub_folders,
                    requests: sub_requests,
                });
            }
        } else if entry.name.ends_with(REQUEST_SUFFIX) {
            let req_rel = format!("{dir_rel}/{}", entry.name);
            let meta: RequestHeaderMeta = read_yaml_abs(&entry.abs, &req_rel)?;
            requests.push(ApiRequestMeta {
                id: meta.id,
                name: meta.name,
                method: meta.method,
                url: meta.url,
                rel_path: req_rel,
            });
        }
    }

    Ok((folders, requests))
}
