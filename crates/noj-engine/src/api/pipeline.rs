//! Full `Variables -> UnresolvedGuard -> Auth -> Send` pipeline (#715, #722, #767, #769, #772).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use noj_core::api::json_cst::CstPathSegment;
use noj_core::api::schema::FormField;
use noj_core::api::signing::{
    apply_placements, decode_hmac_key, format_timestamp, generate_nonce, parse_rsa_private_key_pem,
    prepare_body_for_signing, ComponentSource, CustomSignatureBuilder, HmacKeyEncoding,
    NonceFormat, PlacementTarget, ResolvedComponentValue, SignatureAlgorithm, SignaturePlacement,
    SignatureProfileSpec, SigningComponent, SigningError, SigningRequestContext,
    SigningSecretInput,
};
use noj_core::api::{
    substitute_template, ApiRequestFile, ApiVarScope, AuthApplyTarget, AuthConfig, AuthError,
    AuthRegistry, EngineExchangeSummary, EngineRequest, HttpTransportError, MemoizedDynamicCtx,
    RequestBodySpec, SecretRef,
};
use tokio_util::sync::CancellationToken;

use crate::api::{ApiSendEvent, ApiSendPipeline};

static PREPARED_SEND_SEQ: AtomicU64 = AtomicU64::new(1);

/// Input for preparing a full outbound API send across variables, auth, signature, and unresolved guards.
#[derive(Debug, Clone)]
pub struct FullSendInput {
    pub request: ApiRequestFile,
    pub scope: ApiVarScope,
    pub auth_resolved: AuthConfig,
    pub signature_resolved: Option<SignatureProfileSpec>,
    pub secret_values: BTreeMap<String, String>,
    pub confirm_unresolved: bool,
    pub dyn_seed: u64,
}

/// Prepared outbound request with collected secret values for redaction and any unresolved names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreparedSend {
    pub engine_request: EngineRequest,
    pub used_secrets: Vec<String>,
    pub unresolved: Vec<String>,
}

/// Errors returned while preparing an outbound request before transport dispatch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PipelinePrepareError {
    UnresolvedPlaceholders(Vec<String>),
    Auth(AuthError),
    Signing(SigningError),
}

impl fmt::Display for PipelinePrepareError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnresolvedPlaceholders(names) => {
                write!(f, "unresolved placeholders: {}", names.join(", "))
            }
            Self::Auth(err) => write!(f, "auth error: {err}"),
            Self::Signing(err) => write!(f, "signing error: {err}"),
        }
    }
}

impl std::error::Error for PipelinePrepareError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::UnresolvedPlaceholders(_) => None,
            Self::Auth(err) => Some(err),
            Self::Signing(err) => Some(err),
        }
    }
}

impl From<AuthError> for PipelinePrepareError {
    fn from(err: AuthError) -> Self {
        Self::Auth(err)
    }
}

impl From<SigningError> for PipelinePrepareError {
    fn from(err: SigningError) -> Self {
        Self::Signing(err)
    }
}

/// Internal signature execution details shared with `SignatureService::preview`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SignatureExecutionDetails {
    pub components: Vec<ResolvedComponentValue>,
    pub signing_string: String,
    pub hashed_body: Option<String>,
    pub final_body: Option<String>,
    pub signature: String,
    pub placements_applied: Vec<String>,
}

/// Internal output of `prepare_send_internal` pairing `PreparedSend` with optional signature details.
#[derive(Debug, Clone)]
pub(crate) struct PreparedSendInternal {
    pub prepared: PreparedSend,
    pub signature_details: Option<SignatureExecutionDetails>,
}

#[derive(Default)]
struct ResolveAccumulator {
    unresolved: Vec<String>,
    unresolved_seen: BTreeSet<String>,
    used_secrets: Vec<String>,
    secrets_seen: BTreeSet<String>,
}

impl ResolveAccumulator {
    fn record_unresolved(&mut self, names: impl IntoIterator<Item = String>) {
        for name in names {
            if self.unresolved_seen.insert(name.clone()) {
                self.unresolved.push(name);
            }
        }
    }

    fn record_secret_value(&mut self, value: String) {
        if !value.is_empty() && self.secrets_seen.insert(value.clone()) {
            self.used_secrets.push(value);
        }
    }

