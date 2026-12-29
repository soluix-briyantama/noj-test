//! Deterministic YAML repository for signature profiles (`collections/_signatures/<slug>.sig.yml`, `#852`).

use std::collections::BTreeSet;
use std::path::Path;

use noj_core::api::naming::safe_filename;
use noj_core::api::signing::{
    SignatureAlgorithm, SignatureAttachment, SignatureProfileFile, SIGNATURE_PROFILE_SCHEMA_VERSION,
};
use noj_core::FileSystem;
use serde::{Deserialize, Serialize};

use crate::api_workspace::{
    serialize_api_yaml_checked, COLLECTIONS_DIR, COLLECTION_FILE, FOLDER_FILE, REQUEST_SUFFIX,
};
use crate::atomic::atomic_write;
use crate::error::StoreError;
use crate::path::{WorkspacePath, WorkspaceRoot};
use crate::yaml::from_yaml;

pub const SIGNATURES_SUBDIR: &str = "_signatures";
pub const SIGNATURES_DIR: &str = "collections/_signatures";
pub const SIGNATURE_PROFILE_SUFFIX: &str = ".sig.yml";

/// Lightweight summary returned by `SignatureProfileRepo::list_profiles`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SignatureProfileSummary {
    pub id: String,
    pub name: String,
    pub description: String,
    pub algorithm_kind: String,
}

/// Cursor-paginated page of signature profile summaries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SignatureProfilePage {
    pub items: Vec<SignatureProfileSummary>,
    pub next_cursor: Option<String>,
}

#[derive(Deserialize)]
struct AttachmentProbe {
    #[serde(default)]
    signature: SignatureAttachment,
}

/// Deterministic YAML repository for signature profiles under `collections/_signatures/`.
#[derive(Debug, Default, Clone, Copy)]
pub struct SignatureProfileRepo;

impl SignatureProfileRepo {
    pub fn new() -> Self {
        Self
    }

    /// Lists signature profiles in deterministic ascending `id` order with cursor pagination.
    pub fn list_profiles(
        fs: &dyn FileSystem,
        root: &WorkspaceRoot,
        cursor: Option<&str>,
        limit: usize,
    ) -> Result<SignatureProfilePage, StoreError> {
        if limit == 0 {
            return Ok(SignatureProfilePage {
                items: Vec::new(),
                next_cursor: None,
            });
        }

        let dir_wp = root.resolve(SIGNATURES_DIR)?;
        if !fs.is_dir(dir_wp.abs()) {
            return Ok(SignatureProfilePage {
                items: Vec::new(),
                next_cursor: None,
            });
        }

        let mut profiles = Vec::new();
        for entry in read_dir_sorted(fs, dir_wp.abs())? {
            if entry.is_dir || !entry.name.ends_with(SIGNATURE_PROFILE_SUFFIX) {
                continue;
            }
            let rel = format!("{SIGNATURES_DIR}/{}", entry.name);
            let wp = root.resolve(&rel)?;
            let profile = read_profile_file(fs, &wp)?;
            profiles.push(profile_to_summary(&profile));
        }

        profiles.sort_by(|a, b| a.id.cmp(&b.id));

        let filtered: Vec<SignatureProfileSummary> = match cursor {
            Some(c) if !c.is_empty() => profiles
                .into_iter()
                .filter(|item| item.id.as_str() > c)
                .collect(),
            _ => profiles,
        };

        let has_more = filtered.len() > limit;
        let items: Vec<SignatureProfileSummary> = filtered.into_iter().take(limit).collect();
        let next_cursor = if has_more {
            items.last().map(|item| item.id.clone())
        } else {
            None
        };

        Ok(SignatureProfilePage { items, next_cursor })
    }

    /// Loads a single signature profile by `id`.
    pub fn get_profile(
        fs: &dyn FileSystem,
        root: &WorkspaceRoot,
        id: &str,
    ) -> Result<SignatureProfileFile, StoreError> {
        validate_profile_id(id)?;
        let Some((_wp, profile)) = find_profile_by_id(fs, root, id)? else {
            return Err(StoreError::SignatureProfileNotFound {
                profile_id: id.to_owned(),
            });
        };
        Ok(profile)
    }

