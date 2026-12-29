import { flushSync, mount, unmount } from 'svelte';
import { afterEach, describe, expect, test } from 'vitest';

import ImplicitHeaders from './ImplicitHeaders.svelte';
import RawRequestPanel from './RawRequestPanel.svelte';
import SettingsTab from './SettingsTab.svelte';
import { defaultImplicitHeaders, defaultRequestSettings } from './types';

let mounted: Record<string, unknown> | null = null;

afterEach(() => {
  if (mounted) {
    unmount(mounted);
    mounted = null;
  }
  document.body.innerHTML = '';
});

describe('RawRequestPanel', () => {
  test('masks secret headers by default and toggles reveal with aria-pressed', () => {
    mounted = mount(RawRequestPanel, {
      target: document.body,
      props: {
        request: {
          isExactWire: true,
          limitationLabel: null,
          headerText: 'GET /secret HTTP/1.1\r\nHost: api.example.com\r\nAuthorization: Bearer super-secret-token\r\nX-Api-Key: my-key-123',
          bodyPreview: '',
          bodyTruncated: false,
        },
      },
    });
    flushSync();

    expect(document.querySelector('[data-testid="ad2a-limitation-banner"]')).toBeNull();
    expect(document.body.textContent).not.toContain('super-secret-token');
    expect(document.body.textContent).not.toContain('my-key-123');

    const revealBtns = document.querySelectorAll<HTMLButtonElement>('button.reveal-btn');
    expect(revealBtns.length).toBe(2);
    const firstBtn = revealBtns[0]!;
    expect(firstBtn.getAttribute('aria-pressed')).toBe('false');

    firstBtn.click();
    flushSync();

    expect(firstBtn.getAttribute('aria-pressed')).toBe('true');
    expect(document.body.textContent).toContain('super-secret-token');
    expect(document.body.textContent).not.toContain('my-key-123');

    firstBtn.click();
    flushSync();

    expect(firstBtn.getAttribute('aria-pressed')).toBe('false');
    expect(document.body.textContent).not.toContain('super-secret-token');
  });

  test('renders AD2a HTTP/2 limitation banner and truncation notice when applicable', () => {
    mounted = mount(RawRequestPanel, {
      target: document.body,
      props: {
        request: {
          isExactWire: false,
          limitationLabel: 'HTTP/2 pseudo-headers reconstructed from logical request.',
          headerText: ':method: POST\n:path: /upload',
          bodyPreview: '{"partial":true}',
          bodyTruncated: true,
        },
      },
    });
    flushSync();

    const banner = document.querySelector('[data-testid="ad2a-limitation-banner"]');
    expect(banner).toBeTruthy();
    expect(banner?.textContent).toContain('HTTP/2 pseudo-headers reconstructed from logical request.');
    expect(document.querySelector('[data-testid="raw-request-truncated"]')).toBeTruthy();
  });
});

describe('SettingsTab', () => {
  test('updates controls and shows warning badge when Verify TLS is disabled', () => {
    const settings = defaultRequestSettings();
    mounted = mount(SettingsTab, {
      target: document.body,
      props: { settings },
    });
    flushSync();

    expect(document.querySelector('[data-testid="tls-warning-badge"]')).toBeNull();

    const versionSelect = document.querySelector<HTMLSelectElement>('select[aria-label="HTTP Version"]')!;
    versionSelect.value = 'Http2';
    versionSelect.dispatchEvent(new Event('change', { bubbles: true }));
    flushSync();
    expect(versionSelect.value).toBe('Http2');

    const verifyTlsCheckbox = [...document.querySelectorAll<HTMLInputElement>('input[type="checkbox"]')].find((el) =>
      el.parentElement?.textContent?.includes('Verify TLS'),
    )!;
    verifyTlsCheckbox.checked = false;
    verifyTlsCheckbox.dispatchEvent(new Event('change', { bubbles: true }));
    flushSync();

    const warnBadge = document.querySelector('[data-testid="tls-warning-badge"]');
    expect(warnBadge).toBeTruthy();
    expect(warnBadge?.textContent).toContain('TLS verification disabled');
  });
});

describe('ImplicitHeaders', () => {
  test('toggles Default / Override / Suppress modes with visual state badges', () => {
    const headers = defaultImplicitHeaders();
    mounted = mount(ImplicitHeaders, {
      target: document.body,
      props: { headers },
    });
    flushSync();

    const uaRow = document.querySelector('[data-testid="implicit-header-user-agent"]')!;
    expect(uaRow.textContent).toContain('Default');

    const overrideBtn = [...uaRow.querySelectorAll<HTMLButtonElement>('button')].find((b) => b.textContent?.trim() === 'Override')!;
    overrideBtn.click();
    flushSync();

    expect(uaRow.textContent).toContain('Overridden');
    expect(uaRow.querySelector('input[aria-label="Override User-Agent"]')).toBeTruthy();

    const suppressBtn = [...uaRow.querySelectorAll<HTMLButtonElement>('button')].find((b) => b.textContent?.trim() === 'Suppress')!;
    suppressBtn.click();
    flushSync();

    expect(uaRow.textContent).toContain('Suppressed');
    expect(uaRow.textContent).toContain('Omitted from request');
  });
});
