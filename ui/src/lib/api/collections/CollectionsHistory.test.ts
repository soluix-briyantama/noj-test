import { flushSync, mount, unmount } from 'svelte';
import { afterEach, describe, expect, test, vi } from 'vitest';

import CloseGuardDialog from './CloseGuardDialog.svelte';
import CollectionTree from './CollectionTree.svelte';
import DeleteImpactDialog from './DeleteImpactDialog.svelte';
import { createDirtyState } from './DirtyState.svelte';
import DraftRecoveryBanner from './DraftRecoveryBanner.svelte';
import InheritanceBadge from './InheritanceBadge.svelte';
import MarkdownDescription from './MarkdownDescription.svelte';
import MoveToDialog from './MoveToDialog.svelte';
import type { CollectionNode } from './types';
import HistoryEntryDetail from '../history/HistoryEntryDetail.svelte';
import HistoryPanel from '../history/HistoryPanel.svelte';
import HistorySettings from '../history/HistorySettings.svelte';
import type { HistoryEntry } from '../history/types';

let mounted: Record<string, unknown> | null = null;

afterEach(() => {
  if (mounted) {
    unmount(mounted);
    mounted = null;
  }
  document.body.innerHTML = '';
});

const SAMPLE_TREE: CollectionNode[] = [
  {
    id: 'col-1',
    name: 'Users API',
    kind: 'collection',
    children: [
      {
        id: 'fld-1',
        name: 'Auth',
        kind: 'folder',
        children: [
          { id: 'req-1', name: 'Login', kind: 'request', method: 'POST' },
          { id: 'req-2', name: 'Get Profile', kind: 'request', method: 'GET' },
        ],
      },
      { id: 'fld-2', name: 'Admin', kind: 'folder', children: [] },
    ],
  },
  {
    id: 'col-2',
    name: 'Billing API',
    kind: 'collection',
    children: [],
  },
];

describe('CollectionTree', () => {
  test('filters nodes by name and triggers context menu actions and Alt+Arrow reorder', () => {
    const onAction = vi.fn();
    const onReorder = vi.fn();

    mounted = mount(CollectionTree, {
      target: document.body,
      props: {
        nodes: SAMPLE_TREE,
        onAction,
        onReorder,
      },
    });
    flushSync();

    expect(document.querySelector('[data-testid="method-badge-req-1"]')?.textContent?.trim()).toBe('POST');
    expect(document.querySelector('[data-testid="tree-node-col-2"]')).not.toBeNull();

    const filterInput = document.querySelector<HTMLInputElement>('[data-testid="collection-filter-input"]')!;
    filterInput.value = 'Login';
    filterInput.dispatchEvent(new Event('input', { bubbles: true }));
    flushSync();

    expect(document.querySelector('[data-testid="tree-node-req-1"]')).not.toBeNull();
    expect(document.querySelector('[data-testid="tree-node-req-2"]')).toBeNull();
    expect(document.querySelector('[data-testid="tree-node-col-2"]')).toBeNull();

    const reqRow = document.querySelector<HTMLElement>('[data-testid="tree-node-req-1"]')!;
    reqRow.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowUp', altKey: true, bubbles: true }));
    expect(onReorder).toHaveBeenCalledWith('req-1', 'up');

    const menuBtn = document.querySelector<HTMLButtonElement>('[data-testid="tree-menu-btn-req-1"]')!;
    menuBtn.click();
    flushSync();

    expect(document.querySelector('[data-testid="collection-context-menu"]')).not.toBeNull();
    document.querySelector<HTMLButtonElement>('[data-testid="ctx-move-to"]')!.click();
    flushSync();

    expect(onAction).toHaveBeenCalledWith('move-to', expect.objectContaining({ id: 'req-1' }));
  });
});

