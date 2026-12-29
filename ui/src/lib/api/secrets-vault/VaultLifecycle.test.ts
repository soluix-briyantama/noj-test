import { flushSync, mount, unmount } from 'svelte';
import { afterEach, describe, expect, test, vi } from 'vitest';

import DataLifecycleSettings from '../data-lifecycle/DataLifecycleSettings.svelte';
import SecretFindingsPanel, {
  type SecretFinding,
} from '../secret-findings/SecretFindingsPanel.svelte';
import VaultDialogs from './VaultDialogs.svelte';

let mounted: Record<string, unknown> | null = null;

afterEach(() => {
  if (mounted) {
    unmount(mounted);
    mounted = null;
  }
  document.body.innerHTML = '';
});

function setInputValue(el: HTMLInputElement, value: string): void {
  el.value = value;
  el.dispatchEvent(new Event('input', { bubbles: true }));
  flushSync();
}

describe('VaultDialogs', () => {
  test('validates min 8-char passphrase, confirm match, mask toggle, and submits when valid', () => {
    const onSubmit = vi.fn();
    const onCancel = vi.fn();

    mounted = mount(VaultDialogs, {
      target: document.body,
      props: {
        open: true,
        mode: 'setup',
        onSubmit,
        onCancel,
      },
    });
    flushSync();

    const passInput = document.querySelector<HTMLInputElement>(
      '[data-testid="vault-passphrase-input"]',
    )!;
    const confirmInput = document.querySelector<HTMLInputElement>(
      '[data-testid="vault-confirm-input"]',
    )!;
    const toggleBtn = document.querySelector<HTMLButtonElement>('[data-testid="vault-toggle-mask"]')!;
    const form = document.querySelector<HTMLFormElement>('form')!;

    // Mask toggle switches input type between password and text
    expect(passInput.type).toBe('password');
    toggleBtn.click();
    flushSync();
    expect(passInput.type).toBe('text');

    // Too short (< 8 chars)
    setInputValue(passInput, 'short');
    setInputValue(confirmInput, 'short');
    form.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }));
    flushSync();

    expect(onSubmit).not.toHaveBeenCalled();
    expect(document.querySelector('[data-testid="vault-error"]')?.textContent).toContain(
      'at least 8 characters',
    );

    // Mismatched confirmation
    setInputValue(passInput, 'correct-horse-battery');
    setInputValue(confirmInput, 'different-passphrase');
    form.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }));
    flushSync();

    expect(onSubmit).not.toHaveBeenCalled();
    expect(document.querySelector('[data-testid="vault-error"]')?.textContent).toContain(
      'do not match',
    );

    // Valid matching passphrase
    setInputValue(confirmInput, 'correct-horse-battery');
    form.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }));
    flushSync();

    expect(onSubmit).toHaveBeenCalledWith('correct-horse-battery');
    expect(document.querySelector('[data-testid="vault-error"]')).toBeNull();
  });
});

describe('SecretFindingsPanel', () => {
  test('renders findings, allows editing secret name, and triggers one-click Mark as secret', () => {
    const finding: SecretFinding = {
      id: 'f-1',
      ruleId: 'aws-access-key',
      label: 'AWS Access Key',
      severity: 'high',
      maskedPreview: 'AKIA****XXXX',
      suggestedName: 'AWS_KEY',
    };
    const onMarkSecret = vi.fn();

    mounted = mount(SecretFindingsPanel, {
      target: document.body,
      props: {
        findings: [finding],
        onMarkSecret,
      },
    });
    flushSync();

    expect(document.querySelector('[data-testid="finding-preview-f-1"]')?.textContent?.trim()).toBe(
      'AKIA****XXXX',
    );
    const nameInput = document.querySelector<HTMLInputElement>('[data-testid="finding-name-f-1"]')!;
    expect(nameInput.value).toBe('AWS_KEY');

    setInputValue(nameInput, 'PROD_AWS_KEY');

    const markBtn = document.querySelector<HTMLButtonElement>('[data-testid="mark-secret-f-1"]')!;
    markBtn.click();
    expect(onMarkSecret).toHaveBeenCalledWith(finding, 'PROD_AWS_KEY');
  });
});

describe('DataLifecycleSettings', () => {
  test('enforces typed DELETE confirmation before enabling Delete all local data', () => {
    const onRelocate = vi.fn();
    const onCleanSpool = vi.fn();
    const onRefreshLogs = vi.fn();
    const onClearLogs = vi.fn();
    const onDeleteAllData = vi.fn();

    mounted = mount(DataLifecycleSettings, {
      target: document.body,
      props: {
        dataDir: 'C:\\Users\\demo\\nodra-data',
        spoolSizeBytes: 2048,
        logs: [
          {
            id: 'l-1',
            timestamp: '2026-12-29T10:00:00Z',
            level: 'warn',
            message: 'Redacted token [REDACTED]',
          },
        ],
        onRelocate,
        onCleanSpool,
        onRefreshLogs,
        onClearLogs,
        onDeleteAllData,
      },
    });
    flushSync();

    // Relocate & spool & log actions
    const dirInput = document.querySelector<HTMLInputElement>('[data-testid="relocate-dir-input"]')!;
    setInputValue(dirInput, 'D:\\nodra-data');
    document.querySelector<HTMLButtonElement>('[data-testid="relocate-dir-btn"]')!.click();
    expect(onRelocate).toHaveBeenCalledWith('D:\\nodra-data');

    document.querySelector<HTMLButtonElement>('[data-testid="clean-spool-btn"]')!.click();
    expect(onCleanSpool).toHaveBeenCalledTimes(1);

    document.querySelector<HTMLButtonElement>('[data-testid="logs-refresh-btn"]')!.click();
    expect(onRefreshLogs).toHaveBeenCalledTimes(1);

    document.querySelector<HTMLButtonElement>('[data-testid="logs-clear-btn"]')!.click();
    expect(onClearLogs).toHaveBeenCalledTimes(1);

    // Open Delete all local data dialog
    document.querySelector<HTMLButtonElement>('[data-testid="open-delete-all-btn"]')!.click();
    flushSync();

    const confirmBtn = document.querySelector<HTMLButtonElement>(
      '[data-testid="confirm-delete-all-btn"]',
    )!;
    const confirmInput = document.querySelector<HTMLInputElement>(
      '[data-testid="delete-confirm-input"]',
    )!;

    expect(confirmBtn.disabled).toBe(true);

    // Lowercase or partial text must keep button disabled
    setInputValue(confirmInput, 'delete');
    expect(confirmBtn.disabled).toBe(true);

    setInputValue(confirmInput, 'DELET');
    expect(confirmBtn.disabled).toBe(true);

    // Exact "DELETE" enables destructive button
    setInputValue(confirmInput, 'DELETE');
    expect(confirmBtn.disabled).toBe(false);

    confirmBtn.click();
    flushSync();

    expect(onDeleteAllData).toHaveBeenCalledTimes(1);
    expect(document.querySelector('[data-testid="delete-all-dialog"]')).toBeNull();
  });
});
