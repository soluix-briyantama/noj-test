<script lang="ts">
  import * as ipc from '../ipc';
  import type { ApiSendEventDto, ApiSendRequestDto } from '../ipc';
  import { describeError } from '../ipc/errors';
  import { environments } from '../state/environments.svelte';
  import { workspace } from '../state/workspace.svelte';

  const METHODS = ['GET', 'POST', 'PUT', 'PATCH', 'DELETE', 'HEAD', 'OPTIONS'] as const;

  let method = $state<string>('GET');
  let url = $state<string>('');
  let body = $state<string>('');
  let sending = $state(false);
  let activeSendId = $state<string | null>(null);

  let status = $state<number | null>(null);
  let reason = $state('');
  let httpVersion = $state('');
  let responseHeaders = $state<Array<[string, string]>>([]);
  let responseBody = $state('');
  let elapsedMs = $state<number | null>(null);
  let decodedBodyBytes = $state<number | null>(null);
  let cancelled = $state(false);
  let errorMessage = $state<string | null>(null);

  function resetResponse() {
    status = null;
    reason = '';
    httpVersion = '';
    responseHeaders = [];
    responseBody = '';
    elapsedMs = null;
    decodedBodyBytes = null;
    cancelled = false;
    errorMessage = null;
  }

  function handleEvent(ev: ApiSendEventDto) {
    switch (ev.kind) {
      case 'started':
        activeSendId = ev.sendId;
        break;
      case 'responseHead':
        status = ev.status;
        reason = ev.reason;
        httpVersion = ev.httpVersion;
        responseHeaders = ev.headers;
        break;
      case 'responseChunk':
        responseBody += ev.previewUtf8;
        break;
      case 'finished':
        status = ev.status;
        elapsedMs = ev.elapsedMs;
        decodedBodyBytes = ev.decodedBodyBytes;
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
      case 'requestSent':
        break;
    }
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
      headers: [],
      body: method === 'GET' || method === 'HEAD' ? '' : body,
    };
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
  {/if}

  <section class="card stack api-response" aria-label="Response">
    <div class="row api-response-head">
      <h2>Response</h2>
      {#if sending}
        <span class="meta" role="status">Sending…</span>
      {:else if cancelled}
        <span class="meta" role="status">Cancelled</span>
      {:else if status !== null}
        <span class="mono tabular" data-testid="response-status">
          {status}{reason ? ` ${reason}` : ''}
        </span>
        {#if httpVersion}<span class="meta">{httpVersion}</span>{/if}
        {#if elapsedMs !== null}<span class="meta tabular">{elapsedMs} ms</span>{/if}
        {#if decodedBodyBytes !== null}<span class="meta tabular">{decodedBodyBytes} B</span>{/if}
      {/if}
    </div>

    {#if errorMessage}
      <p class="error" role="alert">{errorMessage}</p>
    {/if}

    {#if responseHeaders.length}
      <div class="api-headers">
        <h3>Headers</h3>
        <dl class="mono">
          {#each responseHeaders as [k, v], i (i)}
            <div class="header-row">
              <dt>{k}</dt>
              <dd>{v}</dd>
            </div>
          {/each}
        </dl>
      </div>
    {/if}

    {#if responseBody}
      <div class="api-body-out">
        <h3>Body</h3>
        <pre data-testid="response-body">{responseBody}</pre>
      </div>
    {:else if !sending && status === null && !errorMessage && !cancelled}
      <p class="meta">Enter a URL and click Send to inspect the response.</p>
    {/if}
  </section>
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
  .api-body-field textarea {
    width: 100%;
    resize: vertical;
  }
  .api-response-head {
    display: flex;
    align-items: baseline;
    gap: var(--space-3);
    flex-wrap: wrap;
  }
  .api-headers dl {
    margin: var(--space-2) 0 0;
    display: grid;
    gap: var(--space-1);
  }
  .header-row {
    display: grid;
    grid-template-columns: minmax(120px, 220px) minmax(0, 1fr);
    gap: var(--space-2);
  }
  .header-row dt {
    color: var(--fg-2);
    font-weight: var(--weight-medium);
    overflow-wrap: anywhere;
  }
  .header-row dd {
    margin: 0;
    overflow-wrap: anywhere;
  }
  .api-body-out pre {
    margin-top: var(--space-2);
    padding: var(--space-3);
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    max-height: 420px;
    overflow: auto;
  }
</style>
