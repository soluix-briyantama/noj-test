import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';
import type {
  SelfTestVectorResultDto,
  SignatureKeyMetaDto,
  SignaturePreviewDto,
  SignatureProfilePageDto,
  SignatureTemplateDto,
} from '../../ipc';

const signatureProfileList = vi.fn();
const signatureProfileGet = vi.fn();
const signatureProfileCreate = vi.fn();
const signatureProfileUpdate = vi.fn();
const signatureProfileDelete = vi.fn();
const signatureKeyImport = vi.fn();
const signaturePreview = vi.fn();
const signatureTemplateList = vi.fn();
const signatureSelfTest = vi.fn();
const hostPickFile = vi.fn();
const hostClipboardWrite = vi.fn();

vi.mock('../../ipc', () => ({
  normalize: (e: unknown) =>
    typeof e === 'object' && e !== null && 'code' in e
      ? e
      : { code: 'INTERNAL', message: String(e), details: null },
  signatureProfileList: (...args: unknown[]) => signatureProfileList(...args),
  signatureProfileGet: (...args: unknown[]) => signatureProfileGet(...args),
  signatureProfileCreate: (...args: unknown[]) => signatureProfileCreate(...args),
  signatureProfileUpdate: (...args: unknown[]) => signatureProfileUpdate(...args),
  signatureProfileDelete: (...args: unknown[]) => signatureProfileDelete(...args),
  signatureKeyImport: (...args: unknown[]) => signatureKeyImport(...args),
  signaturePreview: (...args: unknown[]) => signaturePreview(...args),
  signatureTemplateList: (...args: unknown[]) => signatureTemplateList(...args),
  signatureSelfTest: (...args: unknown[]) => signatureSelfTest(...args),
  hostPickFile: (...args: unknown[]) => hostPickFile(...args),
  hostClipboardWrite: (...args: unknown[]) => hostClipboardWrite(...args),
}));

import PemImportDialog from './PemImportDialog.svelte';
import SignaturePreviewPanel from './SignaturePreviewPanel.svelte';
import SignatureProfileEditor from './SignatureProfileEditor.svelte';
import SignatureSelfTestModal from './SignatureSelfTestModal.svelte';
import SignatureTab from './SignatureTab.svelte';
import {
  defaultSignatureProfileSpec,
  type SignatureAttachment,
  type SignatureProfileSpec,
} from './types';

let mounted: Record<string, unknown> | null = null;

function cleanup(): void {
  if (mounted) {
    unmount(mounted);
    mounted = null;
  }
  document.body.innerHTML = '';
}

async function flushMicrotasks(): Promise<void> {
  flushSync();
  await Promise.resolve();
  await Promise.resolve();
  flushSync();
}

function getAccessibleName(el: HTMLElement): string {
  const ariaLabel = el.getAttribute('aria-label')?.trim();
  if (ariaLabel) return ariaLabel;
  const wrappingLabel = el.closest('label')?.textContent?.trim();
  if (wrappingLabel) return wrappingLabel;
  if (el.tagName === 'BUTTON') return el.textContent?.trim() ?? '';
  return el.getAttribute('title')?.trim() ?? '';
}

function assertControlsNamed(root: ParentNode): void {
  const controls = root.querySelectorAll<HTMLElement>(
    'button, input:not([type="hidden"]), select, textarea',
  );
  expect(controls.length).toBeGreaterThan(0);
  for (const ctrl of controls) {
    expect(getAccessibleName(ctrl).length).toBeGreaterThan(0);
  }
}

