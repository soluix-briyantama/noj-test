export type HttpVersionPreference = 'AlpnDefault' | 'Http1Only' | 'Http2';

export interface RequestSettings {
  httpVersion: HttpVersionPreference;
  autoEncodeUrl: boolean;
  followRedirects: boolean;
  maxRedirects: number;
  connectTimeoutMs: number;
  readTimeoutMs: number;
  verifyTls: boolean;
  decompressResponse: boolean;
}

export function defaultRequestSettings(): RequestSettings {
  return {
    httpVersion: 'AlpnDefault',
    autoEncodeUrl: true,
    followRedirects: true,
    maxRedirects: 10,
    connectTimeoutMs: 10000,
    readTimeoutMs: 30000,
    verifyTls: true,
    decompressResponse: true,
  };
}

export type ImplicitHeaderMode = 'default' | 'override' | 'suppress';

export interface ImplicitHeaderRule {
  name: string;
  defaultValue: string;
  mode: ImplicitHeaderMode;
  overrideValue: string;
}

export function defaultImplicitHeaders(): ImplicitHeaderRule[] {
  return [
    { name: 'Host', defaultValue: '<derived from URL>', mode: 'default', overrideValue: '' },
    { name: 'User-Agent', defaultValue: 'noj-http/0.1', mode: 'default', overrideValue: '' },
    { name: 'Accept', defaultValue: '*/*', mode: 'default', overrideValue: '' },
    { name: 'Accept-Encoding', defaultValue: 'gzip, deflate, br', mode: 'default', overrideValue: '' },
    { name: 'Content-Length', defaultValue: '<computed>', mode: 'default', overrideValue: '' },
    { name: 'Connection', defaultValue: 'keep-alive', mode: 'default', overrideValue: '' },
  ];
}

export interface RawRequestData {
  isExactWire: boolean;
  limitationLabel: string | null;
  headerText: string;
  bodyPreview: string;
  bodyTruncated: boolean;
}

export interface TimingPhases {
  dnsMs: number;
  connectMs: number;
  tlsMs: number;
  ttfbMs: number;
  downloadMs: number;
}

export interface RedirectHop {
  status: number;
  url: string;
  elapsedMs: number;
}

export interface TimelineData {
  phases: TimingPhases;
  redirects: RedirectHop[];
  httpVersion: string;
  tlsVersion?: string | null;
  cipherSuite?: string | null;
}

export type NetworkErrorCategory =
  | 'DNS'
  | 'Timeout'
  | 'Connection Refused'
  | 'TLS: Expired'
  | 'TLS: Hostname Mismatch'
  | 'TLS: Untrusted CA'
  | 'TLS: Cipher'
  | 'Network Error';

export interface NetworkErrorInfo {
  category: NetworkErrorCategory;
  message: string;
  hints: string[];
}

export type SearchMode = 'text' | 'jsonpath' | 'xpath';