describe('DeleteImpactDialog', () => {
  test('renders exact folder and request counts and fires confirm', () => {
    const onConfirm = vi.fn();
    const onCancel = vi.fn();

    mounted = mount(DeleteImpactDialog, {
      target: document.body,
      props: {
        open: true,
        targetName: 'Users API',
        targetKind: 'collection',
        folderCount: 2,
        requestCount: 5,
        onConfirm,
        onCancel,
      },
    });
    flushSync();

    expect(document.querySelector('[data-testid="delete-impact-summary"]')?.textContent).toContain(
      '2 folders, 5 requests',
    );

    document.querySelector<HTMLButtonElement>('[data-testid="delete-confirm-btn"]')!.click();
    expect(onConfirm).toHaveBeenCalledTimes(1);
  });
});

describe('MoveToDialog', () => {
  test('disables self and descendant targets and supports clone toggle', () => {
    const onConfirm = vi.fn();

    mounted = mount(MoveToDialog, {
      target: document.body,
      props: {
        open: true,
        sourceId: 'col-1',
        sourceName: 'Users API',
        nodes: SAMPLE_TREE,
        onConfirm,
        onCancel: vi.fn(),
      },
    });
    flushSync();

    const selfBtn = document.querySelector<HTMLButtonElement>('[data-testid="move-target-col-1"]')!;
    const childBtn = document.querySelector<HTMLButtonElement>('[data-testid="move-target-fld-1"]')!;
    const validBtn = document.querySelector<HTMLButtonElement>('[data-testid="move-target-col-2"]')!;

    expect(selfBtn.disabled).toBe(true);
    expect(childBtn.disabled).toBe(true);
    expect(validBtn.disabled).toBe(false);

    validBtn.click();
    const cloneBox = document.querySelector<HTMLInputElement>('[data-testid="move-clone-checkbox"]')!;
    cloneBox.click();
    flushSync();

    document.querySelector<HTMLButtonElement>('[data-testid="move-confirm-btn"]')!.click();
    expect(onConfirm).toHaveBeenCalledWith('col-2', true);
  });
});

describe('InheritanceBadge', () => {
  test('shows inherited pill and fires revert when overridden', () => {
    const onRevert = vi.fn();

    mounted = mount(InheritanceBadge, {
      target: document.body,
      props: {
        sourceName: 'Users API',
        overridden: true,
        onRevert,
      },
    });
    flushSync();

    const revertBtn = document.querySelector<HTMLButtonElement>('[data-testid="revert-inherited-btn"]')!;
    expect(revertBtn).not.toBeNull();
    revertBtn.click();
    expect(onRevert).toHaveBeenCalledTimes(1);
  });
});

describe('DirtyState, CloseGuardDialog, and DraftRecoveryBanner', () => {
  test('tracks dirty IDs and handles Save/Discard/Recover callbacks', () => {
    const dirty = createDirtyState();
    dirty.markDirty('req-1');
    expect(dirty.isDirty('req-1')).toBe(true);
    expect(dirty.count).toBe(1);
    dirty.markClean('req-1');
    expect(dirty.hasDirty).toBe(false);

    const onSave = vi.fn();
    mounted = mount(CloseGuardDialog, {
      target: document.body,
      props: {
        open: true,
        itemName: 'Login',
        onSave,
        onDiscard: vi.fn(),
        onCancel: vi.fn(),
      },
    });
    flushSync();
    document.querySelector<HTMLButtonElement>('[data-testid="close-guard-save"]')!.click();
    expect(onSave).toHaveBeenCalledTimes(1);

    unmount(mounted);
    mounted = null;
    document.body.innerHTML = '';

    const onRecover = vi.fn();
    mounted = mount(DraftRecoveryBanner, {
      target: document.body,
      props: {
        drafts: [{ requestId: 'req-1', requestName: 'Login', savedAt: '2026-12-29 10:00' }],
        onRecover,
        onDiscard: vi.fn(),
      },
    });
    flushSync();
    document.querySelector<HTMLButtonElement>('[data-testid="draft-recover-req-1"]')!.click();
    expect(onRecover).toHaveBeenCalledWith('req-1');
  });
});

