//! Pure domain signature generation engine (`E29`): models, registries,
//! component sources/transforms, HMAC & RSA PKCS#1 v1.5 signers, PEM key parser,
//! lossless body placement, and built-in Bank Indonesia SNAP templates.

pub mod aes_cbc;
pub mod assembly;
pub mod builder;
pub mod keys;
pub mod md5;
pub mod model;
pub mod placement;
pub mod registry;
pub mod signers;
pub mod sources;
pub mod templates;
pub mod timestamp_nonce;
pub mod transforms;

pub use assembly::{assemble_signing_string, AssembledSigningString, ResolvedComponentValue};
pub use builder::{ComputedSignature, CustomSignatureBuilder, SigningSecretInput};
pub use keys::{parse_rsa_private_key_pem, KeyFormat, KeyParseError, ParsedRsaKey};
pub use model::{
    ComponentSource, HashAlgo, HmacKeyEncoding, NonceConfig, NonceFormat, RsaHashAlgo,
    SignatureAlgorithm, SignatureAttachment, SignatureEncoding, SignaturePlacement,
    SignatureProfileFile, SignatureProfileSpec, SigningComponent, TimestampConfig, TimestampFormat,
    TrailingNewline, TransformStep, UrlEncodeMode, SIGNATURE_PROFILE_SCHEMA_VERSION,
};
pub use placement::{apply_placements, prepare_body_for_signing, PlacementTarget};
pub use registry::{
    RegistryValidationError, SignatureTypeRegistry, TransformRegistry, SIGNATURE_TYPE_IDS,
    TRANSFORM_IDS,
};
pub use signers::{
    compute_hash, compute_hmac, compute_rsa_pkcs1_v15, decode_hmac_key, encode_signature,
    extract_rsa_public_key_der, verify_rsa_pkcs1_v15, SigningError,
};
pub use sources::{resolve_source, SigningRequestContext};
pub use templates::{built_in_signature_templates, find_signature_template, SignatureTemplate};
pub use timestamp_nonce::{format_timestamp, generate_nonce, timestamp_from_clock};
pub use transforms::{apply_transform, apply_transforms, TransformError};