    fn substitute(
        &mut self,
        input: &str,
        scope: &ApiVarScope,
        dyn_ctx: &mut MemoizedDynamicCtx,
    ) -> String {
        let res = substitute_template(input, scope, dyn_ctx);
        self.record_unresolved(res.unresolved);
        for var_name in res.used_secrets {
            if let Some(secret_val) = scope.env_secrets.get(&var_name) {
                self.record_secret_value(secret_val.clone());
            }
        }
        res.rendered
    }
}

fn resolve_secret_ref(
    secret_ref: &SecretRef,
    input: &FullSendInput,
    dyn_ctx: &mut MemoizedDynamicCtx,
    acc: &mut ResolveAccumulator,
    resolved_secrets: &mut BTreeMap<String, String>,
) {
    let raw = if let Some(val) = input.secret_values.get(&secret_ref.name) {
        Some(val.as_str())
    } else if secret_ref.name.contains("{{") {
        Some(secret_ref.name.as_str())
    } else {
        None
    };

    if let Some(raw_val) = raw {
        let rendered = acc.substitute(raw_val, &input.scope, dyn_ctx);
        acc.record_secret_value(rendered.clone());
        resolved_secrets.insert(secret_ref.name.clone(), rendered);
    }
}

fn append_query_params(base_url: &str, params: &[(String, String)]) -> String {
    if params.is_empty() {
        return base_url.to_owned();
    }

    let (before_frag, frag) = match base_url.split_once('#') {
        Some((head, tail)) => (head, Some(tail)),
        None => (base_url, None),
    };

    let mut out = String::with_capacity(base_url.len() + params.len() * 16);
    out.push_str(before_frag);

    let mut first = true;
    for (k, v) in params {
        if first {
            if before_frag.ends_with('?') || before_frag.ends_with('&') {
                // already has a trailing separator
            } else if before_frag.contains('?') {
                out.push('&');
            } else {
                out.push('?');
            }
            first = false;
        } else {
            out.push('&');
        }
        out.push_str(k);
        out.push('=');
        out.push_str(v);
    }

    if let Some(f) = frag {
        out.push('#');
        out.push_str(f);
    }
    out
}

fn apply_cookies(headers: &mut Vec<(String, String)>, cookies: &[(String, String)]) {
    if cookies.is_empty() {
        return;
    }
    let appended = cookies
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("; ");

    if let Some((_, existing)) = headers
        .iter_mut()
        .find(|(name, _)| name.eq_ignore_ascii_case("cookie"))
    {
        if existing.trim().is_empty() {
            *existing = appended;
        } else {
            existing.push_str("; ");
            existing.push_str(&appended);
        }
    } else {
        headers.push(("Cookie".to_owned(), appended));
    }
}

fn now_utc_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

/// Runs Stage 1 (Variables), UnresolvedGuard, and Stage 2 (Auth) to produce a `PreparedSend`.
pub fn prepare_send(input: &FullSendInput) -> Result<PreparedSend, PipelinePrepareError> {
    prepare_send_at(input, now_utc_millis())
}

fn extract_url_path_and_query(url: &str) -> (&str, &str) {
    let without_frag = url.split('#').next().unwrap_or(url);
    let (before_query, query) = without_frag.split_once('?').unwrap_or((without_frag, ""));
    let path = if let Some(scheme_idx) = before_query.find("://") {
        let after_scheme = &before_query[scheme_idx + 3..];
        match after_scheme.find('/') {
            Some(slash_idx) => &after_scheme[slash_idx..],
            None => "/",
        }
    } else {
        before_query
    };
    (path, query)
}

fn format_placement_label(placement: &SignaturePlacement) -> String {
    match placement {
        SignaturePlacement::Header { name } => format!("header:{name}"),
        SignaturePlacement::QueryParam { name } => format!("query:{name}"),
        SignaturePlacement::BodyJsonField { path } => {
            let mut out = String::from("body:");
            for (idx, seg) in path.iter().enumerate() {
                if idx > 0 {
                    out.push('.');
                }
                match seg {
                    CstPathSegment::ObjectEntry { key, .. } => out.push_str(key),
                    CstPathSegment::ArrayIndex(i) => out.push_str(&format!("[{i}]")),
                }
            }
            out
        }
    }
}

