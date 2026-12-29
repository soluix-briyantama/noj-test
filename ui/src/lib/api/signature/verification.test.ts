import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';

const signatureVerify = vi.fn();
const signatureProbeStart = vi.fn();
const signatureProbeCancel = vi.fn();
const signatureDiffCopyText = vi.fn();
const signatureVariationMatrixDocs = vi.fn();
const signatureProbeLimitGet = vi.fn();
const signatureProbeLimitSet = vi.fn();
const apiHistoryAttachVerification = vi.fn();
const hostClipboardWrite = vi.fn();
const signatureProfileList = vi.fn();
const signaturePreview = vi.fn();

vi.mock('../../ipc', () => ({
  signatureVerify: (...args: unknown[]) => signatureVerify(...args),
  signatureProbeStart: (...args: unknown[]) => signatureProbeStart(...args),
  signatureProbeCancel: (...args: unknown[]) => signatureProbeCancel(...args),
  signatureDiffCopyText: (...args: unknown[]) => signatureDiffCopyText(...args),
  signatureVariationMatrixDocs: (...args: unknown[]) => signatureVariationMatrixDocs(...args),
  signatureProbeLimitGet: (...args: unknown[]) => signatureProbeLimitGet(...args),
  signatureProbeLimitSet: (...args: unknown[]) => signatureProbeLimitSet(...args),
  apiHistoryAttachVerification: (...args: unknown[]) => apiHistoryAttachVerification(...args),
  hostClipboardWrite: (...args: unknown[]) => hostClipboardWrite(...args),
  signatureProfileList: (...args: unknown[]) => signatureProfileList(...args),
  signaturePreview: (...args: unknown[]) => signaturePreview(...args),
  normalize: (e: unknown) => ({ message: e instanceof Error ? e.message : String(e) }),
}));

import HistoryEntryDetail from '../history/HistoryEntryDetail.svelte';
import HistoryPanel from '../history/HistoryPanel.svelte';
import type {
  CharDiff,
  ComponentDiffRow,
  HistoryEntry,
  ProbeReportView,
  VerificationHistoryRecord,
  VerificationReportView,
} from '../history/types';
import ComponentDiffPanel from './ComponentDiffPanel.svelte';
import DiagnosticsPanel from './DiagnosticsPanel.svelte';
import SignatureDiffView from './SignatureDiffView.svelte';
import SignatureTab from './SignatureTab.svelte';
import SignatureVerifyPanel from './SignatureVerifyPanel.svelte';
import { defaultSignatureProfileSpec, toInlineAttachment } from './types';
import VariantProbingPanel from './VariantProbingPanel.svelte';

let mounted: Record<string, unknown> | null = null;

function cleanup(): void {
  if (mounted) {
    unmount(mounted);
    mounted = null;
  }
  document.body.innerHTML = '';
}

async function flushMicrotasks(): Promise<void> {
  for (let i = 0; i < 6; i += 1) {
    await Promise.resolve();
  }
  flushSync();
}

function makeReport(overrides: Partial<VerificationReportView> = {}): VerificationReportView {
  return {
    verdict: 'match',
    mode: 'signatureOnly',
    computedSignature: 'abc123',
    expectedSignature: 'abc123',
    computedSigningString: 'POST\n/v1/pay',
    expectedSigningString: null,
    stringDiff: null,
    signatureDiff: {
      spans: [{ kind: 'equal', text: 'abc123' }],
      expectedVisible: 'abc123',
      actualVisible: 'abc123',
      equal: true,
    },
    componentDiffs: [],
    clockSkew: null,
    checklist: [],
    ...overrides,
  };
}

