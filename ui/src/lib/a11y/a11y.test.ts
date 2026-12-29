import { flushSync, mount, unmount } from 'svelte';
import { afterEach, describe, expect, test, vi } from 'vitest';

import ErrorPresenter, { redactSensitiveDetails } from '../components/ErrorPresenter.svelte';
import MoveControls from '../components/MoveControls.svelte';
import SplitPane from '../components/SplitPane.svelte';
import StatusBadge from '../components/StatusBadge.svelte';
import { theme } from '../theme.svelte';
import { rovingFocus } from './rovingFocus';
import SkipLink from './SkipLink.svelte';
import Tree, { type TreeNode } from './Tree.svelte';

let mounted: Record<string, unknown> | null = null;

afterEach(() => {
  if (mounted) {
    unmount(mounted);
    mounted = null;
  }
  theme.dispose();
  document.body.innerHTML = '';
  localStorage.clear();
  vi.restoreAllMocks();
});

describe('Tree.svelte ARIA and keyboard navigation', () => {
  const sampleNodes: TreeNode[] = [
    {
      id: 'col-1',
      label: 'Users API',
      children: [
        { id: 'req-1', label: 'Get User', meta: 'GET' },
        { id: 'req-2', label: 'Create User', meta: 'POST' },
      ],
    },
    {
      id: 'col-2',
      label: 'Billing API',
      children: [{ id: 'req-3', label: 'List Invoices', meta: 'GET' }],
    },
  ];

  test('renders ARIA tree attributes and supports expand/collapse and keyboard navigation', async () => {
    const onSelect = vi.fn();
    mounted = mount(Tree, {
      target: document.body,
      props: { nodes: sampleNodes, label: 'Collections', onSelect },
    });
    flushSync();

    const tree = document.querySelector<HTMLElement>('[role="tree"]');
    expect(tree?.getAttribute('aria-label')).toBe('Collections');

    let items = document.querySelectorAll<HTMLElement>('[role="treeitem"]');
    expect(items.length).toBe(2);
    expect(items[0]?.getAttribute('aria-level')).toBe('1');
    expect(items[0]?.getAttribute('aria-setsize')).toBe('2');
    expect(items[0]?.getAttribute('aria-posinset')).toBe('1');
    expect(items[0]?.getAttribute('aria-expanded')).toBe('false');
    expect(items[0]?.tabIndex).toBe(0);
    expect(items[1]?.tabIndex).toBe(-1);

    // ArrowRight expands first node
    tree?.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowRight', bubbles: true }));
    flushSync();
    items = document.querySelectorAll<HTMLElement>('[role="treeitem"]');
    expect(items.length).toBe(4);
    expect(items[0]?.getAttribute('aria-expanded')).toBe('true');
    expect(items[1]?.getAttribute('aria-level')).toBe('2');
    expect(items[1]?.getAttribute('aria-posinset')).toBe('1');
    expect(items[1]?.getAttribute('aria-setsize')).toBe('2');

    // ArrowDown moves to first child, Enter selects it
    tree?.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowDown', bubbles: true }));
    flushSync();
    await Promise.resolve();
    tree?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
    flushSync();
    expect(onSelect).toHaveBeenCalledWith(expect.objectContaining({ id: 'req-1' }));

    // ArrowLeft from child moves focus back to parent; second ArrowLeft collapses parent
    tree?.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowLeft', bubbles: true }));
    flushSync();
    await Promise.resolve();
    tree?.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowLeft', bubbles: true }));
    flushSync();
    expect(document.querySelectorAll('[role="treeitem"]').length).toBe(2);

    // End jumps to last item, Home jumps back to first
    tree?.dispatchEvent(new KeyboardEvent('keydown', { key: 'End', bubbles: true }));
    flushSync();
    await Promise.resolve();
    expect(document.querySelector('[data-tree-id="col-2"]')?.getAttribute('tabindex')).toBe('0');

    tree?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Home', bubbles: true }));
    flushSync();
    await Promise.resolve();
    expect(document.querySelector('[data-tree-id="col-1"]')?.getAttribute('tabindex')).toBe('0');
  });

  test('virtualizes large trees to a bounded DOM window', () => {
    const manyNodes: TreeNode[] = Array.from({ length: 1000 }, (_, i) => ({
      id: `n-${i}`,
      label: `Item ${i}`,
    }));
    mounted = mount(Tree, {
      target: document.body,
      props: { nodes: manyNodes, rowHeight: 30, viewportHeight: 300, overscan: 4 },
    });
    flushSync();

    const rendered = document.querySelectorAll('[role="treeitem"]');
    expect(rendered.length).toBeGreaterThan(5);
    expect(rendered.length).toBeLessThan(30);
  });
});

