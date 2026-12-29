//! Signature profile validation, inheritance resolution, and redacted live preview (`E29`, `#832`, `#847`, `#853`, `#854`).

use std::fmt;

use noj_core::api::inheritance::{resolve_effective_signature, InheritedSource};
use noj_core::api::json_cst::CstPathSegment;
use noj_core::api::signing::{
    ComponentSource, NonceFormat, ResolvedComponentValue, SignatureAttachment, SignaturePlacement,
    SignatureProfileSpec, SignatureTypeRegistry, TransformRegistry,
};
use noj_core::api::SecretRedactor;

use crate::api::pipeline::{prepare_send_internal, FullSendInput, PipelinePrepareError};

/// Single validation issue detected on a `SignatureProfileSpec`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignatureValidationIssue {
    pub field: String,
    pub message: String,
}

/// Errors produced by signature engine resolution helpers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignatureEngineError {
    ProfileNotFound { profile_id: String },
}

impl fmt::Display for SignatureEngineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ProfileNotFound { profile_id } => {
                write!(f, "signature profile not found: {profile_id}")
            }
        }
    }
}

impl std::error::Error for SignatureEngineError {}

/// Validates a `SignatureProfileSpec` against the algorithm and transform registries
/// plus required component, placement, timestamp, and nonce invariants (`#832`).
pub fn validate_signature_profile(
    spec: &SignatureProfileSpec,
) -> Result<(), Vec<SignatureValidationIssue>> {
    let mut issues = Vec::new();
    let sig_reg = SignatureTypeRegistry;
    let tr_reg = TransformRegistry;

    if let Err(err) = sig_reg.validate_algorithm(&spec.algorithm) {
        issues.push(SignatureValidationIssue {
            field: "algorithm".to_owned(),
            message: err.message,
        });
    }

    if spec.components.is_empty() {
        issues.push(SignatureValidationIssue {
            field: "components".to_owned(),
            message: "at least one signing component is required".to_owned(),
        });
    }

    for (idx, comp) in spec.components.iter().enumerate() {
        match &comp.source {
            ComponentSource::Header { name, .. } if name.trim().is_empty() => {
                issues.push(SignatureValidationIssue {
                    field: format!("components[{idx}].source.name"),
                    message: "header component requires a non-empty header name".to_owned(),
                });
            }
            ComponentSource::Variable { name } if name.trim().is_empty() => {
                issues.push(SignatureValidationIssue {
                    field: format!("components[{idx}].source.name"),
                    message: "variable component requires a non-empty variable name".to_owned(),
                });
            }
            ComponentSource::ExtractedField { name } if name.trim().is_empty() => {
                issues.push(SignatureValidationIssue {
                    field: format!("components[{idx}].source.name"),
                    message: "extracted field component requires a non-empty field name".to_owned(),
                });
            }
            _ => {}
        }

        for (t_idx, step) in comp.transforms.iter().enumerate() {
            if let Err(err) = tr_reg.validate_step(step) {
                issues.push(SignatureValidationIssue {
                    field: format!("components[{idx}].transforms[{t_idx}]"),
                    message: err.message,
                });
            }
        }
    }

    if !(-1439..=1439).contains(&spec.timestamp.tz_offset_minutes) {
        issues.push(SignatureValidationIssue {
            field: "timestamp.tzOffsetMinutes".to_owned(),
            message: format!(
                "timezone offset {} minutes is outside -1439..=1439",
                spec.timestamp.tz_offset_minutes
            ),
        });
    }

    match &spec.nonce.format {
        NonceFormat::AlphaNumeric { length } if *length == 0 || *length > 128 => {
            issues.push(SignatureValidationIssue {
                field: "nonce.format.length".to_owned(),
                message: "alphanumeric nonce length must be between 1 and 128".to_owned(),
            });
        }
        NonceFormat::Hex { byte_len } if *byte_len == 0 || *byte_len > 64 => {
            issues.push(SignatureValidationIssue {
                field: "nonce.format.byteLen".to_owned(),
                message: "hex nonce byte length must be between 1 and 64".to_owned(),
            });
        }
        _ => {}
    }

    if spec.placements.is_empty() {
        issues.push(SignatureValidationIssue {
            field: "placements".to_owned(),
            message: "at least one signature placement is required".to_owned(),
        });
    }

    for (idx, placement) in spec.placements.iter().enumerate() {
        match placement {
            SignaturePlacement::Header { name } if name.trim().is_empty() => {
                issues.push(SignatureValidationIssue {
                    field: format!("placements[{idx}].name"),
                    message: "header placement requires a non-empty header name".to_owned(),
                });
            }
            SignaturePlacement::QueryParam { name } if name.trim().is_empty() => {
                issues.push(SignatureValidationIssue {
                    field: format!("placements[{idx}].name"),
                    message: "query parameter placement requires a non-empty parameter name"
                        .to_owned(),
                });
            }
            SignaturePlacement::BodyJsonField { path } => match path.last() {
                None => {
                    issues.push(SignatureValidationIssue {
                        field: format!("placements[{idx}].path"),
                        message: "body JSON field placement requires a non-empty path".to_owned(),
                    });
                }
                Some(CstPathSegment::ObjectEntry { key, .. }) if key.trim().is_empty() => {
                    issues.push(SignatureValidationIssue {
                        field: format!("placements[{idx}].path"),
                        message: "body JSON field placement target key must not be empty"
                            .to_owned(),
                    });
                }
                Some(CstPathSegment::ArrayIndex(_)) => {
                    issues.push(SignatureValidationIssue {
                        field: format!("placements[{idx}].path"),
                        message: "body JSON field placement target must be an object field"
                            .to_owned(),
                    });
                }
                _ => {}
            },
            _ => {}
        }
    }

    if issues.is_empty() {
        Ok(())
    } else {
        Err(issues)
    }
}

