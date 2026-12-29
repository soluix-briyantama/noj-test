//! Ordered component assembly for canonical signing strings (`#831`).

use serde::{Deserialize, Serialize};

use crate::api::signing::model::{ComponentSource, SignatureProfileSpec};
use crate::api::signing::sources::{resolve_source, SigningRequestContext};
use crate::api::signing::transforms::{apply_transforms, chain_has_hash, TransformError};

/// Resolved raw and post-transform value for a single signing component.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedComponentValue {
    pub index: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub raw_value: String,
    pub transformed_value: String,
}

/// Output of assembling all components of a `SignatureProfileSpec`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssembledSigningString {
    pub components: Vec<ResolvedComponentValue>,
    pub signing_string: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hashed_body: Option<String>,
}

/// Resolves every component in `spec.components`, applies its transform chain,
/// and joins the outputs with `spec.separator` + `spec.trailing_newline`.
pub fn assemble_signing_string(
    spec: &SignatureProfileSpec,
    ctx: &SigningRequestContext<'_>,
) -> Result<AssembledSigningString, TransformError> {
    let mut components = Vec::with_capacity(spec.components.len());
    let mut parts = Vec::with_capacity(spec.components.len());
    let mut hashed_body: Option<String> = None;

    for (index, comp) in spec.components.iter().enumerate() {
        let raw_value = resolve_source(&comp.source, ctx)?;
        let transformed_value = apply_transforms(&raw_value, &comp.transforms)?;

        let is_body_source = matches!(
            comp.source,
            ComponentSource::BodyRaw | ComponentSource::BodyJsonMinified
        );
        if is_body_source
            && (chain_has_hash(&comp.transforms)
                || matches!(comp.source, ComponentSource::BodyJsonMinified))
        {
            hashed_body = Some(transformed_value.clone());
        }

        parts.push(transformed_value.clone());
        components.push(ResolvedComponentValue {
            index,
            label: comp.label.clone(),
            raw_value,
            transformed_value,
        });
    }

    let mut signing_string = parts.join(&spec.separator);
    signing_string.push_str(spec.trailing_newline.as_str());

    Ok(AssembledSigningString {
        components,
        signing_string,
        hashed_body,
    })
}