describe('StatusBadge.svelte', () => {
  test('renders both icon and text label for HTTP status codes and semantic states', () => {
    mounted = mount(StatusBadge, {
      target: document.body,
      props: { status: 201 },
    });
    flushSync();

    const badge = document.querySelector('.status-badge');
    expect(badge?.getAttribute('data-tone')).toBe('success');
    expect(badge?.querySelector('svg[aria-hidden="true"]')).toBeTruthy();
    expect(badge?.querySelector('.status-text')?.textContent).toBe('201 OK');

    unmount(mounted);
    mounted = mount(StatusBadge, {
      target: document.body,
      props: { status: 503 },
    });
    flushSync();
    expect(document.querySelector('.status-badge')?.getAttribute('data-tone')).toBe('error');
    expect(document.querySelector('.status-text')?.textContent).toBe('503 Server Error');

    unmount(mounted);
    mounted = mount(StatusBadge, {
      target: document.body,
      props: { state: 'warning', label: 'Rate Limited' },
    });
    flushSync();
    expect(document.querySelector('.status-badge')?.getAttribute('data-tone')).toBe('warning');
    expect(document.querySelector('.status-text')?.textContent).toBe('Rate Limited');
  });
});

describe('MoveControls.svelte', () => {
  test('handles Alt+ArrowUp/Alt+ArrowDown and updates polite live region', () => {
    const onMoveUp = vi.fn();
    const onMoveDown = vi.fn();
    mounted = mount(MoveControls, {
      target: document.body,
      props: { index: 1, count: 3, itemLabel: 'Step 2', onMoveUp, onMoveDown },
    });
    flushSync();

    const wrapper = document.querySelector<HTMLElement>('.move-controls')!;
    const live = document.querySelector<HTMLElement>('[aria-live="polite"]')!;

    wrapper.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowUp', altKey: true, bubbles: true }));
    flushSync();
    expect(onMoveUp).toHaveBeenCalledTimes(1);
    expect(live.textContent).toContain('Moved Step 2 up to position 1');

    wrapper.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowDown', altKey: true, bubbles: true }));
    flushSync();
    expect(onMoveDown).toHaveBeenCalledTimes(1);
    expect(live.textContent).toContain('Moved Step 2 down to position 3');
  });

  test('disables move buttons at list boundaries', () => {
    mounted = mount(MoveControls, {
      target: document.body,
      props: { index: 0, count: 2, onMoveUp: vi.fn(), onMoveDown: vi.fn() },
    });
    flushSync();

    const buttons = document.querySelectorAll<HTMLButtonElement>('button');
    expect(buttons[0]?.disabled).toBe(true);
    expect(buttons[1]?.disabled).toBe(false);
  });
});

describe('SplitPane.svelte', () => {
  test('supports keyboard resize, orientation toggle, and localStorage persistence', () => {
    const onRatioChange = vi.fn();
    const storageKey = 'test-split-ratio';
    mounted = mount(SplitPane, {
      target: document.body,
      props: { orientation: 'horizontal', ratio: 0.5, step: 0.05, storageKey, onRatioChange },
    });
    flushSync();

    const sep = document.querySelector<HTMLElement>('[role="separator"]')!;
    expect(sep.getAttribute('aria-valuenow')).toBe('50');
    expect(sep.getAttribute('aria-valuemin')).toBe('15');
    expect(sep.getAttribute('aria-valuemax')).toBe('85');
    expect(sep.getAttribute('aria-orientation')).toBe('vertical');

    sep.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowRight', bubbles: true }));
    flushSync();
    expect(sep.getAttribute('aria-valuenow')).toBe('55');
    expect(onRatioChange).toHaveBeenCalledWith(0.55);
    expect(localStorage.getItem(storageKey)).toBe('0.55');

    sep.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowLeft', bubbles: true }));
    flushSync();
    expect(sep.getAttribute('aria-valuenow')).toBe('50');

    // Toggle to vertical orientation and resize with ArrowDown
    const toggleBtn = document.querySelector<HTMLButtonElement>('.split-toggle')!;
    toggleBtn.click();
    flushSync();
    expect(sep.getAttribute('aria-orientation')).toBe('horizontal');

    sep.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowDown', bubbles: true }));
    flushSync();
    expect(sep.getAttribute('aria-valuenow')).toBe('55');
  });
});