    /// Creates a new signature profile, rejecting duplicate `id`s and any plaintext secret leaks.
    pub fn create_profile(
        fs: &dyn FileSystem,
        root: &WorkspaceRoot,
        profile: &SignatureProfileFile,
    ) -> Result<SignatureProfileFile, StoreError> {
        validate_profile_for_write(profile)?;
        if find_profile_by_id(fs, root, &profile.id)?.is_some() {
            return Err(StoreError::SignatureProfileConflict {
                profile_id: profile.id.clone(),
            });
        }

        let wp = canonical_profile_path(root, &profile.id)?;
        if fs.is_file(wp.abs()) {
            return Err(StoreError::SignatureProfileConflict {
                profile_id: profile.id.clone(),
            });
        }

        let yaml = serialize_api_yaml_checked(wp.rel(), profile, &[])?;
        atomic_write(fs, wp.abs(), yaml.as_bytes())?;
        Ok(profile.clone())
    }

    /// Updates an existing signature profile, rejecting missing `id`s and plaintext secret leaks.
    pub fn update_profile(
        fs: &dyn FileSystem,
        root: &WorkspaceRoot,
        profile: &SignatureProfileFile,
    ) -> Result<SignatureProfileFile, StoreError> {
        validate_profile_for_write(profile)?;
        let Some((wp, _existing)) = find_profile_by_id(fs, root, &profile.id)? else {
            return Err(StoreError::SignatureProfileNotFound {
                profile_id: profile.id.clone(),
            });
        };

        let yaml = serialize_api_yaml_checked(wp.rel(), profile, &[])?;
        atomic_write(fs, wp.abs(), yaml.as_bytes())?;
        Ok(profile.clone())
    }

    /// Deletes a signature profile if no collection, folder, or request under `collections/`
    /// currently references it via `SignatureAttachment::Profile { profile_id }`.
    pub fn delete_profile(
        fs: &dyn FileSystem,
        root: &WorkspaceRoot,
        id: &str,
    ) -> Result<(), StoreError> {
        validate_profile_id(id)?;
        let Some((wp, _existing)) = find_profile_by_id(fs, root, id)? else {
            return Err(StoreError::SignatureProfileNotFound {
                profile_id: id.to_owned(),
            });
        };

        let attached_to = find_attached_references(fs, root, id)?;
        if !attached_to.is_empty() {
            return Err(StoreError::SignatureProfileInUse {
                profile_id: id.to_owned(),
                attached_to,
            });
        }

        fs.remove_file(wp.abs())
            .map_err(|e| StoreError::io(wp.abs(), e))?;
        Ok(())
    }
}

fn validate_profile_id(id: &str) -> Result<(), StoreError> {
    let trimmed = id.trim();
    if trimmed.is_empty()
        || trimmed != id
        || id.contains('/')
        || id.contains('\\')
        || id.contains("..")
    {
        return Err(StoreError::InvalidArgument(format!(
            "invalid signature profile id '{id}'"
        )));
    }
    Ok(())
}

fn validate_profile_for_write(profile: &SignatureProfileFile) -> Result<(), StoreError> {
    validate_profile_id(&profile.id)?;
    if profile.name.trim().is_empty() {
        return Err(StoreError::InvalidArgument(
            "signature profile name must not be empty".to_owned(),
        ));
    }
    check_schema_version(&profile.id, profile.schema_version)
}

fn check_schema_version(rel_path: &str, found: u32) -> Result<(), StoreError> {
    if found > SIGNATURE_PROFILE_SCHEMA_VERSION {
        return Err(StoreError::UnsupportedSchemaVersion {
            path: rel_path.to_owned(),
            found,
            supported: SIGNATURE_PROFILE_SCHEMA_VERSION,
        });
    }
    Ok(())
}

fn canonical_profile_path(root: &WorkspaceRoot, id: &str) -> Result<WorkspacePath, StoreError> {
    let slug = safe_filename(id);
    root.resolve(&format!(
        "{SIGNATURES_DIR}/{slug}{SIGNATURE_PROFILE_SUFFIX}"
    ))
}

fn read_profile_file(
    fs: &dyn FileSystem,
    wp: &WorkspacePath,
) -> Result<SignatureProfileFile, StoreError> {
    let bytes = fs.read(wp.abs()).map_err(|e| StoreError::io(wp.abs(), e))?;
    let text = String::from_utf8(bytes).map_err(|e| StoreError::Corrupt {
        path: wp.abs().to_path_buf(),
        message: format!("invalid UTF-8: {e}"),
    })?;
    let profile: SignatureProfileFile = from_yaml(wp.rel(), &text)?;
    check_schema_version(wp.rel(), profile.schema_version)?;
    Ok(profile)
}

