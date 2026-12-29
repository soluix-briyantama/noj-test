export interface HistoryHeader {
  name: string;
  value: string;
  masked?: boolean;
}

export interface HistoryEntry {
  id: string;
  method: string;
  url: string;
  status: number | null;
  durationMs: number;
  responseBytes: number;
  timestamp: string;
  pinned: boolean;
  httpVersion?: string;
  requestHeaders: HistoryHeader[];
  requestBody?: string;
  responseHeaders: HistoryHeader[];
  responseBody?: string | null;
  responseBodyStored: boolean;
}

export type StatusRangeFilter = 'ALL' | '2xx' | '3xx' | '4xx' | '5xx' | 'error';

const SENSITIVE_HEADERS: Record<string, true> = {
  authorization: true,
  'proxy-authorization': true,
  cookie: true,
  'set-cookie': true,
  'x-api-key': true,
  'api-key': true,
  'x-auth-token': true,
};

export const MASK_PLACEHOLDER = '••••••••';

export function maskHistoryHeader(header: HistoryHeader): string {
  if (header.masked || SENSITIVE_HEADERS[header.name.trim().toLowerCase()]) {
    return MASK_PLACEHOLDER;
  }
  return header.value;
}

export function matchesStatusRange(status: number | null, range: StatusRangeFilter): boolean {
  if (range === 'ALL') return true;
  if (range === 'error') return status === null || status === 0;
  if (status === null) return false;
  if (range === '2xx') return status >= 200 && status < 300;
  if (range === '3xx') return status >= 300 && status < 400;
  if (range === '4xx') return status >= 400 && status < 500;
  if (range === '5xx') return status >= 500 && status < 600;
  return true;
}
