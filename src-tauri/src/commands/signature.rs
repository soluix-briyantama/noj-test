//! Signature profile CRUD, key vaulting, redacted live preview, templates,
//! and built-in RFC / BI SNAP self-test vector IPC commands (`E29`, `#832`, `#852`, `#857`, `#866`).

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use noj_core::api::schema::{ApiRequestFile, KeyValueRow, RequestBodySpec};
use noj_core::api::secrets::SecretRedactor;
use noj_core::api::signing::{
    built_in_signature_templates, compute_hash, compute_hmac, compute_rsa_pkcs1_v15,
    encode_signature, extract_rsa_public_key_der, find_signature_template, format_timestamp,
    parse_rsa_private_key_pem, verify_rsa_pkcs1_v15, CustomSignatureBuilder, HashAlgo, RsaHashAlgo,
    SignatureAlgorithm, SignatureEncoding, SignatureProfileFile, SignatureProfileSpec,
    SigningRequestContext, SigningSecretInput,
};
use noj_core::api::vars::ApiVarScope;
use noj_core::api::verification::{
    variation_matrix_docs, ExpectedVerificationInput, ProbeReport, VerificationReport,
    VerificationVerdict,
};
use noj_core::api::AuthConfig;
use noj_core::{ErrorCode, SecretStore, WorkspaceId};
use noj_engine::api::pipeline::{FullSendInput, PipelinePrepareError};
use noj_engine::api::signature::{
    validate_signature_profile, SignaturePreviewReport, SignatureService, SignatureValidationIssue,
};
use noj_engine::api::verification::{
    format_verification_diff_text, run_cancellable_probe, verify_request_signature,
    VerificationHistoryRecorder,
};
use noj_store::{
    delete_signature_private_key, import_signature_private_key, open_workspace_db, ApiHistoryStore,
    SignatureProfileRepo, WorkspaceRoot, SIG_SECRET_SCOPE,
};
use tauri::ipc::Channel;
use tauri::State;
use tokio_util::sync::CancellationToken;

use crate::dto::{
    ChecklistItemDto, ClockSkewHintDto, DimensionDeltaDto, IpcError, ProbeMatchDto, ProbeReportDto,
    SelfTestVectorResultDto, SignatureKeyMetaDto, SignaturePreviewDto, SignaturePreviewRequestDto,
    SignatureProbeEventDto, SignatureProbeStartRequestDto, SignatureProfileDto,
    SignatureProfileInputDto, SignatureProfilePageDto, SignatureProfileSummaryDto,
    SignatureResolvedComponentDto, SignatureSecretRefDto, SignatureTemplateDto,
    SignatureVerifyRequestDto, VariationDimensionDocDto, VerificationReportDto,
};
use crate::state::AppState;

const DEFAULT_PROFILE_LIST_LIMIT: u32 = 50;
const MAX_PROFILE_LIST_LIMIT: u32 = 500;
static PROBE_SEQ: AtomicU64 = AtomicU64::new(1);

// Test-only 2048-bit RSA private key (PKCS#8 unencrypted) used exclusively for
// deterministic in-process RSA PKCS#1 v1.5 and BI SNAP asymmetric self-test vectors.
const SELF_TEST_RSA_PKCS8_PEM: &str = "\
-----BEGIN PRIVATE KEY-----
MIIEvgIBADANBgkqhkiG9w0BAQEFAASCBKgwggSkAgEAAoIBAQDDQeLl+XdqTfzj
6sol27FQeD9KCLKaAYqbj0zrMAF/NdM2Meu7YDVT/Cd/qF1XVmBsfdSU9Yp1H+gy
pFBjHiPH5pBFM1WCOVc+idZnwvl+nTHFpY9izjIZQwp5OGYbOBkGM2fA5HVnqDmd
LsgT0J5Rqfx4frAiwsRyZJodV88ULDDGw8xMGQnALFoCFpwzMHuqO26nVrXGIis0
uTFFxKe8Vi3/AtNkTjhnOZLTEKS62jSLUhbVFEOEnlmTU7yb8NIhBMdPETDq0p+j
Js1p6djOKAu2q9yRw6a8bxcomuPaDBJYqFw2UpeqhfAKlp1RjNlwFHCjssc/ABAr
zIRO9SEHAgMBAAECggEAEjUQHTrHIwoKVWRyR4J2GoIEAM7RJ2GSama77khn3f6y
ZyDTkaxAfMg2v1rUorgYE2B5FLoqwuOKnuz0iVw+S5Mui81kIVm1zsvtSs1YajE/
+rqxUAODPMN5dAv0ICtPJhAKvObGIzgsGyyev+jvAmrJSKEjood/6FzaLsyehOEK
TnojxNq4FdIbV/oxN/vAyDXfKOPcAqDBw1+Wdl6LJUuBpP05gLtMthkx//1H1O9C
sL004a7HCtqCKPZiGD7pHXObG3Ykdc1bjOd5KP+8iMmmxvTKrRrxTtcbCKfkx6PX
AUjM28W2gGx/BEHbaUC+Ioj4aXSU3qnNCVPbnSpBYQKBgQDnJ4jWYgaNxpeSmJCQ
fTTrmS+7WDJ1LpNbnMQu7vkCpAC6rd+89V5e+82CcOMRgfwVi1/JyNiIPLaODYRA
BcnrldG4wAECXqUrjBe1sVmHjOdaR4yIwkatA8MSAoBJawyyQwcvOLohym1u5FwU
dgN8n7VWNLT9/Cy+vxx6DKm0JwKBgQDYPprmim/G6liN71PTIyhVJiqCZeFg1ZRd
sBJBb1meRg7TWBw+77PkcrU/5owdk9mbC23GdUnBZfzZ9lHVaPV2K9OO1ro5yl8m
F8i4ijPF2WQtu5Ohgf4idH3j0/Pgzuo1Im9wUAh6a/fhmUBZryk8SANvXqW3+lkC
oxZBYszYIQKBgQDLhQ1/5BLtJRszIUy3SuYbQWa7Rm42qmln0eERiaqI3qkdtBU4
I7mRW5aX8JicQ5wVw/70hPfRC9OXwuLcE7yyxdg/GB5LXdWDP/doK9wt8quH21Mq
3hKoJpXL95PIEI6/LTDYLNQFCFvNtRY1laqAQYXBfuqUbUFgOJf0Bc4tJQKBgA8h
wmEjitLWjz/PYYRCz421z/+z9WN7TpiHu59MlW7X5C2x2rgkuefghwJjtaZUNEP/
Nr1Oc8zOwDTYYb2XTKXqRzGVoQ5uNN5Lh8YyFZFgtvvkRl5k5E2w7SZGLKiskgMJ
19Z6Iz291Gi6+p/L/Ay11VezvdDz+cqPcv08Vq1BAoGBAL0XkeUGFlXRuHk4ekdi
sH/X1BzFc8lDvoF3Nf5ZRzGeTJ14nooFcZxWJ0/8VJvN4vCzrzlNEpP2/aNESq1s
DQ961mK3ZUEXpnEc3aI93ETJ1xIHLEctGdche7P+TJF3YehdkZqBxyeUa90TPvGd
yUmov305tM+XPwpl0M8KvvoQ
-----END PRIVATE KEY-----";

