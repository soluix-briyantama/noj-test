/**
 * TypeScript domain types matching the exact serde_json wire shape of
 * `crates/noj-core/src/api/signing/model.rs` (`E29`, `#828`).
 *
 * NOTE: Rust `#[serde(tag = "type", rename_all = "camelCase")]` renames enum
 * variant names to camelCase, while struct-variant fields keep snake_case.
 */

export type HashAlgo = 'md5' | 'sha1' | 'sha256' | 'sha384' | 'sha512';

export type RsaHashAlgo = 'sha256' | 'sha384' | 'sha512';

export type HmacKeyEncoding = 'plainText' | 'base64Decoded';

export type SignatureEncoding = 'hexLower' | 'hexUpper' | 'base64' | 'base64Url';

export type TrailingNewline = 'none' | 'lf' | 'crLf';

export type UrlEncodeMode = 'rfc3986' | 'formPlus';

export type TimestampFormat =
  | 'unixSeconds'
  | 'unixMillis'
  | 'iso8601Utc'
  | 'iso8601Offset';

export interface TimestampConfig {
  format: TimestampFormat;
  tzOffsetMinutes: number;
}

export type NonceFormat =
  | { type: 'uuidV4' }
  | { type: 'alphaNumeric'; length: number }
  | { type: 'hex'; byte_len: number };

export interface NonceConfig {
  format: NonceFormat;
}

export interface SecretRef {
  name: string;
  scope?: string;
}

export type ComponentSource =
  | { type: 'method' }
  | { type: 'path' }
  | { type: 'pathAndQuery' }
  | { type: 'query' }
  | { type: 'header'; name: string; case_insensitive?: boolean }
  | { type: 'bodyRaw' }
  | { type: 'bodyJsonMinified' }
  | { type: 'timestamp' }
  | { type: 'nonce' }
  | { type: 'literal'; value: string }
  | { type: 'variable'; name: string }
  | { type: 'extractedField'; name: string };

export type ComponentSourceType = ComponentSource['type'];

export type TransformStep =
  | { type: 'trim' }
  | { type: 'lowercase' }
  | { type: 'uppercase' }
  | { type: 'jsonMinify' }
  | { type: 'hash'; algo: HashAlgo }
  | { type: 'hexEncode'; uppercase?: boolean }
  | { type: 'hexDecode' }
  | { type: 'base64Encode' }
  | { type: 'base64UrlEncode' }
  | { type: 'urlEncode'; mode?: UrlEncodeMode }
  | { type: 'sortLines' }
  | { type: 'sortQueryParams' }
  | { type: 'formatTimestamp'; format: TimestampFormat; tz_offset_minutes?: number }
  | { type: 'join'; separator: string };

export type TransformStepType = TransformStep['type'];

export interface SigningComponent {
  label?: string;
  source: ComponentSource;
  transforms?: TransformStep[];
}

/** Matches Rust `noj_core::api::json_cst::CstPathSegment` externally tagged serde shape. */
export type RustCstPathSegment =
  | { ObjectEntry: { index: number; key: string } }
  | { ArrayIndex: number };

export type RustCstPath = RustCstPathSegment[];

export type SignaturePlacement =
  | { type: 'header'; name: string }
  | { type: 'queryParam'; name: string }
  | { type: 'bodyJsonField'; path: RustCstPath };

export type SignaturePlacementType = SignaturePlacement['type'];

export type SignatureAlgorithm =
  | {
      type: 'hmac';
      hash: HashAlgo;
      secret_ref: SecretRef;
      key_encoding?: HmacKeyEncoding;
    }
  | {
      type: 'rsaPkcs1v15';
      hash: RsaHashAlgo;
      private_key_ref: SecretRef;
    }
  | {
      type: 'custom';
      hash?: HashAlgo | null;
      secret_ref?: SecretRef | null;
      key_encoding?: HmacKeyEncoding;
    };

export type SignatureAlgorithmType = SignatureAlgorithm['type'];

export interface SignatureProfileSpec {
  algorithm: SignatureAlgorithm;
  components: SigningComponent[];
  separator: string;
  trailingNewline: TrailingNewline;
  outputEncoding: SignatureEncoding;
  placements: SignaturePlacement[];
  timestamp: TimestampConfig;
  nonce: NonceConfig;
}

export type SignatureAttachment =
  | { type: 'inherit' }
  | { type: 'disabled' }
  | { type: 'profile'; profile_id: string }
  | ({ type: 'inline' } & SignatureProfileSpec);

export const HASH_ALGOS: readonly HashAlgo[] = [
  'md5',
  'sha1',
  'sha256',
  'sha384',
  'sha512',
];

export const RSA_HASH_ALGOS: readonly RsaHashAlgo[] = ['sha256', 'sha384', 'sha512'];