beforeEach(() => {
  vi.clearAllMocks();
  signatureProbeLimitGet.mockResolvedValue(1200);
  signatureProbeLimitSet.mockImplementation(async (n: number) => n);
  signatureProbeCancel.mockResolvedValue(true);
  signatureDiffCopyText.mockResolvedValue('VERDICT: mismatch\nCOMPUTED: aaa\nEXPECTED: bbb');
  hostClipboardWrite.mockResolvedValue(undefined);
  apiHistoryAttachVerification.mockResolvedValue(true);
  signatureProfileList.mockResolvedValue({ items: [], nextCursor: null });
  signaturePreview.mockResolvedValue({
    components: [],
    signingString: 'POST\n/v1/pay',
    hashedBody: null,
    finalBody: '{}',
    signature: 'abc123',
  });
  signatureVariationMatrixDocs.mockResolvedValue([
    { name: 'Timestamp', variants: ['UnixSeconds', 'UnixMillis', 'Iso8601Utc', 'Iso8601Plus0700'], count: 4, description: 'Timestamp formats' },
    { name: 'Body', variants: ['Raw', 'JsonMinified'], count: 2, description: 'Body canonicalization' },
    { name: 'Encoding', variants: ['HexLower', 'HexUpper', 'Base64', 'Base64Url'], count: 4, description: 'Output encoding' },
    { name: 'TrailingNewline', variants: ['None', 'Lf', 'CrLf'], count: 3, description: 'Trailing newline' },
    { name: 'HeaderCase', variants: ['AsIs', 'Lowercase'], count: 2, description: 'Header casing' },
    { name: 'UrlEncode', variants: ['AsIs', 'Rfc3986', 'FormPlus'], count: 3, description: 'URL encoding' },
    { name: 'HmacKey', variants: ['PlainText', 'Base64Decoded'], count: 2, description: 'HMAC key encoding' },
  ]);
});

afterEach(() => {
  cleanup();
});

describe('SignatureVerifyPanel & SignatureTab sub-tab', () => {
  test('switches modes, verifies Match/Mismatch, and attaches result to history', async () => {
    const spec = defaultSignatureProfileSpec();
    signatureVerify
      .mockResolvedValueOnce(makeReport({ verdict: 'match' }))
      .mockResolvedValueOnce(
        makeReport({
          verdict: 'mismatch',
          mode: 'signingString',
          expectedSignature: 'deadbeef',
          computedSignature: 'cafebabe',
          signatureDiff: {
            spans: [
              { kind: 'removed', text: 'deadbeef' },
              { kind: 'added', text: 'cafebabe' },
            ],
            expectedVisible: 'deadbeef',
            actualVisible: 'cafebabe',
            equal: false,
          },
        }),
      );

    mounted = mount(SignatureVerifyPanel, {
      target: document.body,
      props: {
        method: 'POST',
        url: 'https://api.example.test/v1/pay',
        headers: [['X-Timestamp', '1700000000']],
        body: '{"a":1}',
        spec,
        latestHistoryId: 'hist-42',
        autoProbe: false,
      },
    });
    flushSync();

    const sigInput = document.querySelector<HTMLInputElement>('[data-testid="verify-expected-sig"]')!;
    sigInput.value = 'abc123';
    sigInput.dispatchEvent(new Event('input', { bubbles: true }));
    flushSync();

    document.querySelector<HTMLButtonElement>('[data-testid="verify-submit-btn"]')!.click();
    await flushMicrotasks();

    expect(signatureVerify).toHaveBeenCalledWith(
      expect.objectContaining({
        method: 'POST',
        expected: { type: 'signatureOnly', expected_signature: 'abc123' },
      }),
    );
    expect(document.querySelector('[data-testid="verify-verdict-badge"]')?.textContent).toContain('Match');

    // Attach to history entry
    document.querySelector<HTMLButtonElement>('[data-testid="verify-attach-history-btn"]')!.click();
    await flushMicrotasks();
    expect(apiHistoryAttachVerification).toHaveBeenCalledWith('hist-42', expect.stringContaining('"verdict":"match"'));
    expect(document.querySelector('[data-testid="verify-attach-notice"]')).not.toBeNull();

    // Switch to signingString mode and verify mismatch
    document.querySelector<HTMLButtonElement>('[data-testid="verify-mode-signingString"]')!.click();
    flushSync();
    const strArea = document.querySelector<HTMLTextAreaElement>('[data-testid="verify-expected-string"]')!;
    strArea.value = 'POST\n/v1/other';
    strArea.dispatchEvent(new Event('input', { bubbles: true }));
    flushSync();

    document.querySelector<HTMLButtonElement>('[data-testid="verify-submit-btn"]')!.click();
    await flushMicrotasks();

    expect(document.querySelector('[data-testid="verify-verdict-badge"]')?.textContent).toContain('Mismatch');

    // Switch to components mode
    document.querySelector<HTMLButtonElement>('[data-testid="verify-mode-components"]')!.click();
    flushSync();
    expect(document.querySelector('[data-testid="verify-comp-label-0"]')).not.toBeNull();
  });

  test('SignatureTab toggles between Configure and Verify sub-tabs', () => {
    const spec = defaultSignatureProfileSpec();
    mounted = mount(SignatureTab, {
      target: document.body,
      props: {
        attachment: toInlineAttachment(spec),
        onChange: vi.fn(),
        method: 'POST',
        url: 'https://api.example.test/v1/pay',
        headers: [],
        bodyJson: '{}',
      },
    });
    flushSync();

    expect(document.querySelector('[data-testid="signature-verify-panel"]')).toBeNull();
    document.querySelector<HTMLButtonElement>('[data-testid="sig-subtab-verify"]')!.click();
    flushSync();
    expect(document.querySelector('[data-testid="signature-verify-panel"]')).not.toBeNull();
  });
});