fn resolve_signing_secret_value(
    secret_ref: &SecretRef,
    input: &FullSendInput,
    dyn_ctx: &mut MemoizedDynamicCtx,
    acc: &mut ResolveAccumulator,
    resolved_secrets: &mut BTreeMap<String, String>,
) -> Option<String> {
    resolve_secret_ref(secret_ref, input, dyn_ctx, acc, resolved_secrets);
    if let Some(val) = resolved_secrets.get(&secret_ref.name) {
        return Some(val.clone());
    }
    if let Some(resolved) = input.scope.resolve(&secret_ref.name, dyn_ctx) {
        acc.record_secret_value(resolved.value.clone());
        resolved_secrets.insert(secret_ref.name.clone(), resolved.value.clone());
        return Some(resolved.value);
    }
    None
}

/// Deterministic variant of `prepare_send` accepting an explicit UTC epoch millisecond timestamp.
pub fn prepare_send_at(
    input: &FullSendInput,
    utc_millis: i64,
) -> Result<PreparedSend, PipelinePrepareError> {
    prepare_send_internal(input, utc_millis).map(|res| res.prepared)
}

/// Shared Stage 1–2.5 pipeline implementation used by both `prepare_send_at` and `SignatureService::preview`.
pub(crate) fn prepare_send_internal(
    input: &FullSendInput,
    utc_millis: i64,
) -> Result<PreparedSendInternal, PipelinePrepareError> {
    let mut dyn_ctx = MemoizedDynamicCtx::new(utc_millis, input.dyn_seed);
    let mut acc = ResolveAccumulator::default();
    let req = &input.request;

    // Stage 1: Variables resolution (#772)
    let resolved_url = acc.substitute(&req.url, &input.scope, &mut dyn_ctx);

    let mut query_params = Vec::with_capacity(req.params.len());
    for row in &req.params {
        if !row.enabled {
            continue;
        }
        let k = acc.substitute(&row.key, &input.scope, &mut dyn_ctx);
        let v = acc.substitute(&row.value, &input.scope, &mut dyn_ctx);
        query_params.push((k, v));
    }

    let mut headers = Vec::with_capacity(req.headers.len());
    for row in &req.headers {
        if !row.enabled {
            continue;
        }
        let k = acc.substitute(&row.key, &input.scope, &mut dyn_ctx);
        let v = acc.substitute(&row.value, &input.scope, &mut dyn_ctx);
        headers.push((k, v));
    }

    let mut body = match &req.body {
        RequestBodySpec::None => Vec::new(),
        RequestBodySpec::Json { raw } => {
            // Preserve unedited JSON bodies without `{{` byte-for-byte (#624).
            if !raw.contains("{{") {
                raw.as_bytes().to_vec()
            } else {
                acc.substitute(raw, &input.scope, &mut dyn_ctx).into_bytes()
            }
        }
        RequestBodySpec::Raw { content, .. } => {
            if !content.contains("{{") {
                content.as_bytes().to_vec()
            } else {
                acc.substitute(content, &input.scope, &mut dyn_ctx)
                    .into_bytes()
            }
        }
        RequestBodySpec::UrlEncoded { fields } => {
            let mut pairs = Vec::new();
            for row in fields {
                if !row.enabled {
                    continue;
                }
                let k = acc.substitute(&row.key, &input.scope, &mut dyn_ctx);
                let v = acc.substitute(&row.value, &input.scope, &mut dyn_ctx);
                pairs.push(format!("{k}={v}"));
            }
            pairs.join("&").into_bytes()
        }
        RequestBodySpec::FormData { fields } => {
            let mut lines = Vec::new();
            for field in fields {
                if let FormField::Text {
                    key,
                    value,
                    enabled: true,
                    ..
                } = field
                {
                    let k = acc.substitute(key, &input.scope, &mut dyn_ctx);
                    let v = acc.substitute(value, &input.scope, &mut dyn_ctx);
                    lines.push(format!("{k}={v}"));
                }
            }
            lines.join("&").into_bytes()
        }
        RequestBodySpec::Binary { .. } => Vec::new(),
    };

    // Stage 1 (cont.): Resolve `{{name}}` inside Auth fields (#715)
    let mut resolved_secrets: BTreeMap<String, String> = BTreeMap::new();
    let resolved_auth = match &input.auth_resolved {
        AuthConfig::Inherit => AuthConfig::Inherit,
        AuthConfig::None => AuthConfig::None,
        AuthConfig::Basic {
            username,
            password_ref,
            charset,
        } => {
            let resolved_username = acc.substitute(username, &input.scope, &mut dyn_ctx);
            resolve_secret_ref(
                password_ref,
                input,
                &mut dyn_ctx,
                &mut acc,
                &mut resolved_secrets,
            );
            AuthConfig::Basic {
                username: resolved_username,
                password_ref: password_ref.clone(),
                charset: *charset,
            }
        }
        AuthConfig::Bearer { token_ref, prefix } => {
            let resolved_prefix = acc.substitute(prefix, &input.scope, &mut dyn_ctx);
            resolve_secret_ref(
                token_ref,
                input,
                &mut dyn_ctx,
                &mut acc,
                &mut resolved_secrets,
            );
            AuthConfig::Bearer {
                token_ref: token_ref.clone(),
                prefix: resolved_prefix,
            }
        }
        AuthConfig::ApiKey {
            key,
            value_ref,
            placement,
        } => {
            let resolved_key = acc.substitute(key, &input.scope, &mut dyn_ctx);
            resolve_secret_ref(
                value_ref,
                input,
                &mut dyn_ctx,
                &mut acc,
                &mut resolved_secrets,
            );
            AuthConfig::ApiKey {
                key: resolved_key,
                value_ref: value_ref.clone(),
                placement: *placement,
            }
        }
    };

    // UnresolvedGuard (#769)
    if !input.confirm_unresolved && !acc.unresolved.is_empty() {
        return Err(PipelinePrepareError::UnresolvedPlaceholders(acc.unresolved));
    }

    // Stage 2: Auth application via AuthRegistry (#722)
    let mut auth_target = AuthApplyTarget::default();
    let registry = AuthRegistry::default();
    registry.apply(
        &resolved_auth,
        &|secret_ref| resolved_secrets.get(&secret_ref.name).cloned(),
        &mut auth_target,
    )?;

    headers.extend(auth_target.headers);
    query_params.extend(auth_target.query);
    apply_cookies(&mut headers, &auth_target.cookies);

    let mut final_url = append_query_params(&resolved_url, &query_params);

    // Stage 2.5: Signature generation & placement (#841, #847, #854, #855)
    let signature_details = if let Some(spec) = &input.signature_resolved {
        let mut sig_variables: BTreeMap<String, String> = BTreeMap::new();
        let mut sig_extracted: BTreeMap<String, String> = BTreeMap::new();

        let mut resolved_components = Vec::with_capacity(spec.components.len());
        for comp in &spec.components {
            let resolved_source = match &comp.source {
                ComponentSource::Header {
                    name,
                    case_insensitive,
                } => ComponentSource::Header {
                    name: acc.substitute(name, &input.scope, &mut dyn_ctx),
                    case_insensitive: *case_insensitive,
                },
                ComponentSource::Literal { value } => ComponentSource::Literal {
                    value: acc.substitute(value, &input.scope, &mut dyn_ctx),
                },
                ComponentSource::Variable { name } => {
                    let var_name = acc.substitute(name, &input.scope, &mut dyn_ctx);
                    if let Some(resolved) = input.scope.resolve(&var_name, &mut dyn_ctx) {
                        if resolved.is_secret {
                            acc.record_secret_value(resolved.value.clone());
                        }
                        sig_variables.insert(var_name.clone(), resolved.value);
                    } else if let Some(sec_val) = input.secret_values.get(&var_name) {
                        let rendered = acc.substitute(sec_val, &input.scope, &mut dyn_ctx);
                        acc.record_secret_value(rendered.clone());
                        sig_variables.insert(var_name.clone(), rendered);
                    }
                    ComponentSource::Variable { name: var_name }
                }
                ComponentSource::ExtractedField { name } => {
                    let field_name = acc.substitute(name, &input.scope, &mut dyn_ctx);
                    if let Some(resolved) = input.scope.resolve(&field_name, &mut dyn_ctx) {
                        if resolved.is_secret {
                            acc.record_secret_value(resolved.value.clone());
                        }
                        sig_extracted.insert(field_name.clone(), resolved.value);
                    }
                    ComponentSource::ExtractedField { name: field_name }
                }
                other => other.clone(),
            };
            resolved_components.push(SigningComponent {
                label: comp.label.clone(),
                source: resolved_source,
                transforms: comp.transforms.clone(),
            });
        }

        let mut resolved_placements = Vec::with_capacity(spec.placements.len());
        for placement in &spec.placements {
            resolved_placements.push(match placement {
                SignaturePlacement::Header { name } => SignaturePlacement::Header {
                    name: acc.substitute(name, &input.scope, &mut dyn_ctx),
                },
                SignaturePlacement::QueryParam { name } => SignaturePlacement::QueryParam {
                    name: acc.substitute(name, &input.scope, &mut dyn_ctx),
                },
                SignaturePlacement::BodyJsonField { path } => {
                    SignaturePlacement::BodyJsonField { path: path.clone() }
                }
            });
        }

        if !input.confirm_unresolved && !acc.unresolved.is_empty() {
            return Err(PipelinePrepareError::UnresolvedPlaceholders(acc.unresolved));
        }

        let resolved_spec = SignatureProfileSpec {
            algorithm: spec.algorithm.clone(),
            components: resolved_components,
            separator: spec.separator.clone(),
            trailing_newline: spec.trailing_newline,
            output_encoding: spec.output_encoding,
            placements: resolved_placements,
            timestamp: spec.timestamp,
            nonce: spec.nonce.clone(),
        };

        let timestamp = format_timestamp(dyn_ctx.now_utc_millis(), &resolved_spec.timestamp);
        let nonce = match &resolved_spec.nonce.format {
            NonceFormat::UuidV4 | NonceFormat::Hex { byte_len: 16 } => {
                dyn_ctx.resolve("$nonce").unwrap_or_else(|| {
                    generate_nonce(
                        dyn_ctx.now_utc_millis(),
                        input.dyn_seed,
                        &resolved_spec.nonce,
                    )
                })
            }
            _ => generate_nonce(
                dyn_ctx.now_utc_millis(),
                input.dyn_seed,
                &resolved_spec.nonce,
            ),
        };

        let has_body_placement = resolved_spec
            .placements
            .iter()
            .any(|p| matches!(p, SignaturePlacement::BodyJsonField { .. }));

        let signing_body = if has_body_placement {
            let body_utf8 = std::str::from_utf8(&body).map_err(|_| {
                SigningError::BodyPlacementInvalidJson("request body is not valid UTF-8".to_owned())
            })?;
            prepare_body_for_signing(body_utf8, &resolved_spec.placements)?
        } else {
            String::from_utf8_lossy(&body).into_owned()
        };

        let (url_path, url_query) = extract_url_path_and_query(&final_url);
        let sig_ctx = SigningRequestContext {
            method: &req.method,
            path: url_path,
            query: url_query,
            headers: &headers,
            body: &signing_body,
            timestamp: &timestamp,
            nonce: &nonce,
            variables: &sig_variables,
            extracted_fields: &sig_extracted,
        };

        let computed = match &resolved_spec.algorithm {
            SignatureAlgorithm::Hmac {
                secret_ref,
                key_encoding,
                ..
            } => {
                let raw_secret = resolve_signing_secret_value(
                    secret_ref,
                    input,
                    &mut dyn_ctx,
                    &mut acc,
                    &mut resolved_secrets,
                )
                .ok_or_else(|| SigningError::MissingSigningSecret(secret_ref.name.clone()))?;
                if *key_encoding == HmacKeyEncoding::Base64Decoded {
                    let decoded = decode_hmac_key(raw_secret.as_bytes(), *key_encoding)?;
                    if let Ok(decoded_str) = std::str::from_utf8(&decoded) {
                        acc.record_secret_value(decoded_str.to_owned());
                    }
                }
                CustomSignatureBuilder::build(
                    &resolved_spec,
                    &sig_ctx,
                    SigningSecretInput::HmacSecret(raw_secret.as_bytes()),
                )?
            }
            SignatureAlgorithm::RsaPkcs1v15 {
                private_key_ref, ..
            } => {
                let pem = resolve_signing_secret_value(
                    private_key_ref,
                    input,
                    &mut dyn_ctx,
                    &mut acc,
                    &mut resolved_secrets,
                )
                .ok_or_else(|| SigningError::MissingSigningSecret(private_key_ref.name.clone()))?;
                let pass_ref_colon = SecretRef::new(format!("{}:passphrase", private_key_ref.name));
                let pass_ref_under = SecretRef::new(format!("{}_passphrase", private_key_ref.name));
                let passphrase = resolve_signing_secret_value(
                    &pass_ref_colon,
                    input,
                    &mut dyn_ctx,
                    &mut acc,
                    &mut resolved_secrets,
                )
                .or_else(|| {
                    resolve_signing_secret_value(
                        &pass_ref_under,
                        input,
                        &mut dyn_ctx,
                        &mut acc,
                        &mut resolved_secrets,
                    )
                });
                let parsed_key = parse_rsa_private_key_pem(&pem, passphrase.as_deref())
                    .map_err(SigningError::from)?;
                CustomSignatureBuilder::build(
                    &resolved_spec,
                    &sig_ctx,
                    SigningSecretInput::RsaPrivateKey(&parsed_key),
                )?
            }
            SignatureAlgorithm::Custom {
                hash: Some(_),
                secret_ref: Some(secret_ref),
                key_encoding,
            } => {
                let raw_secret = resolve_signing_secret_value(
                    secret_ref,
                    input,
                    &mut dyn_ctx,
                    &mut acc,
                    &mut resolved_secrets,
                )
                .ok_or_else(|| SigningError::MissingSigningSecret(secret_ref.name.clone()))?;
                if *key_encoding == HmacKeyEncoding::Base64Decoded {
                    let decoded = decode_hmac_key(raw_secret.as_bytes(), *key_encoding)?;
                    if let Ok(decoded_str) = std::str::from_utf8(&decoded) {
                        acc.record_secret_value(decoded_str.to_owned());
                    }
                }
                CustomSignatureBuilder::build(
                    &resolved_spec,
                    &sig_ctx,
                    SigningSecretInput::HmacSecret(raw_secret.as_bytes()),
                )?
            }
            SignatureAlgorithm::Custom { .. } => {
                CustomSignatureBuilder::build(&resolved_spec, &sig_ctx, SigningSecretInput::None)?
            }
        };

        let mut target = PlacementTarget {
            headers,
            query_params,
            body: if has_body_placement {
                Some(String::from_utf8(body.clone()).map_err(|_| {
                    SigningError::BodyPlacementInvalidJson(
                        "request body is not valid UTF-8".to_owned(),
                    )
                })?)
            } else {
                None
            },
        };
        apply_placements(
            &mut target,
            &resolved_spec.placements,
            &computed.encoded_signature,
        )?;
        headers = target.headers;
        query_params = target.query_params;
        if let Some(updated_body) = target.body {
            body = updated_body.into_bytes();
        }
        final_url = append_query_params(&resolved_url, &query_params);

        let hashed_body = computed
            .assembled
            .hashed_body
            .or(has_body_placement.then_some(signing_body));
        let final_body = if body.is_empty() {
            None
        } else {
            Some(String::from_utf8_lossy(&body).into_owned())
        };
        let placements_applied = resolved_spec
            .placements
            .iter()
            .map(format_placement_label)
            .collect();

        Some(SignatureExecutionDetails {
            components: computed.assembled.components,
            signing_string: computed.assembled.signing_string,
            hashed_body,
            final_body,
            signature: computed.encoded_signature,
            placements_applied,
        })
    } else {
        None
    };

    let engine_request = EngineRequest {
        method: req.method.clone(),
        url: final_url,
        auto_encode_url: req.settings.auto_encode_url,
        headers,
        body,
        http_version: req.settings.http_version,
        connect_timeout_ms: u32::try_from(req.settings.connect_timeout_ms).unwrap_or(u32::MAX),
        read_timeout_ms: u32::try_from(req.settings.read_timeout_ms).unwrap_or(u32::MAX),
        follow_redirects: req.settings.follow_redirects,
        max_redirects: u32::from(req.settings.max_redirects),
        verify_tls: req.settings.verify_tls,
        decompress: true,
    };

    Ok(PreparedSendInternal {
        prepared: PreparedSend {
            engine_request,
            used_secrets: acc.used_secrets,
            unresolved: acc.unresolved,
        },
        signature_details,
    })
}

