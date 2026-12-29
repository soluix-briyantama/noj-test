//! Effective variable resolution (AD5 6-level precedence) and post-response extraction apply
//! (#570, #632, #650).

use std::collections::{BTreeMap, BTreeSet};

use noj_core::api::schema::{ExtractionRule, ExtractionTargetScope};
use noj_core::api::vars::{evaluate_extraction, ApiVarScope, MemoizedDynamicCtx, VarOrigin};
use noj_core::secrets::SECRET_MASK;

/// Single variable in the effective-variables inspection table, with secrets masked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectiveVarEntry {
    pub name: String,
    pub value_masked: String,
    pub origin: VarOrigin,
    pub is_secret: bool,
}

/// Outcome of evaluating one post-response extraction rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtractionResult {
    pub rule_name: String,
    pub target_var: String,
    pub target_scope: ExtractionTargetScope,
    pub extracted_value: Option<String>,
    pub succeeded: bool,
}

/// Evaluates all variables visible in `scope` using AD5 6-level precedence
/// (`local` > `env_secrets` > `env_current` > `env_initial` > `folders` > `collection` > `global`)
/// and masks secret values before returning.
pub fn compute_effective_variables(scope: &ApiVarScope) -> Vec<EffectiveVarEntry> {
    let mut names = BTreeSet::new();
    names.extend(scope.local.keys().cloned());
    names.extend(scope.env_secrets.keys().cloned());
    names.extend(scope.env_current.keys().cloned());
    names.extend(scope.env_initial.keys().cloned());
    for (_, folder_vars) in &scope.folders {
        names.extend(folder_vars.keys().cloned());
    }
    names.extend(scope.collection.keys().cloned());
    names.extend(scope.global.keys().cloned());

    let mut dyn_ctx = MemoizedDynamicCtx::new(0, 0);
    let mut out = Vec::with_capacity(names.len());
    for name in names {
        if let Some(resolved) = scope.resolve(&name, &mut dyn_ctx) {
            let value_masked = if resolved.is_secret {
                SECRET_MASK.to_owned()
            } else {
                resolved.value
            };
            out.push(EffectiveVarEntry {
                name,
                value_masked,
                origin: resolved.origin,
                is_secret: resolved.is_secret,
            });
        }
    }
    out
}

/// Evaluates all `rules` against the HTTP response and writes successful extractions into
/// `target_vars`. Failed or disabled rules NEVER clobber prior values in `target_vars`.
pub fn apply_extractions(
    rules: &[ExtractionRule],
    status: u16,
    headers: &[(String, String)],
    body: &str,
    target_vars: &mut BTreeMap<String, String>,
) -> Vec<ExtractionResult> {
    let mut results = Vec::with_capacity(rules.len());
    for rule in rules {
        let extracted = evaluate_extraction(rule, status, headers, body);
        let succeeded = extracted.is_some();
        if let Some(val) = &extracted {
            target_vars.insert(rule.target_var.clone(), val.clone());
        }
        results.push(ExtractionResult {
            rule_name: rule.name.clone(),
            target_var: rule.target_var.clone(),
            target_scope: rule.target_scope,
            extracted_value: extracted,
            succeeded,
        });
    }
    results
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use noj_core::api::schema::ExtractionSource;

    #[test]
    fn compute_effective_variables_follows_ad5_precedence_and_masks_secrets() {
        let mut scope = ApiVarScope::default();
        scope
            .global
            .insert("baseUrl".into(), "https://global.example.com".into());
        scope.global.insert("onlyGlobal".into(), "g".into());
        scope
            .collection
            .insert("baseUrl".into(), "https://col.example.com".into());
        scope.folders.push((
            "inner".into(),
            BTreeMap::from([("folderVar".into(), "inner-val".into())]),
        ));
        scope.folders.push((
            "outer".into(),
            BTreeMap::from([("folderVar".into(), "outer-val".into())]),
        ));
        scope
            .env_initial
            .insert("baseUrl".into(), "https://env-init.example.com".into());
        scope
            .env_current
            .insert("baseUrl".into(), "https://env-cur.example.com".into());
        scope
            .env_secrets
            .insert("apiKey".into(), "super-secret-token".into());
        scope
            .local
            .insert("localOverride".into(), "local-val".into());

        let vars = compute_effective_variables(&scope);
        let by_name: BTreeMap<&str, &EffectiveVarEntry> =
            vars.iter().map(|v| (v.name.as_str(), v)).collect();

        assert_eq!(
            by_name["baseUrl"].value_masked,
            "https://env-cur.example.com"
        );
        assert_eq!(by_name["baseUrl"].origin, VarOrigin::Environment);
        assert_eq!(by_name["apiKey"].value_masked, SECRET_MASK);
        assert!(by_name["apiKey"].is_secret);
        assert_eq!(by_name["folderVar"].value_masked, "inner-val");
        assert_eq!(
            by_name["folderVar"].origin,
            VarOrigin::Folder("inner".into())
        );
        assert_eq!(by_name["onlyGlobal"].origin, VarOrigin::Global);
        assert_eq!(by_name["localOverride"].origin, VarOrigin::Local);
    }

    #[test]
    fn apply_extractions_updates_on_success_and_preserves_prior_on_failure() {
        let rules = vec![
            ExtractionRule {
                name: "Extract Token".into(),
                source: ExtractionSource::JsonPath("$.auth.token".into()),
                target_scope: ExtractionTargetScope::Environment,
                target_var: "accessToken".into(),
                enabled: true,
            },
            ExtractionRule {
                name: "Missing Field".into(),
                source: ExtractionSource::JsonPath("$.missing.field".into()),
                target_scope: ExtractionTargetScope::Environment,
                target_var: "preservedVar".into(),
                enabled: true,
            },
            ExtractionRule {
                name: "Header ETag".into(),
                source: ExtractionSource::Header("ETag".into()),
                target_scope: ExtractionTargetScope::Local,
                target_var: "etag".into(),
                enabled: true,
            },
        ];

        let mut vars = BTreeMap::from([("preservedVar".into(), "keep-me".into())]);
        let headers = vec![("ETag".into(), "\"v1\"".into())];
        let body = r#"{"auth":{"token":"tok-abc"}}"#;

        let results = apply_extractions(&rules, 200, &headers, body, &mut vars);
        assert_eq!(results.len(), 3);
        assert!(results[0].succeeded);
        assert_eq!(results[0].extracted_value.as_deref(), Some("tok-abc"));
        assert!(!results[1].succeeded);
        assert!(results[1].extracted_value.is_none());
        assert!(results[2].succeeded);

        assert_eq!(vars["accessToken"], "tok-abc");
        assert_eq!(vars["preservedVar"], "keep-me");
        assert_eq!(vars["etag"], "\"v1\"");
    }
}
