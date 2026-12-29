<script lang="ts">
  import type { HttpVersionPreference, RequestSettings } from './types';

  interface Props {
    settings: RequestSettings;
    disabled?: boolean;
  }

  let { settings = $bindable(), disabled = false }: Props = $props();

  const HTTP_VERSIONS: Array<{ value: HttpVersionPreference; label: string }> = [
    { value: 'AlpnDefault', label: 'ALPN Default (HTTP/2 + HTTP/1.1)' },
    { value: 'Http1Only', label: 'HTTP/1.1 Only' },
    { value: 'Http2', label: 'HTTP/2' },
  ];

  function patch(partial: Partial<RequestSettings>) {
    settings = { ...settings, ...partial };
  }
</script>

<section class="settings-tab" aria-label="Request Settings">
  <div class="settings-grid">
    <label>
      <span class="meta">HTTP Version</span>
      <select
        aria-label="HTTP Version"
        value={settings.httpVersion}
        onchange={(e) => patch({ httpVersion: e.currentTarget.value as HttpVersionPreference })}
        {disabled}
      >
        {#each HTTP_VERSIONS as v (v.value)}
          <option value={v.value}>{v.label}</option>
        {/each}
      </select>
    </label>

    <label>
      <span class="meta">Connect Timeout (ms)</span>
      <input
        type="number"
        min="0"
        step="100"
        aria-label="Connect timeout (ms)"
        value={settings.connectTimeoutMs}
        oninput={(e) => patch({ connectTimeoutMs: Number(e.currentTarget.value) || 0 })}
        {disabled}
      />
    </label>

    <label>
      <span class="meta">Read Timeout (ms)</span>
      <input
        type="number"
        min="0"
        step="100"
        aria-label="Read timeout (ms)"
        value={settings.readTimeoutMs}
        oninput={(e) => patch({ readTimeoutMs: Number(e.currentTarget.value) || 0 })}
        {disabled}
      />
    </label>

    <label>
      <span class="meta">Max Redirects</span>
      <input
        type="number"
        min="0"
        max="50"
        aria-label="Max redirects"
        value={settings.maxRedirects}
        oninput={(e) => patch({ maxRedirects: Number(e.currentTarget.value) || 0 })}
        disabled={disabled || !settings.followRedirects}
      />
    </label>
  </div>

  <div class="settings-toggles">
    <label>
      <input
        type="checkbox"
        checked={settings.autoEncodeUrl}
        onchange={(e) => patch({ autoEncodeUrl: e.currentTarget.checked })}
        {disabled}
      />
      <span>Auto-encode URL</span>
    </label>

    <label>
      <input
        type="checkbox"
        checked={settings.followRedirects}
        onchange={(e) => patch({ followRedirects: e.currentTarget.checked })}
        {disabled}
      />
      <span>Follow redirects</span>
    </label>

    <label>
      <input
        type="checkbox"
        checked={settings.decompressResponse}
        onchange={(e) => patch({ decompressResponse: e.currentTarget.checked })}
        {disabled}
      />
      <span>Decompress response</span>
    </label>

    <div class="tls-row">
      <label>
        <input
          type="checkbox"
          checked={settings.verifyTls}
          onchange={(e) => patch({ verifyTls: e.currentTarget.checked })}
          {disabled}
        />
        <span>Verify TLS</span>
      </label>
      {#if !settings.verifyTls}
        <span class="tls-warn-badge" role="status" data-testid="tls-warning-badge">
          TLS verification disabled — insecure
        </span>
      {/if}
    </div>
  </div>
</section>

<style>
  .settings-tab {
    display: grid;
    gap: var(--space-3);
  }
  .settings-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(200px, 1fr));
    gap: var(--space-3);
  }
  .settings-toggles {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-4);
    align-items: center;
  }
  .tls-row {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    flex-wrap: wrap;
  }
  .tls-warn-badge {
    display: inline-flex;
    align-items: center;
    padding: 2px var(--space-2);
    border-radius: var(--radius-pill);
    font-size: var(--text-2xs);
    font-weight: var(--weight-medium);
    color: var(--warn);
    background: var(--status-paused-bg);
    border: 1px solid var(--warn);
  }
</style>
