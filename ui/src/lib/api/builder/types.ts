export const STANDARD_HTTP_METHODS = [
  'GET',
  'POST',
  'PUT',
  'PATCH',
  'DELETE',
  'HEAD',
  'OPTIONS',
  'TRACE',
  'CONNECT',
] as const;

export type StandardHttpMethod = (typeof STANDARD_HTTP_METHODS)[number];

export interface KeyValueRow {
  id: string;
  key: string;
  value: string;
  description?: string;
  enabled: boolean;
}

export interface VariableSuggestion {
  name: string;
  value: string;
  origin: string;
  isSecret: boolean;
}

export type BodyType = 'none' | 'json' | 'raw' | 'urlencoded' | 'form-data' | 'binary';

export type FormDataFieldMode = 'text' | 'file';

export interface FormDataRow {
  id: string;
  key: string;
  mode: FormDataFieldMode;
  value: string;
  filePath: string;
  contentType?: string;
  enabled: boolean;
}

export interface BinaryBodyState {
  filePath: string;
  fileName?: string;
  missing?: boolean;
}

export interface BodyContentMap {
  none: '';
  json: string;
  raw: string;
  urlencoded: KeyValueRow[];
  'form-data': FormDataRow[];
  binary: BinaryBodyState;
}

export interface BodyState {
  activeType: BodyType;
  rawContentType: string;
  content: BodyContentMap;
}

export type AuthType = 'inherit' | 'none' | 'basic' | 'bearer' | 'api-key';

export type BasicAuthCharset = 'utf-8' | 'iso-8859-1';

export type ApiKeyPlacement = 'header' | 'query' | 'cookie';

export interface AuthConfig {
  type: AuthType;
  basic: {
    username: string;
    password: string;
    charset: BasicAuthCharset;
  };
  bearer: {
    token: string;
    prefix: string;
  };
  apiKey: {
    key: string;
    value: string;
    placement: ApiKeyPlacement;
  };
}

export interface RequestDraft {
  id: string;
  name: string;
  method: string;
  url: string;
  pathParams: Record<string, string>;
  queryParams: KeyValueRow[];
  headers: KeyValueRow[];
  body: BodyState;
  auth: AuthConfig;
  docs: string;
}

export function createDefaultBodyState(): BodyState {
  return {
    activeType: 'none',
    rawContentType: 'text/plain',
    content: {
      none: '',
      json: '',
      raw: '',
      urlencoded: [],
      'form-data': [],
      binary: { filePath: '' },
    },
  };
}

export function createDefaultAuthConfig(): AuthConfig {
  return {
    type: 'inherit',
    basic: {
      username: '',
      password: '',
      charset: 'utf-8',
    },
    bearer: {
      token: '',
      prefix: 'Bearer',
    },
    apiKey: {
      key: '',
      value: '',
      placement: 'header',
    },
  };
}

/**
 * RFC 9110 §5.6.2 token restricted to uppercase ASCII letters for HTTP methods.
 */
const RFC9110_UPPERCASE_TOKEN = /^[A-Z0-9!#$%&'*+\-.^_`|~]+$/;

export function isStandardMethod(method: string): method is StandardHttpMethod {
  return (STANDARD_HTTP_METHODS as readonly string[]).includes(method);
}

export function validateHttpMethod(method: string): string | null {
  if (!method) {
    return 'Method is required.';
  }
  if (!RFC9110_UPPERCASE_TOKEN.test(method)) {
    return 'Method must be an uppercase RFC 9110 token (no spaces or lowercase letters).';
  }
  return null;
}

/**
 * 56 IANA / RFC 9110 HTTP header field names.
 */
export const IANA_HEADERS: readonly string[] = [
  'Accept',
  'Accept-Charset',
  'Accept-Encoding',
  'Accept-Language',
  'Accept-Ranges',
  'Access-Control-Allow-Credentials',
  'Access-Control-Allow-Headers',
  'Access-Control-Allow-Methods',
  'Access-Control-Allow-Origin',
  'Access-Control-Expose-Headers',
  'Access-Control-Max-Age',
  'Access-Control-Request-Headers',
  'Access-Control-Request-Method',
  'Age',
  'Allow',
  'Authorization',
  'Cache-Control',
  'Connection',
  'Content-Disposition',
  'Content-Encoding',
  'Content-Language',
  'Content-Length',
  'Content-Location',
  'Content-Range',
  'Content-Type',
  'Cookie',
  'Date',
  'ETag',
  'Expect',
  'Expires',
  'Forwarded',
  'From',
  'Host',
  'If-Match',
  'If-Modified-Since',
  'If-None-Match',
  'If-Range',
  'If-Unmodified-Since',
  'Keep-Alive',
  'Last-Modified',
  'Link',
  'Location',
  'Max-Forwards',
  'Origin',
  'Pragma',
  'Proxy-Authorization',
  'Range',
  'Referer',
  'Retry-After',
  'TE',
  'Trailer',
  'Transfer-Encoding',
  'Upgrade',
  'User-Agent',
  'Vary',
  'Via',
  'WWW-Authenticate',
  'X-Correlation-ID',
  'X-Forwarded-For',
  'X-Forwarded-Host',
  'X-Forwarded-Proto',
  'X-Request-ID',
] as const;

export const IANA_HEADER_VALUES: Readonly<Record<string, readonly string[]>> = {
  accept: [
    'application/json',
    'application/xml',
    'text/plain',
    'text/html',
    'application/octet-stream',
    '*/*',
  ],
  'accept-encoding': ['gzip, deflate, br', 'gzip', 'br', 'identity'],
  'accept-language': ['en-US,en;q=0.9', 'en-US', '*'],
  authorization: ['Bearer {{token}}', 'Basic {{credentials}}'],
  'cache-control': ['no-cache', 'no-store', 'max-age=0', 'max-age=3600', 'public, max-age=86400'],
  connection: ['keep-alive', 'close'],
  'content-encoding': ['gzip', 'br', 'deflate'],
  'content-type': [
    'application/json',
    'application/json; charset=utf-8',
    'application/x-www-form-urlencoded',
    'multipart/form-data',
    'text/plain',
    'text/html',
    'application/xml',
    'application/octet-stream',
  ],
  pragma: ['no-cache'],
  'transfer-encoding': ['chunked', 'gzip'],
  'user-agent': ['Nodra-NOJ-Test/1.0'],
};

export function getHeaderValueSuggestions(headerName: string): readonly string[] {
  const normalized = headerName.trim().toLowerCase();
  return IANA_HEADER_VALUES[normalized] ?? [];
}