describe('SignatureDiffView', () => {
  test('renders character spans and toggles visible whitespace markers', () => {
    const stringDiff: CharDiff = {
      spans: [
        { kind: 'equal', text: 'POST ' },
        { kind: 'removed', text: '/a\n' },
        { kind: 'added', text: '/b\r\t' },
      ],
      expectedVisible: 'POST·/a↵\n',
      actualVisible: 'POST·/b⏎→\t',
      equal: false,
    };

    mounted = mount(SignatureDiffView, {
      target: document.body,
      props: { stringDiff },
    });
    flushSync();

    const expectedEl = document.querySelector('[data-testid="diff-string-expected"]')!;
    const actualEl = document.querySelector('[data-testid="diff-string-actual"]')!;
    expect(expectedEl.textContent).toBe('POST /a\n');
    expect(actualEl.textContent).toBe('POST /b\r\t');

    const toggle = document.querySelector<HTMLInputElement>('[data-testid="diff-whitespace-toggle"]')!;
    toggle.click();
    flushSync();

    expect(expectedEl.textContent).toContain('POST·');
    expect(expectedEl.textContent).toContain('↵');
    expect(actualEl.textContent).toContain('⏎');
    expect(actualEl.textContent).toContain('→\t');
  });
});

describe('ComponentDiffPanel', () => {
  test('highlights first diverging component row', () => {
    const rows: ComponentDiffRow[] = [
      { index: 0, label: 'method', expected: 'POST', actual: 'POST', equal: true, diff: null, firstDiverging: false },
      {
        index: 1,
        label: 'path',
        expected: '/v1/a',
        actual: '/v1/b',
        equal: false,
        diff: {
          spans: [
            { kind: 'equal', text: '/v1/' },
            { kind: 'removed', text: 'a' },
            { kind: 'added', text: 'b' },
          ],
          expectedVisible: '/v1/a',
          actualVisible: '/v1/b',
          equal: false,
        },
        firstDiverging: true,
      },
    ];

    mounted = mount(ComponentDiffPanel, {
      target: document.body,
      props: { rows },
    });
    flushSync();

    expect(document.querySelectorAll('[data-testid="component-first-diverging"]').length).toBe(1);
    const divergingRow = document.querySelector('[data-testid="component-diff-row-1"]')!;
    expect(divergingRow.textContent).toContain('First diverging');
    expect(divergingRow.textContent).toContain('Mismatch');
  });
});

