import { flushSync, mount, unmount } from 'svelte';
import { afterEach, describe, expect, test, vi } from 'vitest';

import HtmlPreview from './HtmlPreview.svelte';
import JsonTree from './JsonTree.svelte';
import JsonView from './JsonView.svelte';
import NetworkErrorView from './NetworkErrorView.svelte';
import RawView from './RawView.svelte';
import ResponseViewer from './ResponseViewer.svelte';
import TimelinePanel from './TimelinePanel.svelte';

let mounted: Record<string, unknown> | null = null;

afterEach(() => {
  if (mounted) {
    unmount(mounted);
    mounted = null;
  }
  document.body.innerHTML = '';
  vi.restoreAllMocks();
});

describe('JsonView virtualization', () => {
  test('renders only a small windowed subset of rows for 100,000+ lines', () => {
    const bigLines = Array.from({ length: 100_000 }, (_, i) => `  "k${i}": ${i},`);
    const bigText = `{\n${bigLines.join('\n')}\n  "end": true\n}`;

    const t0 = performance.now();
    mounted = mount(JsonView, {
      target: document.body,
      props: { text: bigText, viewportHeight: 400 },
    });
    flushSync();
    const elapsed = performance.now() - t0;

    const renderedRows = document.querySelectorAll('[data-testid="json-row"]');
    expect(renderedRows.length).toBeGreaterThan(10);
    expect(renderedRows.length).toBeLessThan(80);
    expect(elapsed).toBeLessThan(1000);
  });

  test('highlights search matches safely with <mark> elements', () => {
    mounted = mount(JsonView, {
      target: document.body,
      props: { text: '{"token":"alpha-beta","other":"ALPHA"}', searchQuery: 'alpha', caseSensitive: false },
    });
    flushSync();

    const marks = document.querySelectorAll('mark');
    expect(marks.length).toBe(2);
    expect(marks[0]?.textContent).toBe('alpha');
    expect(marks[1]?.textContent).toBe('ALPHA');
  });
});

describe('JsonTree expand/collapse and copy', () => {
  test('collapses and expands nested nodes and copies JSONPath', () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, 'clipboard', {
      value: { writeText },
      configurable: true,
    });

    mounted = mount(JsonTree, {
      target: document.body,
      props: { text: JSON.stringify({ user: { name: 'Ada', roles: ['admin'] } }) },
    });
    flushSync();

    expect(document.querySelector('[data-testid="tree-node-$.user.name"]')).toBeTruthy();

    const collapseAllBtn = [...document.querySelectorAll('button')].find((b) => b.textContent?.trim() === 'Collapse all')!;
    collapseAllBtn.click();
    flushSync();
    expect(document.querySelector('[data-testid="tree-node-$.user.name"]')).toBeNull();

    const expandAllBtn = [...document.querySelectorAll('button')].find((b) => b.textContent?.trim() === 'Expand all')!;
    expandAllBtn.click();
    flushSync();
    expect(document.querySelector('[data-testid="tree-node-$.user.name"]')).toBeTruthy();

    const copyPathBtn = document.querySelector<HTMLButtonElement>('button[aria-label="Copy path $.user.name"]')!;
    copyPathBtn.click();
    expect(writeText).toHaveBeenCalledWith('$.user.name');
  });
});

describe('RawView pagination', () => {
  test('paginates large responses with Prev/Next and updates byte range indicator', async () => {
    const content = 'A'.repeat(100) + 'B'.repeat(100) + 'C'.repeat(50);
    mounted = mount(RawView, {
      target: document.body,
      props: { content, pageSize: 100 },
    });
    flushSync();

    expect(document.querySelector('[data-testid="raw-byte-range"]')?.textContent).toContain('Bytes 1–100 of 250');
    expect(document.querySelector('[data-testid="response-body"]')?.textContent).toBe('A'.repeat(100));

    const nextBtn = [...document.querySelectorAll<HTMLButtonElement>('button')].find((b) => b.textContent?.trim() === 'Next')!;
    nextBtn.click();
    await Promise.resolve();
    flushSync();

    expect(document.querySelector('[data-testid="raw-byte-range"]')?.textContent).toContain('Bytes 101–200 of 250');
    expect(document.querySelector('[data-testid="response-body"]')?.textContent).toBe('B'.repeat(100));
  });
});