/// Resolves the effective `SignatureProfileSpec` across collection, folder chain (root-to-leaf),
/// and request attachments using nearest-wins precedence (`#853`, `AR6.13`, `AR8.4`).
pub fn resolve_inherited_signature(
    collection: &SignatureAttachment,
    folder_chain: &[SignatureAttachment],
    request: &SignatureAttachment,
    profile_lookup: &dyn Fn(&str) -> Option<SignatureProfileSpec>,
) -> Result<(Option<SignatureProfileSpec>, InheritedSource), SignatureEngineError> {
    let folder_labels: Vec<String> = (0..folder_chain.len())
        .map(|i| format!("folder-{i}"))
        .collect();
    let folder_refs: Vec<(&str, &str, &SignatureAttachment)> = folder_chain
        .iter()
        .enumerate()
        .map(|(i, att)| (folder_labels[i].as_str(), folder_labels[i].as_str(), att))
        .collect();

    let (effective, source) = resolve_effective_signature(
        ("collection", "collection", collection),
        &folder_refs,
        request,
    );

    match effective {
        SignatureAttachment::Disabled | SignatureAttachment::Inherit => Ok((None, source)),
        SignatureAttachment::Inline(spec) => Ok((Some(*spec), source)),
        SignatureAttachment::Profile { profile_id } => {
            let spec = profile_lookup(&profile_id)
                .ok_or(SignatureEngineError::ProfileNotFound { profile_id })?;
            Ok((Some(spec), source))
        }
    }
}

/// Redacted live preview of a signature calculation produced without HTTP I/O (`#847`, `#854`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SignaturePreviewReport {
    pub components: Vec<ResolvedComponentValue>,
    pub signing_string: String,
    pub hashed_body: Option<String>,
    pub final_body: Option<String>,
    pub signature: String,
    pub placements_applied: Vec<String>,
}

/// Stateless signature preview service backed by the Stage 1–2.5 send pipeline.
#[derive(Debug, Clone, Copy, Default)]
pub struct SignatureService;

