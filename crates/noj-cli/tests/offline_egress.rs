//! Offline & zero-egress startup E2E (#696, #697) and SQLite/YAML canary binary-scan (#711).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;

use noj_core::api::{
    ApiCollectionFile, ApiKeyPlacement, ApiRequestFile, ApiVarScope, AuthConfig, BasicCharset,
    DefaultOutboundPolicy, KeyValueRow, NetworkPurpose, OutboundDecision, OutboundPolicy,
    RequestBodySpec, SecretRef,
};
use noj_core::testcase::{ActionKind, Step};
use noj_core::{EnvironmentFile, WorkspaceId};
use noj_engine::api::history::{
    mask_and_record_history, HistoryRecordInput, HistoryRecordOptions, HistorySink,
    MaskedHistoryRecord,
};
use noj_engine::api::pipeline::{prepare_send, FullSendInput};
use noj_store::{
    open_workspace_db, workspace_db_path, ApiHistoryEntry, ApiHistoryStore, ApiWorkspaceRepo, Deps,
    OpenWorkspace, StdFileSystem, StoreError, SystemClock, WorkspaceRoot,
};

const CANARY_VAR: &str = "CANARY_VAR_SECRET_991";
const CANARY_BASIC: &str = "CANARY_BASIC_PASS_992";
const CANARY_BEARER: &str = "CANARY_BEARER_TOK_993";
const CANARY_APIKEY: &str = "CANARY_APIKEY_VAL_994";

const ALL_CANARIES: [&str; 4] = [CANARY_VAR, CANARY_BASIC, CANARY_BEARER, CANARY_APIKEY];

fn cli_bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_noj-cli"))
}

fn contains_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() || needle.len() > haystack.len() {
        return false;
    }
    haystack.windows(needle.len()).any(|w| w == needle)
}

fn assert_zero_canaries(surface: &str, bytes: &[u8]) {
    for canary in ALL_CANARIES {
        assert!(
            !contains_bytes(bytes, canary.as_bytes()),
            "canary secret '{canary}' leaked into surface '{surface}'"
        );
    }
}

fn scan_dir_files_recursive(dir: &Path) -> usize {
    let mut scanned = 0;
    if !dir.is_dir() {
        return 0;
    }
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            scanned += scan_dir_files_recursive(&path);
        } else {
            let bytes = std::fs::read(&path).unwrap();
            assert_zero_canaries(&path.display().to_string(), &bytes);
            scanned += 1;
        }
    }
    scanned
}

