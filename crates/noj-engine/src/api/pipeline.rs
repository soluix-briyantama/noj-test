//! Full `Variables -> UnresolvedGuard -> Auth -> Send` pipeline (#715, #722, #767, #769, #772).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use noj_core::api::schema::FormField;
use noj_core::api::{
    substitute_template, ApiRequestFile, ApiVarScope, AuthApplyTarget, AuthConfig, AuthError,
    AuthRegistry, EngineExchangeSummary, EngineRequest, HttpTransportError, MemoizedDynamicCtx,
    RequestBodySpec, SecretRef,
};
use tokio_util::sync::CancellationToken;

use crate::api::{ApiSendEvent, ApiSendPipeline};

static PREPARED_SEND_SEQ: AtomicU64 = AtomicU64::new(1);

/// Input for preparing a full outbound API send across variables, auth, and unresolved guards.
#[derive(Debug, Clone)]
pub struct FullSendInput {
    pub request: ApiRequestFile,
    pub scope: ApiVarScope,
    pub auth_resolved: AuthConfig,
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
}

impl fmt::Display for PipelinePrepareError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnresolvedPlaceholders(names) => {
                write!(f, "unresolved placeholders: {}", names.join(", "))
            }
            Self::Auth(err) => write!(f, "auth error: {err}"),
        }
    }
}

impl std::error::Error for PipelinePrepareError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::UnresolvedPlaceholders(_) => None,
            Self::Auth(err) => Some(err),
        }
    }
}

impl From<AuthError> for PipelinePrepareError {
    fn from(err: AuthError) -> Self {
        Self::Auth(err)
    }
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

/// Deterministic variant of `prepare_send` accepting an explicit UTC epoch millisecond timestamp.
pub fn prepare_send_at(
    input: &FullSendInput,
    utc_millis: i64,
) -> Result<PreparedSend, PipelinePrepareError> {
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

    let body = match &req.body {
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

    let final_url = append_query_params(&resolved_url, &query_params);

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

    Ok(PreparedSend {
        engine_request,
        used_secrets: acc.used_secrets,
        unresolved: acc.unresolved,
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
