//! API collection/folder/request use cases, tree filtering, move validation, and secret scan gate
//! (#594, #595, #602, #603, #669).

use std::path::Path;

use noj_core::api::schema::{ApiCollectionFile, ApiFolderFile, ApiRequestFile};
use noj_core::api::secrets::{SecretScanner, SecretSeverity};

/// Errors produced by collection/folder/request use cases.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CollectionError {
    InvalidMove {
        from: String,
        to: String,
        reason: String,
    },
    NotFound(String),
    Repo(String),
    Io(String),
}

impl std::fmt::Display for CollectionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidMove { from, to, reason } => {
                write!(f, "cannot move '{from}' into '{to}': {reason}")
            }
            Self::NotFound(p) => write!(f, "not found: {p}"),
            Self::Repo(msg) => write!(f, "repository error: {msg}"),
            Self::Io(msg) => write!(f, "I/O error: {msg}"),
        }
    }
}

impl std::error::Error for CollectionError {}

/// Lightweight indexed request metadata for tree rendering and fast filtering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestIndexItem {
    pub id: String,
    pub name: String,
    pub method: String,
    pub url: String,
    pub rel_path: String,
}

/// Lightweight indexed folder node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderIndexItem {
    pub id: String,
    pub name: String,
    pub rel_path: String,
    pub order: Vec<String>,
    pub folders: Vec<FolderIndexItem>,
    pub requests: Vec<RequestIndexItem>,
}

/// Lightweight indexed collection root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollectionIndexItem {
    pub id: String,
    pub name: String,
    pub rel_path: String,
    pub order: Vec<String>,
    pub folders: Vec<FolderIndexItem>,
    pub requests: Vec<RequestIndexItem>,
}

/// In-memory workspace collection index.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorkspaceIndex {
    pub collections: Vec<CollectionIndexItem>,
}

impl WorkspaceIndex {
    pub fn total_requests(&self) -> usize {
        self.collections
            .iter()
            .map(|c| {
                c.requests.len()
                    + c.folders
                        .iter()
                        .map(|f| delete_impact_counts(f).request_count)
                        .sum::<usize>()
            })
            .sum()
    }
}

/// Counts of nested folders and requests that would be affected by deleting a container.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DeleteImpact {
    pub folder_count: usize,
    pub request_count: usize,
}

/// Single secret finding returned by `scan_workspace_for_secrets`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceSecretFinding {
    pub rel_path: String,
    pub rule_id: &'static str,
    pub label: &'static str,
    pub severity: SecretSeverity,
}

/// Storage port implemented by workspace YAML repositories (e.g. `noj_store::ApiWorkspaceRepo`).
pub trait ApiCollectionRepo {
    fn save_collection(&self, dir_name: &str, col: &ApiCollectionFile) -> Result<String, String>;
    fn load_collection(&self, rel_path: &str) -> Result<ApiCollectionFile, String>;
    fn save_folder(&self, rel_dir: &str, folder: &ApiFolderFile) -> Result<String, String>;
    fn load_folder(&self, rel_path: &str) -> Result<ApiFolderFile, String>;
    fn save_request(
        &self,
        rel_dir: &str,
        slug_hint: &str,
        req: &ApiRequestFile,
    ) -> Result<String, String>;
    fn load_request(&self, rel_path: &str) -> Result<ApiRequestFile, String>;
    fn delete_path(&self, rel_path: &str) -> Result<(), String>;
    fn move_path(&self, from_rel: &str, to_dir_rel: &str) -> Result<String, String>;
}

pub fn create_collection(
    repo: &dyn ApiCollectionRepo,
    dir_name: &str,
    col: &ApiCollectionFile,
) -> Result<String, CollectionError> {
    repo.save_collection(dir_name, col)
        .map_err(CollectionError::Repo)
}

pub fn create_folder(
    repo: &dyn ApiCollectionRepo,
    rel_dir: &str,
    folder: &ApiFolderFile,
) -> Result<String, CollectionError> {
    repo.save_folder(rel_dir, folder)
        .map_err(CollectionError::Repo)
}

