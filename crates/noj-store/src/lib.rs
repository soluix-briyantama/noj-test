//! Workspace files and SQLite persistence.

pub mod api_db;
pub mod api_drafts;
pub mod api_env_store;
pub mod api_history;
pub mod api_tabs;
pub mod api_workspace;
pub mod app_settings;
pub mod archive;
pub mod atomic;
pub mod auth_persistence;
pub mod backup;
pub mod baselines;
pub mod batch;
pub mod clock;
pub mod data;
pub mod data_location;
pub mod drafts;
pub mod elements;
pub mod environments;
pub mod error;
pub mod fs;
pub mod history;
pub mod ids;
pub mod lock;
pub mod manifest;
pub mod path;
pub mod purge;
pub mod recent;
pub mod registry;
pub mod reports;
pub mod secrets;
pub mod secrets_backup;
pub mod secrets_vault;
pub mod session;
pub mod signature_profiles;
pub mod signature_secrets;
pub mod spool;
pub mod state_dir;
pub mod suites;
pub mod test_files;
pub mod trust;
pub mod watch;
pub mod xlsx;
pub mod yaml;

pub use api_db::{
    open_workspace_db, reset_workspace_db, with_wal_retry, workspace_db_path, WORKSPACE_DB_FILE,
};
pub use api_drafts::{ApiDraftRecord, ApiDraftStore};
pub use api_env_store::{save_environment_initial_only, ApiEnvCurrentStore};
pub use api_history::{
    escape_fts5_query, ApiHistoryEntry, ApiHistoryStore, HistoryPrunePolicy, HistoryPruneReport,
    HistorySearchQuery, DEFAULT_HISTORY_MAX_AGE_DAYS, DEFAULT_HISTORY_MAX_BYTES,
    DEFAULT_HISTORY_MAX_ENTRIES,
};
pub use api_tabs::{
    clear_tab_session, load_tab_session, save_tab_session, TabSessionItem, TabSessionState,
};
pub use api_workspace::{
    serialize_api_yaml_checked, ApiCollectionIndex, ApiFolderIndex, ApiRequestMeta,
    ApiWorkspaceIndex, ApiWorkspaceRepo, COLLECTIONS_DIR, COLLECTION_FILE, FOLDER_FILE,
    REQUEST_EXT, REQUEST_SUFFIX,
};
pub use app_settings::{AppSettings, AppSettingsStore};
pub use archive::{
    commit_import_report, detect_conflicts, export_workspace_zip, import_workspace_zip,
    preview_workspace_zip, ImportCommitSummary, ZipExportSummary, ZipImportSummary, ZipPreview,
};
pub use atomic::{atomic_write, clean_stale_temps, TEMP_SUFFIX};
pub use auth_persistence::{delete_auth_secrets, load_auth_secrets, save_auth_secrets};
pub use backup::{
    backup_workspace, run_forward_migrations, MigrationOutcome, MigrationRegistry, SchemaMigration,
    BACKUPS_DIR,
};
pub use baselines::{delete_baseline, list_baselines, read_baseline, save_baseline, BASELINES_DIR};
pub use batch::{AtomicBatchWriter, BatchOp};
pub use clock::SystemClock;
pub use data::load_data_file;
pub use data_location::{
    relocate_data_dir, sweep_orphan_spools, RelocationSummary, SpoolSweepSummary,
};
pub use drafts::RecorderDraft;
pub use elements::{
    delete_element, element_keys, list_elements, load_element_source, read_element_file,
    save_element, FsElementSource, StoredElement, ELEMENTS_DIR,
};
pub use environments::{
    delete_environment, list_environments, read_environment, save_environment, ENVIRONMENTS_DIR,
};
pub use error::StoreError;
pub use fs::StdFileSystem;
pub use history::{
    ElementHealth, HealProposal, HistoryCursor, HistoryFilter, HistoryPage, HistoryWriter,
    LaunchedFrom, PruneReport, RunDetail, RunKind, RunMeta, RunRecorder, RunRow, RunTestDetail,
    RunTestRow, SqliteHistoryStore, SuiteRecorder, DEFAULT_KEEP_RUNS,
};
pub use ids::{new_run_id, new_test_id, new_workspace_id};
pub use lock::{WorkspaceWriteLock, DEFAULT_LOCK_TTL, WORKSPACE_LOCK_FILE};
pub use manifest::{create_layout, read_manifest, ManifestLoad, LAYOUT_DIRS, MANIFEST_FILE};
pub use path::{normalize_workspace_rel_path, WorkspacePath, WorkspaceRoot};
pub use purge::{purge_all_local_data, PurgeSummary};
pub use recent::{RecentEntry, RecentWorkspaces, MAX_RECENT_WORKSPACES};
pub use registry::{hash_bytes, FileRegistry};
pub use reports::{export_report, render_report, ReportFormat};
pub use secrets::{
    auth_secret_key, ChainSecretStore, EnvSecretStore, KeyringSecretStore, MemorySecretStore,
    KEYRING_INLINE_LIMIT,
};
pub use secrets_backup::{
    export_encrypted_backup, export_encrypted_backup_with_iterations, import_encrypted_backup,
    SECRET_BACKUP_FORMAT, SECRET_BACKUP_VERSION,
};
pub use secrets_vault::{
    PassphraseVaultStore, DEFAULT_PBKDF2_ITERATIONS, VAULT_FILE_NAME, VAULT_KDF, VAULT_VERSION,
};
pub use session::{
    Deps, HistoryStatus, OpenWorkspace, ProfileSave, ReadOnly, RunSnapshot, TestView, WorkspaceInfo,
};
pub use signature_profiles::{
    SignatureProfilePage, SignatureProfileRepo, SignatureProfileSummary, SIGNATURES_DIR,
    SIGNATURES_SUBDIR, SIGNATURE_PROFILE_SUFFIX,
};
pub use signature_secrets::{
    delete_signature_private_key, import_signature_private_key, load_signature_private_key,
    signature_secret_key, SignatureKeyMeta, SIG_SECRET_SCOPE,
};
pub use spool::{
    ResponseSpool, ResponseSpoolWriter, SpoolFinish, SpoolPage, SPOOL_THRESHOLD_BYTES,
};
pub use state_dir::{ensure_state_dir, STATE_DIR};
pub use suites::{
    delete_suite, list_suites, read_suite, resolve_suite_tests, save_suite, SUITES_DIR,
};
pub use test_files::{
    call_graph, callee_info, create_test_file, list_tests, read_test, write_test, FsTestSource,
    TestLoad, TestSummary, TESTS_DIR,
};
pub use trust::{scan_workspace_scripts, ScriptLocation, ScriptScan, WorkspaceTrustStore};
pub use watch::{ChangeKind, ChangeSink, WorkspaceChange, WorkspaceWatcher};
pub use yaml::{from_yaml, to_yaml};
