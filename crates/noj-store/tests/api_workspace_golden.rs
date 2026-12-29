#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use noj_core::api::auth::{ApiKeyPlacement, AuthConfig, BasicCharset};
use noj_core::api::schema::{
    ApiCollectionFile, ApiFolderFile, ApiRequestFile, KeyValueRow, RequestBodySpec,
    API_SCHEMA_VERSION,
};
use noj_core::api::secrets::SecretRef;
use noj_store::{
    serialize_api_yaml_checked, ApiWorkspaceRepo, StoreError, WorkspaceRoot, COLLECTION_FILE,
    FOLDER_FILE,
};
use serde_json::json;

#[test]
fn golden_round_trip_collection_folder_request_byte_identical_with_extra() {
    let dir = tempfile::tempdir().unwrap();
    let root = WorkspaceRoot::open(dir.path()).unwrap();
    let repo = ApiWorkspaceRepo::new();

    // Collection with inheritable headers, auth, variables, order, and unknown extra fields
    let mut col = ApiCollectionFile::new("col-01", "Payments API");
    col.description = Some("Core payments endpoints".to_owned());
    col.order = vec!["fld-01".to_owned(), "req-01".to_owned()];
    col.headers = vec![KeyValueRow::new("X-Tenant", "{{tenant_id}}")];
    col.auth = AuthConfig::Bearer {
        token_ref: SecretRef::new("payments_token"),
        prefix: "Bearer".to_owned(),
    };
    col.variables = BTreeMap::from([
        (
            "base_url".to_owned(),
            "https://api.payments.local".to_owned(),
        ),
        ("tenant_id".to_owned(), "acme".to_owned()),
    ]);
    col.extra.insert("xFutureFlag".to_owned(), json!(true));
    col.extra.insert(
        "xMetadata".to_owned(),
        json!({ "owner": "platform", "tier": 1 }),
    );

    let col_abs = repo.save_collection(&root, "payments", &col, &[]).unwrap();
    let col_bytes_1 = std::fs::read_to_string(&col_abs).unwrap();
    let col_loaded = repo
        .load_collection(&root, &format!("collections/payments/{COLLECTION_FILE}"))
        .unwrap();
    assert_eq!(col_loaded, col);
    assert_eq!(col_loaded.extra.get("xFutureFlag"), Some(&json!(true)));
    let col_bytes_2 =
        serialize_api_yaml_checked("collections/payments/collection.yml", &col_loaded, &[])
            .unwrap();
    assert_eq!(col_bytes_1, col_bytes_2);

    // Nested folder with inheritable headers, auth, variables, and unknown extra fields
    let mut folder = ApiFolderFile::new("fld-01", "Auth");
    folder.order = vec!["req-01".to_owned()];
    folder.headers = vec![KeyValueRow::new("X-Scope", "auth")];
    folder.auth = AuthConfig::Basic {
        username: "service-user".to_owned(),
        password_ref: SecretRef::scoped("svc_pass", "staging"),
        charset: BasicCharset::Utf8,
    };
    folder
        .variables
        .insert("auth_version".to_owned(), "v2".to_owned());
    folder
        .extra
        .insert("xFolderCustom".to_owned(), json!(["a", "b"]));

    let folder_abs = repo
        .save_folder(&root, "collections/payments/auth", &folder, &[])
        .unwrap();
    let folder_bytes_1 = std::fs::read_to_string(&folder_abs).unwrap();
    let folder_loaded = repo
        .load_folder(&root, &format!("collections/payments/auth/{FOLDER_FILE}"))
        .unwrap();
    assert_eq!(folder_loaded, folder);
    assert_eq!(
        folder_loaded.extra.get("xFolderCustom"),
        Some(&json!(["a", "b"]))
    );
    let folder_bytes_2 =
        serialize_api_yaml_checked("collections/payments/auth/folder.yml", &folder_loaded, &[])
            .unwrap();
    assert_eq!(folder_bytes_1, folder_bytes_2);

    // Request with body, auth, params, headers, and unknown extra fields
    let mut req = ApiRequestFile::new("req-01", "Create Charge", "POST", "{{base_url}}/v1/charges");
    req.params = vec![KeyValueRow::new("expand", "balance_transaction")];
    req.headers = vec![KeyValueRow::new("Content-Type", "application/json")];
    req.body = RequestBodySpec::Json {
        raw: "{\n  \"amount\": 1.00,\n  \"id\": 9007199254740993\n}".to_owned(),
    };
    req.auth = AuthConfig::ApiKey {
        key: "X-API-Key".to_owned(),
        value_ref: SecretRef::new("stripe_key"),
        placement: ApiKeyPlacement::Header,
    };
    req.extra
        .insert("xUnknownNested".to_owned(), json!({ "keep": "lossless" }));

    let req_abs = repo
        .save_request(
            &root,
            "collections/payments/auth",
            "create-charge",
            &req,
            &[],
        )
        .unwrap();
    let req_bytes_1 = std::fs::read_to_string(&req_abs).unwrap();
    let req_rel = root.relativize(&req_abs).unwrap();
    let req_loaded = repo.load_request(&root, req_rel.rel()).unwrap();
    assert_eq!(req_loaded, req);
    assert_eq!(
        req_loaded.extra.get("xUnknownNested"),
        Some(&json!({ "keep": "lossless" }))
    );
    let req_bytes_2 = serialize_api_yaml_checked(req_rel.rel(), &req_loaded, &[]).unwrap();
    assert_eq!(req_bytes_1, req_bytes_2);
}

