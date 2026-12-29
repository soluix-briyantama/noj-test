import { flushSync, mount, unmount } from 'svelte';
import { afterEach, expect, test, vi } from 'vitest';
import type { ApiSendEventDto, ApiSendRequestDto } from '../ipc';

const apiSendStart = vi.fn();
const apiSendCancel = vi.fn();

vi.mock('../ipc', () => ({
  normalize: (e: unknown) =>
    typeof e === 'object' && e !== null && 'code' in e ? e : { code: 'INTERNAL', message: String(e), details: null },
  apiSendStart: (...args: unknown[]) => apiSendStart(...args),
  apiSendCancel: (...args: unknown[]) => apiSendCancel(...args),
}));

import ApiWorkbench from './ApiWorkbench.svelte';
import { environments } from '../state/environments.svelte';
import { workspace } from '../state/workspace.svelte';

let mounted: Record<string, unknown> | null = null;

afterEach(() => {
  if (mounted) {
    void unmount(mounted);
    mounted = null;
  }
  workspace.info = null;
  environments.reset();
  vi.clearAllMocks();
});

test('send flow streams status, headers, and body and reflects shared workspace/env state', async () => {
  workspace.info = {
    root: 'C:\\demo',
    name: 'Payments',
    id: null,
    readOnly: null,
    history: { kind: 'ready' },
    restricted: false,
    scriptLocations: [],
  };
  environments.active = 'uat';

  apiSendStart.mockImplementation(async (_req: ApiSendRequestDto, onEvent: (e: ApiSendEventDto) => void) => {
    onEvent({ kind: 'started', sendId: 'send-1' });
    onEvent({
      kind: 'responseHead',
      status: 200,
      reason: 'OK',
      httpVersion: 'HTTP/1.1',
      headers: [['content-type', 'application/json']],
      headerWireBytes: 42,
    });
    onEvent({ kind: 'responseChunk', bytesLen: 11, previewUtf8: '{"ok":true}' });
    onEvent({ kind: 'finished', status: 200, wireBodyBytes: 11, decodedBodyBytes: 11, elapsedMs: 18 });
    return 'send-1';
  });

  mounted = mount(ApiWorkbench, { target: document.body });
  flushSync();

  expect(document.body.textContent).toContain('Payments');
  expect(document.body.textContent).toContain('uat');

  const urlInput = document.querySelector<HTMLInputElement>('input[aria-label="Request URL"]')!;
  urlInput.value = 'http://127.0.0.1:8080/health';
  urlInput.dispatchEvent(new Event('input', { bubbles: true }));
  flushSync();

  document.querySelector<HTMLButtonElement>('button[type="submit"]')!.click();
  await Promise.resolve();
  flushSync();

  expect(apiSendStart).toHaveBeenCalledWith(
    { method: 'GET', url: 'http://127.0.0.1:8080/health', headers: [], body: '' },
    expect.any(Function),
  );
  expect(document.querySelector('[data-testid="response-status"]')?.textContent?.trim()).toBe('200 OK');
  expect(document.body.textContent).toContain('content-type');
  expect(document.querySelector('[data-testid="response-body"]')?.textContent).toBe('{"ok":true}');
});

test('cancel flow calls apiSendCancel and updates status on cancelled event', async () => {
  let emit: ((e: ApiSendEventDto) => void) | null = null;
  apiSendStart.mockImplementation(async (_req: ApiSendRequestDto, onEvent: (e: ApiSendEventDto) => void) => {
    emit = onEvent;
    onEvent({ kind: 'started', sendId: 'send-cancel-1' });
    return 'send-cancel-1';
  });
  apiSendCancel.mockImplementation(async () => {
    emit?.({ kind: 'cancelled' });
    return true;
  });

  mounted = mount(ApiWorkbench, { target: document.body });
  flushSync();

  const urlInput = document.querySelector<HTMLInputElement>('input[aria-label="Request URL"]')!;
  urlInput.value = 'http://127.0.0.1:8080/slow';
  urlInput.dispatchEvent(new Event('input', { bubbles: true }));
  flushSync();

  document.querySelector<HTMLButtonElement>('button[type="submit"]')!.click();
  await Promise.resolve();
  flushSync();

  const cancelBtn = [...document.querySelectorAll<HTMLButtonElement>('button')].find((b) => b.textContent === 'Cancel');
  expect(cancelBtn).toBeTruthy();
  cancelBtn!.click();
  await Promise.resolve();
  flushSync();

  expect(apiSendCancel).toHaveBeenCalledWith('send-cancel-1');
  expect(document.body.textContent).toContain('Cancelled');
});