pub fn save_request(
    repo: &dyn ApiCollectionRepo,
    rel_dir: &str,
    slug_hint: &str,
    req: &ApiRequestFile,
) -> Result<String, CollectionError> {
    repo.save_request(rel_dir, slug_hint, req)
        .map_err(CollectionError::Repo)
}

pub fn delete_item(repo: &dyn ApiCollectionRepo, rel_path: &str) -> Result<(), CollectionError> {
    repo.delete_path(rel_path).map_err(CollectionError::Repo)
}

/// Duplicates an existing request into its same parent directory with a new ID and "(Copy)" name.
pub fn duplicate_request(
    repo: &dyn ApiCollectionRepo,
    source_rel_path: &str,
    new_id: impl Into<String>,
) -> Result<(ApiRequestFile, String), CollectionError> {
    let mut cloned = repo
        .load_request(source_rel_path)
        .map_err(CollectionError::Repo)?;
    cloned.id = new_id.into();
    cloned.name = format!("{} (Copy)", cloned.name);

    let parent_dir = parent_rel_dir(source_rel_path);
    let saved_path = repo
        .save_request(&parent_dir, &cloned.name, &cloned)
        .map_err(CollectionError::Repo)?;
    Ok((cloned, saved_path))
}

/// Clones a request into a different collection or folder directory with a new ID.
pub fn clone_to_collection(
    repo: &dyn ApiCollectionRepo,
    source_rel_path: &str,
    target_dir_rel: &str,
    new_id: impl Into<String>,
) -> Result<(ApiRequestFile, String), CollectionError> {
    let mut cloned = repo
        .load_request(source_rel_path)
        .map_err(CollectionError::Repo)?;
    cloned.id = new_id.into();
    let target = normalize_rel(target_dir_rel);
    let saved_path = repo
        .save_request(&target, &cloned.name, &cloned)
        .map_err(CollectionError::Repo)?;
    Ok((cloned, saved_path))
}

/// Moves a folder or request to `target_dir_rel`.
/// Rejects moving a folder into itself or any of its own descendants.
pub fn move_item(
    repo: &dyn ApiCollectionRepo,
    from_rel_path: &str,
    target_dir_rel: &str,
    is_folder: bool,
) -> Result<String, CollectionError> {
    let from = normalize_rel(from_rel_path);
    let to = normalize_rel(target_dir_rel);

    if from.is_empty() || to.is_empty() {
        return Err(CollectionError::InvalidMove {
            from,
            to,
            reason: "source and destination paths must be non-empty".to_owned(),
        });
    }

    if is_folder {
        let from_dir = strip_container_filename(&from);
        if to == from_dir || to.starts_with(&format!("{from_dir}/")) {
            return Err(CollectionError::InvalidMove {
                from,
                to,
                reason: "cannot move a folder into itself or a descendant folder".to_owned(),
            });
        }
    }

    repo.move_path(&from, &to).map_err(CollectionError::Repo)
}

/// Counts nested folders (excluding `folder` itself) and all requests beneath `folder`.
pub fn delete_impact_counts(folder: &FolderIndexItem) -> DeleteImpact {
    let mut folder_count = folder.folders.len();
    let mut request_count = folder.requests.len();
    for child in &folder.folders {
        let sub = delete_impact_counts(child);
        folder_count += sub.folder_count;
        request_count += sub.request_count;
    }
    DeleteImpact {
        folder_count,
        request_count,
    }
}

/// Counts all folders and requests beneath a collection.
pub fn collection_delete_impact(col: &CollectionIndexItem) -> DeleteImpact {
    let mut folder_count = col.folders.len();
    let mut request_count = col.requests.len();
    for child in &col.folders {
        let sub = delete_impact_counts(child);
        folder_count += sub.folder_count;
        request_count += sub.request_count;
    }
    DeleteImpact {
        folder_count,
        request_count,
    }
}

