import { flushSync, mount, unmount } from 'svelte';
import { afterEach, describe, expect, test, vi } from 'vitest';

import MaskedValue from '../../components/MaskedValue.svelte';
import AuthTab from './AuthTab.svelte';
import BinaryBodyEditor from './BinaryBodyEditor.svelte';
import BodyPanel from './BodyPanel.svelte';
import DocsTab from './DocsTab.svelte';
import FormDataEditor from './FormDataEditor.svelte';
import HeadersTab from './HeadersTab.svelte';
import MethodSelect from './MethodSelect.svelte';
import PathParamsTable from './PathParamsTable.svelte';
import SendControls from './SendControls.svelte';
import UrlInput from './UrlInput.svelte';
import {
  IANA_HEADERS,
  createDefaultAuthConfig,
  createDefaultBodyState,
  type AuthConfig,
  type BodyState,
  type VariableSuggestion,
} from './types';

let mounted: Record<string, unknown> | null = null;

function cleanup(): void {
  if (mounted) {
    unmount(mounted);
    mounted = null;
  }
  document.body.innerHTML = '';
}

afterEach(cleanup);

const SAMPLE_VARS: VariableSuggestion[] = [
  { name: 'baseUrl', value: 'https://api.example.com', origin: 'Env: Dev', isSecret: false },
  { name: 'apiToken', value: 'super-secret-token', origin: 'Env: Dev', isSecret: true },
  { name: 'userBase', value: 'https://users.example.com', origin: 'Collection', isSecret: false },
];

describe('MaskedValue', () => {
  test('masks value by default, reveals on toggle, re-masks on blur, and invokes onCopy', () => {
    const onCopy = vi.fn();
    mounted = mount(MaskedValue, {
      target: document.body,
      props: { value: 's3cr3t-value', label: 'API Key', onCopy },
    });
    flushSync();

    const text = document.querySelector('[data-testid="masked-value-text"]')!;
    const toggle = document.querySelector<HTMLButtonElement>('[data-testid="masked-value-toggle"]')!;
    const copy = document.querySelector<HTMLButtonElement>('[data-testid="masked-value-copy"]')!;

    expect(text.textContent?.trim()).toBe('••••');
    expect(document.body.textContent).not.toContain('s3cr3t-value');
    expect(toggle.getAttribute('aria-pressed')).toBe('false');

    toggle.click();
    flushSync();
    expect(text.textContent?.trim()).toBe('s3cr3t-value');
    expect(toggle.getAttribute('aria-pressed')).toBe('true');

    copy.click();
    flushSync();
    expect(onCopy).toHaveBeenCalledWith('s3cr3t-value');

    toggle.dispatchEvent(new FocusEvent('blur', { relatedTarget: null }));
    flushSync();
    expect(text.textContent?.trim()).toBe('••••');
    expect(toggle.getAttribute('aria-pressed')).toBe('false');
  });
});

describe('MethodSelect', () => {
  test('accepts valid custom RFC 9110 uppercase method PURGE and rejects bad method', () => {
    const onChange = vi.fn();
    const onValidityChange = vi.fn();

    mounted = mount(MethodSelect, {
      target: document.body,
      props: { value: 'GET', onChange, onValidityChange },
    });
    flushSync();

    const dropdown = document.querySelector<HTMLSelectElement>('[data-testid="method-dropdown"]')!;
    dropdown.value = '__CUSTOM__';
    dropdown.dispatchEvent(new Event('change', { bubbles: true }));
    flushSync();

    const customInput = document.querySelector<HTMLInputElement>('[data-testid="custom-method-input"]')!;
    expect(customInput).not.toBeNull();

    customInput.value = 'bad method';
    customInput.dispatchEvent(new Event('input', { bubbles: true }));
    flushSync();

    expect(document.querySelector('[data-testid="method-error"]')?.getAttribute('role')).toBe('alert');
    expect(onChange).not.toHaveBeenCalledWith('bad method');
    expect(onValidityChange).toHaveBeenLastCalledWith(false);

    customInput.value = 'PURGE';
    customInput.dispatchEvent(new Event('input', { bubbles: true }));
    flushSync();

    expect(document.querySelector('[data-testid="method-error"]')).toBeNull();
    expect(onChange).toHaveBeenCalledWith('PURGE');
    expect(onValidityChange).toHaveBeenLastCalledWith(true);
  });
});

