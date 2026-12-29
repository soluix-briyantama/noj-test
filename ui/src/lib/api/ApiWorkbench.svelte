<script lang="ts">
  import * as ipc from '../ipc';
  import type { ApiSendEventDto, ApiSendRequestDto } from '../ipc';
  import { describeError } from '../ipc/errors';
  import { environments } from '../state/environments.svelte';
  import { workspace } from '../state/workspace.svelte';
  import ImplicitHeaders from './ImplicitHeaders.svelte';
  import ResponseViewer from './ResponseViewer.svelte';
  import SettingsTab from './SettingsTab.svelte';
  import {
    defaultImplicitHeaders,
    defaultRequestSettings,
    type ImplicitHeaderRule,
    type RawRequestData,
    type RequestSettings,
    type TimelineData,
  } from './types';

  const METHODS = ['GET', 'POST', 'PUT', 'PATCH', 'DELETE', 'HEAD', 'OPTIONS'] as const;
  const DEFAULTS = defaultRequestSettings();

  type RequestConfigTab = 'body' | 'implicitHeaders' | 'settings';

  let method = $state<string>('GET');
  let url = $state<string>('');
  let body = $state<string>('');
  let requestTab = $state<RequestConfigTab>('body');
  let implicitHeaders = $state<ImplicitHeaderRule[]>(defaultImplicitHeaders());
  let settings = $state<RequestSettings>(defaultRequestSettings());

  let sending = $state(false);
  let activeSendId = $state<string | null>(null);

  let status = $state<number | null>(null);
  let reason = $state('');
  let httpVersion = $state('');
  let responseHeaders = $state<Array<[string, string]>>([]);
  let responseBody = $state('');
  let headerWireBytes = $state<number | null>(null);
  let wireBodyBytes = $state<number | null>(null);
  let decodedBodyBytes = $state<number | null>(null);
  let elapsedMs = $state<number | null>(null);
  let rawRequest = $state<RawRequestData | null>(null);
  let timeline = $state<TimelineData | null>(null);
  let cancelled = $state(false);
  let errorMessage = $state<string | null>(null);

  function resetResponse() {
    status = null;
    reason = '';
    httpVersion = '';
    responseHeaders = [];
    responseBody = '';
    headerWireBytes = null;
    wireBodyBytes = null;
    decodedBodyBytes = null;
    elapsedMs = null;
    rawRequest = null;
    timeline = null;
    cancelled = false;
    errorMessage = null;
  }

  function handleEvent(ev: ApiSendEventDto) {
    switch (ev.kind) {
      case 'started':
        activeSendId = ev.sendId;
        break;
      case 'requestSent':
        rawRequest = {
          isExactWire: ev.isExactWire,
          limitationLabel: ev.limitationLabel,
          headerText: ev.headerText,
          bodyPreview: ev.bodyPreview,
          bodyTruncated: ev.bodyTruncated,
        };
        break;
      case 'responseHead':
        status = ev.status;
        reason = ev.reason;
        httpVersion = ev.httpVersion;
        responseHeaders = ev.headers;
        headerWireBytes = ev.headerWireBytes;
        break;
      case 'responseChunk':
        responseBody += ev.previewUtf8;
        break;
      case 'finished':
        status = ev.status;
        wireBodyBytes = ev.wireBodyBytes;
        decodedBodyBytes = ev.decodedBodyBytes;
        elapsedMs = ev.elapsedMs;
        timeline = {
          httpVersion,
          redirects: [],
          phases: {
            dnsMs: 0,
            connectMs: 0,
            tlsMs: 0,
            ttfbMs: ev.elapsedMs,
            downloadMs: 0,
          },
        };
        sending = false;
        activeSendId = null;
        break;
      case 'cancelled':
        cancelled = true;
        sending = false;
        activeSendId = null;
        break;
      case 'failed':
        errorMessage = ev.message;
        sending = false;
        activeSendId = null;
        break;
    }
  }

  function buildHeaders(): Array<[string, string]> {
    const out: Array<[string, string]> = [];
    for (const rule of implicitHeaders) {
      if (rule.mode === 'override' && rule.overrideValue.trim()) {
        out.push([rule.name, rule.overrideValue.trim()]);
      }
    }
    return out;
  }

  async function send(e: SubmitEvent) {
    e.preventDefault();
    const targetUrl = url.trim();
    if (!targetUrl || sending) return;
    resetResponse();
    sending = true;
    const req: ApiSendRequestDto = {
      method,
      url: targetUrl,
      headers: buildHeaders(),
      body: method === 'GET' || method === 'HEAD' ? '' : body,
    };
    if (settings.followRedirects !== DEFAULTS.followRedirects) {
      req.followRedirects = settings.followRedirects;
    }
    if (settings.verifyTls !== DEFAULTS.verifyTls) {
      req.verifyTls = settings.verifyTls;
    }
    if (settings.connectTimeoutMs !== DEFAULTS.connectTimeoutMs) {
      req.connectTimeoutMs = settings.connectTimeoutMs;
    }
    if (settings.readTimeoutMs !== DEFAULTS.readTimeoutMs) {
      req.readTimeoutMs = settings.readTimeoutMs;
    }
    try {
      const id = await ipc.apiSendStart(req, handleEvent);
      if (sending) activeSendId = id;
    } catch (err) {
      errorMessage = describeError(ipc.normalize(err), 'Send request');
      sending = false;
      activeSendId = null;
    }
  }

  async function cancel() {
    if (!activeSendId) return;
    try {
      await ipc.apiSendCancel(activeSendId);
    } catch (err) {
      errorMessage = describeError(ipc.normalize(err), 'Cancel request');
    }
  }