fn find_profile_by_id(
    fs: &dyn FileSystem,
    root: &WorkspaceRoot,
    id: &str,
) -> Result<Option<(WorkspacePath, SignatureProfileFile)>, StoreError> {
    let canonical = canonical_profile_path(root, id)?;
    if fs.is_file(canonical.abs()) {
        let loaded = read_profile_file(fs, &canonical)?;
        if loaded.id == id {
            return Ok(Some((canonical, loaded)));
        }
    }

    let dir_wp = root.resolve(SIGNATURES_DIR)?;
    if !fs.is_dir(dir_wp.abs()) {
        return Ok(None);
    }

    for entry in read_dir_sorted(fs, dir_wp.abs())? {
        if entry.is_dir || !entry.name.ends_with(SIGNATURE_PROFILE_SUFFIX) {
            continue;
        }
        let rel = format!("{SIGNATURES_DIR}/{}", entry.name);
        let wp = root.resolve(&rel)?;
        let loaded = read_profile_file(fs, &wp)?;
        if loaded.id == id {
            return Ok(Some((wp, loaded)));
        }
    }

    Ok(None)
}

fn profile_to_summary(profile: &SignatureProfileFile) -> SignatureProfileSummary {
    let algorithm_kind = match &profile.spec.algorithm {
        SignatureAlgorithm::Hmac { .. } => "hmac",
        SignatureAlgorithm::RsaPkcs1v15 { .. } => "rsaPkcs1v15",
        SignatureAlgorithm::Custom { .. } => "custom",
    };
    SignatureProfileSummary {
        id: profile.id.clone(),
        name: profile.name.clone(),
        description: profile.description.clone().unwrap_or_default(),
        algorithm_kind: algorithm_kind.to_owned(),
    }
}

fn is_attachment_yaml_file(name: &str) -> bool {
    name == COLLECTION_FILE
        || name == "_collection.yml"
        || name == FOLDER_FILE
        || name == "_folder.yml"
        || name.ends_with(REQUEST_SUFFIX)
        || name.ends_with(".req.yml")
}

fn find_attached_references(
    fs: &dyn FileSystem,
    root: &WorkspaceRoot,
    profile_id: &str,
) -> Result<Vec<String>, StoreError> {
    let collections_wp = root.resolve(COLLECTIONS_DIR)?;
    if !fs.is_dir(collections_wp.abs()) {
        return Ok(Vec::new());
    }

    let mut attached = BTreeSet::new();
    scan_dir_for_profile_refs(
        fs,
        collections_wp.abs(),
        COLLECTIONS_DIR,
        profile_id,
        &mut attached,
    )?;
    Ok(attached.into_iter().collect())
}

fn scan_dir_for_profile_refs(
    fs: &dyn FileSystem,
    dir_abs: &Path,
    dir_rel: &str,
    profile_id: &str,
    attached: &mut BTreeSet<String>,
) -> Result<(), StoreError> {
    for entry in read_dir_sorted(fs, dir_abs)? {
        if entry.is_dir {
            if dir_rel == COLLECTIONS_DIR && entry.name == SIGNATURES_SUBDIR {
                continue;
            }
            let sub_rel = format!("{dir_rel}/{}", entry.name);
            scan_dir_for_profile_refs(
                fs,
                &dir_abs.join(&entry.name),
                &sub_rel,
                profile_id,
                attached,
            )?;
            continue;
        }

        if !is_attachment_yaml_file(&entry.name) {
            continue;
        }

        let file_abs = dir_abs.join(&entry.name);
        let file_rel = format!("{dir_rel}/{}", entry.name);
        let bytes = fs
            .read(&file_abs)
            .map_err(|e| StoreError::io(&file_abs, e))?;
        let Ok(text) = String::from_utf8(bytes) else {
            continue;
        };
        let Ok(probe) = from_yaml::<AttachmentProbe>(&file_rel, &text) else {
            continue;
        };
        if matches!(
            probe.signature,
            SignatureAttachment::Profile { profile_id: ref pid } if pid == profile_id
        ) {
            attached.insert(file_rel);
        }
    }
    Ok(())
}

struct SortedEntry {
    name: String,
    is_dir: bool,
}

