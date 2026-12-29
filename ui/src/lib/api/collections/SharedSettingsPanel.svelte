<script lang="ts">
  import MarkdownDescription from './MarkdownDescription.svelte';
  import type { SharedAuthMode, SharedKeyValue, SharedSettings } from './types';

  interface Props {
    scopeKind: 'collection' | 'folder';
    scopeName: string;
    settings: SharedSettings;
    onChange: (next: SharedSettings) => void;
  }

  let { scopeKind, scopeName, settings, onChange }: Props = $props();

  let activeTab = $state<'headers' | 'variables' | 'auth' | 'description'>('headers');
  let previewDesc = $state(false);

  function addHeader() {
    const id = `hdr-${Date.now()}-${settings.headers.length}`;
    onChange({
      ...settings,
      headers: [...settings.headers, { id, key: '', value: '', enabled: true }],
    });
  }

  function updateHeader(id: string, patch: Partial<SharedKeyValue>) {
    onChange({
      ...settings,
      headers: settings.headers.map((row) => (row.id === id ? { ...row, ...patch } : row)),
    });
  }

  function removeHeader(id: string) {
    onChange({
      ...settings,
      headers: settings.headers.filter((row) => row.id !== id),
    });
  }

  function addVariable() {
    const id = `var-${Date.now()}-${settings.variables.length}`;
    onChange({
      ...settings,
      variables: [...settings.variables, { id, key: '', value: '', enabled: true, secret: false }],
    });
  }

  function updateVariable(id: string, patch: Partial<SharedKeyValue>) {
    onChange({
      ...settings,
      variables: settings.variables.map((row) => (row.id === id ? { ...row, ...patch } : row)),
    });
  }

  function removeVariable(id: string) {
    onChange({
      ...settings,
      variables: settings.variables.filter((row) => row.id !== id),
    });
  }

  function setAuthMode(mode: SharedAuthMode) {
    onChange({ ...settings, auth: { ...settings.auth, mode } });
  }
</script>