describe('UrlInput', () => {
  test('shows {{ autocomplete listbox, masks secret preview, and flags unresolved placeholders', () => {
    const onChange = vi.fn();
    mounted = mount(UrlInput, {
      target: document.body,
      props: {
        value: '{{base',
        variables: SAMPLE_VARS,
        onChange,
      },
    });
    flushSync();

    const input = document.querySelector<HTMLInputElement>('[data-testid="url-input"]')!;
    input.focus();
    input.setSelectionRange(6, 6);
    input.dispatchEvent(new Event('input', { bubbles: true }));
    flushSync();

    const listbox = document.querySelector('[data-testid="variable-autocomplete"]');
    expect(listbox?.getAttribute('role')).toBe('listbox');
    const options = Array.from(document.querySelectorAll('[role="option"]')).map(
      (el) => el.getAttribute('data-testid'),
    );
    expect(options).toEqual(['var-option-baseUrl', 'var-option-userBase']);

    const firstOption = document.querySelector<HTMLLIElement>('[data-testid="var-option-baseUrl"]')!;
    firstOption.dispatchEvent(new MouseEvent('mousedown', { bubbles: true }));
    flushSync();
    expect(onChange).toHaveBeenCalledWith('{{baseUrl}}');

    cleanup();
    mounted = mount(UrlInput, {
      target: document.body,
      props: {
        value: '{{baseUrl}}/items?token={{apiToken}}&env={{missingVar}}',
        variables: SAMPLE_VARS,
        onChange: vi.fn(),
      },
    });
    flushSync();

    const badge = document.querySelector('[data-testid="unresolved-badge"]');
    expect(badge?.textContent).toContain('missingVar');

    const input2 = document.querySelector<HTMLInputElement>('[data-testid="url-input"]')!;
    input2.dispatchEvent(new FocusEvent('focus'));
    flushSync();

    const tooltip = document.querySelector('[data-testid="variable-preview-tooltip"]');
    expect(tooltip?.textContent).toContain('https://api.example.com');
    expect(tooltip?.textContent).toContain('••••');
    expect(tooltip?.textContent).not.toContain('super-secret-token');
  });
});

describe('PathParamsTable', () => {
  test('extracts :id and :slug params and shows percent-encoded preview', () => {
    const onChange = vi.fn();
    mounted = mount(PathParamsTable, {
      target: document.body,
      props: {
        url: 'https://api.example.com:8443/users/:id/posts/:slug?draft=1',
        values: { id: '42', slug: 'hello world/2026' },
        onChange,
      },
    });
    flushSync();

    expect(document.querySelector('[data-testid="path-param-row-id"]')).not.toBeNull();
    expect(document.querySelector('[data-testid="path-param-row-slug"]')).not.toBeNull();
    expect(document.querySelector('[data-testid="path-param-encoded-slug"]')?.textContent?.trim()).toBe(
      'hello%20world%2F2026',
    );
    expect(document.querySelector('[data-testid="path-params-preview"]')?.textContent).toContain(
      '/users/42/posts/hello%20world%2F2026',
    );

    const idInput = document.querySelector<HTMLInputElement>('[data-testid="path-param-input-id"]')!;
    idInput.value = '99';
    idInput.dispatchEvent(new Event('input', { bubbles: true }));
    flushSync();
    expect(onChange).toHaveBeenCalledWith({ id: '99', slug: 'hello world/2026' });
  });
});

describe('HeadersTab', () => {
  test('provides at least 45 IANA header suggestions in datalist', () => {
    expect(IANA_HEADERS.length).toBeGreaterThanOrEqual(45);

    mounted = mount(HeadersTab, {
      target: document.body,
      props: {
        headers: [{ id: 'h-1', key: 'Content-Type', value: 'application/json', enabled: true }],
        onChange: vi.fn(),
      },
    });
    flushSync();

    const datalist = document.querySelector('[data-testid="headers-tab-key-suggestions"]');
    const options = datalist?.querySelectorAll('option') ?? [];
    expect(options.length).toBeGreaterThanOrEqual(45);
    expect(Array.from(options).some((opt) => opt.getAttribute('value') === 'Authorization')).toBe(true);
  });
});

describe('BodyPanel', () => {
  test('retains per-type content across switches and shows warning when leaving non-empty structured body', () => {
    let state: BodyState = {
      ...createDefaultBodyState(),
      activeType: 'json',
      content: {
        ...createDefaultBodyState().content,
        json: '{"hello":"world"}',
      },
    };
    const onChange = vi.fn((next: BodyState) => {
      state = next;
    });

    mounted = mount(BodyPanel, {
      target: document.body,
      props: { body: state, onChange },
    });
    flushSync();

    document.querySelector<HTMLButtonElement>('[data-testid="body-type-raw"]')!.click();
    flushSync();

    expect(document.querySelector('[data-testid="body-switch-warning"]')).not.toBeNull();
    expect(state.activeType).toBe('raw');
    expect(state.content.json).toBe('{"hello":"world"}');

    cleanup();
    mounted = mount(BodyPanel, {
      target: document.body,
      props: { body: state, onChange },
    });
    flushSync();

    const rawInput = document.querySelector<HTMLTextAreaElement>('[data-testid="body-raw-input"]')!;
    rawInput.value = 'plain payload';
    rawInput.dispatchEvent(new Event('input', { bubbles: true }));
    flushSync();
    expect(state.content.raw).toBe('plain payload');

    cleanup();
    state = { ...state, activeType: 'json' };
    mounted = mount(BodyPanel, {
      target: document.body,
      props: { body: state, onChange },
    });
    flushSync();

    const jsonInput = document.querySelector<HTMLTextAreaElement>('[data-testid="body-json-input"]')!;
    expect(jsonInput.value).toBe('{"hello":"world"}');
  });

  test('BinaryBodyEditor warns on non-portable absolute path and FormDataEditor supports file mode', () => {
    const onClear = vi.fn();
    mounted = mount(BinaryBodyEditor, {
      target: document.body,
      props: {
        value: { filePath: 'C:\\Users\\alice\\payload.bin' },
        onChooseFile: vi.fn(),
        onClear,
      },
    });
    flushSync();
    expect(document.querySelector('[data-testid="binary-path-warning"]')).not.toBeNull();
    document.querySelector<HTMLButtonElement>('[data-testid="binary-clear-btn"]')!.click();
    expect(onClear).toHaveBeenCalledOnce();

    cleanup();
    const onPickFile = vi.fn();
    mounted = mount(FormDataEditor, {
      target: document.body,
      props: {
        rows: [
          {
            id: 'r1',
            key: 'avatar',
            mode: 'file',
            value: '',
            filePath: 'fixtures/avatar.png',
            contentType: 'image/png',
            enabled: true,
          },
        ],
        onChange: vi.fn(),
        onPickFile,
      },
    });
    flushSync();
    document.querySelector<HTMLButtonElement>('[data-testid="form-data-pick-0"]')!.click();
    expect(onPickFile).toHaveBeenCalledWith('r1');
  });
});