#[test]
fn cli_cold_start_offline_help_list_validate_zero_login_prompts() {
    let tmp = tempfile::tempdir().unwrap();
    let ws_id = WorkspaceId::parse("01ARZ3NDEKTSV4RRFFQ69G5FAW").unwrap();
    let deps = Deps {
        fs: Arc::new(StdFileSystem),
        clock: Arc::new(SystemClock),
    };
    let mut ws = OpenWorkspace::create(tmp.path(), "OfflineWs", ws_id, deps).unwrap();
    let mut tv = ws.create_test("offline-smoke").unwrap();
    let test = tv.test.as_mut().unwrap();
    test.steps = vec![Step {
        id: "s1".into(),
        action: ActionKind::Navigate,
        enabled: true,
        target: None,
        value: Some("about:blank".into()),
        options: None,
        optional: false,
        when: None,
        extra: Default::default(),
    }];
    ws.apply_edit(
        &tv.path,
        noj_core::EditCommand::AddStep {
            after: None,
            action: ActionKind::Navigate,
        },
    )
    .unwrap();
    ws.save_test(&tv.path).unwrap();

    let ws_str = tmp.path().to_str().unwrap();

    for args in [
        vec!["--help"],
        vec!["list", ws_str],
        vec!["validate", ws_str],
    ] {
        let out = cli_bin()
            .args(&args)
            .env("NO_PROXY", "*")
            .output()
            .expect("noj-cli should spawn");
        assert!(
            out.status.success(),
            "noj-cli {:?} failed: stderr={}",
            args,
            String::from_utf8_lossy(&out.stderr)
        );
        let combined = format!(
            "{}\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
        .to_ascii_lowercase();
        for forbidden in [
            "sign in",
            "log in",
            "login",
            "create account",
            "api key required",
        ] {
            assert!(
                !combined.contains(forbidden),
                "unexpected auth/login prompt '{forbidden}' in output for {args:?}"
            );
        }
    }
}

#[test]
fn offline_outbound_policy_allows_loopback_and_blocks_external() {
    let policy = DefaultOutboundPolicy {
        offline_mode: true,
        allow_update_check: false,
    };

    for host in ["127.0.0.1", "localhost", "::1", "[::1]"] {
        assert_eq!(
            policy.check(NetworkPurpose::ApiCall, host),
            OutboundDecision::Allow
        );
    }

    assert!(matches!(
        policy.check(NetworkPurpose::ApiCall, "api.example.com"),
        OutboundDecision::Deny { .. }
    ));
    assert!(matches!(
        policy.check(NetworkPurpose::UpdateCheck, "github.com"),
        OutboundDecision::Deny { .. }
    ));
}

struct FnHistorySink<F>(F);

impl<F> HistorySink for FnHistorySink<F>
where
    F: Fn(&MaskedHistoryRecord) -> Result<(), String>,
{
    fn record(&self, entry: &MaskedHistoryRecord) -> Result<(), String> {
        (self.0)(entry)
    }
}

#[test]
fn canary_secrets_zero_leak_in_sqlite_db_and_workspace_yaml() {
    let tmp = tempfile::tempdir().unwrap();
    let ws_id = WorkspaceId::parse("01ARZ3NDEKTSV4RRFFQ69G5FAW").unwrap();
    let deps = Deps {
        fs: Arc::new(StdFileSystem),
        clock: Arc::new(SystemClock),
    };
    let ws = OpenWorkspace::create(tmp.path(), "CanaryWs", ws_id, deps).unwrap();
    let root = WorkspaceRoot::open(tmp.path()).unwrap();

    // 1. Write masked history for all 4 canary types into real `.noj-test/noj-test.db`.
    let conn = RefCell::new(open_workspace_db(&root).unwrap());
    let sink = FnHistorySink(|entry: &MaskedHistoryRecord| {
        let mut guard = conn.borrow_mut();
        let row = ApiHistoryEntry {
            id: entry.id.clone(),
            method: entry.method.clone(),
            url: entry.url.clone(),
            status: entry.status,
            duration_ms: entry.duration_ms,
            request_headers_json: entry.request_headers_json.clone(),
            raw_request_masked: entry.raw_request_masked.clone(),
            response_headers_json: entry.response_headers_json.clone(),
            response_body_masked: entry.response_body_masked.clone(),
            response_size_bytes: entry.response_size_bytes,
            pinned: entry.pinned,
            created_at: entry.created_at.clone(),
            verification_json: None,
        };
        ApiHistoryStore::insert(&mut guard, &row).map_err(|e| e.to_string())
    });

    let scenarios: Vec<(&str, AuthConfig, BTreeMap<String, String>)> = vec![
        ("env-var", AuthConfig::None, BTreeMap::new()),
        (
            "basic",
            AuthConfig::Basic {
                username: "u".to_owned(),
                password_ref: SecretRef::new("basic_pass"),
                charset: BasicCharset::Utf8,
            },
            BTreeMap::from([("basic_pass".to_owned(), CANARY_BASIC.to_owned())]),
        ),
        (
            "bearer",
            AuthConfig::Bearer {
                token_ref: SecretRef::new("bearer_tok"),
                prefix: "Bearer".to_owned(),
            },
            BTreeMap::from([("bearer_tok".to_owned(), CANARY_BEARER.to_owned())]),
        ),
        (
            "apikey-header",
            AuthConfig::ApiKey {
                key: "X-Api-Key".to_owned(),
                value_ref: SecretRef::new("apikey_val"),
                placement: ApiKeyPlacement::Header,
            },
            BTreeMap::from([("apikey_val".to_owned(), CANARY_APIKEY.to_owned())]),
        ),
        (
            "apikey-query",
            AuthConfig::ApiKey {
                key: "api_key".to_owned(),
                value_ref: SecretRef::new("apikey_val"),
                placement: ApiKeyPlacement::Query,
            },
            BTreeMap::from([("apikey_val".to_owned(), CANARY_APIKEY.to_owned())]),
        ),
        (
            "apikey-cookie",
            AuthConfig::ApiKey {
                key: "session_key".to_owned(),
                value_ref: SecretRef::new("apikey_val"),
                placement: ApiKeyPlacement::Cookie,
            },
            BTreeMap::from([("apikey_val".to_owned(), CANARY_APIKEY.to_owned())]),
        ),
    ];

    for (label, auth, secret_values) in scenarios {
        let mut req = ApiRequestFile::new(
            format!("req-{label}"),
            format!("Req {label}"),
            "POST",
            "https://api.example.test/v1/items?secret={{env_secret}}",
        );
        req.headers = vec![KeyValueRow {
            key: "X-Env-Secret".to_owned(),
            value: "{{env_secret}}".to_owned(),
            enabled: true,
            description: None,
        }];
        req.body = RequestBodySpec::Json {
            raw: r#"{"secret":"{{env_secret}}"}"#.to_owned(),
        };

        let mut scope = ApiVarScope::default();
        scope
            .env_secrets
            .insert("env_secret".to_owned(), CANARY_VAR.to_owned());

        let prepared = prepare_send(&FullSendInput {
            request: req,
            scope,
            auth_resolved: auth,
            signature_resolved: None,
            secret_values,
            confirm_unresolved: false,
            dyn_seed: 7,
        })
        .unwrap();

        let mut raw_req = format!(
            "{} {} HTTP/1.1\r\n",
            prepared.engine_request.method, prepared.engine_request.url
        );
        for (k, v) in &prepared.engine_request.headers {
            raw_req.push_str(&format!("{k}: {v}\r\n"));
        }
        raw_req.push_str("\r\n");
        raw_req.push_str(&String::from_utf8_lossy(&prepared.engine_request.body));

        let mut known_secrets = prepared.used_secrets.clone();
        for c in ALL_CANARIES {
            if !known_secrets.iter().any(|s| s == c) {
                known_secrets.push(c.to_owned());
            }
        }

        let input = HistoryRecordInput {
            id: format!("h-{label}"),
            method: prepared.engine_request.method,
            url: prepared.engine_request.url,
            status: Some(200),
            duration_ms: 12,
            request_headers: prepared.engine_request.headers,
            raw_request: raw_req,
            response_headers: vec![("X-Echo".to_owned(), CANARY_VAR.to_owned())],
            response_body: Some(format!(
                r#"{{"v":"{CANARY_VAR}","b":"{CANARY_BASIC}","t":"{CANARY_BEARER}","k":"{CANARY_APIKEY}"}}"#
            )),
            response_size_bytes: 128,
            created_at: "2026-12-29T00:00:00Z".to_owned(),
        };
        mask_and_record_history(
            &input,
            &HistoryRecordOptions {
                known_secrets,
                skip_response_bodies: false,
            },
            &sink,
        )
        .unwrap();
    }

    // Flush WAL into main DB file and close connection before raw binary scan.
    {
        let guard = conn.borrow();
        let _ = guard.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
    }
    drop(conn);

    let db_path = workspace_db_path(&root).unwrap();
    let db_bytes = std::fs::read(&db_path).unwrap();
    assert!(!db_bytes.is_empty());
    assert_zero_canaries("sqlite:.noj-test/noj-test.db", &db_bytes);
    for suffix in ["-wal", "-shm"] {
        let mut os = db_path.as_os_str().to_os_string();
        os.push(suffix);
        let sidecar = std::path::PathBuf::from(os);
        if sidecar.exists() {
            let bytes = std::fs::read(&sidecar).unwrap();
            assert_zero_canaries(&format!("sqlite:noj-test.db{suffix}"), &bytes);
        }
    }

    // 2. Verify ApiWorkspaceRepo::save_request rejects raw canaries and safe YAML has zero canaries.
    let repo = ApiWorkspaceRepo::new();
    let col = ApiCollectionFile::new("col-canary", "Canary Collection");
    repo.save_collection(&root, "canary-col", &col, &ALL_CANARIES)
        .unwrap();

    for (idx, canary) in ALL_CANARIES.iter().enumerate() {
        let mut leaking_req = ApiRequestFile::new(
            format!("leak-{idx}"),
            format!("Leak {idx}"),
            "GET",
            format!("https://api.example.test/leak?token={canary}"),
        );
        leaking_req.headers = vec![KeyValueRow {
            key: "X-Leak".to_owned(),
            value: (*canary).to_owned(),
            enabled: true,
            description: None,
        }];
        let err = repo
            .save_request(
                &root,
                "collections/canary-col",
                &format!("leak-{idx}"),
                &leaking_req,
                &ALL_CANARIES,
            )
            .expect_err("secret-free YAML write guard must reject raw canary");
        assert!(
            matches!(err, StoreError::SecretLeakDetected { .. }),
            "expected SecretLeakDetected, got {err:?}"
        );
    }

    // Save a safe request referencing secret placeholders / SecretRef only.
    let mut safe_req = ApiRequestFile::new(
        "safe-req",
        "Safe Request",
        "POST",
        "https://api.example.test/v1/echo?token={{env_secret}}",
    );
    safe_req.auth = AuthConfig::Bearer {
        token_ref: SecretRef::new("bearer_tok"),
        prefix: "Bearer".to_owned(),
    };
    repo.save_request(
        &root,
        "collections/canary-col",
        "safe-req",
        &safe_req,
        &ALL_CANARIES,
    )
    .unwrap();

    // Save a safe environment under environments/.
    let mut env_file = EnvironmentFile::new("canary-env".to_owned());
    env_file.base_url = Some("https://api.example.test".to_owned());
    ws.save_environment(&env_file).unwrap();

    // Scan EVERY raw byte of all files under collections/ and environments/.
    let col_files = scan_dir_files_recursive(&tmp.path().join("collections"));
    let env_files = scan_dir_files_recursive(&tmp.path().join("environments"));
    assert!(col_files >= 2, "expected collection + request YAML files");
    assert!(env_files >= 1, "expected environment YAML file");
}