export const COMPONENT_SOURCE_TYPES: readonly ComponentSourceType[] = [
  'method',
  'path',
  'pathAndQuery',
  'query',
  'header',
  'bodyRaw',
  'bodyJsonMinified',
  'timestamp',
  'nonce',
  'literal',
  'variable',
  'extractedField',
];

export const TRANSFORM_STEP_TYPES: readonly TransformStepType[] = [
  'trim',
  'lowercase',
  'uppercase',
  'jsonMinify',
  'hash',
  'hexEncode',
  'hexDecode',
  'base64Encode',
  'base64UrlEncode',
  'urlEncode',
  'sortLines',
  'sortQueryParams',
  'formatTimestamp',
  'join',
];

export const DYNAMIC_VAR_TOKENS: readonly string[] = [
  '{{$timestamp}}',
  '{{$isoTimestamp}}',
  '{{$isoOffsetTimestamp}}',
  '{{$nonce}}',
  '{{$uuid}}',
];

export function defaultSignatureProfileSpec(): SignatureProfileSpec {
  return {
    algorithm: {
      type: 'hmac',
      hash: 'sha256',
      secret_ref: { name: 'signing_secret' },
      key_encoding: 'plainText',
    },
    components: [
      { label: 'method', source: { type: 'method' }, transforms: [] },
      { label: 'path', source: { type: 'path' }, transforms: [] },
      { label: 'timestamp', source: { type: 'timestamp' }, transforms: [] },
    ],
    separator: '\n',
    trailingNewline: 'none',
    outputEncoding: 'hexLower',
    placements: [{ type: 'header', name: 'X-Signature' }],
    timestamp: { format: 'unixSeconds', tzOffsetMinutes: 0 },
    nonce: { format: { type: 'uuidV4' } },
  };
}

export function defaultComponentSource(type: ComponentSourceType): ComponentSource {
  switch (type) {
    case 'header':
      return { type: 'header', name: 'X-Timestamp', case_insensitive: true };
    case 'literal':
      return { type: 'literal', value: '' };
    case 'variable':
      return { type: 'variable', name: 'client_id' };
    case 'extractedField':
      return { type: 'extractedField', name: 'access_token' };
    default:
      return { type };
  }
}

export function defaultTransformStep(type: TransformStepType): TransformStep {
  switch (type) {
    case 'hash':
      return { type: 'hash', algo: 'sha256' };
    case 'hexEncode':
      return { type: 'hexEncode', uppercase: false };
    case 'urlEncode':
      return { type: 'urlEncode', mode: 'rfc3986' };
    case 'formatTimestamp':
      return { type: 'formatTimestamp', format: 'iso8601Offset', tz_offset_minutes: 420 };
    case 'join':
      return { type: 'join', separator: ':' };
    default:
      return { type };
  }
}

export function defaultPlacement(type: SignaturePlacementType): SignaturePlacement {
  switch (type) {
    case 'header':
      return { type: 'header', name: 'X-Signature' };
    case 'queryParam':
      return { type: 'queryParam', name: 'signature' };
    case 'bodyJsonField':
      return {
        type: 'bodyJsonField',
        path: [{ ObjectEntry: { index: 0, key: 'signature' } }],
      };
  }
}

export function formatBodyJsonPath(path: RustCstPath): string {
  return path
    .map((seg) => ('ObjectEntry' in seg ? seg.ObjectEntry.key : `[${seg.ArrayIndex}]`))
    .join('.');
}

export function parseBodyJsonPath(input: string): RustCstPath {
  const trimmed = input.trim();
  if (!trimmed) return [];
  const segments: RustCstPath = [];
  for (const part of trimmed.split('.')) {
    const token = part.trim();
    if (!token) continue;
    const arrayMatch = /^\[(\d+)\]$/.exec(token);
    if (arrayMatch) {
      segments.push({ ArrayIndex: Number(arrayMatch[1]) });
    } else {
      segments.push({ ObjectEntry: { index: 0, key: token } });
    }
  }
  return segments;
}

export function extractInlineSpec(attachment: SignatureAttachment): SignatureProfileSpec | null {
  if (attachment.type !== 'inline') return null;
  const copy = { ...attachment } as Record<string, unknown>;
  delete copy.type;
  return copy as unknown as SignatureProfileSpec;
}

export function toInlineAttachment(spec: SignatureProfileSpec): SignatureAttachment {
  return { type: 'inline', ...spec };
}

export function cloneSignatureSpec(spec: SignatureProfileSpec): SignatureProfileSpec {
  // Kept over structuredClone: callers (e.g. SignatureTemplateGallery) pass Svelte 5 $state proxies, which throw DataCloneError under structuredClone.
  return JSON.parse(JSON.stringify(spec)) as SignatureProfileSpec;
}