/// Stage 3 (Send, #767): Dispatches a `PreparedSend` through `ApiSendPipeline` (`HttpEngine` port only).
pub async fn execute_prepared_send(
    pipeline: &ApiSendPipeline,
    prepared: PreparedSend,
    cancel: CancellationToken,
    sink: Arc<dyn Fn(ApiSendEvent) + Send + Sync>,
) -> Result<EngineExchangeSummary, HttpTransportError> {
    let seq = PREPARED_SEND_SEQ.fetch_add(1, Ordering::Relaxed);
    let send_id = format!("send-{seq}");
    pipeline
        .execute_with_extra_secrets(
            send_id,
            prepared.engine_request,
            prepared.used_secrets,
            cancel,
            sink,
        )
        .await
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use noj_core::api::{ApiKeyPlacement, BasicCharset, KeyValueRow};

    use super::*;

    fn base_input(url: &str) -> FullSendInput {
        FullSendInput {
            request: ApiRequestFile::new("r1", "Test", "GET", url),
            scope: ApiVarScope::default(),
            auth_resolved: AuthConfig::None,
            signature_resolved: None,
            secret_values: BTreeMap::new(),
            confirm_unresolved: false,
            dyn_seed: 42,
        }
    }

    #[test]
    fn memoized_dynamic_uuid_is_consistent_across_url_headers_and_auth() {
        let mut input = base_input("https://api.example.com/items/{{$uuid}}");
        input
            .request
            .headers
            .push(KeyValueRow::new("X-Correlation-Id", "{{$uuid}}"));
        input.auth_resolved = AuthConfig::ApiKey {
            key: "X-Trace-Key".into(),
            value_ref: SecretRef::new("trace_key"),
            placement: ApiKeyPlacement::Header,
        };
        input
            .secret_values
            .insert("trace_key".into(), "tok-{{$uuid}}".into());

        let prepared = prepare_send_at(&input, 1_700_000_000_000).unwrap();
        let url_uuid = prepared
            .engine_request
            .url
            .rsplit('/')
            .next()
            .unwrap()
            .to_owned();
        assert_eq!(url_uuid.len(), 36);
        assert_eq!(
            prepared.engine_request.headers[0],
            ("X-Correlation-Id".into(), url_uuid.clone())
        );
        assert_eq!(
            prepared.engine_request.headers[1],
            ("X-Trace-Key".into(), format!("tok-{url_uuid}"))
        );
    }

    #[test]
    fn disabled_params_and_headers_do_not_trigger_unresolved_guard() {
        let mut input = base_input("https://api.example.com/ok");
        input.request.params.push(KeyValueRow {
            key: "skip".into(),
            value: "{{missing_param}}".into(),
            enabled: false,
            description: None,
        });
        input.request.headers.push(KeyValueRow {
            key: "X-Skip".into(),
            value: "{{missing_header}}".into(),
            enabled: false,
            description: None,
        });

        let prepared = prepare_send(&input).unwrap();
        assert_eq!(prepared.engine_request.url, "https://api.example.com/ok");
        assert!(prepared.engine_request.headers.is_empty());
        assert!(prepared.unresolved.is_empty());
    }

    #[test]
    fn basic_auth_missing_secret_returns_auth_error() {
        let mut input = base_input("https://api.example.com/secure");
        input.auth_resolved = AuthConfig::Basic {
            username: "alice".into(),
            password_ref: SecretRef::new("missing_pw"),
            charset: BasicCharset::Utf8,
        };

        let err = prepare_send(&input).unwrap_err();
        assert_eq!(
            err,
            PipelinePrepareError::Auth(AuthError::MissingSecret("missing_pw".into()))
        );
    }
}