/// Case-insensitive tree filter across collection names, folder names, and request
/// name/method/URL. Empty/whitespace queries return a full clone.
pub fn filter_index(index: &WorkspaceIndex, query: &str) -> WorkspaceIndex {
    let needle = query.trim().to_ascii_lowercase();
    if needle.is_empty() {
        return index.clone();
    }

    let mut collections = Vec::new();
    for col in &index.collections {
        if contains_ascii_ci(&col.name, &needle) {
            collections.push(col.clone());
            continue;
        }
        let folders = filter_folders(&col.folders, &needle);
        let requests = filter_requests(&col.requests, &needle);
        if !folders.is_empty() || !requests.is_empty() {
            collections.push(CollectionIndexItem {
                id: col.id.clone(),
                name: col.name.clone(),
                rel_path: col.rel_path.clone(),
                order: col.order.clone(),
                folders,
                requests,
            });
        }
    }

    WorkspaceIndex { collections }
}

fn filter_folders(folders: &[FolderIndexItem], needle: &str) -> Vec<FolderIndexItem> {
    let mut out = Vec::new();
    for folder in folders {
        if contains_ascii_ci(&folder.name, needle) {
            out.push(folder.clone());
            continue;
        }
        let sub_folders = filter_folders(&folder.folders, needle);
        let requests = filter_requests(&folder.requests, needle);
        if !sub_folders.is_empty() || !requests.is_empty() {
            out.push(FolderIndexItem {
                id: folder.id.clone(),
                name: folder.name.clone(),
                rel_path: folder.rel_path.clone(),
                order: folder.order.clone(),
                folders: sub_folders,
                requests,
            });
        }
    }
    out
}

fn filter_requests(requests: &[RequestIndexItem], needle: &str) -> Vec<RequestIndexItem> {
    requests
        .iter()
        .filter(|r| {
            contains_ascii_ci(&r.name, needle)
                || contains_ascii_ci(&r.method, needle)
                || contains_ascii_ci(&r.url, needle)
        })
        .cloned()
        .collect()
}

fn contains_ascii_ci(haystack: &str, needle_lower: &str) -> bool {
    if haystack.is_ascii() && needle_lower.is_ascii() {
        let h = haystack.as_bytes();
        let n = needle_lower.as_bytes();
        if n.len() > h.len() {
            return false;
        }
        return h
            .windows(n.len())
            .any(|w| w.iter().zip(n).all(|(a, b)| a.to_ascii_lowercase() == *b));
    }
    haystack.to_lowercase().contains(needle_lower)
}

/// Secret scan gate (#669): recursively scans workspace YAML files with `SecretScanner`,
/// skipping `.git` and `.noj-test`.
pub fn scan_workspace_for_secrets(
    root: &Path,
) -> Result<Vec<WorkspaceSecretFinding>, CollectionError> {
    let mut findings = Vec::new();
    scan_dir_recursive(root, root, &mut findings)?;
    Ok(findings)
}

fn scan_dir_recursive(
    root: &Path,
    dir: &Path,
    out: &mut Vec<WorkspaceSecretFinding>,
) -> Result<(), CollectionError> {
    if !dir.is_dir() {
        return Ok(());
    }
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .map_err(|e| CollectionError::Io(e.to_string()))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| CollectionError::Io(e.to_string()))?;
    entries.sort_by_key(std::fs::DirEntry::file_name);

    for entry in entries {
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if name_str == ".git" || name_str == ".noj-test" || name_str == "node_modules" {
            continue;
        }
        let path = entry.path();
        let ft = entry
            .file_type()
            .map_err(|e| CollectionError::Io(e.to_string()))?;
        if ft.is_dir() {
            scan_dir_recursive(root, &path, out)?;
        } else if ft.is_file() && (name_str.ends_with(".yml") || name_str.ends_with(".yaml")) {
            let content =
                std::fs::read_to_string(&path).map_err(|e| CollectionError::Io(e.to_string()))?;
            let rel = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            for f in SecretScanner.scan_text(&content) {
                out.push(WorkspaceSecretFinding {
                    rel_path: rel.clone(),
                    rule_id: f.rule_id,
                    label: f.label,
                    severity: f.severity,
                });
            }
        }
    }
    Ok(())
}

