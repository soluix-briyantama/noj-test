//! Multi-target signature placement (`Header`, `QueryParam`, lossless `BodyJsonField`) (`#842`, `#843`, `AR6.18`).

use crate::api::json_cst::{
    apply_cst_patch, parse_json_cst_spanned, CstPatchOp, CstPath, CstPathSegment, CstValueInput,
    SpannedKind, SpannedNode,
};
use crate::api::signing::model::SignaturePlacement;
use crate::api::signing::signers::SigningError;

/// Mutable outbound request targets onto which computed signatures are placed.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PlacementTarget {
    pub headers: Vec<(String, String)>,
    pub query_params: Vec<(String, String)>,
    pub body: Option<String>,
}

/// Resolves a `CstPath` against `root` by matching object entries by `(index, key)` first,
/// falling back to matching the first entry with the same `key` if the index shifted.
/// Returns `Ok(Some(resolved_path))` if the target exists, `Ok(None)` if the final entry
/// does not exist yet (while its parent object does), or `Err` if the parent path is invalid.
fn resolve_path_for_placement(
    root: &SpannedNode,
    path: &[CstPathSegment],
) -> Result<(CstPath, bool, usize), SigningError> {
    if path.is_empty() {
        return Err(SigningError::BodyPlacementInvalidJson(
            "body placement path must not be empty".to_owned(),
        ));
    }
    let (parent_segs, last_seg) = path.split_at(path.len() - 1);
    let mut node = root;
    let mut resolved_parent = Vec::with_capacity(parent_segs.len());

    for seg in parent_segs {
        match (seg, &node.kind) {
            (CstPathSegment::ObjectEntry { index, key }, SpannedKind::Object { entries }) => {
                let matched = entries
                    .get(*index)
                    .filter(|e| e.decoded_key == *key)
                    .map(|e| (*index, e))
                    .or_else(|| {
                        entries
                            .iter()
                            .enumerate()
                            .find(|(_, e)| e.decoded_key == *key)
                    })
                    .ok_or_else(|| {
                        SigningError::BodyPlacementInvalidJson(format!(
                            "parent object key '{key}' not found"
                        ))
                    })?;
                resolved_parent.push(CstPathSegment::ObjectEntry {
                    index: matched.0,
                    key: matched.1.decoded_key.clone(),
                });
                node = &matched.1.value;
            }
            (CstPathSegment::ArrayIndex(idx), SpannedKind::Array { items }) => {
                let item = items.get(*idx).ok_or_else(|| {
                    SigningError::BodyPlacementInvalidJson(format!(
                        "parent array index {idx} out of bounds"
                    ))
                })?;
                resolved_parent.push(CstPathSegment::ArrayIndex(*idx));
                node = item;
            }
            _ => {
                return Err(SigningError::BodyPlacementInvalidJson(
                    "parent path segment does not match container type".to_owned(),
                ));
            }
        }
    }

    match (&last_seg[0], &node.kind) {
        (CstPathSegment::ObjectEntry { index, key }, SpannedKind::Object { entries }) => {
            if let Some((found_idx, entry)) = entries
                .get(*index)
                .filter(|e| e.decoded_key == *key)
                .map(|e| (*index, e))
                .or_else(|| {
                    entries
                        .iter()
                        .enumerate()
                        .find(|(_, e)| e.decoded_key == *key)
                })
            {
                let mut full = resolved_parent;
                full.push(CstPathSegment::ObjectEntry {
                    index: found_idx,
                    key: entry.decoded_key.clone(),
                });
                Ok((full, true, entries.len()))
            } else {
                Ok((resolved_parent, false, entries.len()))
            }
        }
        _ => Err(SigningError::BodyPlacementInvalidJson(
            "body signature placement target must be an object field".to_owned(),
        )),
    }
}

/// Returns a copy of `body` with every `BodyJsonField` placement target omitted via lossless
/// CST deletion (`AR6.18`), so body hashes are computed over the body without the signature field.
/// If no `BodyJsonField` placements are configured, returns `body` unchanged.
pub fn prepare_body_for_signing(
    body: &str,
    placements: &[SignaturePlacement],
) -> Result<String, SigningError> {
    let mut working = body.to_owned();
    for placement in placements {
        if let SignaturePlacement::BodyJsonField { path } = placement {
            let doc = parse_json_cst_spanned(&working)
                .map_err(|e| SigningError::BodyPlacementInvalidJson(e.to_string()))?;
            let (resolved, exists, _parent_len) = resolve_path_for_placement(&doc.root, path)?;
            if exists {
                let outcome =
                    apply_cst_patch(&working, &CstPatchOp::DeleteEntry { path: resolved })
                        .map_err(|e| SigningError::BodyPlacementInvalidJson(e.to_string()))?;
                working = outcome.source;
            }
        }
    }
    Ok(working)
}

/// Applies all configured `placements` simultaneously onto `target`.
/// `BodyJsonField` placements splice the signature into the JSON body via lossless CST patching.
pub fn apply_placements(
    target: &mut PlacementTarget,
    placements: &[SignaturePlacement],
    signature: &str,
) -> Result<(), SigningError> {
    for placement in placements {
        match placement {
            SignaturePlacement::Header { name } => {
                if let Some((_, existing_val)) = target
                    .headers
                    .iter_mut()
                    .find(|(k, _)| k.eq_ignore_ascii_case(name))
                {
                    *existing_val = signature.to_owned();
                } else {
                    target.headers.push((name.clone(), signature.to_owned()));
                }
            }
            SignaturePlacement::QueryParam { name } => {
                if let Some((_, existing_val)) =
                    target.query_params.iter_mut().find(|(k, _)| k == name)
                {
                    *existing_val = signature.to_owned();
                } else {
                    target
                        .query_params
                        .push((name.clone(), signature.to_owned()));
                }
            }
            SignaturePlacement::BodyJsonField { path } => {
                let body_str = target.body.as_deref().ok_or_else(|| {
                    SigningError::BodyPlacementInvalidJson("request has no JSON body".to_owned())
                })?;
                let doc = parse_json_cst_spanned(body_str)
                    .map_err(|e| SigningError::BodyPlacementInvalidJson(e.to_string()))?;
                let (resolved_or_parent, exists, parent_len) =
                    resolve_path_for_placement(&doc.root, path)?;
                let op = if exists {
                    CstPatchOp::SetValue {
                        path: resolved_or_parent,
                        value: CstValueInput::String {
                            decoded: signature.to_owned(),
                        },
                    }
                } else {
                    let Some(CstPathSegment::ObjectEntry { index, key }) = path.last() else {
                        return Err(SigningError::BodyPlacementInvalidJson(
                            "body signature placement target must be an object field".to_owned(),
                        ));
                    };
                    CstPatchOp::InsertObjectEntry {
                        parent: resolved_or_parent,
                        index: (*index).min(parent_len),
                        key: key.clone(),
                        value: CstValueInput::String {
                            decoded: signature.to_owned(),
                        },
                    }
                };
                let outcome = apply_cst_patch(body_str, &op)
                    .map_err(|e| SigningError::BodyPlacementInvalidJson(e.to_string()))?;
                target.body = Some(outcome.source);
            }
        }
    }
    Ok(())
}