describe('ErrorPresenter.svelte', () => {
  test('renders error code, cause, remediation and redacts secrets when copying details', async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, 'clipboard', {
      value: { writeText },
      configurable: true,
    });

    const onCopy = vi.fn();
    mounted = mount(ErrorPresenter, {
      target: document.body,
      props: {
        code: 'E-HTTP-001',
        title: 'Upstream connection failed',
        cause: 'TLS handshake timed out',
        remediation: ['Verify endpoint URL', 'Check proxy settings'],
        details: 'Authorization: Bearer secret-jwt-token\nX-Api-Key: sk_live_12345\npassword=hunter2',
        onCopy,
      },
    });
    flushSync();

    expect(document.querySelector('[data-testid="error-code"]')?.textContent).toBe('E-HTTP-001');
    expect(document.querySelectorAll('.err-steps li').length).toBe(2);

    const copyBtn = document.querySelector<HTMLButtonElement>('.err-copy')!;
    copyBtn.click();
    await Promise.resolve();
    await Promise.resolve();
    flushSync();

    expect(writeText).toHaveBeenCalledTimes(1);
    const copied = writeText.mock.calls[0]?.[0] as string;
    expect(copied).toContain('E-HTTP-001');
    expect(copied).not.toContain('secret-jwt-token');
    expect(copied).not.toContain('sk_live_12345');
    expect(copied).not.toContain('hunter2');
    expect(copied).toContain('[REDACTED]');
    expect(onCopy).toHaveBeenCalledWith(copied);
    expect(copyBtn.textContent?.trim()).toBe('Copied');
  });

  test('redactSensitiveDetails strips Bearer tokens and secret headers', () => {
    const out = redactSensitiveDetails('Cookie: session=abc\nBearer my.token.here');
    expect(out).toBe('Cookie: [REDACTED]\nBearer [REDACTED]');
  });
});

describe('SkipLink and rovingFocus action', () => {
  test('SkipLink renders target href and label', () => {
    mounted = mount(SkipLink, {
      target: document.body,
      props: { href: '#workbench', label: 'Skip to workbench' },
    });
    flushSync();
    const link = document.querySelector<HTMLAnchorElement>('a.skip-link')!;
    expect(link.getAttribute('href')).toBe('#workbench');
    expect(link.textContent).toBe('Skip to workbench');
  });

  test('rovingFocus manages tabindex on ArrowDown/ArrowUp/Home/End', () => {
    const container = document.createElement('div');
    container.innerHTML = '<button>One</button><button>Two</button><button>Three</button>';
    document.body.appendChild(container);
    const action = rovingFocus(container, { orientation: 'vertical' });

    const buttons = Array.from(container.querySelectorAll<HTMLButtonElement>('button'));
    expect(buttons.map((b) => b.tabIndex)).toEqual([0, -1, -1]);

    buttons[0]?.focus();
    container.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowDown', bubbles: true }));
    expect(buttons.map((b) => b.tabIndex)).toEqual([-1, 0, -1]);
    expect(document.activeElement).toBe(buttons[1]);

    container.dispatchEvent(new KeyboardEvent('keydown', { key: 'End', bubbles: true }));
    expect(document.activeElement).toBe(buttons[2]);

    container.dispatchEvent(new KeyboardEvent('keydown', { key: 'Home', bubbles: true }));
    expect(document.activeElement).toBe(buttons[0]);

    action?.destroy?.();
  });
});

describe('theme system mode', () => {
  test('follows prefers-color-scheme when set to system and updates on change', () => {
    let matches = false;
    const listeners: Array<(ev: MediaQueryListEvent) => void> = [];

    vi.stubGlobal('matchMedia', vi.fn().mockImplementation((query: string) => ({
      matches,
      media: query,
      addEventListener: (_event: string, cb: (ev: MediaQueryListEvent) => void) => {
        listeners.push(cb);
      },
      removeEventListener: vi.fn(),
    })));

    theme.set('system');
    expect(theme.current).toBe('system');
    expect(theme.resolved).toBe('light');
    expect(document.documentElement.dataset.theme).toBe('light');

    matches = true;
    for (const cb of listeners) {
      cb({ matches: true } as MediaQueryListEvent);
    }
    expect(theme.resolved).toBe('dark');
    expect(document.documentElement.dataset.theme).toBe('dark');
  });
});