fn read_dir_sorted(fs: &dyn FileSystem, dir: &Path) -> Result<Vec<SortedEntry>, StoreError> {
    let mut entries: Vec<SortedEntry> = fs
        .read_dir(dir)
        .map_err(|e| StoreError::io(dir, e))?
        .into_iter()
        .map(|e| SortedEntry {
            name: e.name,
            is_dir: e.is_dir,
        })
        .collect();
    entries.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(entries)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use noj_core::api::schema::{ApiCollectionFile, ApiFolderFile, ApiRequestFile};
    use noj_core::api::secrets::SecretRef;
    use noj_core::api::signing::{
        ComponentSource, HashAlgo, HmacKeyEncoding, NonceConfig, RsaHashAlgo, SignatureAlgorithm,
        SignatureAttachment, SignatureEncoding, SignaturePlacement, SignatureProfileFile,
        SignatureProfileSpec, SigningComponent, TimestampConfig, TrailingNewline,
    };
    use tempfile::TempDir;

    use crate::api_workspace::ApiWorkspaceRepo;
    use crate::fs::StdFileSystem;

    use super::*;

    fn setup_workspace() -> (TempDir, WorkspaceRoot) {
        let dir = TempDir::new().unwrap();
        let root = WorkspaceRoot::open(dir.path()).unwrap();
        (dir, root)
    }

    fn sample_profile(id: &str, name: &str) -> SignatureProfileFile {
        let spec = SignatureProfileSpec {
            algorithm: SignatureAlgorithm::Hmac {
                hash: HashAlgo::Sha256,
                secret_ref: SecretRef::scoped("hmac_key", "sig"),
                key_encoding: HmacKeyEncoding::PlainText,
            },
            components: vec![
                SigningComponent::new(ComponentSource::Method).with_label("method"),
                SigningComponent::new(ComponentSource::Path),
            ],
            separator: "\n".to_owned(),
            trailing_newline: TrailingNewline::None,
            output_encoding: SignatureEncoding::HexLower,
            placements: vec![SignaturePlacement::Header {
                name: "X-Signature".to_owned(),
            }],
            timestamp: TimestampConfig::default(),
            nonce: NonceConfig::default(),
        };
        let mut p = SignatureProfileFile::new(id, name, spec);
        p.description = Some(format!("Profile {name}"));
        p
    }

    #[test]
    fn signature_profile_crud_and_cursor_pagination() {
        let (_dir, root) = setup_workspace();
        let fs = &StdFileSystem;

        // Empty list before directory exists
        let empty = SignatureProfileRepo::list_profiles(fs, &root, None, 10).unwrap();
        assert!(empty.items.is_empty());
        assert_eq!(empty.next_cursor, None);

        // Create 3 profiles out of alphabetical order
        let p_c = sample_profile("prof-c", "Gamma");
        let mut p_a = sample_profile("prof-a", "Alpha");
        p_a.spec.algorithm = SignatureAlgorithm::RsaPkcs1v15 {
            hash: RsaHashAlgo::Sha256,
            private_key_ref: SecretRef::scoped("rsa_key", "sig"),
        };
        let p_b = sample_profile("prof-b", "Beta");

        SignatureProfileRepo::create_profile(fs, &root, &p_c).unwrap();
        SignatureProfileRepo::create_profile(fs, &root, &p_a).unwrap();
        SignatureProfileRepo::create_profile(fs, &root, &p_b).unwrap();

        // Duplicate ID rejected
        let dup_err = SignatureProfileRepo::create_profile(fs, &root, &p_a).unwrap_err();
        assert!(matches!(
            dup_err,
            StoreError::SignatureProfileConflict { ref profile_id } if profile_id == "prof-a"
        ));

        // Cursor pagination (page size 2 -> [prof-a, prof-b], then [prof-c])
        let page1 = SignatureProfileRepo::list_profiles(fs, &root, None, 2).unwrap();
        assert_eq!(page1.items.len(), 2);
        assert_eq!(page1.items[0].id, "prof-a");
        assert_eq!(page1.items[0].algorithm_kind, "rsaPkcs1v15");
        assert_eq!(page1.items[1].id, "prof-b");
        assert_eq!(page1.items[1].algorithm_kind, "hmac");
        assert_eq!(page1.next_cursor.as_deref(), Some("prof-b"));

        let page2 = SignatureProfileRepo::list_profiles(fs, &root, page1.next_cursor.as_deref(), 2)
            .unwrap();
        assert_eq!(page2.items.len(), 1);
        assert_eq!(page2.items[0].id, "prof-c");
        assert_eq!(page2.next_cursor, None);

        // Get + Update + Delete
        let loaded = SignatureProfileRepo::get_profile(fs, &root, "prof-b").unwrap();
        assert_eq!(loaded, p_b);

        let mut updated = loaded;
        updated.name = "Beta Renamed".to_owned();
        SignatureProfileRepo::update_profile(fs, &root, &updated).unwrap();
        let reloaded = SignatureProfileRepo::get_profile(fs, &root, "prof-b").unwrap();
        assert_eq!(reloaded.name, "Beta Renamed");

        // Missing ID rejected on update and get
        let missing = sample_profile("prof-missing", "Missing");
        assert!(matches!(
            SignatureProfileRepo::update_profile(fs, &root, &missing),
            Err(StoreError::SignatureProfileNotFound { .. })
        ));
        assert!(matches!(
            SignatureProfileRepo::get_profile(fs, &root, "prof-missing"),
            Err(StoreError::SignatureProfileNotFound { .. })
        ));

        SignatureProfileRepo::delete_profile(fs, &root, "prof-b").unwrap();
        assert!(matches!(
            SignatureProfileRepo::get_profile(fs, &root, "prof-b"),
            Err(StoreError::SignatureProfileNotFound { .. })
        ));
    }

    #[test]
    fn signature_profile_resave_produces_byte_identical_yaml() {
        let (_dir, root) = setup_workspace();
        let fs = &StdFileSystem;
        let profile = sample_profile("bi-snap-sym", "BI SNAP Symmetric");

        SignatureProfileRepo::create_profile(fs, &root, &profile).unwrap();
        let path = root
            .resolve("collections/_signatures/bi-snap-sym.sig.yml")
            .unwrap();
        let bytes_before = fs.read(path.abs()).unwrap();

        let reloaded = SignatureProfileRepo::get_profile(fs, &root, "bi-snap-sym").unwrap();
        SignatureProfileRepo::update_profile(fs, &root, &reloaded).unwrap();
        let bytes_after = fs.read(path.abs()).unwrap();

        assert_eq!(bytes_before, bytes_after);
    }

    #[test]
    fn signature_profile_rejects_plaintext_pem_secret_leak() {
        let (_dir, root) = setup_workspace();
        let fs = &StdFileSystem;
        let mut profile = sample_profile("leaky-prof", "Leaky");
        profile.description = Some(
            "-----BEGIN PRIVATE KEY-----\nMIIEvgIBADANBgkqhkiG9w0BAQE\n-----END PRIVATE KEY-----"
                .to_owned(),
        );

        let err = SignatureProfileRepo::create_profile(fs, &root, &profile).unwrap_err();
        assert!(matches!(err, StoreError::SecretLeakDetected { .. }));
    }

    #[test]
    fn signature_profile_delete_blocked_when_attached_to_collection_folder_or_request() {
        let (_dir, root) = setup_workspace();
        let fs = &StdFileSystem;
        let repo = ApiWorkspaceRepo::new();

        let profile = sample_profile("in-use-prof", "In Use");
        SignatureProfileRepo::create_profile(fs, &root, &profile).unwrap();

        let mut col = ApiCollectionFile::new("col-1", "Payments");
        col.signature = SignatureAttachment::Profile {
            profile_id: "in-use-prof".to_owned(),
        };
        repo.save_collection(&root, "payments", &col, &[]).unwrap();

        let mut folder = ApiFolderFile::new("fld-1", "Transfers");
        folder.signature = SignatureAttachment::Profile {
            profile_id: "in-use-prof".to_owned(),
        };
        repo.save_folder(&root, "collections/payments/transfers", &folder, &[])
            .unwrap();

        let mut req = ApiRequestFile::new("req-1", "Create VA", "POST", "https://api.example/va");
        req.signature = SignatureAttachment::Profile {
            profile_id: "in-use-prof".to_owned(),
        };
        repo.save_request(
            &root,
            "collections/payments/transfers",
            "create-va",
            &req,
            &[],
        )
        .unwrap();

        let err = SignatureProfileRepo::delete_profile(fs, &root, "in-use-prof").unwrap_err();
        match err {
            StoreError::SignatureProfileInUse {
                profile_id,
                attached_to,
            } => {
                assert_eq!(profile_id, "in-use-prof");
                assert_eq!(
                    attached_to,
                    vec![
                        "collections/payments/collection.yml".to_owned(),
                        "collections/payments/transfers/create-va.request.yml".to_owned(),
                        "collections/payments/transfers/folder.yml".to_owned(),
                    ]
                );
            }
            other => panic!("expected SignatureProfileInUse, got {other:?}"),
        }
    }
}