describe('VariantProbingPanel & VariationMatrixModal', () => {
  test('streams progress, cancels, renders match cards & limit-reached, and opens 7-dim modal', async () => {
    const emitter: { fn: ((ev: unknown) => void) | null } = { fn: null };
    signatureProbeStart.mockImplementation(async (_req: unknown, onEvent: (ev: unknown) => void) => {
      emitter.fn = onEvent;
      return 'probe-1';
    });

    const spec = defaultSignatureProfileSpec();
    mounted = mount(VariantProbingPanel, {
      target: document.body,
      props: {
        method: 'POST',
        url: 'https://api.example.test/v1/pay',
        headers: [],
        body: '{}',
        spec,
        expectedSignature: 'deadbeef',
        autoProbe: false,
      },
    });
    await flushMicrotasks();

    // Update attempt limit
    const limitInput = document.querySelector<HTMLInputElement>('[data-testid="probe-limit-input"]')!;
    limitInput.value = '500';
    limitInput.dispatchEvent(new Event('input', { bubbles: true }));
    flushSync();
    document.querySelector<HTMLButtonElement>('[data-testid="probe-limit-save-btn"]')!.click();
    await flushMicrotasks();
    expect(signatureProbeLimitSet).toHaveBeenCalledWith(500);

    // Start probe & emit progress
    document.querySelector<HTMLButtonElement>('[data-testid="probe-start-btn"]')!.click();
    await flushMicrotasks();
    emitter.fn?.({ kind: 'progress', probeId: 'probe-1', attempted: 64, total: 500 });
    flushSync();

    const bar = document.querySelector('[data-testid="probe-progressbar"]')!;
    expect(bar.getAttribute('aria-valuenow')).toBe('64');

    // Cancel probe
    document.querySelector<HTMLButtonElement>('[data-testid="probe-cancel-btn"]')!.click();
    await flushMicrotasks();
    expect(signatureProbeCancel).toHaveBeenCalledWith('probe-1');

    // Emit done with match card
    const matchReport: ProbeReportView = {
      attempted: 64,
      totalApplicable: 1152,
      limit: 500,
      limitReached: false,
      cancelled: false,
      matches: [
        {
          distance: 2,
          differingDimensions: [
            { dimension: 'TrailingNewline', baseline: 'None', matched: 'Lf' },
            { dimension: 'HmacKey', baseline: 'PlainText', matched: 'Base64Decoded' },
          ],
        },
      ],
    };
    emitter.fn?.({ kind: 'done', probeId: 'probe-1', report: matchReport });
    flushSync();

    const matchCard = document.querySelector('[data-testid="probe-match-0"]')!;
    expect(matchCard.textContent).toContain('Distance 2');
    expect(matchCard.textContent).toContain('TrailingNewline: None → Lf');

    // Emit limit reached with zero matches
    emitter.fn?.({
      kind: 'done',
      probeId: 'probe-1',
      report: {
        attempted: 500,
        totalApplicable: 1152,
        limit: 500,
        limitReached: true,
        cancelled: false,
        matches: [],
      },
    });
    flushSync();
    expect(document.querySelector('[data-testid="probe-limit-reached"]')).not.toBeNull();

    // Open 7-Dimension Matrix modal
    document.querySelector<HTMLButtonElement>('[data-testid="probe-view-matrix-btn"]')!.click();
    await flushMicrotasks();
    const modal = document.querySelector('[data-testid="variation-matrix-modal"]')!;
    expect(modal).not.toBeNull();
    expect(modal.querySelectorAll('tbody tr').length).toBe(7);

    // Close modal with Escape
    modal.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
    flushSync();
    expect(document.querySelector('[data-testid="variation-matrix-modal"]')).toBeNull();
  });
});

describe('DiagnosticsPanel', () => {
  test('renders clock skew, evidence-only checklist, and copies diff text', async () => {
    const emptyReport = makeReport({ checklist: [], clockSkew: null });
    mounted = mount(DiagnosticsPanel, {
      target: document.body,
      props: { report: emptyReport },
    });
    flushSync();

    expect(document.querySelector('[data-testid="verify-clock-skew"]')).toBeNull();
    expect(document.querySelector('[data-testid="verify-checklist"]')).toBeNull();

    cleanup();

    const diagReport = makeReport({
      verdict: 'mismatch',
      clockSkew: { expectedRaw: '1700000000', actualRaw: '1700000300', deltaSeconds: 300 },
      checklist: [
        {
          kind: 'clockSkewDetected',
          title: 'Clock skew exceeds 60s',
          evidence: 'Delta 300s between expected and actual timestamp',
        },
      ],
    });
    mounted = mount(DiagnosticsPanel, {
      target: document.body,
      props: { report: diagReport },
    });
    flushSync();

    expect(document.querySelector('[data-testid="verify-clock-skew"]')?.textContent).toContain('300s');
    expect(document.querySelector('[data-testid="checklist-item-clockSkewDetected"]')).not.toBeNull();

    document.querySelector<HTMLButtonElement>('[data-testid="copy-diff-btn"]')!.click();
    await flushMicrotasks();
    expect(signatureDiffCopyText).toHaveBeenCalledWith(diagReport, null);
    expect(hostClipboardWrite).toHaveBeenCalledWith('VERDICT: mismatch\nCOMPUTED: aaa\nEXPECTED: bbb');
    expect(document.querySelector('[data-testid="copy-diff-status"]')).not.toBeNull();
  });
});