</script>

<section class="api-workbench stack" aria-label="API Workbench">
  <div class="api-context row">
    {#if workspace.info}
      <span class="meta">Workspace: <strong>{workspace.info.name}</strong></span>
    {/if}
    <span class="meta">Environment: <strong>{environments.active || 'Default env'}</strong></span>
  </div>

  <form class="api-request-bar" onsubmit={send}>
    <select aria-label="HTTP method" bind:value={method} disabled={sending}>
      {#each METHODS as m (m)}
        <option value={m}>{m}</option>
      {/each}
    </select>
    <input
      type="text"
      aria-label="Request URL"
      placeholder="https://api.example.com/health"
      bind:value={url}
      disabled={sending}
    />
    {#if sending}
      <button type="button" class="btn stop" onclick={cancel} disabled={!activeSendId}>Cancel</button>
    {:else}
      <button type="submit" class="btn pri" disabled={!url.trim()}>Send</button>
    {/if}
  </form>

  <section class="card stack api-request-config" aria-label="Request Configuration">
    <div class="req-tabs" role="tablist" aria-label="Request Configuration Tabs">
      <button
        type="button"
        role="tab"
        class="req-tab"
        aria-selected={requestTab === 'body'}
        onclick={() => (requestTab = 'body')}
      >
        Body
      </button>
      <button
        type="button"
        role="tab"
        class="req-tab"
        aria-selected={requestTab === 'implicitHeaders'}
        onclick={() => (requestTab = 'implicitHeaders')}
      >
        Implicit Headers
      </button>
      <button
        type="button"
        role="tab"
        class="req-tab"
        aria-selected={requestTab === 'settings'}
        onclick={() => (requestTab = 'settings')}
      >
        Settings
      </button>
    </div>

    {#if requestTab === 'body'}
      {#if method !== 'GET' && method !== 'HEAD'}
        <label class="api-body-field">
          <span class="meta">Request body</span>
          <textarea
            aria-label="Request body"
            rows="4"
            class="mono"
            placeholder="Raw request body"
            bind:value={body}
            disabled={sending}
          ></textarea>
        </label>
      {:else}
        <p class="meta">{method} requests do not send a request body.</p>
      {/if}
    {:else if requestTab === 'implicitHeaders'}
      <ImplicitHeaders bind:headers={implicitHeaders} disabled={sending} />
    {:else}
      <SettingsTab bind:settings disabled={sending} />
    {/if}
  </section>

  <ResponseViewer
    {status}
    {reason}
    {httpVersion}
    {elapsedMs}
    {headerWireBytes}
    {wireBodyBytes}
    {decodedBodyBytes}
    headers={responseHeaders}
    body={responseBody}
    {sending}
    {cancelled}
    {errorMessage}
    {timeline}
    {rawRequest}
  />
</section>

<style>
  .api-workbench {
    padding: var(--space-4);
    max-width: 1120px;
    width: 100%;
    margin: 0 auto;
    display: grid;
    gap: var(--space-4);
  }
  .api-context {
    display: flex;
    gap: var(--space-4);
    flex-wrap: wrap;
  }
  .api-request-bar {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    gap: var(--space-2);
    align-items: center;
  }
  .api-request-config {
    display: grid;
    gap: var(--space-3);
  }
  .req-tabs {
    display: flex;
    gap: var(--space-1);
    border-bottom: 1px solid var(--border);
  }
  .req-tab {
    padding: var(--space-1) var(--space-3);
    background: none;
    border: none;
    border-bottom: 2px solid transparent;
    color: var(--muted);
    font: inherit;
    font-size: var(--text-xs);
    font-weight: var(--weight-medium);
    cursor: pointer;
  }
  .req-tab:hover {
    color: var(--fg);
  }
  .req-tab[aria-selected='true'] {
    color: var(--fg);
    border-bottom-color: var(--accent);
  }
  .api-body-field textarea {
    width: 100%;
    resize: vertical;
  }
</style>