describe('MarkdownDescription', () => {
  test('neutralizes script tags and javascript: links while rendering safe https links', () => {
    const md = [
      '# Endpoint Docs',
      '',
      'Safe [Docs](https://example.com/docs) and evil [Click](javascript:alert(1)).',
      '',
      '<script>window.__xss = true</script>',
    ].join('\n');

    mounted = mount(MarkdownDescription, {
      target: document.body,
      props: { content: md },
    });
    flushSync();

    expect(document.querySelector('script')).toBeNull();
    const links = Array.from(document.querySelectorAll('a'));
    expect(links.length).toBe(1);
    expect(links[0]!.getAttribute('href')).toBe('https://example.com/docs');
    expect(document.body.textContent).toContain('<script>window.__xss = true</script>');
    expect(document.body.textContent).toContain('Click');
  });
});

const SAMPLE_HISTORY: HistoryEntry[] = [
  {
    id: 'h-1',
    method: 'POST',
    url: 'https://api.example.com/login',
    status: 200,
    durationMs: 42,
    responseBytes: 512,
    timestamp: '10:01:00',
    pinned: true,
    requestHeaders: [
      { name: 'Authorization', value: 'Bearer secret-jwt-token' },
      { name: 'Content-Type', value: 'application/json' },
    ],
    responseHeaders: [{ name: 'Set-Cookie', value: 'sid=super-secret-cookie' }],
    responseBodyStored: false,
  },
  {
    id: 'h-2',
    method: 'GET',
    url: 'https://api.example.com/orders',
    status: 500,
    durationMs: 120,
    responseBytes: 256,
    timestamp: '10:02:00',
    pinned: false,
    requestHeaders: [],
    responseHeaders: [],
    responseBodyStored: true,
    responseBody: '{"error":"boom"}',
  },
];

describe('HistoryPanel, HistoryEntryDetail, and HistorySettings', () => {
  test('filters by pinned-only and triggers pin callback', () => {
    const onTogglePin = vi.fn();

    mounted = mount(HistoryPanel, {
      target: document.body,
      props: {
        entries: SAMPLE_HISTORY,
        onTogglePin,
      },
    });
    flushSync();

    expect(document.querySelectorAll('[data-testid^="history-entry-"]').length).toBe(2);

    document.querySelector<HTMLButtonElement>('[data-testid="history-pinned-toggle"]')!.click();
    flushSync();

    expect(document.querySelectorAll('[data-testid^="history-entry-"]').length).toBe(1);
    expect(document.querySelector('[data-testid="history-entry-h-1"]')).not.toBeNull();

    document.querySelector<HTMLButtonElement>('[data-testid="history-pin-h-1"]')!.click();
    expect(onTogglePin).toHaveBeenCalledWith('h-1');
  });

  test('masks secrets in HistoryEntryDetail and toggles HistorySettings', () => {
    mounted = mount(HistoryEntryDetail, {
      target: document.body,
      props: { entry: SAMPLE_HISTORY[0]! },
    });
    flushSync();

    expect(document.body.textContent).not.toContain('secret-jwt-token');
    expect(document.body.textContent).not.toContain('super-secret-cookie');
    expect(document.querySelector('[data-testid="history-body-omitted"]')).not.toBeNull();

    unmount(mounted);
    mounted = null;
    document.body.innerHTML = '';

    const onToggle = vi.fn();
    mounted = mount(HistorySettings, {
      target: document.body,
      props: {
        doNotStoreResponseBodies: false,
        onToggle,
      },
    });
    flushSync();

    expect(document.querySelector('[data-testid="history-retention-summary"]')?.textContent).toContain(
      '1,000 entries / 30 days / 500 MB',
    );
    document.querySelector<HTMLInputElement>('[data-testid="history-no-body-toggle"]')!.click();
    expect(onToggle).toHaveBeenCalledWith(true);
  });
});
