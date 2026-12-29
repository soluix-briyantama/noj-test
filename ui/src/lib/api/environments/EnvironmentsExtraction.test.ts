import { flushSync, mount, unmount } from 'svelte';
import { afterEach, describe, expect, test, vi } from 'vitest';

import ApiEnvironmentManager from './ApiEnvironmentManager.svelte';
import ExtractionRulesEditor from './ExtractionRulesEditor.svelte';
import ProtectedBanner from './ProtectedBanner.svelte';
import ProtectedConfirmDialog from './ProtectedConfirmDialog.svelte';
import QuickLookPopover from './QuickLookPopover.svelte';
import type { ApiEnvironment, ExtractionRule, ResolvedVariable } from './types';

let mounted: Record<string, unknown> | null = null;

afterEach(() => {
  if (mounted) {
    unmount(mounted);
    mounted = null;
  }
  document.body.innerHTML = '';
});

const SAMPLE_ENVS: ApiEnvironment[] = [
  {
    id: 'env-dev',
    name: 'Development',
    protected: false,
    variables: [
      {
        id: 'v-1',
        key: 'BASE_URL',
        initialValue: 'https://dev.example.com',
        currentValue: 'http://localhost:8080',
        secret: false,
        enabled: true,
      },
      {
        id: 'v-2',
        key: 'API_SECRET',
        initialValue: 'yaml-secret-val',
        currentValue: 'sqlite-secret-val',
        secret: true,
        enabled: true,
      },
    ],
  },
  {
    id: 'env-prod',
    name: 'Production',
    protected: true,
    variables: [],
  },
];

describe('ApiEnvironmentManager', () => {
  test('separates Initial vs Current values and masks secrets by default', () => {
    const onSelectEnvironment = vi.fn();
    const onChangeVariables = vi.fn();

    mounted = mount(ApiEnvironmentManager, {
      target: document.body,
      props: {
        environments: SAMPLE_ENVS,
        activeEnvironmentId: 'env-dev',
        onSelectEnvironment,
        onChangeVariables,
      },
    });
    flushSync();

    const initialPublic = document.querySelector<HTMLInputElement>('[data-testid="env-initial-v-1"]')!;
    const currentPublic = document.querySelector<HTMLInputElement>('[data-testid="env-current-v-1"]')!;
    expect(initialPublic.value).toBe('https://dev.example.com');
    expect(currentPublic.value).toBe('http://localhost:8080');

    const initialSecret = document.querySelector<HTMLInputElement>('[data-testid="env-initial-v-2"]')!;
    const currentSecret = document.querySelector<HTMLInputElement>('[data-testid="env-current-v-2"]')!;
    expect(initialSecret.type).toBe('password');
    expect(currentSecret.type).toBe('password');
    expect(initialSecret.value).not.toContain('yaml-secret-val');
    expect(currentSecret.value).not.toContain('sqlite-secret-val');

    document.querySelector<HTMLButtonElement>('[data-testid="env-reveal-v-2"]')!.click();
    flushSync();
    expect(initialSecret.type).toBe('text');
    expect(initialSecret.value).toBe('yaml-secret-val');
    expect(currentSecret.value).toBe('sqlite-secret-val');
  });
});

describe('QuickLookPopover', () => {
  test('renders all AD5 scope provenance badges and masks secret values', () => {
    const vars: ResolvedVariable[] = [
      { key: 'a', value: '1', scope: 'Local', secret: false },
      { key: 'b', value: '2', scope: 'Env', secret: false },
      { key: 'c', value: '3', scope: 'Folder', secret: false },
      { key: 'd', value: '4', scope: 'Collection', secret: false },
      { key: 'e', value: 'top-secret', scope: 'Global', secret: true },
    ];

    mounted = mount(QuickLookPopover, {
      target: document.body,
      props: {
        open: true,
        variables: vars,
      },
    });
    flushSync();

    expect(document.querySelector('[data-testid="quicklook-scope-a"]')?.textContent?.trim()).toBe('Local');
    expect(document.querySelector('[data-testid="quicklook-scope-b"]')?.textContent?.trim()).toBe('Env');
    expect(document.querySelector('[data-testid="quicklook-scope-c"]')?.textContent?.trim()).toBe('Folder');
    expect(document.querySelector('[data-testid="quicklook-scope-d"]')?.textContent?.trim()).toBe('Collection');
    expect(document.querySelector('[data-testid="quicklook-scope-e"]')?.textContent?.trim()).toBe('Global');
    expect(document.querySelector('[data-testid="quicklook-value-e"]')?.textContent).not.toContain('top-secret');
  });
});

describe('ProtectedBanner and ProtectedConfirmDialog', () => {
  test('blocks mutating methods until confirmed and does not block GET', () => {
    mounted = mount(ProtectedBanner, {
      target: document.body,
      props: { environmentName: 'Production', isProtected: true },
    });
    flushSync();
    expect(document.querySelector('[data-testid="protected-banner"]')?.textContent).toContain('Production');

    unmount(mounted);
    mounted = null;
    document.body.innerHTML = '';

    mounted = mount(ProtectedConfirmDialog, {
      target: document.body,
      props: {
        open: true,
        environmentName: 'Production',
        method: 'GET',
        url: 'https://prod.example.com/users',
        onConfirm: vi.fn(),
        onCancel: vi.fn(),
      },
    });
    flushSync();
    expect(document.querySelector('[data-testid="protected-confirm-dialog"]')).toBeNull();

    unmount(mounted);
    mounted = null;
    document.body.innerHTML = '';

    const onConfirm = vi.fn();
    mounted = mount(ProtectedConfirmDialog, {
      target: document.body,
      props: {
        open: true,
        environmentName: 'Production',
        method: 'DELETE',
        url: 'https://prod.example.com/users/42',
        onConfirm,
        onCancel: vi.fn(),
      },
    });
    flushSync();

    expect(document.querySelector('[data-testid="protected-confirm-dialog"]')).not.toBeNull();
    document.querySelector<HTMLButtonElement>('[data-testid="protected-confirm-btn"]')!.click();
    expect(onConfirm).toHaveBeenCalledTimes(1);
  });
});

describe('ExtractionRulesEditor', () => {
  test('adds, edits, and deletes extraction rules', () => {
    let currentRules: ExtractionRule[] = [
      {
        id: 'r-1',
        name: 'Auth Token',
        source: 'JSONPath',
        expression: '$.token',
        targetScope: 'Env',
        targetVariable: 'TOKEN',
        enabled: true,
      },
    ];
    const onChange = vi.fn((next: ExtractionRule[]) => {
      currentRules = next;
    });

    mounted = mount(ExtractionRulesEditor, {
      target: document.body,
      props: {
        rules: currentRules,
        onChange,
      },
    });
    flushSync();

    const exprInput = document.querySelector<HTMLInputElement>('[data-testid="extraction-expr-r-1"]')!;
    exprInput.value = '$.data.accessToken';
    exprInput.dispatchEvent(new Event('input', { bubbles: true }));
    expect(currentRules[0]?.expression).toBe('$.data.accessToken');

    document.querySelector<HTMLButtonElement>('[data-testid="extraction-add-btn"]')!.click();
    expect(currentRules.length).toBe(2);

    document.querySelector<HTMLButtonElement>('[data-testid="extraction-remove-r-1"]')!.click();
    expect(currentRules.length).toBe(0);
  });
});
