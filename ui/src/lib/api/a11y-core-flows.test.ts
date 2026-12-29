import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, test, vi, type Mock } from 'vitest';

import CommandPalette, { type CommandPaletteItem } from '../components/CommandPalette.svelte';
import ErrorPresenter from '../components/ErrorPresenter.svelte';
import StatusBadge from '../components/StatusBadge.svelte';
import { ShortcutRegistry } from '../shortcuts/registry';
import ShortcutsSettings from '../shortcuts/ShortcutsSettings.svelte';
import AuthTab from './builder/AuthTab.svelte';
import BodyPanel from './builder/BodyPanel.svelte';
import MethodSelect from './builder/MethodSelect.svelte';
import SendControls from './builder/SendControls.svelte';
import UrlInput from './builder/UrlInput.svelte';
import { createDefaultAuthConfig, createDefaultBodyState, type VariableSuggestion } from './builder/types';
import CollectionTree from './collections/CollectionTree.svelte';
import ExternalConflictDialog from './collections/ExternalConflictDialog.svelte';
import type { CollectionNode } from './collections/types';
import DataLifecycleSettings from './data-lifecycle/DataLifecycleSettings.svelte';
import ApiEnvironmentManager from './environments/ApiEnvironmentManager.svelte';
import ProtectedConfirmDialog from './environments/ProtectedConfirmDialog.svelte';
import type { ApiEnvironment } from './environments/types';
import HtmlPreview from './HtmlPreview.svelte';
import RawRequestPanel from './RawRequestPanel.svelte';
import ResponseViewer from './ResponseViewer.svelte';
import TabBar from './tabs/TabBar.svelte';

let mounted: Record<string, unknown> | null = null;
let fetchSpy: Mock;

function cleanup(): void {
  if (mounted) {
    unmount(mounted);
    mounted = null;
  }
  document.body.innerHTML = '';
}

function getAccessibleName(el: HTMLElement): string {
  const ariaLabel = el.getAttribute('aria-label')?.trim();
  if (ariaLabel) return ariaLabel;

  const labelledBy = el.getAttribute('aria-labelledby')?.trim();
  if (labelledBy) {
    const text = labelledBy
      .split(/\s+/)
      .map((id) => document.getElementById(id)?.textContent?.trim() ?? '')
      .join(' ')
      .trim();
    if (text) return text;
  }

  if (el.id) {
    const explicitLabel = document.querySelector(`label[for="${el.id}"]`)?.textContent?.trim();
    if (explicitLabel) return explicitLabel;
  }

  const wrappingLabel = el.closest('label')?.textContent?.trim();
  if (wrappingLabel) return wrappingLabel;

  if (el.tagName === 'BUTTON') {
    const text = el.textContent?.trim();
    if (text) return text;
  }

  const title = el.getAttribute('title')?.trim();
  if (title) return title;

  return '';
}

function assertAllControlsHaveAccessibleNames(root: ParentNode, context: string): void {
  const controls = root.querySelectorAll<HTMLElement>(
    'button, input:not([type="hidden"]), select, textarea',
  );
  expect(controls.length, `${context}: expected at least one interactive control`).toBeGreaterThan(0);
  for (const control of controls) {
    const name = getAccessibleName(control);
    expect(
      name.length,
      `${context}: control <${control.tagName.toLowerCase()} data-testid="${control.getAttribute('data-testid') ?? ''}"> lacks an accessible name`,
    ).toBeGreaterThan(0);
  }
}

beforeEach(() => {
  fetchSpy = vi.fn(() => Promise.reject(new Error('Offline audit: external fetch is forbidden')));
  vi.stubGlobal('fetch', fetchSpy);
});