async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, IpcError> + Send + 'static,
) -> Result<T, IpcError> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| IpcError::new(ErrorCode::Internal, e.to_string()))?
}

fn lock<T>(m: &Mutex<T>) -> Result<MutexGuard<'_, T>, IpcError> {
    m.lock()
        .map_err(|_| IpcError::new(ErrorCode::Internal, "state lock poisoned"))
}

fn current_workspace_root(
    current: &Mutex<Option<noj_store::OpenWorkspace>>,
) -> Result<WorkspaceRoot, IpcError> {
    let guard = lock(current)?;
    let ws = guard
        .as_ref()
        .ok_or_else(|| IpcError::new(ErrorCode::NoOpenWorkspace, "no workspace is open"))?;
    Ok(WorkspaceRoot::open(std::path::Path::new(&ws.info().root))?)
}

fn current_workspace_id(
    current: &Mutex<Option<noj_store::OpenWorkspace>>,
) -> Result<WorkspaceId, IpcError> {
    let guard = lock(current)?;
    let ws = guard
        .as_ref()
        .ok_or_else(|| IpcError::new(ErrorCode::NoOpenWorkspace, "no workspace is open"))?;
    ws.info()
        .id
        .ok_or_else(|| IpcError::new(ErrorCode::InvalidArgument, "workspace has no id"))
}

fn now_utc_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

fn parse_spec_value(value: serde_json::Value) -> Result<SignatureProfileSpec, IpcError> {
    serde_json::from_value(value).map_err(|e| {
        IpcError::new(
            ErrorCode::InvalidArgument,
            format!("invalid signature profile spec: {e}"),
        )
    })
}

fn validation_issues_error(issues: Vec<SignatureValidationIssue>) -> IpcError {
    let summary = issues
        .iter()
        .map(|i| format!("{}: {}", i.field, i.message))
        .collect::<Vec<_>>()
        .join("; ");
    let details = serde_json::json!({
        "issues": issues
            .into_iter()
            .map(|i| serde_json::json!({ "field": i.field, "message": i.message }))
            .collect::<Vec<_>>()
    });
    let mut err = IpcError::new(
        ErrorCode::InvalidArgument,
        format!("signature profile validation failed: {summary}"),
    );
    err.details = Some(details);
    err
}

fn map_profile_to_dto(profile: SignatureProfileFile) -> Result<SignatureProfileDto, IpcError> {
    let spec = serde_json::to_value(&profile.spec)
        .map_err(|e| IpcError::new(ErrorCode::Internal, format!("spec serialize error: {e}")))?;
    Ok(SignatureProfileDto {
        schema_version: profile.schema_version,
        id: profile.id,
        name: profile.name,
        description: profile.description,
        spec,
    })
}

fn map_preview_to_dto(report: SignaturePreviewReport) -> SignaturePreviewDto {
    SignaturePreviewDto {
        components: report
            .components
            .into_iter()
            .map(|c| SignatureResolvedComponentDto {
                index: c.index,
                label: c.label,
                raw_value: c.raw_value,
                transformed_value: c.transformed_value,
            })
            .collect(),
        signing_string: report.signing_string,
        hashed_body: report.hashed_body,
        final_body: report.final_body,
        signature: report.signature,
        placements_applied: report.placements_applied,
    }
}

fn map_pipeline_error(err: PipelinePrepareError) -> IpcError {
    match err {
        PipelinePrepareError::UnresolvedPlaceholders(names) => {
            let mut ipc = IpcError::new(
                ErrorCode::InvalidArgument,
                format!("unresolved placeholders: {}", names.join(", ")),
            );
            ipc.details = Some(serde_json::json!({ "unresolved": names }));
            ipc
        }
        PipelinePrepareError::Auth(e) => IpcError::new(ErrorCode::InvalidArgument, e.to_string()),
        PipelinePrepareError::Signing(e) => {
            IpcError::new(ErrorCode::InvalidArgument, e.to_string())
        }
    }
}