beforeEach(() => {
  signatureProfileList.mockResolvedValue({
    items: [],
    nextCursor: null,
  } satisfies SignatureProfilePageDto);
  signaturePreview.mockResolvedValue({
    components: [{ index: 0, label: 'method', rawValue: 'POST', transformedValue: 'POST' }],
    signingString: 'POST\n/v1/pay\n1700000000',
    hashedBody: null,
    finalBody: null,
    signature: 'deadbeef01234567',
    placementsApplied: ['header:X-Signature'],
  } satisfies SignaturePreviewDto);
  signatureTemplateList.mockResolvedValue([
    {
      id: 'bi-snap-symmetric-transactional',
      name: 'BI SNAP Symmetric Transactional',
      description: 'Bank Indonesia SNAP v1.0/v1.1 HMAC-SHA512 transactional signing',
      spec: {
        ...defaultSignatureProfileSpec(),
        algorithm: {
          type: 'hmac',
          hash: 'sha512',
          secret_ref: { name: 'client_secret' },
          key_encoding: 'plainText',
        },
        separator: ':',
        outputEncoding: 'base64',
        placements: [{ type: 'header', name: 'X-SIGNATURE' }],
      },
    },
  ] satisfies SignatureTemplateDto[]);
  hostClipboardWrite.mockResolvedValue(undefined);
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

describe('SignatureTab', () => {
  test('switches modes and instantiates an editable copy from template gallery', async () => {
    const updates: SignatureAttachment[] = [];
    const onChange = vi.fn((next: SignatureAttachment) => {
      updates.push(next);
    });

    mounted = mount(SignatureTab, {
      target: document.body,
      props: {
        attachment: { type: 'inherit' },
        onChange,
        method: 'POST',
        url: 'https://api.example.com/v1.0/transfer-va/create-va',
        headers: [],
        inheritedFrom: 'Payments Collection',
        inheritedSourceKind: 'collection',
      },
    });
    await flushMicrotasks();

    expect(document.querySelector('[data-testid="inheritance-badge"]')?.textContent).toContain(
      'Payments Collection',
    );
    expect(document.querySelector('[data-testid="sig-source-pill"]')?.textContent?.trim()).toBe(
      'Collection',
    );

    const modeSelect = document.querySelector<HTMLSelectElement>('[data-testid="sig-mode-select"]')!;
    modeSelect.value = 'disabled';
    modeSelect.dispatchEvent(new Event('change', { bubbles: true }));
    flushSync();
    expect(onChange).toHaveBeenCalledWith({ type: 'disabled' });

    // Open template gallery and pick BI SNAP template
    document.querySelector<HTMLButtonElement>('[data-testid="sig-new-from-template-btn"]')!.click();
    await flushMicrotasks();

    expect(document.querySelector('[data-testid="sig-template-gallery"]')).not.toBeNull();
    document
      .querySelector<HTMLButtonElement>('[data-testid="sig-template-use-bi-snap-symmetric-transactional"]')!
      .click();
    await flushMicrotasks();

    const latest = updates.at(-1);
    expect(latest?.type).toBe('inline');
    if (latest?.type === 'inline') {
      expect(latest.separator).toBe(':');
      expect(latest.outputEncoding).toBe('base64');
      expect(latest.algorithm.type).toBe('hmac');
    }
    assertControlsNamed(document.body);
  });
});

describe('SignatureProfileEditor', () => {
  test('reorders components via Alt+ArrowDown and Move Up/Down buttons', () => {
    let spec: SignatureProfileSpec = defaultSignatureProfileSpec();
    const onChange = vi.fn((next: SignatureProfileSpec) => {
      spec = next;
    });

    mounted = mount(SignatureProfileEditor, {
      target: document.body,
      props: {
        spec,
        onChange,
        variables: ['client_id', 'access_token'],
      },
    });
    flushSync();

    // Alt+ArrowDown on row 0 moves 'method' past 'path'
    const row0 = document.querySelector<HTMLElement>('[data-testid="sig-comp-row-0"]')!;
    row0.dispatchEvent(
      new KeyboardEvent('keydown', { key: 'ArrowDown', altKey: true, bubbles: true }),
    );
    flushSync();
    expect(spec.components.map((c) => c.source.type)).toEqual(['path', 'method', 'timestamp']);

    // Re-mount with updated spec and click Move Up on row 1
    cleanup();
    mounted = mount(SignatureProfileEditor, {
      target: document.body,
      props: { spec, onChange },
    });
    flushSync();

    document.querySelector<HTMLButtonElement>('[data-testid="sig-comp-up-1"]')!.click();
    flushSync();
    expect(spec.components.map((c) => c.source.type)).toEqual(['method', 'path', 'timestamp']);
    assertControlsNamed(document.body);
  });
});

describe('PemImportDialog', () => {
  test('imports PEM key and displays only SHA-256 fingerprint without echoing raw PEM or passphrase', async () => {
    const fakePem = '-----BEGIN PRIVATE KEY-----\nSECRET_PEM_MATERIAL_XYZ\n-----END PRIVATE KEY-----';
    const fakePass = 'super-secret-passphrase-999';
    const fakeMeta: SignatureKeyMetaDto = {
      secretRef: { name: 'bi_snap_key', scope: 'sig' },
      algorithm: 'rsa',
      sha256FingerprintHex: 'a1b2c3d4e5f60718293a4b5c6d7e8f90a1b2c3d4e5f60718293a4b5c6d7e8f90',
    };
    signatureKeyImport.mockResolvedValueOnce(fakeMeta);
    const onImported = vi.fn();

    mounted = mount(PemImportDialog, {
      target: document.body,
      props: {
        open: true,
        initialKeyName: 'bi_snap_key',
        onImported,
        onClose: vi.fn(),
      },
    });
    flushSync();

    const pemArea = document.querySelector<HTMLTextAreaElement>('[data-testid="pem-content-input"]')!;
    pemArea.value = fakePem;
    pemArea.dispatchEvent(new Event('input', { bubbles: true }));

    const passInput = document.querySelector<HTMLInputElement>('[data-testid="pem-passphrase-input"]')!;
    passInput.value = fakePass;
    passInput.dispatchEvent(new Event('input', { bubbles: true }));
    flushSync();

    document.querySelector<HTMLFormElement>('form')!.dispatchEvent(
      new Event('submit', { bubbles: true, cancelable: true }),
    );
    await flushMicrotasks();

    expect(signatureKeyImport).toHaveBeenCalledWith('bi_snap_key', fakePem, fakePass);
    expect(onImported).toHaveBeenCalledWith(fakeMeta);
    expect(document.querySelector('[data-testid="pem-imported-fingerprint"]')?.textContent?.trim()).toBe(
      fakeMeta.sha256FingerprintHex,
    );
    expect(document.body.textContent).not.toContain('SECRET_PEM_MATERIAL_XYZ');
    expect(document.body.textContent).not.toContain(fakePass);
    assertControlsNamed(document.body);
  });
});

describe('SignaturePreviewPanel', () => {
  test('renders separate hashed body vs final sent body panes for BodyJsonField placement and copies signature', async () => {
    const spec: SignatureProfileSpec = {
      ...defaultSignatureProfileSpec(),
      placements: [
        {
          type: 'bodyJsonField',
          path: [{ ObjectEntry: { index: 0, key: 'signature' } }],
        },
      ],
    };

    signaturePreview.mockResolvedValueOnce({
      components: [
        { index: 0, label: 'body', rawValue: '{"amount":100}', transformedValue: '{"amount":100}' },
      ],
      signingString: 'POST\n/v1/pay\n{"amount":100}',
      hashedBody: '{"amount":100}',
      finalBody: '{"amount":100,"signature":"abc123sig"}',
      signature: 'abc123sig',
      placementsApplied: ['bodyJsonField:signature'],
    } satisfies SignaturePreviewDto);

    vi.useFakeTimers();
    try {
      mounted = mount(SignaturePreviewPanel, {
        target: document.body,
        props: {
          method: 'POST',
          url: 'https://api.example.com/v1/pay',
          headers: [],
          bodyJson: '{"amount":100}',
          spec,
          debounceMs: 50,
        },
      });
      flushSync();
      await vi.advanceTimersByTimeAsync(60);
      flushSync();
    } finally {
      vi.useRealTimers();
    }

    expect(document.querySelector('[data-testid="sig-preview-hashed-body"]')?.textContent).toBe(
      '{"amount":100}',
    );
    expect(document.querySelector('[data-testid="sig-preview-final-body"]')?.textContent).toBe(
      '{"amount":100,"signature":"abc123sig"}',
    );
    expect(document.querySelector('[data-testid="sig-preview-signature"]')?.textContent).toBe(
      'abc123sig',
    );

    document.querySelector<HTMLButtonElement>('[data-testid="sig-preview-copy"]')!.click();
    await flushMicrotasks();
    expect(hostClipboardWrite).toHaveBeenCalledWith('abc123sig');
    assertControlsNamed(document.body);
  });
});

describe('SignatureSelfTestModal', () => {
  test('displays pass and fail StatusBadges for RFC and BI SNAP vectors', async () => {
    signatureSelfTest.mockResolvedValueOnce([
      {
        id: 'rfc4231-case-1',
        name: 'RFC 4231 Test Case 1 (HMAC-SHA256)',
        standard: 'RFC 4231',
        passed: true,
        expected: 'b0344c61',
        actual: 'b0344c61',
        error: null,
      },
      {
        id: 'bi-snap-sym-1',
        name: 'BI SNAP Symmetric HMAC-SHA512',
        standard: 'BI SNAP v1.1',
        passed: false,
        expected: 'AAAA',
        actual: 'BBBB',
        error: 'mismatch',
      },
    ] satisfies SelfTestVectorResultDto[]);

    mounted = mount(SignatureSelfTestModal, {
      target: document.body,
      props: {
        open: true,
        onClose: vi.fn(),
      },
    });
    await flushMicrotasks();

    expect(document.querySelector('[data-testid="sig-selftest-summary"]')?.textContent).toContain(
      '1 / 2',
    );
    const passRow = document.querySelector('[data-testid="sig-selftest-row-rfc4231-case-1"]')!;
    const failRow = document.querySelector('[data-testid="sig-selftest-row-bi-snap-sym-1"]')!;
    expect(passRow.querySelector('[data-tone="success"]')?.textContent).toContain('Pass');
    expect(failRow.querySelector('[data-tone="error"]')?.textContent).toContain('Fail');
    assertControlsNamed(document.body);
  });
});
