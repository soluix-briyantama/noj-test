import { flushSync, mount, unmount } from 'svelte';
import { afterEach, describe, expect, test, vi } from 'vitest';

import CommandPalette, { type CommandPaletteItem } from '../../components/CommandPalette.svelte';
import EmptyState from '../../components/EmptyState.svelte';
import { DEFAULT_SHORTCUTS, ShortcutRegistry } from '../../shortcuts/registry';
import ShortcutsSettings from '../../shortcuts/ShortcutsSettings.svelte';
import TabBar from './TabBar.svelte';
import { MAX_CLOSED_STACK, createTabStore } from './tabs.svelte';

let mounted: Record<string, unknown> | null = null;

afterEach(() => {
  if (mounted) {
    unmount(mounted);
    mounted = null;
  }
  document.body.innerHTML = '';
});

describe('TabStore & TabBar', () => {
  test('opens tabs, replaces unpinned preview tab, promotes on pin, and reorders', () => {
    const store = createTabStore();
    store.openTab({ id: 'req-1', title: 'List Users', method: 'GET' });
    store.openPreviewTab({ id: 'req-2', title: 'Preview A', method: 'POST' });
    expect(store.tabs.map((t) => t.id)).toEqual(['req-1', 'req-2']);
    expect(store.tabs[1]?.preview).toBe(true);

    // Opening another preview replaces existing unpinned preview
    store.openPreviewTab({ id: 'req-3', title: 'Preview B', method: 'DELETE' });
    expect(store.tabs.map((t) => t.id)).toEqual(['req-1', 'req-3']);
    expect(store.activeId).toBe('req-3');

    // Pinning promotes preview and moves it to the pinned group at the left
    store.togglePin('req-3');
    expect(store.tabs.map((t) => t.id)).toEqual(['req-3', 'req-1']);
    expect(store.tabs[0]?.pinned).toBe(true);
    expect(store.tabs[0]?.preview).toBe(false);

    // New preview does NOT replace pinned tab
    store.openPreviewTab({ id: 'req-4', title: 'Preview C', method: 'PUT' });
    expect(store.tabs.map((t) => t.id)).toEqual(['req-3', 'req-1', 'req-4']);

    // Reorder via moveTab
    store.moveTab(2, 1);
    expect(store.tabs.map((t) => t.id)).toEqual(['req-3', 'req-4', 'req-1']);

    // closeOthers keeps target + pinned tabs
    store.closeOthers('req-1');
    expect(store.tabs.map((t) => t.id)).toEqual(['req-3', 'req-1']);

    // Serialize & restore session
    const snapshot = store.serializeSession();
    const restored = createTabStore();
    expect(restored.restoreSession(snapshot)).toBe(true);
    expect(restored.tabs.map((t) => t.id)).toEqual(['req-3', 'req-1']);
    expect(restored.activeId).toBe('req-1');
  });

  test('caps closedStack at 20 entries and reopens LIFO with reopenLastClosed', () => {
    const store = createTabStore();
    for (let i = 1; i <= 25; i++) {
      store.openTab({ id: `t-${i}`, title: `Tab ${i}`, method: 'GET' });
    }
    for (let i = 1; i <= 25; i++) {
      store.closeTab(`t-${i}`);
    }

    expect(store.tabs).toHaveLength(0);
    expect(store.closedStack).toHaveLength(MAX_CLOSED_STACK);
    expect(store.closedStack[0]?.id).toBe('t-6');
    expect(store.closedStack[MAX_CLOSED_STACK - 1]?.id).toBe('t-25');

    const reopened = store.reopenLastClosed();
    expect(reopened?.id).toBe('t-25');
    expect(store.activeId).toBe('t-25');
    expect(store.closedStack).toHaveLength(19);
  });

  test('TabBar renders preview italic, dirty dot, pin icon, middle-click close, and move buttons', () => {
    const onSelect = vi.fn();
    const onClose = vi.fn();
    const onMove = vi.fn();

    mounted = mount(TabBar, {
      target: document.body,
      props: {
        tabs: [
          { id: 'a', title: 'Pinned', method: 'GET', preview: false, pinned: true, dirty: true },
          { id: 'b', title: 'Preview', method: 'POST', preview: true, pinned: false, dirty: false },
        ],
        activeId: 'a',
        onSelect,
        onClose,
        onMove,
      },
    });
    flushSync();

    expect(document.querySelector('[role="tablist"]')).not.toBeNull();
    expect(document.querySelector('[data-testid="pin-icon-a"]')).not.toBeNull();
    expect(document.querySelector('[data-testid="dirty-dot-a"]')).not.toBeNull();
    expect(document.querySelector('[data-testid="tab-title-b"]')?.classList.contains('preview')).toBe(
      true,
    );

    // Middle-click (auxclick button === 1) closes tab
    const tabB = document.querySelector<HTMLElement>('[data-testid="tab-b"]')!;
    tabB.dispatchEvent(new MouseEvent('auxclick', { button: 1, bubbles: true }));
    expect(onClose).toHaveBeenCalledWith('b');

    // Keyboard Move left button
    const moveLeftBtn = document.querySelector<HTMLButtonElement>('[data-testid="tab-move-left-b"]')!;
    moveLeftBtn.click();
    expect(onMove).toHaveBeenCalledWith(1, 0);
  });
});