#[test]
fn secret_guard_blocks_aws_key_and_known_secret_without_writing_disk() {
    let dir = tempfile::tempdir().unwrap();
    let root = WorkspaceRoot::open(dir.path()).unwrap();
    let repo = ApiWorkspaceRepo::new();

    // 1. AWS Access Key ID detected by SecretScanner
    let mut aws_req = ApiRequestFile::new("req-aws", "AWS Leak", "GET", "https://example.com");
    aws_req
        .headers
        .push(KeyValueRow::new("X-Key", "AKIAIOSFODNN7EXAMPLE"));

    let err = repo
        .save_request(&root, "collections/sec", "aws-leak", &aws_req, &[])
        .unwrap_err();
    assert!(
        matches!(err, StoreError::SecretLeakDetected { .. }),
        "expected SecretLeakDetected, got {err:?}"
    );
    assert!(
        !dir.path()
            .join("collections/sec/aws-leak.request.yml")
            .exists(),
        "file must not be written when secret leak is detected"
    );

    // 2. Literal known secret value (len >= 4)
    let mut known_req = ApiRequestFile::new(
        "req-known",
        "Known Leak",
        "POST",
        "https://example.com/login",
    );
    known_req.body = RequestBodySpec::Raw {
        content: "payload=super_secret_canary_991".to_owned(),
        content_type: Some("text/plain".to_owned()),
    };

    let err = repo
        .save_request(
            &root,
            "collections/sec",
            "known-leak",
            &known_req,
            &["super_secret_canary_991"],
        )
        .unwrap_err();
    assert!(
        matches!(err, StoreError::SecretLeakDetected { .. }),
        "expected SecretLeakDetected, got {err:?}"
    );
    assert!(
        !dir.path()
            .join("collections/sec/known-leak.request.yml")
            .exists(),
        "file must not be written when known secret is detected"
    );

    // 3. Short known secret (< 4 chars) is ignored and clean request succeeds
    let clean_req = ApiRequestFile::new("req-ok", "Clean", "GET", "https://example.com/ok");
    let saved = repo
        .save_request(&root, "collections/sec", "clean", &clean_req, &["ok"])
        .unwrap();
    assert!(saved.is_file());
}