describe('HtmlPreview sandboxing', () => {
  test('renders iframe with empty sandbox attribute and security notice', () => {
    mounted = mount(HtmlPreview, {
      target: document.body,
      props: { html: '<h1>Hello</h1><script>alert(1)</script>' },
    });
    flushSync();

    const iframe = document.querySelector('iframe');
    expect(iframe).toBeTruthy();
    expect(iframe?.getAttribute('sandbox')).toBe('');
    expect(iframe?.getAttribute('title')).toBe('HTML Response Preview');
    expect(document.querySelector('[data-testid="html-sandbox-notice"]')?.textContent).toContain('Sandboxed preview');
  });
});

describe('ResponseViewer integration, TimelinePanel, and NetworkErrorView', () => {
  test('renders tabs, duplicate headers, JSONPath filter, and Preview HTML sandbox', () => {
    mounted = mount(ResponseViewer, {
      target: document.body,
      props: {
        status: 200,
        reason: 'OK',
        httpVersion: 'HTTP/2',
        elapsedMs: 42,
        headerWireBytes: 80,
        wireBodyBytes: 30,
        decodedBodyBytes: 64,
        headers: [
          ['content-type', 'application/json'],
          ['set-cookie', 'a=1'],
          ['set-cookie', 'b=2'],
        ],
        body: JSON.stringify({ items: [{ name: 'first' }, { name: 'second' }] }),
      },
    });
    flushSync();

    expect(document.querySelector('[data-testid="response-status"]')?.textContent?.trim()).toBe('200 OK');
    expect(document.querySelector('[data-testid="response-size-bar"]')?.textContent).toContain('Wire body:');

    // Switch search mode to JSONPath and filter
    const modeSelect = document.querySelector<HTMLSelectElement>('select[aria-label="Search mode"]')!;
    modeSelect.value = 'jsonpath';
    modeSelect.dispatchEvent(new Event('change', { bubbles: true }));
    flushSync();

    const searchInput = document.querySelector<HTMLInputElement>('input[aria-label="Search response"]')!;
    searchInput.value = '$.items[*].name';
    searchInput.dispatchEvent(new Event('input', { bubbles: true }));
    flushSync();

    const filterOut = document.querySelector('[data-testid="filter-result"]');
    expect(filterOut?.textContent).toContain('first');
    expect(filterOut?.textContent).toContain('second');

    // Duplicate headers preserved in Headers tab
    const headerRows = document.querySelectorAll('[data-testid="response-headers-table"] tbody tr');
    expect(headerRows.length).toBe(3);
  });

  test('TimelinePanel renders socket phases, protocol info, and redirects', () => {
    mounted = mount(TimelinePanel, {
      target: document.body,
      props: {
        timeline: {
          httpVersion: 'HTTP/2',
          tlsVersion: 'TLSv1.3',
          cipherSuite: 'TLS_AES_256_GCM_SHA384',
          phases: { dnsMs: 5, connectMs: 12, tlsMs: 18, ttfbMs: 40, downloadMs: 7 },
          redirects: [{ status: 301, url: 'https://example.com/v2', elapsedMs: 15 }],
        },
      },
    });
    flushSync();

    expect(document.querySelector('[data-testid="timeline-protocol"]')?.textContent).toContain('TLSv1.3');
    expect(document.querySelector('[data-testid="phase-dns"]')?.textContent).toContain('5.0 ms');
    expect(document.querySelector('[data-testid="timeline-redirects"]')?.textContent).toContain('301');
  });

  test('NetworkErrorView classifies TLS expired certificate error with remediation hints', () => {
    mounted = mount(NetworkErrorView, {
      target: document.body,
      props: { message: 'TLS handshake failed: certificate has expired' },
    });
    flushSync();

    expect(document.querySelector('[data-testid="network-error-category"]')?.textContent).toBe('TLS: Expired');
    expect(document.querySelector('[data-testid="network-error-view"]')?.textContent).toContain('Renew the server TLS certificate');
  });
});