afterEach(() => {
  cleanup();
  expect(fetchSpy).toHaveBeenCalledTimes(0);
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

const SAMPLE_VARS: VariableSuggestion[] = [
  { name: 'baseUrl', value: 'https://api.example.com', origin: 'Env: Dev', isSecret: false },
  { name: 'apiToken', value: 'secret-token-value', origin: 'Env: Dev', isSecret: true },
];

const SAMPLE_TREE: CollectionNode[] = [
  {
    id: 'col-1',
    name: 'Payments API',
    kind: 'collection',
    children: [
      { id: 'req-1', name: 'Create Charge', kind: 'request', method: 'POST' },
      { id: 'req-2', name: 'List Charges', kind: 'request', method: 'GET' },
    ],
  },
];

const SAMPLE_ENVS: ApiEnvironment[] = [
  {
    id: 'env-prod',
    name: 'Production',
    protected: true,
    variables: [
      {
        id: 'v-1',
        key: 'BASE_URL',
        initialValue: 'https://api.prod.example.com',
        currentValue: 'https://api.prod.example.com',
        secret: false,
        enabled: true,
      },
      {
        id: 'v-2',
        key: 'API_KEY',
        initialValue: 'prod-secret-init',
        currentValue: 'prod-secret-cur',
        secret: true,
        enabled: true,
      },
    ],
  },
];

describe('WCAG 2.2 AA & Offline Audit — Request Builder Flow', () => {
  test('MethodSelect, UrlInput, BodyPanel, AuthTab, and SendControls meet structural a11y criteria offline', () => {
    mounted = mount(MethodSelect, {
      target: document.body,
      props: { value: 'POST', onChange: vi.fn(), onValidityChange: vi.fn() },
    });
    flushSync();
    assertAllControlsHaveAccessibleNames(document.body, 'MethodSelect');

    cleanup();
    mounted = mount(UrlInput, {
      target: document.body,
      props: { value: '{{baseUrl}}/charges', variables: SAMPLE_VARS, onChange: vi.fn() },
    });
    flushSync();
    assertAllControlsHaveAccessibleNames(document.body, 'UrlInput');

    cleanup();
    mounted = mount(BodyPanel, {
      target: document.body,
      props: { body: createDefaultBodyState(), onChange: vi.fn() },
    });
    flushSync();
    assertAllControlsHaveAccessibleNames(document.body, 'BodyPanel');

    cleanup();
    mounted = mount(AuthTab, {
      target: document.body,
      props: {
        auth: {
          ...createDefaultAuthConfig(),
          type: 'bearer',
          bearer: { token: 'tok_secret_999', prefix: 'Bearer' },
        },
        inheritedFrom: 'Payments API',
        onChange: vi.fn(),
      },
    });
    flushSync();
    assertAllControlsHaveAccessibleNames(document.body, 'AuthTab');
    const authToggle = document.querySelector<HTMLButtonElement>('[data-testid="auth-bearer-token-toggle"]')!;
    expect(authToggle.getAttribute('aria-pressed')).toBe('false');
    authToggle.click();
    flushSync();
    expect(authToggle.getAttribute('aria-pressed')).toBe('true');

    cleanup();
    mounted = mount(SendControls, {
      target: document.body,
      props: {
        inFlight: false,
        unresolvedVariables: ['tenantId'],
        onSend: vi.fn(),
        onCancel: vi.fn(),
      },
    });
    flushSync();
    assertAllControlsHaveAccessibleNames(document.body, 'SendControls');

    document.querySelector<HTMLButtonElement>('[data-testid="send-btn"]')!.click();
    flushSync();
    const unresolvedDialog = document.querySelector<HTMLElement>('[data-testid="unresolved-dialog"]')!;
    expect(unresolvedDialog.getAttribute('role')).toBe('dialog');
    expect(unresolvedDialog.getAttribute('aria-modal')).toBe('true');
    assertAllControlsHaveAccessibleNames(unresolvedDialog, 'SendControls unresolved dialog');
  });
});

describe('WCAG 2.2 AA & Offline Audit — Response Viewer Flow', () => {
  test('ResponseViewer, RawRequestPanel, HtmlPreview, and StatusBadge satisfy ARIA, masking, sandbox, and color+text rules', () => {
    mounted = mount(ResponseViewer, {
      target: document.body,
      props: {
        status: 200,
        reason: 'OK',
        httpVersion: 'HTTP/2',
        elapsedMs: 38,
        headerWireBytes: 96,
        wireBodyBytes: 42,
        decodedBodyBytes: 64,
        headers: [['content-type', 'application/json']],
        body: JSON.stringify({ ok: true }),
      },
    });
    flushSync();
    assertAllControlsHaveAccessibleNames(document.body, 'ResponseViewer');
    expect(document.querySelector('[role="tablist"]')).not.toBeNull();
    expect(document.querySelectorAll('[role="tab"]').length).toBeGreaterThanOrEqual(2);
    expect(document.querySelector('[data-testid="response-status"]')?.textContent?.trim()).toBe('200 OK');

    cleanup();
    mounted = mount(StatusBadge, {
      target: document.body,
      props: { status: 201 },
    });
    flushSync();
    const badge = document.querySelector('.status-badge')!;
    expect(badge.querySelector('svg[aria-hidden="true"]')).not.toBeNull();
    expect(badge.querySelector('.status-text')?.textContent?.trim()).toBe('201 OK');

    cleanup();
    mounted = mount(RawRequestPanel, {
      target: document.body,
      props: {
        request: {
          isExactWire: false,
          limitationLabel: 'HTTP/2 pseudo-headers reconstructed from logical request.',
          headerText: 'GET /secret HTTP/2\nAuthorization: Bearer top-secret-jwt',
          bodyPreview: '',
          bodyTruncated: false,
        },
      },
    });
    flushSync();
    assertAllControlsHaveAccessibleNames(document.body, 'RawRequestPanel');
    expect(document.querySelector('[data-testid="ad2a-limitation-banner"]')).not.toBeNull();
    expect(document.body.textContent).not.toContain('top-secret-jwt');
    const revealBtn = document.querySelector<HTMLButtonElement>('button.reveal-btn')!;
    expect(revealBtn.getAttribute('aria-pressed')).toBe('false');
    revealBtn.click();
    flushSync();
    expect(revealBtn.getAttribute('aria-pressed')).toBe('true');
    expect(document.body.textContent).toContain('top-secret-jwt');

    cleanup();
    mounted = mount(HtmlPreview, {
      target: document.body,
      props: { html: '<main><h1>Offline Preview</h1><script>fetch("https://evil.test")</script></main>' },
    });
    flushSync();
    const iframe = document.querySelector('iframe')!;
    expect(iframe.getAttribute('sandbox')).toBe('');
    expect(iframe.getAttribute('title')).toBeTruthy();
  });
});

describe('WCAG 2.2 AA & Offline Audit — Collections & External Conflict Flow', () => {
  test('CollectionTree supports keyboard reorder and ExternalConflictDialog offers Keep mine, Take from disk, Compare, and Escape', () => {
    const onReorder = vi.fn();
    mounted = mount(CollectionTree, {
      target: document.body,
      props: { nodes: SAMPLE_TREE, onAction: vi.fn(), onReorder },
    });
    flushSync();
    assertAllControlsHaveAccessibleNames(document.body, 'CollectionTree');
    expect(document.querySelector('[data-testid="method-badge-req-1"]')?.textContent?.trim()).toBe('POST');

    const reqRow = document.querySelector<HTMLElement>('[data-testid="tree-node-req-1"]')!;
    reqRow.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowDown', altKey: true, bubbles: true }));
    expect(onReorder).toHaveBeenCalledWith('req-1', 'down');

    cleanup();
    const onKeepMine = vi.fn();
    const onTakeFromDisk = vi.fn();
    const onCancel = vi.fn();
    mounted = mount(ExternalConflictDialog, {
      target: document.body,
      props: {
        open: true,
        filePath: 'collections/payments/create-charge.yml',
        localContent: 'name: Create Charge\nmethod: POST\nurl: https://local.test',
        diskContent: 'name: Create Charge\nmethod: POST\nurl: https://disk.test',
        onKeepMine,
        onTakeFromDisk,
        onCancel,
      },
    });
    flushSync();

    const dialog = document.querySelector<HTMLElement>('[data-testid="external-conflict-dialog"]')!;
    expect(dialog.getAttribute('role')).toBe('dialog');
    expect(dialog.getAttribute('aria-modal')).toBe('true');
    expect(dialog.getAttribute('aria-labelledby')).toBe('external-conflict-title');
    assertAllControlsHaveAccessibleNames(dialog, 'ExternalConflictDialog');

    const compareBtn = document.querySelector<HTMLButtonElement>('[data-testid="external-conflict-compare-btn"]')!;
    expect(compareBtn.getAttribute('aria-pressed')).toBe('false');
    expect(document.querySelector('[data-testid="external-conflict-compare"]')).toBeNull();

    compareBtn.click();
    flushSync();
    expect(compareBtn.getAttribute('aria-pressed')).toBe('true');
    expect(document.querySelector('[data-testid="external-conflict-local"]')?.textContent).toContain(
      'https://local.test',
    );
    expect(document.querySelector('[data-testid="external-conflict-disk"]')?.textContent).toContain(
      'https://disk.test',
    );

    document.querySelector<HTMLButtonElement>('[data-testid="external-conflict-keep-btn"]')!.click();
    expect(onKeepMine).toHaveBeenCalledTimes(1);

    document.querySelector<HTMLButtonElement>('[data-testid="external-conflict-disk-btn"]')!.click();
    expect(onTakeFromDisk).toHaveBeenCalledTimes(1);

    dialog.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
    expect(onCancel).toHaveBeenCalledTimes(1);
  });
});

describe('WCAG 2.2 AA & Offline Audit — Environments & Protected Guard Flow', () => {
  test('ApiEnvironmentManager and ProtectedConfirmDialog satisfy ARIA, masking, and Escape keyboard handling', () => {
    mounted = mount(ApiEnvironmentManager, {
      target: document.body,
      props: {
        environments: SAMPLE_ENVS,
        activeEnvironmentId: 'env-prod',
        onSelectEnvironment: vi.fn(),
        onChangeVariables: vi.fn(),
      },
    });
    flushSync();
    assertAllControlsHaveAccessibleNames(document.body, 'ApiEnvironmentManager');
    const secretInput = document.querySelector<HTMLInputElement>('[data-testid="env-initial-v-2"]')!;
    expect(secretInput.type).toBe('password');

    cleanup();
    const onConfirm = vi.fn();
    const onCancel = vi.fn();
    mounted = mount(ProtectedConfirmDialog, {
      target: document.body,
      props: {
        open: true,
        environmentName: 'Production',
        method: 'DELETE',
        url: 'https://api.prod.example.com/charges/1',
        onConfirm,
        onCancel,
      },
    });
    flushSync();

    const dialog = document.querySelector<HTMLElement>('[data-testid="protected-confirm-dialog"]')!;
    expect(dialog.getAttribute('role')).toBe('dialog');
    expect(dialog.getAttribute('aria-modal')).toBe('true');
    expect(dialog.getAttribute('aria-labelledby')).toBe('protected-confirm-title');
    assertAllControlsHaveAccessibleNames(dialog, 'ProtectedConfirmDialog');

    dialog.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
    expect(onCancel).toHaveBeenCalledTimes(1);
  });
});

describe('WCAG 2.2 AA & Offline Audit — Workbench UX Flow', () => {
  test('TabBar, CommandPalette, ShortcutsSettings, DataLifecycleSettings, and ErrorPresenter pass a11y & keyboard checks offline', () => {
    mounted = mount(TabBar, {
      target: document.body,
      props: {
        tabs: [
          { id: 't-1', title: 'List Charges', method: 'GET', preview: false, pinned: true, dirty: false },
          { id: 't-2', title: 'Create Charge', method: 'POST', preview: true, pinned: false, dirty: true },
        ],
        activeId: 't-1',
        onSelect: vi.fn(),
        onClose: vi.fn(),
        onMove: vi.fn(),
      },
    });
    flushSync();
    expect(document.querySelector('[role="tablist"]')).not.toBeNull();
    expect(document.querySelectorAll('[role="tab"]').length).toBe(2);
    assertAllControlsHaveAccessibleNames(document.body, 'TabBar');

    cleanup();
    const paletteItems: CommandPaletteItem[] = [
      { id: 'ar-1', label: 'Create Charge', category: 'api-request', subtitle: 'POST /charges' },
      { id: 'ae-1', label: 'Production', category: 'api-environment' },
    ];
    const onPaletteSelect = vi.fn();
    const onPaletteClose = vi.fn();
    mounted = mount(CommandPalette, {
      target: document.body,
      props: {
        open: true,
        items: paletteItems,
        onSelect: onPaletteSelect,
        onClose: onPaletteClose,
      },
    });
    flushSync();
    const palette = document.querySelector<HTMLElement>('[data-testid="command-palette"]')!;
    expect(palette.getAttribute('role')).toBe('dialog');
    expect(palette.getAttribute('aria-modal')).toBe('true');
    assertAllControlsHaveAccessibleNames(palette, 'CommandPalette');

    palette.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowDown', bubbles: true }));
    flushSync();
    palette.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
    flushSync();
    expect(onPaletteSelect).toHaveBeenCalledWith(paletteItems[1]);
    palette.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
    expect(onPaletteClose).toHaveBeenCalled();

    cleanup();
    mounted = mount(ShortcutsSettings, {
      target: document.body,
      props: { registry: new ShortcutRegistry(), onChange: vi.fn() },
    });
    flushSync();
    assertAllControlsHaveAccessibleNames(document.body, 'ShortcutsSettings');

    cleanup();
    mounted = mount(DataLifecycleSettings, {
      target: document.body,
      props: {
        dataDir: 'C:\\Users\\demo\\nodra-data',
        spoolSizeBytes: 1024,
        logs: [],
        onRelocate: vi.fn(),
        onCleanSpool: vi.fn(),
        onRefreshLogs: vi.fn(),
        onClearLogs: vi.fn(),
        onDeleteAllData: vi.fn(),
      },
    });
    flushSync();
    assertAllControlsHaveAccessibleNames(document.body, 'DataLifecycleSettings');

    document.querySelector<HTMLButtonElement>('[data-testid="open-delete-all-btn"]')!.click();
    flushSync();
    const deleteDialog = document.querySelector<HTMLElement>('[data-testid="delete-all-dialog"]')!;
    expect(deleteDialog.getAttribute('role')).toBe('dialog');
    expect(deleteDialog.getAttribute('aria-modal')).toBe('true');
    assertAllControlsHaveAccessibleNames(deleteDialog, 'DataLifecycleSettings delete dialog');

    cleanup();
    mounted = mount(ErrorPresenter, {
      target: document.body,
      props: {
        code: 'E-HTTP-001',
        title: 'Upstream connection failed',
        cause: 'TLS handshake timed out',
        remediation: ['Verify endpoint URL', 'Check proxy settings'],
        details: 'Authorization: Bearer secret-jwt-token',
      },
    });
    flushSync();
    assertAllControlsHaveAccessibleNames(document.body, 'ErrorPresenter');
  });
});