#[test]
fn windows_safe_naming_and_case_insensitive_collisions() {
    let dir = tempfile::tempdir().unwrap();
    let root = WorkspaceRoot::open(dir.path()).unwrap();
    let repo = ApiWorkspaceRepo::new();

    let req_con = ApiRequestFile::new("r1", "CON", "GET", "https://example.com/con");
    let path_con = repo
        .save_request(&root, "collections/win", "CON", &req_con, &[])
        .unwrap();
    assert_eq!(
        path_con.file_name().unwrap().to_string_lossy(),
        "_CON.request.yml"
    );

    let req_u1 = ApiRequestFile::new("r2", "Users", "GET", "https://example.com/users");
    let path_u1 = repo
        .save_request(&root, "collections/win", "Users", &req_u1, &[])
        .unwrap();
    assert_eq!(
        path_u1.file_name().unwrap().to_string_lossy(),
        "Users.request.yml"
    );

    let req_u2 = ApiRequestFile::new("r3", "users", "POST", "https://example.com/users");
    let path_u2 = repo
        .save_request(&root, "collections/win", "users", &req_u2, &[])
        .unwrap();
    assert_eq!(
        path_u2.file_name().unwrap().to_string_lossy(),
        "users-2.request.yml"
    );

    assert_ne!(path_u1, path_u2);
    let loaded_u1 = repo
        .load_request(&root, root.relativize(&path_u1).unwrap().rel())
        .unwrap();
    let loaded_u2 = repo
        .load_request(&root, root.relativize(&path_u2).unwrap().rel())
        .unwrap();
    assert_eq!(loaded_u1.id, "r2");
    assert_eq!(loaded_u2.id, "r3");
}

#[test]
fn lazy_index_2000_requests_benchmark() {
    let dir = tempfile::tempdir().unwrap();
    let root = WorkspaceRoot::open(dir.path()).unwrap();

    let collections_root = dir.path().join("collections");
    std::fs::create_dir_all(&collections_root).unwrap();

    // Generate 20 collections x 100 requests = 2,000 .request.yml files with realistic bodies
    let large_body = "x".repeat(512);
    for c in 0..20usize {
        let col_dir = collections_root.join(format!("col-{c:02}"));
        std::fs::create_dir_all(&col_dir).unwrap();
        let col_yaml = format!(
            "schemaVersion: {API_SCHEMA_VERSION}\nid: col-{c:02}\nname: Collection {c:02}\n"
        );
        std::fs::write(col_dir.join(COLLECTION_FILE), col_yaml).unwrap();

        for r in 0..100usize {
            let req_yaml = format!(
                "schemaVersion: {API_SCHEMA_VERSION}\n\
                 id: req-{c:02}-{r:03}\n\
                 name: Request {c:02}-{r:03}\n\
                 method: POST\n\
                 url: https://api.example.com/v1/c{c}/r{r}\n\
                 headers:\n\
                   - key: Accept\n\
                     value: application/json\n\
                     enabled: true\n\
                 body:\n\
                   type: raw\n\
                   content: \"{large_body}\"\n"
            );
            std::fs::write(col_dir.join(format!("req-{r:03}.request.yml")), req_yaml).unwrap();
        }
    }

    let start = Instant::now();
    let index = ApiWorkspaceRepo::build_lazy_index(&root).unwrap();
    let elapsed = start.elapsed();

    assert_eq!(index.collections.len(), 20);
    assert_eq!(index.total_requests(), 2_000);
    assert_eq!(index.collections[0].id, "col-00");
    assert_eq!(index.collections[0].requests.len(), 100);
    assert_eq!(index.collections[0].requests[0].id, "req-00-000");
    assert_eq!(index.collections[0].requests[0].method, "POST");
    assert_eq!(
        index.collections[0].requests[0].url,
        "https://api.example.com/v1/c0/r0"
    );
    assert_eq!(
        index.collections[0].requests[0].rel_path,
        "collections/col-00/req-000.request.yml"
    );

    assert!(
        elapsed < Duration::from_secs(10),
        "build_lazy_index for 2,000 requests took {elapsed:?} (limit 10s)"
    );
}