fn lookup_signing_secret(
    secrets: &dyn SecretStore,
    ws_id: &WorkspaceId,
    scope_hint: Option<&str>,
    env_name: Option<&str>,
    name: &str,
) -> Option<String> {
    let mut scopes: Vec<&str> = Vec::with_capacity(3);
    if let Some(s) = scope_hint.filter(|s| !s.trim().is_empty()) {
        scopes.push(s);
    }
    if let Some(env) = env_name.filter(|s| !s.trim().is_empty()) {
        if !scopes.contains(&env) {
            scopes.push(env);
        }
    }
    if !scopes.contains(&SIG_SECRET_SCOPE) {
        scopes.push(SIG_SECRET_SCOPE);
    }

    for scope in scopes {
        if let Ok(Some(sec)) = secrets.get(ws_id, scope, name) {
            return Some(sec.expose().to_owned());
        }
    }
    None
}

#[tauri::command]
pub async fn signature_profile_list(
    state: State<'_, AppState>,
    cursor: Option<String>,
    limit: Option<u32>,
) -> Result<SignatureProfilePageDto, IpcError> {
    let current = Arc::clone(&state.current);
    let fs = Arc::clone(&state.deps.fs);
    let page_limit = limit
        .unwrap_or(DEFAULT_PROFILE_LIST_LIMIT)
        .clamp(1, MAX_PROFILE_LIST_LIMIT) as usize;
    blocking(move || {
        let root = current_workspace_root(&current)?;
        let page =
            SignatureProfileRepo::list_profiles(fs.as_ref(), &root, cursor.as_deref(), page_limit)?;
        Ok(SignatureProfilePageDto {
            items: page
                .items
                .into_iter()
                .map(|s| SignatureProfileSummaryDto {
                    id: s.id,
                    name: s.name,
                    description: s.description,
                    algorithm_kind: s.algorithm_kind,
                })
                .collect(),
            next_cursor: page.next_cursor,
        })
    })
    .await
}

#[tauri::command]
pub async fn signature_profile_get(
    state: State<'_, AppState>,
    id: String,
) -> Result<SignatureProfileDto, IpcError> {
    let current = Arc::clone(&state.current);
    let fs = Arc::clone(&state.deps.fs);
    blocking(move || {
        let root = current_workspace_root(&current)?;
        let profile = SignatureProfileRepo::get_profile(fs.as_ref(), &root, &id)?;
        map_profile_to_dto(profile)
    })
    .await
}

#[tauri::command]
pub async fn signature_profile_create(
    state: State<'_, AppState>,
    profile: SignatureProfileInputDto,
) -> Result<SignatureProfileDto, IpcError> {
    let current = Arc::clone(&state.current);
    let fs = Arc::clone(&state.deps.fs);
    blocking(move || {
        let spec = parse_spec_value(profile.spec)?;
        if let Err(issues) = validate_signature_profile(&spec) {
            return Err(validation_issues_error(issues));
        }
        let mut file = SignatureProfileFile::new(profile.id, profile.name, spec);
        file.description = profile.description;
        let root = current_workspace_root(&current)?;
        let created = SignatureProfileRepo::create_profile(fs.as_ref(), &root, &file)?;
        map_profile_to_dto(created)
    })
    .await
}

#[tauri::command]
pub async fn signature_profile_update(
    state: State<'_, AppState>,
    profile: SignatureProfileInputDto,
) -> Result<SignatureProfileDto, IpcError> {
    let current = Arc::clone(&state.current);
    let fs = Arc::clone(&state.deps.fs);
    blocking(move || {
        let spec = parse_spec_value(profile.spec)?;
        if let Err(issues) = validate_signature_profile(&spec) {
            return Err(validation_issues_error(issues));
        }
        let mut file = SignatureProfileFile::new(profile.id, profile.name, spec);
        file.description = profile.description;
        let root = current_workspace_root(&current)?;
        let updated = SignatureProfileRepo::update_profile(fs.as_ref(), &root, &file)?;
        map_profile_to_dto(updated)
    })
    .await
}

