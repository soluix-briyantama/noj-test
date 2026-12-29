//! Component source extraction for canonical signing strings (`#830`, `AR6.3`).

use std::collections::BTreeMap;

use crate::api::json_cst::minify_json_cst;
use crate::api::signing::model::ComponentSource;
use crate::api::signing::transforms::TransformError;

/// Borrowed view of the outbound request inputs used to resolve signing components.
#[derive(Debug, Clone, Copy)]
pub struct SigningRequestContext<'a> {
    pub method: &'a str,
    pub path: &'a str,
    pub query: &'a str,
    pub headers: &'a [(String, String)],
    pub body: &'a str,
    pub timestamp: &'a str,
    pub nonce: &'a str,
    pub variables: &'a BTreeMap<String, String>,
    pub extracted_fields: &'a BTreeMap<String, String>,
}

/// Resolves a single `ComponentSource` against `ctx`.
pub fn resolve_source(
    source: &ComponentSource,
    ctx: &SigningRequestContext<'_>,
) -> Result<String, TransformError> {
    match source {
        ComponentSource::Method => Ok(ctx.method.to_owned()),
        ComponentSource::Path => Ok(ctx.path.to_owned()),
        ComponentSource::PathAndQuery => {
            if ctx.query.is_empty() {
                Ok(ctx.path.to_owned())
            } else {
                Ok(format!("{}?{}", ctx.path, ctx.query))
            }
        }
        ComponentSource::Query => Ok(ctx.query.to_owned()),
        ComponentSource::Header {
            name,
            case_insensitive,
        } => {
            let values: Vec<&str> = ctx
                .headers
                .iter()
                .filter(|(k, _)| {
                    if *case_insensitive {
                        k.eq_ignore_ascii_case(name)
                    } else {
                        k == name
                    }
                })
                .map(|(_, v)| v.as_str())
                .collect();
            Ok(values.join(","))
        }
        ComponentSource::BodyRaw => Ok(ctx.body.to_owned()),
        ComponentSource::BodyJsonMinified => {
            minify_json_cst(ctx.body).map_err(|e| TransformError::InvalidJson(e.to_string()))
        }
        ComponentSource::Timestamp => Ok(ctx.timestamp.to_owned()),
        ComponentSource::Nonce => Ok(ctx.nonce.to_owned()),
        ComponentSource::Literal { value } => Ok(value.clone()),
        ComponentSource::Variable { name } => {
            Ok(ctx.variables.get(name).cloned().unwrap_or_default())
        }
        ComponentSource::ExtractedField { name } => {
            Ok(ctx.extracted_fields.get(name).cloned().unwrap_or_default())
        }
    }
}