fn normalize_rel(p: &str) -> String {
    p.replace('\\', "/").trim().trim_matches('/').to_owned()
}

fn strip_container_filename(rel: &str) -> &str {
    rel.strip_suffix("/folder.yml")
        .or_else(|| rel.strip_suffix("/collection.yml"))
        .unwrap_or(rel)
}

fn parent_rel_dir(rel: &str) -> String {
    let norm = normalize_rel(rel);
    match norm.rsplit_once('/') {
        Some((parent, _)) => parent.to_owned(),
        None => String::new(),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::sync::Mutex;
    use std::time::Instant;

    #[derive(Default)]
    struct MemRepo {
        requests: Mutex<BTreeMap<String, ApiRequestFile>>,
        moved: Mutex<Vec<(String, String)>>,
    }

    impl ApiCollectionRepo for MemRepo {
        fn save_collection(
            &self,
            dir_name: &str,
            _col: &ApiCollectionFile,
        ) -> Result<String, String> {
            Ok(format!("collections/{dir_name}/collection.yml"))
        }
        fn load_collection(&self, rel_path: &str) -> Result<ApiCollectionFile, String> {
            Err(format!("missing collection {rel_path}"))
        }
        fn save_folder(&self, rel_dir: &str, _folder: &ApiFolderFile) -> Result<String, String> {
            Ok(format!("{rel_dir}/folder.yml"))
        }
        fn load_folder(&self, rel_path: &str) -> Result<ApiFolderFile, String> {
            Err(format!("missing folder {rel_path}"))
        }
        fn save_request(
            &self,
            rel_dir: &str,
            slug_hint: &str,
            req: &ApiRequestFile,
        ) -> Result<String, String> {
            let slug = slug_hint.to_ascii_lowercase().replace(' ', "-");
            let path = format!("{rel_dir}/{slug}.request.yml");
            self.requests
                .lock()
                .unwrap()
                .insert(path.clone(), req.clone());
            Ok(path)
        }
        fn load_request(&self, rel_path: &str) -> Result<ApiRequestFile, String> {
            self.requests
                .lock()
                .unwrap()
                .get(rel_path)
                .cloned()
                .ok_or_else(|| format!("not found: {rel_path}"))
        }
        fn delete_path(&self, rel_path: &str) -> Result<(), String> {
            self.requests.lock().unwrap().remove(rel_path);
            Ok(())
        }
        fn move_path(&self, from_rel: &str, to_dir_rel: &str) -> Result<String, String> {
            self.moved
                .lock()
                .unwrap()
                .push((from_rel.to_owned(), to_dir_rel.to_owned()));
            Ok(format!("{to_dir_rel}/moved"))
        }
    }

    #[test]
    fn move_item_rejects_folder_into_self_or_descendant() {
        let repo = MemRepo::default();
        let err_self = move_item(
            &repo,
            "collections/shop/auth",
            "collections/shop/auth",
            true,
        )
        .unwrap_err();
        assert!(matches!(err_self, CollectionError::InvalidMove { .. }));

        let err_desc = move_item(
            &repo,
            "collections/shop/auth/folder.yml",
            "collections/shop/auth/oauth/tokens",
            true,
        )
        .unwrap_err();
        assert!(matches!(err_desc, CollectionError::InvalidMove { .. }));

        // Sibling move is allowed.
        let ok = move_item(
            &repo,
            "collections/shop/auth",
            "collections/shop/billing",
            true,
        )
        .unwrap();
        assert_eq!(ok, "collections/shop/billing/moved");
    }

    #[test]
    fn duplicate_and_clone_request() {
        let repo = MemRepo::default();
        let req = ApiRequestFile::new("r1", "Get Users", "GET", "https://api.example.com/users");
        let path = save_request(&repo, "collections/core", "get-users", &req).unwrap();

        let (dup, dup_path) = duplicate_request(&repo, &path, "r2").unwrap();
        assert_eq!(dup.id, "r2");
        assert_eq!(dup.name, "Get Users (Copy)");
        assert!(dup_path.starts_with("collections/core/"));

        let (cloned, clone_path) =
            clone_to_collection(&repo, &path, "collections/other", "r3").unwrap();
        assert_eq!(cloned.id, "r3");
        assert!(clone_path.starts_with("collections/other/"));
    }

    #[test]
    fn delete_impact_counts_nested_folders_and_requests() {
        let folder = FolderIndexItem {
            id: "f1".into(),
            name: "Root".into(),
            rel_path: "collections/c/f1/folder.yml".into(),
            order: vec![],
            requests: vec![RequestIndexItem {
                id: "r1".into(),
                name: "Req 1".into(),
                method: "GET".into(),
                url: "https://example.com/1".into(),
                rel_path: "collections/c/f1/r1.request.yml".into(),
            }],
            folders: vec![FolderIndexItem {
                id: "f2".into(),
                name: "Sub".into(),
                rel_path: "collections/c/f1/f2/folder.yml".into(),
                order: vec![],
                folders: vec![],
                requests: vec![
                    RequestIndexItem {
                        id: "r2".into(),
                        name: "Req 2".into(),
                        method: "POST".into(),
                        url: "https://example.com/2".into(),
                        rel_path: "collections/c/f1/f2/r2.request.yml".into(),
                    },
                    RequestIndexItem {
                        id: "r3".into(),
                        name: "Req 3".into(),
                        method: "DELETE".into(),
                        url: "https://example.com/3".into(),
                        rel_path: "collections/c/f1/f2/r3.request.yml".into(),
                    },
                ],
            }],
        };

        let impact = delete_impact_counts(&folder);
        assert_eq!(impact.folder_count, 1);
        assert_eq!(impact.request_count, 3);
    }

    #[test]
    fn filter_index_handles_2000_requests_under_200ms() {
        let mut collections = Vec::new();
        for c in 0..20 {
            let mut requests = Vec::with_capacity(100);
            for r in 0..100 {
                let idx = c * 100 + r;
                let url = if idx == 1337 {
                    "https://api.example.com/v2/needle-invoice".to_owned()
                } else {
                    format!("https://api.example.com/v2/items/{idx}")
                };
                requests.push(RequestIndexItem {
                    id: format!("req-{idx}"),
                    name: format!("Request {idx}"),
                    method: if idx % 2 == 0 { "GET" } else { "POST" }.to_owned(),
                    url,
                    rel_path: format!("collections/col-{c}/req-{idx}.request.yml"),
                });
            }
            collections.push(CollectionIndexItem {
                id: format!("col-{c}"),
                name: format!("Collection {c}"),
                rel_path: format!("collections/col-{c}/collection.yml"),
                order: vec![],
                folders: vec![],
                requests,
            });
        }
        let index = WorkspaceIndex { collections };
        assert_eq!(index.total_requests(), 2000);

        let start = Instant::now();
        let filtered = filter_index(&index, "NEEDLE-INVOICE");
        let elapsed = start.elapsed();

        assert_eq!(filtered.total_requests(), 1);
        assert_eq!(filtered.collections[0].requests[0].id, "req-1337");
        assert!(
            elapsed.as_millis() < 200,
            "filter_index took {}ms (budget < 200ms)",
            elapsed.as_millis()
        );
    }

    #[test]
    fn scan_workspace_for_secrets_detects_leaked_key() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("collections/demo")).unwrap();
        std::fs::write(
            dir.path().join("collections/demo/leak.request.yml"),
            "name: Leak\nurl: https://api.example.com\nheader: AKIAIOSFODNN7EXAMPLE\n",
        )
        .unwrap();
        std::fs::create_dir_all(dir.path().join(".noj-test")).unwrap();
        std::fs::write(
            dir.path().join(".noj-test/ignored.yml"),
            "key: AKIAIOSFODNN7EXAMPLE\n",
        )
        .unwrap();

        let findings = scan_workspace_for_secrets(dir.path()).unwrap();
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].rel_path, "collections/demo/leak.request.yml");
        assert_eq!(findings[0].rule_id, "aws-access-key");
    }
}