describe('HistoryPanel & HistoryEntryDetail verification column', () => {
  const matchRecord: VerificationHistoryRecord = {
    schemaVersion: 1,
    verdict: 'match',
    mode: 'signatureOnly',
    verifiedAt: '2026-12-30T05:00:00Z',
    report: makeReport({ verdict: 'match' }),
  };

  const mismatchRecord: VerificationHistoryRecord = {
    schemaVersion: 1,
    verdict: 'mismatch',
    mode: 'signatureOnly',
    verifiedAt: '2026-12-30T05:05:00Z',
    report: makeReport({
      verdict: 'mismatch',
      expectedSignature: 'expected123',
      computedSignature: 'actual456',
      checklist: [
        {
          kind: 'outputEncodingMismatch',
          title: 'Output encoding differs',
          evidence: 'Matched with Base64',
        },
      ],
    }),
  };

  const entries: HistoryEntry[] = [
    {
      id: 'h-none',
      method: 'GET',
      url: 'https://api.example.test/unverified',
      status: 200,
      durationMs: 12,
      responseBytes: 100,
      timestamp: '2026-12-30 05:00',
      pinned: false,
      requestHeaders: [],
      responseHeaders: [],
      responseBodyStored: false,
      verificationJson: null,
    },
    {
      id: 'h-match',
      method: 'POST',
      url: 'https://api.example.test/verified-ok',
      status: 200,
      durationMs: 25,
      responseBytes: 200,
      timestamp: '2026-12-30 05:01',
      pinned: false,
      requestHeaders: [],
      responseHeaders: [],
      responseBodyStored: false,
      verificationJson: JSON.stringify(matchRecord),
    },
    {
      id: 'h-mismatch',
      method: 'POST',
      url: 'https://api.example.test/verified-fail',
      status: 401,
      durationMs: 30,
      responseBytes: 80,
      timestamp: '2026-12-30 05:02',
      pinned: false,
      requestHeaders: [],
      responseHeaders: [],
      responseBodyStored: false,
      verificationJson: JSON.stringify(mismatchRecord),
    },
  ];

  test('HistoryPanel renders Verification column with empty, Match, and Mismatch cells', () => {
    mounted = mount(HistoryPanel, {
      target: document.body,
      props: { entries },
    });
    flushSync();

    expect(document.querySelector('[data-testid="history-col-verification"]')?.textContent?.trim()).toBe('Verification');
    expect(document.querySelector('[data-testid="history-verification-h-none"]')?.textContent?.trim()).toBe('');
    expect(document.querySelector('[data-testid="history-verification-h-match"]')?.textContent).toContain('Match');
    expect(document.querySelector('[data-testid="history-verification-h-mismatch"]')?.textContent).toContain('Mismatch');
  });

  test('HistoryEntryDetail renders stored verification verdict and diagnostics only when present', () => {
    mounted = mount(HistoryEntryDetail, {
      target: document.body,
      props: { entry: entries[0]! },
    });
    flushSync();
    expect(document.querySelector('[data-testid="history-verification-detail"]')).toBeNull();

    cleanup();

    mounted = mount(HistoryEntryDetail, {
      target: document.body,
      props: { entry: entries[2]! },
    });
    flushSync();

    const detail = document.querySelector('[data-testid="history-verification-detail"]')!;
    expect(detail).not.toBeNull();
    expect(detail.textContent).toContain('Mismatch');
    expect(detail.textContent).toContain('expected123');
    expect(detail.textContent).toContain('Output encoding differs');
  });
});