describe('ShortcutRegistry & ShortcutsSettings', () => {
  test('provides defaults, matches KeyboardEvents, detects conflicts, and resets', () => {
    const reg = new ShortcutRegistry();
    expect(reg.getBinding('commandPalette')).toBe(DEFAULT_SHORTCUTS.commandPalette);
    expect(reg.getBinding('reopenTab')).toBe('Ctrl+Shift+T');
    expect(reg.detectConflicts()).toEqual({});

    const reopenEvt = new KeyboardEvent('keydown', { key: 't', ctrlKey: true, shiftKey: true });
    expect(reg.matchEvent(reopenEvt)).toBe('reopenTab');

    reg.setBinding('save', 'Ctrl+K');
    expect(reg.detectConflicts()).toEqual({
      'Ctrl+K': ['save', 'commandPalette'],
    });

    reg.resetAll();
    expect(reg.detectConflicts()).toEqual({});
    expect(reg.getBinding('save')).toBe('Ctrl+S');
  });

  test('ShortcutsSettings captures rebind, displays conflict badge, and resets to defaults', () => {
    const reg = new ShortcutRegistry();
    const onChange = vi.fn();

    mounted = mount(ShortcutsSettings, {
      target: document.body,
      props: { registry: reg, onChange },
    });
    flushSync();

    const saveBindBtn = document.querySelector<HTMLButtonElement>('[data-testid="shortcut-bind-save"]')!;
    saveBindBtn.click();
    flushSync();

    const captureInput = document.querySelector<HTMLInputElement>(
      '[data-testid="shortcut-capture-save"]',
    )!;
    captureInput.dispatchEvent(
      new KeyboardEvent('keydown', { key: 'k', ctrlKey: true, bubbles: true }),
    );
    flushSync();

    expect(document.querySelector('[data-testid="shortcuts-conflict-banner"]')).not.toBeNull();
    expect(document.querySelector('[data-testid="shortcut-conflict-save"]')).not.toBeNull();
    expect(onChange).toHaveBeenCalled();

    document.querySelector<HTMLButtonElement>('[data-testid="shortcuts-reset-btn"]')!.click();
    flushSync();

    expect(document.querySelector('[data-testid="shortcuts-conflict-banner"]')).toBeNull();
    expect(reg.getBinding('save')).toBe('Ctrl+S');
  });
});

describe('CommandPalette & EmptyState', () => {
  const ITEMS: CommandPaletteItem[] = [
    { id: 'wt-1', label: 'Checkout Flow', category: 'web-test', subtitle: 'tests/checkout.yml' },
    { id: 'ws-1', label: 'Smoke Suite', category: 'web-suite' },
    { id: 'ar-1', label: 'Create Order', category: 'api-request', subtitle: 'POST /orders' },
    { id: 'ae-1', label: 'Production Env', category: 'api-environment' },
  ];

  test('filters Web and API items and supports ArrowDown/Enter selection and empty state', () => {
    const onSelect = vi.fn();
    const onClose = vi.fn();

    mounted = mount(CommandPalette, {
      target: document.body,
      props: {
        open: true,
        items: ITEMS,
        onSelect,
        onClose,
      },
    });
    flushSync();

    const dialog = document.querySelector<HTMLElement>('[data-testid="command-palette"]')!;
    expect(dialog.getAttribute('role')).toBe('dialog');
    expect(dialog.getAttribute('aria-modal')).toBe('true');

    // Navigate down to second item and press Enter
    dialog.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowDown', bubbles: true }));
    flushSync();
    dialog.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
    flushSync();

    expect(onSelect).toHaveBeenCalledWith(ITEMS[1]);
    expect(onClose).toHaveBeenCalled();

    // Filter to API item
    const input = document.querySelector<HTMLInputElement>('[data-testid="command-palette-input"]')!;
    input.value = 'order';
    input.dispatchEvent(new Event('input', { bubbles: true }));
    flushSync();

    expect(document.querySelector('[data-testid="palette-item-ar-1"]')).not.toBeNull();
    expect(document.querySelector('[data-testid="palette-item-wt-1"]')).toBeNull();

    // Empty result state
    input.value = 'zzzz-nonexistent';
    input.dispatchEvent(new Event('input', { bubbles: true }));
    flushSync();

    expect(document.querySelector('[data-testid="command-palette-empty"]')).not.toBeNull();
  });

  test('EmptyState renders kind, text, and optional CTA button', () => {
    const onCta = vi.fn();
    mounted = mount(EmptyState, {
      target: document.body,
      props: {
        kind: 'collections',
        title: 'No collections yet',
        description: 'Create your first API collection to organize requests.',
        ctaLabel: 'New collection',
        onCta,
      },
    });
    flushSync();

    const root = document.querySelector<HTMLElement>('[data-testid="empty-state"]')!;
    expect(root.dataset.kind).toBe('collections');
    expect(document.querySelector('[data-testid="empty-state-title"]')?.textContent).toBe(
      'No collections yet',
    );

    const cta = document.querySelector<HTMLButtonElement>('[data-testid="empty-state-cta"]')!;
    cta.click();
    expect(onCta).toHaveBeenCalledTimes(1);
  });
});
