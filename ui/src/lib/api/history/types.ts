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
  verificationJson?: string | null;
}

export type HistoryRow = HistoryEntry;

export type DiffSpanKind = 'equal' | 'removed' | 'added';

export interface DiffSpan {
  kind: DiffSpanKind;
  text: string;
}

export interface CharDiff {
  spans: DiffSpan[];
  expectedVisible: string;
  actualVisible: string;
  equal: boolean;
}

export interface ComponentDiffRow {
  index: number;
  label: string;
  expected?: string | null;
  actual?: string | null;
  equal: boolean;
  diff?: CharDiff | null;
  firstDiverging: boolean;
}

export interface ClockSkewHint {
  expectedRaw: string;
  actualRaw: string;
  deltaSeconds: number;
}

export interface ChecklistItem {
  kind: string;
  title: string;
  evidence: string;
}

export interface VerificationReportView {
  verdict: 'match' | 'mismatch';
  mode: string;
  computedSignature: string;
  expectedSignature?: string | null;
  computedSigningString: string;
  expectedSigningString?: string | null;
  stringDiff?: CharDiff | null;
  signatureDiff?: CharDiff | null;
  componentDiffs: ComponentDiffRow[];
  clockSkew?: ClockSkewHint | null;
  checklist: ChecklistItem[];
}

export interface ProbeDimensionDelta {
  dimension: string;
  baseline: string;
  matched: string;
}

export interface ProbeMatchView {
  distance: number;
  differingDimensions: ProbeDimensionDelta[];
}

export interface ProbeReportView {
  attempted: number;
  totalApplicable: number;
  limit: number;
  limitReached: boolean;
  cancelled: boolean;
  matches: ProbeMatchView[];
}

export interface VerificationHistoryRecord {
  schemaVersion: number;
  verdict: 'match' | 'mismatch';
  mode: string;
  verifiedAt: string;
  report: VerificationReportView;
  probe?: ProbeReportView | null;
}

export function formatVisibleWhitespace(text: string): string {
  let out = '';
  for (const ch of text) {
    if (ch === ' ') out += '·';
    else if (ch === '\t') out += '→\t';
    else if (ch === '\n') out += '↵\n';
    else if (ch === '\r') out += '⏎';
    else if (ch === '\u00A0') out += '␣';
    else out += ch;
  }
  return out;
}

export function parseVerificationRecord(
  json?: string | null,
): VerificationHistoryRecord | null {
  if (!json) return null;
  try {
    const raw = JSON.parse(json) as Record<string, unknown>;
    if (!raw || typeof raw !== 'object') return null;
    const verdict = raw.verdict;
    if (verdict !== 'match' && verdict !== 'mismatch') return null;
    const report = raw.report as VerificationReportView | undefined;
    if (!report || typeof report !== 'object') return null;
    return {
      schemaVersion: Number(raw.schemaVersion ?? raw.schema_version ?? 1),
      verdict,
      mode: String(raw.mode ?? report.mode ?? 'signatureOnly'),
      verifiedAt: String(raw.verifiedAt ?? raw.verified_at ?? ''),
      report,
      probe: (raw.probe as ProbeReportView | null | undefined) ?? null,
    };
  } catch {
    return null;
  }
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