export function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KiB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MiB`;
}

export function classifyNetworkError(message: string): NetworkErrorInfo {
  const lower = message.toLowerCase();
  if (lower.includes('dns') || lower.includes('enotfound') || lower.includes('name or service not known') || lower.includes('resolve')) {
    return {
      category: 'DNS',
      message,
      hints: [
        'Verify the hostname spelling and active environment variables.',
        'Check local DNS resolver, VPN, or /etc/hosts entries.',
      ],
    };
  }
  if (lower.includes('timed out') || lower.includes('timeout')) {
    return {
      category: 'Timeout',
      message,
      hints: [
        'Increase Connect or Read timeout in Request Settings.',
        'Verify the target service is reachable and not stalled behind a firewall.',
      ],
    };
  }
  if (lower.includes('connection refused') || lower.includes('econnrefused')) {
    return {
      category: 'Connection Refused',
      message,
      hints: [
        'Confirm the server is running and listening on the target host and port.',
        'Check local firewall or proxy settings.',
      ],
    };
  }
  if (lower.includes('expired') && (lower.includes('cert') || lower.includes('tls') || lower.includes('ssl'))) {
    return {
      category: 'TLS: Expired',
      message,
      hints: [
        'Renew the server TLS certificate.',
        'For local development only, you may disable Verify TLS in Request Settings.',
      ],
    };
  }
  if ((lower.includes('hostname') || lower.includes('san') || lower.includes('name mismatch')) && (lower.includes('cert') || lower.includes('tls') || lower.includes('ssl'))) {
    return {
      category: 'TLS: Hostname Mismatch',
      message,
      hints: [
        'Ensure the request hostname matches the certificate Subject Alternative Name (SAN).',
        'Check whether a reverse proxy is serving the wrong default certificate.',
      ],
    };
  }
  if ((lower.includes('untrusted') || lower.includes('self-signed') || lower.includes('unknown ca') || lower.includes('issuer')) && (lower.includes('cert') || lower.includes('tls') || lower.includes('ssl'))) {
    return {
      category: 'TLS: Untrusted CA',
      message,
      hints: [
        'Install or trust the corporate/self-signed CA certificate in the OS trust store.',
        'For local testing only, disable Verify TLS in Request Settings.',
      ],
    };
  }
  if ((lower.includes('cipher') || lower.includes('handshake') || lower.includes('protocol version')) && (lower.includes('tls') || lower.includes('ssl') || lower.includes('cipher'))) {
    return {
      category: 'TLS: Cipher',
      message,
      hints: [
        'Verify the server supports TLS 1.2 or TLS 1.3 with modern cipher suites.',
        'Check HTTP version setting (try Http1Only if ALPN negotiation fails).',
      ],
    };
  }
  return {
    category: 'Network Error',
    message,
    hints: [
      'Inspect the request URL, headers, and network connectivity.',
      'Check Timeline and Raw Request panels for partial exchange details.',
    ],
  };
}

export function getContentType(headers: Array<[string, string]>): string {
  for (const [k, v] of headers) {
    if (k.toLowerCase() === 'content-type') return (v.split(';')[0] ?? '').trim().toLowerCase();
  }
  return '';
}

export function downloadBlob(content: BlobPart, filename: string, mime = 'application/octet-stream'): void {
  const blob = new Blob([content], { type: mime });
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = filename;
  a.click();
  URL.revokeObjectURL(url);
}

/**
 * Minimal JSONPath evaluator supporting $, .prop, ['prop'], [index], [*], and ..prop.
 */
export function evaluateJsonPath(data: unknown, expr: string): unknown[] {
  const trimmed = expr.trim();
  if (!trimmed.startsWith('$')) {
    throw new Error('JSONPath expression must start with $');
  }
  let current: unknown[] = [data];
  let i = 1;
  while (i < trimmed.length) {
    if (trimmed.startsWith('..', i)) {
      i += 2;
      const start = i;
      while (i < trimmed.length && trimmed[i] !== '.' && trimmed[i] !== '[') i++;
      const key = trimmed.slice(start, i);
      const next: unknown[] = [];
      const walk = (node: unknown) => {
        if (node && typeof node === 'object') {
          if (Array.isArray(node)) {
            for (const item of node) walk(item);
          } else {
            const rec = node as Record<string, unknown>;
            if (key === '*' || key in rec) {
              if (key === '*') next.push(...Object.values(rec));
              else next.push(rec[key]);
            }
            for (const val of Object.values(rec)) walk(val);
          }
        }
      };
      for (const item of current) walk(item);
      current = next;
    } else if (trimmed[i] === '.') {
      i++;
      const start = i;
      while (i < trimmed.length && trimmed[i] !== '.' && trimmed[i] !== '[') i++;
      const key = trimmed.slice(start, i);
      const next: unknown[] = [];
      for (const item of current) {
        if (item && typeof item === 'object' && !Array.isArray(item)) {
          const rec = item as Record<string, unknown>;
          if (key === '*') next.push(...Object.values(rec));
          else if (key in rec) next.push(rec[key]);
        }
      }
      current = next;
    } else if (trimmed[i] === '[') {
      const close = trimmed.indexOf(']', i);
      if (close === -1) throw new Error('Unclosed [ in JSONPath');
      const token = trimmed.slice(i + 1, close).trim();
      i = close + 1;
      const next: unknown[] = [];
      if (token === '*') {
        for (const item of current) {
          if (Array.isArray(item)) next.push(...item);
          else if (item && typeof item === 'object') next.push(...Object.values(item as Record<string, unknown>));
        }
      } else if ((token.startsWith("'") && token.endsWith("'")) || (token.startsWith('"') && token.endsWith('"'))) {
        const key = token.slice(1, -1);
        for (const item of current) {
          if (item && typeof item === 'object' && !Array.isArray(item) && key in (item as Record<string, unknown>)) {
            next.push((item as Record<string, unknown>)[key]);
          }
        }
      } else {
        const idx = Number(token);
        if (!Number.isInteger(idx)) throw new Error(`Invalid array index: ${token}`);
        for (const item of current) {
          if (Array.isArray(item)) {
            const resolved = idx < 0 ? item.length + idx : idx;
            if (resolved >= 0 && resolved < item.length) next.push(item[resolved]);
          }
        }
      }
      current = next;
    } else {
      throw new Error(`Unexpected token at position ${i}: ${trimmed.slice(i)}`);
    }
  }
  return current;
}

export function evaluateXPath(xmlText: string, expr: string): string[] {
  const parser = new DOMParser();
  const doc = parser.parseFromString(xmlText, 'application/xml');
  const parseErr = doc.querySelector('parsererror');
  if (parseErr) throw new Error('Response is not valid XML');
  const result = doc.evaluate(expr, doc, null, XPathResult.ANY_TYPE, null);
  switch (result.resultType) {
    case XPathResult.STRING_TYPE:
      return [result.stringValue];
    case XPathResult.NUMBER_TYPE:
      return [String(result.numberValue)];
    case XPathResult.BOOLEAN_TYPE:
      return [String(result.booleanValue)];
    default: {
      const out: string[] = [];
      let node = result.iterateNext();
      while (node) {
        out.push(node.textContent ?? '');
        node = result.iterateNext();
      }
      return out;
    }
  }
}

export function formatHexPreview(bytes: Uint8Array, limit = 256): string[] {
  const slice = bytes.subarray(0, limit);
  const rows: string[] = [];
  for (let offset = 0; offset < slice.length; offset += 16) {
    const chunk = slice.subarray(offset, offset + 16);
    const addr = offset.toString(16).padStart(4, '0');
    const hex = Array.from(chunk, (b) => b.toString(16).padStart(2, '0')).join(' ').padEnd(47, ' ');
    const ascii = Array.from(chunk, (b) => (b >= 0x20 && b <= 0x7e ? String.fromCharCode(b) : '.')).join('');
    rows.push(`${addr}  ${hex}  |${ascii}|`);
  }
  return rows;
}
