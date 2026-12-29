<script lang="ts">
  import * as ipc from '../ipc';
  import type { ApiSendEventDto, ApiSendRequestDto } from '../ipc';
  import { describeError } from '../ipc/errors';
  import { environments } from '../state/environments.svelte';
  import { workspace } from '../state/workspace.svelte';
  import { t } from '../i18n/i18n.svelte';
  import AuthTab from './builder/AuthTab.svelte';
  import BodyPanel from './builder/BodyPanel.svelte';
  import HeadersTab from './builder/HeadersTab.svelte';
  import {
    createDefaultAuthConfig,
    createDefaultBodyState,
    type AuthConfig,
    type BodyState,
    type KeyValueRow,
  } from './builder/types';
  import ImplicitHeaders from './ImplicitHeaders.svelte';
  import ResponseViewer from './ResponseViewer.svelte';
  import SettingsTab from './SettingsTab.svelte';
  import SignatureTab from './signature/SignatureTab.svelte';
  import type { SignatureAttachment } from './signature/types';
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

  type RequestConfigTab =
    | 'headers'
    | 'body'
    | 'auth'
    | 'signature'
    | 'implicitHeaders'
    | 'settings';

  let method = $state<string>('GET');
  let url = $state<string>('');
  let userHeaders = $state<KeyValueRow[]>([]);
  let bodyState = $state<BodyState>(createDefaultBodyState());
  let auth = $state<AuthConfig>(createDefaultAuthConfig());
  let signature = $state<SignatureAttachment>({ type: 'inherit' });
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
    for (const row of userHeaders) {
      if (row.enabled && row.key.trim()) {
        out.push([row.key.trim(), row.value]);
      }
    }
    for (const rule of implicitHeaders) {
      if (rule.mode === 'override' && rule.overrideValue.trim()) {
        out.push([rule.name, rule.overrideValue.trim()]);
      }
    }
    return out;
  }

  function serializeRequestBody(): string {
    if (bodyState.activeType === 'json') return bodyState.content.json;
    if (bodyState.activeType === 'raw') return bodyState.content.raw;
    if (bodyState.activeType === 'urlencoded') {
      return bodyState.content.urlencoded
        .filter((row) => row.enabled && row.key.trim())
        .map((row) => `${encodeURIComponent(row.key)}=${encodeURIComponent(row.value)}`)
        .join('&');
    }
    return '';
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
      body: method === 'GET' || method === 'HEAD' ? '' : serializeRequestBody(),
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
        aria-selected={requestTab === 'headers'}
        onclick={() => (requestTab = 'headers')}
      >
        Headers
      </button>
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
        aria-selected={requestTab === 'auth'}
        onclick={() => (requestTab = 'auth')}
      >
        Auth
      </button>
      <button
        type="button"
        role="tab"
        class="req-tab"
        aria-selected={requestTab === 'signature'}
        onclick={() => (requestTab = 'signature')}
      >
        {t('signature.tabLabel')}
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

    {#if requestTab === 'headers'}
      <HeadersTab headers={userHeaders} onChange={(next) => (userHeaders = next)} />
    {:else if requestTab === 'body'}
      {#if method !== 'GET' && method !== 'HEAD'}
        <BodyPanel body={bodyState} onChange={(next) => (bodyState = next)} />
      {:else}
        <p class="meta">{method} requests do not send a request body.</p>
      {/if}
    {:else if requestTab === 'auth'}
      <AuthTab {auth} onChange={(next) => (auth = next)} />
    {:else if requestTab === 'signature'}
      <SignatureTab
        attachment={signature}
        onChange={(next) => (signature = next)}
        {method}
        {url}
        headers={buildHeaders()}
        bodyJson={bodyState.activeType === 'json' ? bodyState.content.json : null}
        bodyRaw={bodyState.activeType === 'raw' ? bodyState.content.raw : null}
        envName={environments.active || null}
        disabled={sending}
      />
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
</style>