describe('AuthTab', () => {
  test('shows inheritance indicator and masks secret fields with reveal toggle', () => {
    const auth: AuthConfig = createDefaultAuthConfig();
    mounted = mount(AuthTab, {
      target: document.body,
      props: {
        auth,
        inheritedFrom: 'Payments API',
        onChange: vi.fn(),
      },
    });
    flushSync();

    expect(document.querySelector('[data-testid="inheritance-badge"]')?.textContent).toContain(
      'Inherited from Payments API',
    );

    cleanup();
    const bearerAuth: AuthConfig = {
      ...createDefaultAuthConfig(),
      type: 'bearer',
      bearer: { token: 'tok_live_123', prefix: 'Token' },
    };
    mounted = mount(AuthTab, {
      target: document.body,
      props: {
        auth: bearerAuth,
        inheritedFrom: 'Payments API',
        onChange: vi.fn(),
      },
    });
    flushSync();

    const tokenInput = document.querySelector<HTMLInputElement>('[data-testid="auth-bearer-token"]')!;
    const toggleBtn = document.querySelector<HTMLButtonElement>(
      '[data-testid="auth-bearer-token-toggle"]',
    )!;
    expect(tokenInput.type).toBe('password');
    expect(toggleBtn.getAttribute('aria-pressed')).toBe('false');

    toggleBtn.click();
    flushSync();
    expect(tokenInput.type).toBe('text');
    expect(toggleBtn.getAttribute('aria-pressed')).toBe('true');
  });
});

describe('SendControls and DocsTab', () => {
  test('shows spinner + elapsed ms + Cancel while in flight and unresolved placeholder dialog on Send', () => {
    const onSend = vi.fn();
    const onCancel = vi.fn();

    mounted = mount(SendControls, {
      target: document.body,
      props: {
        inFlight: true,
        elapsedMs: 340,
        onSend,
        onCancel,
      },
    });
    flushSync();

    expect(document.querySelector('[data-testid="send-spinner"]')).not.toBeNull();
    expect(document.querySelector('[data-testid="elapsed-ms"]')?.textContent).toContain('340 ms');
    document.querySelector<HTMLButtonElement>('[data-testid="cancel-btn"]')!.click();
    expect(onCancel).toHaveBeenCalledOnce();

    cleanup();
    mounted = mount(SendControls, {
      target: document.body,
      props: {
        inFlight: false,
        unresolvedVariables: ['apiHost', 'tenantId'],
        onSend,
        onCancel,
      },
    });
    flushSync();

    document.querySelector<HTMLButtonElement>('[data-testid="send-btn"]')!.click();
    flushSync();

    const dialog = document.querySelector('[data-testid="unresolved-dialog"]');
    expect(dialog?.getAttribute('role')).toBe('dialog');
    expect(dialog?.textContent).toContain('{{apiHost}}');
    expect(dialog?.textContent).toContain('{{tenantId}}');
    expect(onSend).not.toHaveBeenCalled();

    document.querySelector<HTMLButtonElement>('[data-testid="send-anyway-btn"]')!.click();
    flushSync();
    expect(onSend).toHaveBeenCalledOnce();
    expect(document.querySelector('[data-testid="unresolved-dialog"]')).toBeNull();
  });

  test('DocsTab toggles between Markdown editor and preview', () => {
    mounted = mount(DocsTab, {
      target: document.body,
      props: {
        content: '# Endpoint Docs\n\nUses **Bearer** auth.',
        onChange: vi.fn(),
      },
    });
    flushSync();

    expect(document.querySelector('[data-testid="docs-textarea"]')).not.toBeNull();
    document.querySelector<HTMLButtonElement>('[data-testid="docs-preview-btn"]')!.click();
    flushSync();
    expect(document.querySelector('[data-testid="docs-preview"]')?.textContent).toContain(
      'Endpoint Docs',
    );
  });
});