impl SignatureService {
    /// Runs Stage 1–2.5 resolution without performing HTTP I/O and returns a secret-redacted
    /// `SignaturePreviewReport`.
    pub fn preview(
        input: &FullSendInput,
        utc_millis: i64,
    ) -> Result<SignaturePreviewReport, PipelinePrepareError> {
        let internal = prepare_send_internal(input, utc_millis)?;
        let redactor = SecretRedactor::new(&internal.prepared.used_secrets);

        let Some(details) = internal.signature_details else {
            let final_body = if internal.prepared.engine_request.body.is_empty() {
                None
            } else {
                let raw = String::from_utf8_lossy(&internal.prepared.engine_request.body);
                Some(redactor.redact(&raw).text)
            };
            return Ok(SignaturePreviewReport {
                final_body,
                ..SignaturePreviewReport::default()
            });
        };

        let components = details
            .components
            .into_iter()
            .map(|c| ResolvedComponentValue {
                index: c.index,
                label: c.label,
                raw_value: redactor.redact(&c.raw_value).text,
                transformed_value: redactor.redact(&c.transformed_value).text,
            })
            .collect();

        Ok(SignaturePreviewReport {
            components,
            signing_string: redactor.redact(&details.signing_string).text,
            hashed_body: details.hashed_body.map(|b| redactor.redact(&b).text),
            final_body: details.final_body.map(|b| redactor.redact(&b).text),
            signature: redactor.redact(&details.signature).text,
            placements_applied: details
                .placements_applied
                .into_iter()
                .map(|p| redactor.redact(&p).text)
                .collect(),
        })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use noj_core::api::secrets::SecretRef;
    use noj_core::api::signing::{
        built_in_signature_templates, HashAlgo, HmacKeyEncoding, NonceConfig, SignatureAlgorithm,
        SignatureEncoding, SigningComponent, TimestampConfig, TimestampFormat, TrailingNewline,
        TransformStep,
    };

    use super::*;

    fn valid_spec() -> SignatureProfileSpec {
        built_in_signature_templates()[0].spec.clone()
    }

    #[test]
    fn validate_signature_profile_accepts_built_in_templates() {
        for tmpl in built_in_signature_templates() {
            assert_eq!(
                validate_signature_profile(&tmpl.spec),
                Ok(()),
                "template {} should be valid",
                tmpl.id
            );
        }
    }

    #[test]
    fn validate_signature_profile_reports_multiple_issues() {
        let bad = SignatureProfileSpec {
            algorithm: SignatureAlgorithm::Hmac {
                hash: HashAlgo::Sha256,
                secret_ref: SecretRef::new("  "),
                key_encoding: HmacKeyEncoding::PlainText,
            },
            components: vec![SigningComponent::new(ComponentSource::Header {
                name: "".to_owned(),
                case_insensitive: true,
            })
            .with_transforms(vec![TransformStep::FormatTimestamp {
                format: TimestampFormat::Iso8601Offset,
                tz_offset_minutes: 2000,
            }])],
            separator: "\n".to_owned(),
            trailing_newline: TrailingNewline::None,
            output_encoding: SignatureEncoding::HexLower,
            placements: vec![SignaturePlacement::Header {
                name: " ".to_owned(),
            }],
            timestamp: TimestampConfig {
                format: TimestampFormat::Iso8601Offset,
                tz_offset_minutes: -1500,
            },
            nonce: NonceConfig {
                format: NonceFormat::AlphaNumeric { length: 0 },
            },
        };

        let issues = validate_signature_profile(&bad).unwrap_err();
        let fields: Vec<&str> = issues.iter().map(|i| i.field.as_str()).collect();
        assert!(fields.contains(&"algorithm"));
        assert!(fields.contains(&"components[0].source.name"));
        assert!(fields.contains(&"components[0].transforms[0]"));
        assert!(fields.contains(&"timestamp.tzOffsetMinutes"));
        assert!(fields.contains(&"nonce.format.length"));
        assert!(fields.contains(&"placements[0].name"));
    }

    #[test]
    fn resolve_inherited_signature_handles_profile_inline_disabled_and_missing() {
        let spec = valid_spec();
        let lookup = |id: &str| {
            if id == "snap-prod" {
                Some(spec.clone())
            } else {
                None
            }
        };

        let (resolved, src) = resolve_inherited_signature(
            &SignatureAttachment::Profile {
                profile_id: "snap-prod".to_owned(),
            },
            &[SignatureAttachment::Inherit],
            &SignatureAttachment::Inherit,
            &lookup,
        )
        .unwrap();
        assert_eq!(resolved, Some(spec.clone()));
        assert!(matches!(src, InheritedSource::Collection { .. }));

        let (disabled, src_dis) = resolve_inherited_signature(
            &SignatureAttachment::Profile {
                profile_id: "snap-prod".to_owned(),
            },
            &[],
            &SignatureAttachment::Disabled,
            &lookup,
        )
        .unwrap();
        assert_eq!(disabled, None);
        assert_eq!(src_dis, InheritedSource::Request);

        let err = resolve_inherited_signature(
            &SignatureAttachment::Inherit,
            &[SignatureAttachment::Profile {
                profile_id: "missing-id".to_owned(),
            }],
            &SignatureAttachment::Inherit,
            &lookup,
        )
        .unwrap_err();
        assert_eq!(
            err,
            SignatureEngineError::ProfileNotFound {
                profile_id: "missing-id".to_owned()
            }
        );
    }
}