#[tauri::command]
pub async fn signature_profile_delete(
    state: State<'_, AppState>,
    id: String,
) -> Result<(), IpcError> {
    let current = Arc::clone(&state.current);
    let fs = Arc::clone(&state.deps.fs);
    blocking(move || {
        let root = current_workspace_root(&current)?;
        SignatureProfileRepo::delete_profile(fs.as_ref(), &root, &id)?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn signature_key_import(
    state: State<'_, AppState>,
    key_name: String,
    pem_text: String,
    passphrase: Option<String>,
) -> Result<SignatureKeyMetaDto, IpcError> {
    let current = Arc::clone(&state.current);
    let secrets = Arc::clone(&state.secrets);
    blocking(move || {
        let ws_id = current_workspace_id(&current)?;
        let meta = import_signature_private_key(
            secrets.as_ref(),
            &ws_id,
            &key_name,
            &pem_text,
            passphrase.as_deref(),
        )?;
        Ok(SignatureKeyMetaDto {
            secret_ref: SignatureSecretRefDto {
                name: meta.secret_ref.name,
                scope: meta.secret_ref.scope,
            },
            algorithm: meta.algorithm,
            sha256_fingerprint_hex: meta.sha256_fingerprint_hex,
        })
    })
    .await
}

#[tauri::command]
pub async fn signature_key_delete(
    state: State<'_, AppState>,
    key_name: String,
) -> Result<(), IpcError> {
    let current = Arc::clone(&state.current);
    let secrets = Arc::clone(&state.secrets);
    blocking(move || {
        let ws_id = current_workspace_id(&current)?;
        delete_signature_private_key(secrets.as_ref(), &ws_id, &key_name)?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn signature_preview(
    state: State<'_, AppState>,
    request: SignaturePreviewRequestDto,
) -> Result<SignaturePreviewDto, IpcError> {
    let current = Arc::clone(&state.current);
    let fs = Arc::clone(&state.deps.fs);
    let secrets = Arc::clone(&state.secrets);
    blocking(move || {
        let spec: Option<SignatureProfileSpec> = if let Some(val) = request.spec {
            Some(parse_spec_value(val)?)
        } else if let Some(profile_id) = &request.profile_id {
            let root = current_workspace_root(&current)?;
            let loaded = SignatureProfileRepo::get_profile(fs.as_ref(), &root, profile_id)?;
            Some(loaded.spec)
        } else {
            None
        };

        if let Some(s) = &spec {
            if let Err(issues) = validate_signature_profile(s) {
                return Err(validation_issues_error(issues));
            }
        }

        let mut req_file = ApiRequestFile::new("preview", "preview", request.method, request.url);
        req_file.headers = request
            .headers
            .into_iter()
            .map(|(key, value)| KeyValueRow::new(key, value))
            .collect();
        req_file.body = if let Some(raw) = request.body_json {
            RequestBodySpec::Json { raw }
        } else if let Some(content) = request.body_raw {
            RequestBodySpec::Raw {
                content,
                content_type: None,
            }
        } else {
            RequestBodySpec::None
        };

        let mut scope = ApiVarScope {
            local: request.variables,
            ..ApiVarScope::default()
        };
        let mut secret_values = BTreeMap::new();

        // Populate environment variables/secrets and referenced signing secret if a workspace is open.
        if let Ok(guard) = lock(&current) {
            if let Some(ws) = guard.as_ref() {
                let ws_id = ws.info().id;
                if let Some(env_name) = &request.env_name {
                    if let Ok(env_file) = ws.read_environment(env_name) {
                        scope.env_initial = env_file.variables;
                        if let Some(id) = &ws_id {
                            for secret_name in env_file.secrets {
                                if let Ok(Some(sec)) = secrets.get(id, env_name, &secret_name) {
                                    scope
                                        .env_secrets
                                        .insert(secret_name, sec.expose().to_owned());
                                }
                            }
                        }
                    }
                }
                if let (Some(id), Some(s)) = (ws_id, &spec) {
                    let alg_secret_ref = match &s.algorithm {
                        SignatureAlgorithm::Hmac { secret_ref, .. } => Some(secret_ref),
                        SignatureAlgorithm::RsaPkcs1v15 {
                            private_key_ref, ..
                        } => Some(private_key_ref),
                        SignatureAlgorithm::Custom { secret_ref, .. } => secret_ref.as_ref(),
                    };
                    if let Some(sr) = alg_secret_ref {
                        if let Some(val) = lookup_signing_secret(
                            secrets.as_ref(),
                            &id,
                            sr.scope.as_deref(),
                            request.env_name.as_deref(),
                            &sr.name,
                        ) {
                            secret_values.insert(sr.name.clone(), val);
                        }
                    }
                }
            }
        }

        let utc_millis = request.utc_millis.unwrap_or_else(now_utc_millis);
        let input = FullSendInput {
            request: req_file,
            scope,
            auth_resolved: AuthConfig::None,
            signature_resolved: spec,
            secret_values,
            confirm_unresolved: request.confirm_unresolved.unwrap_or(true),
            dyn_seed: 1,
        };

        let report = SignatureService::preview(&input, utc_millis).map_err(map_pipeline_error)?;
        Ok(map_preview_to_dto(report))
    })
    .await
}

#[tauri::command]
pub async fn signature_template_list() -> Result<Vec<SignatureTemplateDto>, IpcError> {
    let templates = built_in_signature_templates();
    let mut out = Vec::with_capacity(templates.len());
    for tpl in templates {
        let spec = serde_json::to_value(&tpl.spec).map_err(|e| {
            IpcError::new(
                ErrorCode::Internal,
                format!("template serialize error: {e}"),
            )
        })?;
        out.push(SignatureTemplateDto {
            id: tpl.id,
            name: tpl.name,
            description: tpl.description,
            spec,
        });
    }
    Ok(out)
}

#[tauri::command]
pub async fn signature_self_test() -> Result<Vec<SelfTestVectorResultDto>, IpcError> {
    blocking(|| Ok(run_self_test_vectors())).await
}

fn hmac_vector(
    id: &str,
    name: &str,
    standard: &str,
    algo: HashAlgo,
    key: &[u8],
    data: &[u8],
    expected_hex: &str,
) -> SelfTestVectorResultDto {
    let actual = encode_signature(&compute_hmac(algo, key, data), SignatureEncoding::HexLower);
    let passed = actual == expected_hex;
    SelfTestVectorResultDto {
        id: id.to_owned(),
        name: name.to_owned(),
        standard: standard.to_owned(),
        passed,
        expected: expected_hex.to_owned(),
        actual,
        error: if passed {
            None
        } else {
            Some("HMAC digest mismatch".to_owned())
        },
    }
}

fn rsa_vector(
    id: &str,
    name: &str,
    algo: RsaHashAlgo,
    key: &noj_core::api::signing::ParsedRsaKey,
    pub_der: &[u8],
) -> SelfTestVectorResultDto {
    let msg = b"noj-test-rsa-self-test-vector";
    match compute_rsa_pkcs1_v15(algo, key, msg) {
        Ok(sig) => {
            let ok = verify_rsa_pkcs1_v15(algo, pub_der, msg, &sig);
            SelfTestVectorResultDto {
                id: id.to_owned(),
                name: name.to_owned(),
                standard: "RFC 8017 (RSASSA-PKCS1-v1_5)".to_owned(),
                passed: ok,
                expected: "verified".to_owned(),
                actual: if ok {
                    "verified".to_owned()
                } else {
                    "verification failed".to_owned()
                },
                error: if ok {
                    None
                } else {
                    Some("RSA signature verification failed".to_owned())
                },
            }
        }
        Err(e) => SelfTestVectorResultDto {
            id: id.to_owned(),
            name: name.to_owned(),
            standard: "RFC 8017 (RSASSA-PKCS1-v1_5)".to_owned(),
            passed: false,
            expected: "verified".to_owned(),
            actual: "error".to_owned(),
            error: Some(e.to_string()),
        },
    }
}

fn bi_snap_asymmetric_vector(
    key: &noj_core::api::signing::ParsedRsaKey,
    pub_der: &[u8],
) -> SelfTestVectorResultDto {
    let id = "bi-snap-asymmetric-token".to_owned();
    let name = "BI SNAP Asymmetric Token (RSA-SHA256 Base64)".to_owned();
    let standard = "Bank Indonesia SNAP v1.0/v1.1 (OP-7)".to_owned();
    let Some(tpl) = find_signature_template("bi-snap-asymmetric-token") else {
        return SelfTestVectorResultDto {
            id,
            name,
            standard,
            passed: false,
            expected: "CLIENT-BI-001|2026-10-13T10:00:00+07:00".to_owned(),
            actual: "missing template".to_owned(),
            error: Some("bi-snap-asymmetric-token template not found".to_owned()),
        };
    };

    let ts = format_timestamp(1_791_860_400_000, &tpl.spec.timestamp);
    let mut vars = BTreeMap::new();
    vars.insert("client_id".to_owned(), "CLIENT-BI-001".to_owned());
    let empty = BTreeMap::new();
    let ctx = SigningRequestContext {
        method: "POST",
        path: "/v1.0/access-token/b2b",
        query: "",
        headers: &[],
        body: r#"{"grantType":"client_credentials"}"#,
        timestamp: &ts,
        nonce: "",
        variables: &vars,
        extracted_fields: &empty,
    };

    let expected_signing_string = "CLIENT-BI-001|2026-10-13T10:00:00+07:00";
    match CustomSignatureBuilder::build(&tpl.spec, &ctx, SigningSecretInput::RsaPrivateKey(key)) {
        Ok(computed) => {
            let signing_match = computed.assembled.signing_string == expected_signing_string;
            let raw_verified = verify_rsa_pkcs1_v15(
                RsaHashAlgo::Sha256,
                pub_der,
                computed.assembled.signing_string.as_bytes(),
                &computed.raw_signature,
            );
            let b64_expected = encode_signature(&computed.raw_signature, SignatureEncoding::Base64);
            let b64_match = computed.encoded_signature == b64_expected;
            let passed = signing_match && raw_verified && b64_match;
            SelfTestVectorResultDto {
                id,
                name,
                standard,
                passed,
                expected: format!("{expected_signing_string} (verified Base64)"),
                actual: format!(
                    "{} ({})",
                    computed.assembled.signing_string,
                    if raw_verified && b64_match {
                        "verified Base64"
                    } else {
                        "verification failed"
                    }
                ),
                error: if passed {
                    None
                } else {
                    Some("BI SNAP asymmetric signing string or RSA verification failed".to_owned())
                },
            }
        }
        Err(e) => SelfTestVectorResultDto {
            id,
            name,
            standard,
            passed: false,
            expected: expected_signing_string.to_owned(),
            actual: "error".to_owned(),
            error: Some(e.to_string()),
        },
    }
}

fn bi_snap_symmetric_vector() -> SelfTestVectorResultDto {
    let id = "bi-snap-symmetric-transactional".to_owned();
    let name = "BI SNAP Symmetric Transactional (HMAC-SHA512 Base64)".to_owned();
    let standard = "Bank Indonesia SNAP v1.0/v1.1 (OP-7)".to_owned();
    let Some(tpl) = find_signature_template("bi-snap-symmetric-transactional") else {
        return SelfTestVectorResultDto {
            id,
            name,
            standard,
            passed: false,
            expected: "present".to_owned(),
            actual: "missing template".to_owned(),
            error: Some("bi-snap-symmetric-transactional template not found".to_owned()),
        };
    };

    let sent_body = "{\n  \"partnerServiceId\": \"  088899\",\n  \"customerNo\": \"1234567890\",\n  \"amount\": {\n    \"value\": \"10000.00\",\n    \"currency\": \"IDR\"\n  }\n}";
    let minified = r#"{"partnerServiceId":"  088899","customerNo":"1234567890","amount":{"value":"10000.00","currency":"IDR"}}"#;
    let access_token = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.payload.sig";
    let client_secret = b"bi-snap-client-secret-2026";
    let ts = format_timestamp(1_791_860_400_000, &tpl.spec.timestamp);

    let body_hash_hex = encode_signature(
        &compute_hash(HashAlgo::Sha256, minified.as_bytes()),
        SignatureEncoding::HexLower,
    );
    let expected_signing_string = format!(
        "POST:/v1.0/transfer-va/create-va:{access_token}:{body_hash_hex}:2026-10-13T10:00:00+07:00"
    );
    let expected_b64 = encode_signature(
        &compute_hmac(
            HashAlgo::Sha512,
            client_secret,
            expected_signing_string.as_bytes(),
        ),
        SignatureEncoding::Base64,
    );

    let mut vars = BTreeMap::new();
    vars.insert("access_token".to_owned(), access_token.to_owned());
    let empty = BTreeMap::new();
    let ctx = SigningRequestContext {
        method: "POST",
        path: "/v1.0/transfer-va/create-va",
        query: "",
        headers: &[],
        body: sent_body,
        timestamp: &ts,
        nonce: "",
        variables: &vars,
        extracted_fields: &empty,
    };

    match CustomSignatureBuilder::build(
        &tpl.spec,
        &ctx,
        SigningSecretInput::HmacSecret(client_secret),
    ) {
        Ok(computed) => {
            let passed = computed.assembled.signing_string == expected_signing_string
                && computed.encoded_signature == expected_b64;
            SelfTestVectorResultDto {
                id,
                name,
                standard,
                passed,
                expected: expected_b64,
                actual: computed.encoded_signature,
                error: if passed {
                    None
                } else {
                    Some("BI SNAP symmetric signature mismatch".to_owned())
                },
            }
        }
        Err(e) => SelfTestVectorResultDto {
            id,
            name,
            standard,
            passed: false,
            expected: expected_b64,
            actual: "error".to_owned(),
            error: Some(e.to_string()),
        },
    }
}

pub(crate) fn run_self_test_vectors() -> Vec<SelfTestVectorResultDto> {
    let mut results = vec![
        hmac_vector(
            "rfc2202-hmac-md5-case1",
            "HMAC-MD5 Case 1",
            "RFC 2202",
            HashAlgo::Md5,
            &[0x0bu8; 16],
            b"Hi There",
            "9294727a3638bb1c13f48ef8158bfc9d",
        ),
        hmac_vector(
            "rfc2202-hmac-md5-case2",
            "HMAC-MD5 Case 2",
            "RFC 2202",
            HashAlgo::Md5,
            b"Jefe",
            b"what do ya want for nothing?",
            "750c783e6ab0b503eaa86e310a5db738",
        ),
        hmac_vector(
            "rfc2202-hmac-sha1-case1",
            "HMAC-SHA-1 Case 1",
            "RFC 2202",
            HashAlgo::Sha1,
            &[0x0bu8; 20],
            b"Hi There",
            "b617318655057264e28bc0b6fb378c8ef146be00",
        ),
        hmac_vector(
            "rfc2202-hmac-sha1-case2",
            "HMAC-SHA-1 Case 2",
            "RFC 2202",
            HashAlgo::Sha1,
            b"Jefe",
            b"what do ya want for nothing?",
            "effcdf6ae5eb2fa2d27416d5f184df9c259a7c79",
        ),
        hmac_vector(
            "rfc4231-hmac-sha256-case1",
            "HMAC-SHA-256 Case 1",
            "RFC 4231",
            HashAlgo::Sha256,
            &[0x0bu8; 20],
            b"Hi There",
            "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7",
        ),
        hmac_vector(
            "rfc4231-hmac-sha256-case2",
            "HMAC-SHA-256 Case 2",
            "RFC 4231",
            HashAlgo::Sha256,
            b"Jefe",
            b"what do ya want for nothing?",
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843",
        ),
        hmac_vector(
            "rfc4231-hmac-sha384-case1",
            "HMAC-SHA-384 Case 1",
            "RFC 4231",
            HashAlgo::Sha384,
            &[0x0bu8; 20],
            b"Hi There",
            "afd03944d84895626b0825f4ab46907f15f9dadbe4101ec682aa034c7cebc59cfaea9ea9076ede7f4af152e8b2fa9cb6",
        ),
        hmac_vector(
            "rfc4231-hmac-sha512-case1",
            "HMAC-SHA-512 Case 1",
            "RFC 4231",
            HashAlgo::Sha512,
            &[0x0bu8; 20],
            b"Hi There",
            "87aa7cdea5ef619d4ff0b4241a1d6cb02379f4e2ce4ec2787ad0b30545e17cdedaa833b7d6b8a702038b274eaea3f4e4be9d914eeb61f1702e696c203a126854",
        ),
    ];

    match parse_rsa_private_key_pem(SELF_TEST_RSA_PKCS8_PEM, None).and_then(|key| {
        let pub_der = extract_rsa_public_key_der(&key)
            .map_err(|_| noj_core::api::signing::KeyParseError::InvalidPem)?;
        Ok((key, pub_der))
    }) {
        Ok((rsa_key, pub_der)) => {
            results.push(rsa_vector(
                "rsa-pkcs1v15-sha256",
                "RSA PKCS#1 v1.5 SHA-256",
                RsaHashAlgo::Sha256,
                &rsa_key,
                &pub_der,
            ));
            results.push(rsa_vector(
                "rsa-pkcs1v15-sha384",
                "RSA PKCS#1 v1.5 SHA-384",
                RsaHashAlgo::Sha384,
                &rsa_key,
                &pub_der,
            ));
            results.push(rsa_vector(
                "rsa-pkcs1v15-sha512",
                "RSA PKCS#1 v1.5 SHA-512",
                RsaHashAlgo::Sha512,
                &rsa_key,
                &pub_der,
            ));
            results.push(bi_snap_asymmetric_vector(&rsa_key, &pub_der));
        }
        Err(e) => {
            for (id, name, std_name) in [
                (
                    "rsa-pkcs1v15-sha256",
                    "RSA PKCS#1 v1.5 SHA-256",
                    "RFC 8017 (RSASSA-PKCS1-v1_5)",
                ),
                (
                    "rsa-pkcs1v15-sha384",
                    "RSA PKCS#1 v1.5 SHA-384",
                    "RFC 8017 (RSASSA-PKCS1-v1_5)",
                ),
                (
                    "rsa-pkcs1v15-sha512",
                    "RSA PKCS#1 v1.5 SHA-512",
                    "RFC 8017 (RSASSA-PKCS1-v1_5)",
                ),
                (
                    "bi-snap-asymmetric-token",
                    "BI SNAP Asymmetric Token (RSA-SHA256 Base64)",
                    "Bank Indonesia SNAP v1.0/v1.1 (OP-7)",
                ),
            ] {
                results.push(SelfTestVectorResultDto {
                    id: id.to_owned(),
                    name: name.to_owned(),
                    standard: std_name.to_owned(),
                    passed: false,
                    expected: "verified".to_owned(),
                    actual: "key load error".to_owned(),
                    error: Some(e.to_string()),
                });
            }
        }
    }

    results.push(bi_snap_symmetric_vector());
    results
}

#[allow(clippy::too_many_arguments)]
fn build_verification_send_input(
    current: &Mutex<Option<noj_store::OpenWorkspace>>,
    secrets: &dyn SecretStore,
    method: String,
    url: String,
    headers: Vec<(String, String)>,
    body: String,
    env_name: Option<&str>,
    spec: SignatureProfileSpec,
) -> FullSendInput {
    let mut req_file = ApiRequestFile::new("verify", "verify", method, url);
    req_file.headers = headers
        .into_iter()
        .map(|(key, value)| KeyValueRow::new(key, value))
        .collect();
    req_file.body = if body.is_empty() {
        RequestBodySpec::None
    } else {
        RequestBodySpec::Raw {
            content: body,
            content_type: None,
        }
    };

    let mut scope = ApiVarScope::default();
    let mut secret_values = BTreeMap::new();

    if let Ok(guard) = lock(current) {
        if let Some(ws) = guard.as_ref() {
            let ws_id = ws.info().id;
            if let Some(env) = env_name {
                if let Ok(env_file) = ws.read_environment(env) {
                    scope.env_initial = env_file.variables;
                    if let Some(id) = &ws_id {
                        for secret_name in env_file.secrets {
                            if let Ok(Some(sec)) = secrets.get(id, env, &secret_name) {
                                scope
                                    .env_secrets
                                    .insert(secret_name, sec.expose().to_owned());
                            }
                        }
                    }
                }
            }
            if let Some(id) = ws_id {
                let alg_secret_ref = match &spec.algorithm {
                    SignatureAlgorithm::Hmac { secret_ref, .. } => Some(secret_ref),
                    SignatureAlgorithm::RsaPkcs1v15 {
                        private_key_ref, ..
                    } => Some(private_key_ref),
                    SignatureAlgorithm::Custom { secret_ref, .. } => secret_ref.as_ref(),
                };
                if let Some(sr) = alg_secret_ref {
                    if let Some(val) =
                        lookup_signing_secret(secrets, &id, sr.scope.as_deref(), env_name, &sr.name)
                    {
                        secret_values.insert(sr.name.clone(), val);
                    }
                }
            }
        }
    }

    FullSendInput {
        request: req_file,
        scope,
        auth_resolved: AuthConfig::None,
        signature_resolved: Some(spec),
        secret_values,
        confirm_unresolved: true,
        dyn_seed: 1,
    }
}

fn map_verification_report_to_dto(
    report: VerificationReport,
) -> Result<VerificationReportDto, IpcError> {
    let verdict = match report.verdict {
        VerificationVerdict::Match => "match".to_owned(),
        VerificationVerdict::Mismatch => "mismatch".to_owned(),
    };
    let string_diff = report
        .string_diff
        .map(serde_json::to_value)
        .transpose()
        .map_err(|e| IpcError::new(ErrorCode::Internal, format!("serialize stringDiff: {e}")))?;
    let signature_diff = report
        .signature_diff
        .map(serde_json::to_value)
        .transpose()
        .map_err(|e| IpcError::new(ErrorCode::Internal, format!("serialize signatureDiff: {e}")))?;
    let mut component_diffs = Vec::with_capacity(report.component_diffs.len());
    for row in report.component_diffs {
        component_diffs.push(serde_json::to_value(row).map_err(|e| {
            IpcError::new(ErrorCode::Internal, format!("serialize componentDiff: {e}"))
        })?);
    }
    let clock_skew = report.clock_skew.map(|s| ClockSkewHintDto {
        expected_raw: s.expected_raw,
        actual_raw: s.actual_raw,
        delta_seconds: s.delta_seconds,
    });
    let checklist = report
        .checklist
        .into_iter()
        .map(|item| {
            let kind = serde_json::to_value(item.kind)
                .ok()
                .and_then(|v| v.as_str().map(ToOwned::to_owned))
                .unwrap_or_else(|| format!("{:?}", item.kind));
            ChecklistItemDto {
                kind,
                title: item.title,
                evidence: item.evidence,
            }
        })
        .collect();

    Ok(VerificationReportDto {
        verdict,
        mode: report.mode,
        computed_signature: report.computed_signature,
        expected_signature: report.expected_signature,
        computed_signing_string: report.computed_signing_string,
        expected_signing_string: report.expected_signing_string,
        string_diff,
        signature_diff,
        component_diffs,
        clock_skew,
        checklist,
    })
}

fn map_probe_report_to_dto(report: ProbeReport) -> ProbeReportDto {
    ProbeReportDto {
        attempted: report.attempted,
        total_applicable: report.total_applicable,
        limit: report.limit,
        limit_reached: report.limit_reached,
        cancelled: report.cancelled,
        matches: report
            .matches
            .into_iter()
            .map(|m| ProbeMatchDto {
                distance: m.distance,
                differing_dimensions: m
                    .differing_dimensions
                    .into_iter()
                    .map(|d| DimensionDeltaDto {
                        dimension: d.dimension,
                        baseline: d.baseline,
                        matched: d.matched,
                    })
                    .collect(),
            })
            .collect(),
    }
}

#[tauri::command]
pub async fn signature_verify(
    state: State<'_, AppState>,
    request: SignatureVerifyRequestDto,
) -> Result<VerificationReportDto, IpcError> {
    let current = Arc::clone(&state.current);
    let secrets = Arc::clone(&state.secrets);
    blocking(move || {
        let spec = parse_spec_value(request.spec)?;
        if let Err(issues) = validate_signature_profile(&spec) {
            return Err(validation_issues_error(issues));
        }
        let expected: ExpectedVerificationInput = serde_json::from_value(request.expected)
            .map_err(|e| {
                IpcError::new(
                    ErrorCode::InvalidArgument,
                    format!("invalid expected verification input: {e}"),
                )
            })?;
        let utc_millis = request.utc_millis.unwrap_or_else(now_utc_millis);
        let input = build_verification_send_input(
            &current,
            secrets.as_ref(),
            request.method,
            request.url,
            request.headers,
            request.body,
            request.env_name.as_deref(),
            spec,
        );
        let report = verify_request_signature(
            &input,
            &expected,
            request.expected_timestamp_hint.as_deref(),
            utc_millis,
        )
        .map_err(map_pipeline_error)?;
        map_verification_report_to_dto(report)
    })
    .await
}

#[tauri::command]
pub async fn signature_probe_start(
    state: State<'_, AppState>,
    request: SignatureProbeStartRequestDto,
    on_event: Channel<SignatureProbeEventDto>,
) -> Result<String, IpcError> {
    let spec = parse_spec_value(request.spec)?;
    if let Err(issues) = validate_signature_profile(&spec) {
        return Err(validation_issues_error(issues));
    }

    let limit = match request.limit {
        Some(l) => l.clamp(1, 10_000) as usize,
        None => state
            .settings
            .get()
            .map(|s| s.effective_probe_attempt_limit())
            .unwrap_or(1200) as usize,
    };

    let probe_id = format!("probe-{}", PROBE_SEQ.fetch_add(1, Ordering::Relaxed));
    let cancel = CancellationToken::new();
    {
        let mut guard = lock(&state.signature_probes)?;
        guard.insert(probe_id.clone(), cancel.clone());
    }

    let current = Arc::clone(&state.current);
    let secrets = Arc::clone(&state.secrets);
    let probes = Arc::clone(&state.signature_probes);
    let probe_id_task = probe_id.clone();

    tauri::async_runtime::spawn_blocking(move || {
        let utc_millis = request.utc_millis.unwrap_or_else(now_utc_millis);
        let input = build_verification_send_input(
            &current,
            secrets.as_ref(),
            request.method,
            request.url,
            request.headers,
            request.body,
            request.env_name.as_deref(),
            spec,
        );

        let result = run_cancellable_probe(
            &input,
            &request.expected_signature,
            limit,
            utc_millis,
            cancel,
            &|ev| {
                let _ = on_event.send(SignatureProbeEventDto::Progress {
                    probe_id: probe_id_task.clone(),
                    attempted: ev.attempted,
                    total: ev.total,
                });
            },
        );

        if let Ok(mut guard) = probes.lock() {
            guard.remove(&probe_id_task);
        }

        match result {
            Ok(report) => {
                let _ = on_event.send(SignatureProbeEventDto::Done {
                    probe_id: probe_id_task,
                    report: map_probe_report_to_dto(report),
                });
            }
            Err(err) => {
                let _ = on_event.send(SignatureProbeEventDto::Error {
                    probe_id: probe_id_task,
                    message: err.to_string(),
                });
            }
        }
    });

    Ok(probe_id)
}

#[tauri::command]
pub async fn signature_probe_cancel(
    state: State<'_, AppState>,
    probe_id: String,
) -> Result<bool, IpcError> {
    let guard = lock(&state.signature_probes)?;
    if let Some(token) = guard.get(&probe_id) {
        token.cancel();
        Ok(true)
    } else {
        Ok(false)
    }
}

#[tauri::command]
pub async fn signature_diff_copy_text(
    report: serde_json::Value,
    probe: Option<serde_json::Value>,
) -> Result<String, IpcError> {
    blocking(move || {
        let parsed_report: VerificationReport = serde_json::from_value(report).map_err(|e| {
            IpcError::new(
                ErrorCode::InvalidArgument,
                format!("invalid verification report: {e}"),
            )
        })?;
        let parsed_probe: Option<ProbeReport> =
            probe.map(serde_json::from_value).transpose().map_err(|e| {
                IpcError::new(
                    ErrorCode::InvalidArgument,
                    format!("invalid probe report: {e}"),
                )
            })?;
        let redactor = SecretRedactor::new(std::iter::empty::<&str>());
        Ok(format_verification_diff_text(
            &parsed_report,
            parsed_probe.as_ref(),
            &redactor,
        ))
    })
    .await
}

#[tauri::command]
pub async fn signature_variation_matrix_docs() -> Result<Vec<VariationDimensionDocDto>, IpcError> {
    Ok(variation_matrix_docs()
        .into_iter()
        .map(|d| VariationDimensionDocDto {
            name: d.name,
            variants: d.variants,
            count: d.count,
            description: d.description,
        })
        .collect())
}

#[tauri::command]
pub async fn signature_probe_limit_get(state: State<'_, AppState>) -> Result<u32, IpcError> {
    let settings = Arc::clone(&state.settings);
    blocking(move || Ok(settings.get()?.effective_probe_attempt_limit())).await
}

#[tauri::command]
pub async fn signature_probe_limit_set(
    state: State<'_, AppState>,
    limit: u32,
) -> Result<u32, IpcError> {
    let settings = Arc::clone(&state.settings);
    blocking(move || Ok(settings.set_signature_probe_attempt_limit(limit)?)).await
}

#[tauri::command]
pub async fn api_history_attach_verification(
    state: State<'_, AppState>,
    history_id: String,
    verification_json: String,
) -> Result<bool, IpcError> {
    let root = current_workspace_root(&state.current)?;
    blocking(move || {
        serde_json::from_str::<serde_json::Value>(&verification_json).map_err(|e| {
            IpcError::new(
                ErrorCode::InvalidArgument,
                format!("verification_json must be valid JSON: {e}"),
            )
        })?;
        let redactor = SecretRedactor::new(std::iter::empty::<&str>());
        let scrubbed = VerificationHistoryRecorder::scrub_json(&verification_json, &redactor);
        let mut conn = open_workspace_db(&root)?;
        Ok(ApiHistoryStore::attach_verification(
            &mut conn,
            &history_id,
            &scrubbed,
        )?)
    })
    .await
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn self_test_vectors_all_pass() {
        let results = run_self_test_vectors();
        assert_eq!(results.len(), 13);
        for v in &results {
            assert!(
                v.passed,
                "self-test vector '{}' ({}) failed: expected='{}', actual='{}', err={:?}",
                v.id, v.standard, v.expected, v.actual, v.error
            );
            assert!(v.error.is_none());
        }
    }
}