<section class="shared-panel" aria-label={`${scopeKind} shared settings`} data-testid="shared-settings-panel">
  <header class="panel-header">
    <h2 class="panel-title">{scopeName}</h2>
    <span class="scope-tag">{scopeKind}</span>
  </header>

  <div class="tabs" role="tablist">
    <button type="button" role="tab" aria-selected={activeTab === 'headers'} class:active={activeTab === 'headers'} onclick={() => (activeTab = 'headers')}>
      Headers ({settings.headers.length})
    </button>
    <button type="button" role="tab" aria-selected={activeTab === 'variables'} class:active={activeTab === 'variables'} onclick={() => (activeTab = 'variables')}>
      Variables ({settings.variables.length})
    </button>
    <button type="button" role="tab" aria-selected={activeTab === 'auth'} class:active={activeTab === 'auth'} onclick={() => (activeTab = 'auth')}>
      Auth
    </button>
    <button type="button" role="tab" aria-selected={activeTab === 'description'} class:active={activeTab === 'description'} onclick={() => (activeTab = 'description')}>
      Description
    </button>
  </div>

  {#if activeTab === 'headers'}
    <div class="section">
      <table class="kv-table">
        <thead>
          <tr>
            <th>On</th>
            <th>Header</th>
            <th>Value</th>
            <th></th>
          </tr>
        </thead>
        <tbody>
          {#each settings.headers as row (row.id)}
            <tr>
              <td>
                <input
                  type="checkbox"
                  checked={row.enabled}
                  aria-label="Enable header"
                  onchange={(e) => updateHeader(row.id, { enabled: e.currentTarget.checked })}
                />
              </td>
              <td>
                <input
                  type="text"
                  class="input"
                  value={row.key}
                  placeholder="Header name"
                  oninput={(e) => updateHeader(row.id, { key: e.currentTarget.value })}
                />
              </td>
              <td>
                <input
                  type="text"
                  class="input"
                  value={row.value}
                  placeholder="Value"
                  oninput={(e) => updateHeader(row.id, { value: e.currentTarget.value })}
                />
              </td>
              <td>
                <button type="button" class="btn-icon" aria-label="Remove header" onclick={() => removeHeader(row.id)}>×</button>
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
      <button type="button" class="btn" onclick={addHeader}>+ Add header</button>
    </div>
  {:else if activeTab === 'variables'}
    <div class="section">
      <table class="kv-table">
        <thead>
          <tr>
            <th>On</th>
            <th>Variable</th>
            <th>Value</th>
            <th>Secret</th>
            <th></th>
          </tr>
        </thead>
        <tbody>
          {#each settings.variables as row (row.id)}
            <tr>
              <td>
                <input
                  type="checkbox"
                  checked={row.enabled}
                  aria-label="Enable variable"
                  onchange={(e) => updateVariable(row.id, { enabled: e.currentTarget.checked })}
                />
              </td>
              <td>
                <input
                  type="text"
                  class="input"
                  value={row.key}
                  placeholder="Variable name"
                  oninput={(e) => updateVariable(row.id, { key: e.currentTarget.value })}
                />
              </td>
              <td>
                <input
                  type={row.secret ? 'password' : 'text'}
                  class="input"
                  value={row.value}
                  placeholder="Value"
                  oninput={(e) => updateVariable(row.id, { value: e.currentTarget.value })}
                />
              </td>
              <td>
                <input
                  type="checkbox"
                  checked={Boolean(row.secret)}
                  aria-label="Mark variable secret"
                  onchange={(e) => updateVariable(row.id, { secret: e.currentTarget.checked })}
                />
              </td>
              <td>
                <button type="button" class="btn-icon" aria-label="Remove variable" onclick={() => removeVariable(row.id)}>×</button>
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
      <button type="button" class="btn" onclick={addVariable}>+ Add variable</button>
    </div>
  {:else if activeTab === 'auth'}
    <div class="section auth-section">
      <label class="field">
        <span class="label">Auth mode</span>
        <select
          class="input"
          value={settings.auth.mode}
          onchange={(e) => setAuthMode(e.currentTarget.value as SharedAuthMode)}
        >
          {#if scopeKind === 'folder'}
            <option value="inherit">Inherit from parent</option>
          {/if}
          <option value="none">No auth</option>
          <option value="bearer">Bearer token</option>
          <option value="basic">Basic auth</option>
          <option value="api-key">API key</option>
        </select>
      </label>

      {#if settings.auth.mode === 'bearer'}
        <label class="field">
          <span class="label">Token</span>
          <input
            type="password"
            class="input"
            value={settings.auth.token ?? ''}
            placeholder="Bearer token or {'{{token}}'}"
            oninput={(e) => onChange({ ...settings, auth: { ...settings.auth, token: e.currentTarget.value } })}
          />
        </label>
      {:else if settings.auth.mode === 'basic'}
        <label class="field">
          <span class="label">Username</span>
          <input
            type="text"
            class="input"
            value={settings.auth.username ?? ''}
            oninput={(e) => onChange({ ...settings, auth: { ...settings.auth, username: e.currentTarget.value } })}
          />
        </label>
        <label class="field">
          <span class="label">Password</span>
          <input
            type="password"
            class="input"
            value={settings.auth.password ?? ''}
            oninput={(e) => onChange({ ...settings, auth: { ...settings.auth, password: e.currentTarget.value } })}
          />
        </label>
      {:else if settings.auth.mode === 'api-key'}
        <label class="field">
          <span class="label">Header name</span>
          <input
            type="text"
            class="input"
            value={settings.auth.apiKeyHeader ?? 'X-API-Key'}
            oninput={(e) => onChange({ ...settings, auth: { ...settings.auth, apiKeyHeader: e.currentTarget.value } })}
          />
        </label>
        <label class="field">
          <span class="label">API key value</span>
          <input
            type="password"
            class="input"
            value={settings.auth.apiKeyValue ?? ''}
            oninput={(e) => onChange({ ...settings, auth: { ...settings.auth, apiKeyValue: e.currentTarget.value } })}
          />
        </label>
      {/if}
    </div>
  {:else}
    <div class="section">
      <div class="desc-toolbar">
        <button type="button" class="btn" aria-pressed={!previewDesc} onclick={() => (previewDesc = false)}>
          Edit
        </button>
        <button type="button" class="btn" aria-pressed={previewDesc} onclick={() => (previewDesc = true)}>
          Preview
        </button>
      </div>
      {#if previewDesc}
        <div class="desc-preview">
          <MarkdownDescription content={settings.description} />
        </div>
      {:else}
        <textarea
          class="textarea"
          rows="6"
          value={settings.description}
          placeholder="Markdown description..."
          oninput={(e) => onChange({ ...settings, description: e.currentTarget.value })}
        ></textarea>
      {/if}
    </div>
  {/if}
</section>

<style>
  .shared-panel {
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    padding: var(--space-4);
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    color: var(--fg);
  }

  .panel-header {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }

  .panel-title {
    margin: 0;
    font-size: var(--text-base);
    font-weight: var(--weight-semibold);
  }

  .scope-tag {
    font-size: var(--text-2xs);
    text-transform: uppercase;
    letter-spacing: var(--tracking-label);
    color: var(--meta);
    border: 1px solid var(--border-soft);
    border-radius: var(--radius-pill);
    padding: 2px var(--space-2);
  }

  .tabs {
    display: flex;
    gap: var(--space-1);
    border-bottom: 1px solid var(--border-soft);
    padding-bottom: var(--space-2);
  }

  .tabs button {
    background: transparent;
    border: 1px solid transparent;
    border-radius: var(--radius-sm);
    color: var(--muted);
    font-size: var(--text-xs);
    padding: var(--space-1) var(--space-2);
    cursor: pointer;
  }

  .tabs button.active {
    background: var(--sel);
    color: var(--accent-fg);
    border-color: var(--border-soft);
  }

  .section {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .kv-table {
    width: 100%;
    border-collapse: collapse;
    font-size: var(--text-xs);
  }

  .kv-table th {
    text-align: left;
    color: var(--meta);
    font-weight: var(--weight-medium);
    padding: var(--space-1);
  }

  .kv-table td {
    padding: var(--space-1);
  }

  .input,
  .textarea {
    width: 100%;
    background: var(--bg);
    color: var(--fg);
    border: 1px solid var(--border-control);
    border-radius: var(--radius-sm);
    padding: var(--space-1) var(--space-2);
    font-size: var(--text-xs);
    font-family: var(--font-mono);
    box-sizing: border-box;
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }

  .label {
    font-size: var(--text-xs);
    color: var(--muted);
  }

  .btn {
    align-self: flex-start;
    height: 28px;
    padding: 0 var(--space-2);
    border-radius: var(--radius-sm);
    border: 1px solid var(--btn-border);
    background: var(--btn-bg);
    color: var(--btn-fg);
    font-size: var(--text-xs);
    cursor: pointer;
  }

  .btn-icon {
    background: transparent;
    border: none;
    color: var(--muted);
    cursor: pointer;
    font-size: var(--text-sm);
  }

  .desc-toolbar {
    display: flex;
    gap: var(--space-2);
  }

  .desc-preview {
    background: var(--bg);
    border: 1px solid var(--border-soft);
    border-radius: var(--radius-sm);
    padding: var(--space-3);
  }
</style>
