//! Vertical Field Editor (VFE) lossless JSON CST service wrappers (E28-S06).

use noj_core::api::json_cst::{
    apply_cst_patch, normalize_lenient_json, parse_json_cst_with_limit, search_json_cst,
    CstPatchOp, CstPatchOutcome, CstPath, JsonCstError, JsonCstPatchError, JsonCstSpanned,
    LenientJsonResult, DEFAULT_VFE_DEPTH_LIMIT,
};

/// Parses a JSON document into a lossless spanned CST for VFE rendering.
///
/// Containers nested beyond `depth_limit` (defaulting to `DEFAULT_VFE_DEPTH_LIMIT`) are emitted
/// as `RawFallback` nodes while preserving exact source bytes.
pub fn parse_json_for_vfe(
    input: &str,
    depth_limit: Option<usize>,
) -> Result<JsonCstSpanned, JsonCstError> {
    parse_json_cst_with_limit(input, depth_limit.unwrap_or(DEFAULT_VFE_DEPTH_LIMIT))
}

/// Applies a single structural or value patch via byte-range splicing without reformatting
/// untouched regions of `src`.
pub fn patch_json_for_vfe(
    src: &str,
    op: &CstPatchOp,
) -> Result<CstPatchOutcome, JsonCstPatchError> {
    apply_cst_patch(src, op)
}

/// Searches a JSON document case-insensitively across object keys and leaf values.
pub fn search_json_for_vfe(input: &str, query: &str) -> Result<Vec<CstPath>, JsonCstError> {
    search_json_cst(input, query)
}

/// Strips comments and trailing commas from lenient JSON input and validates the result.
pub fn normalize_lenient_json_for_vfe(input: &str) -> Result<LenientJsonResult, JsonCstError> {
    normalize_lenient_json(input)
}
