<script lang="ts">
  import InheritanceBadge from '../collections/InheritanceBadge.svelte';
  import type {
    ApiKeyPlacement,
    AuthConfig,
    AuthType,
    BasicAuthCharset,
  } from './types';

  interface Props {
    auth: AuthConfig;
    inheritedFrom?: string;
    inheritedSourceKind?: 'collection' | 'folder';
    onChange: (next: AuthConfig) => void;
  }

  let {
    auth,
    inheritedFrom,
    inheritedSourceKind = 'collection',
    onChange,
  }: Props = $props();

  let showBasicPassword = $state(false);
  let showBearerToken = $state(false);
  let showApiKeyValue = $state(false);

  function setType(type: AuthType): void {
    onChange({ ...auth, type });
  }
</script>

<div class="auth-tab" data-testid="auth-tab">
  <div class="auth-header">
    <label class="field-label">
      Auth Type
      <select
        class="auth-select"
        data-testid="auth-type-select"
        value={auth.type}
        onchange={(e) => setType(e.currentTarget.value as AuthType)}
      >
        <option value="inherit">Inherit</option>
        <option value="none">None</option>
        <option value="basic">Basic</option>
        <option value="bearer">Bearer</option>
        <option value="api-key">API Key</option>
      </select>
    </label>

    {#if inheritedFrom}
      <InheritanceBadge
        sourceName={inheritedFrom}
        sourceKind={inheritedSourceKind}
        overridden={auth.type !== 'inherit'}
        onRevert={() => setType('inherit')}
      />
    {/if}
  </div>

  {#if auth.type === 'inherit'}
    <p class="auth-hint" data-testid="auth-inherit-hint">
      {#if inheritedFrom}
        Using authentication inherited from {inheritedFrom}.
      {:else}
        Using authentication inherited from parent folder or collection.
      {/if}
    </p>
  {:else if auth.type === 'none'}
    <p class="auth-hint" data-testid="auth-none-hint">
      No authentication will be attached to this request.
    </p>
  {:else if auth.type === 'basic'}
    <div class="auth-grid" data-testid="auth-basic-fields">
      <label class="field-label">
        Username
        <input
          type="text"
          class="auth-input"
          data-testid="auth-basic-username"
          value={auth.basic.username}
          oninput={(e) =>
            onChange({
              ...auth,
              basic: { ...auth.basic, username: e.currentTarget.value },
            })}
        />
      </label>

      <label class="field-label">
        Password
        <span class="secret-row">
          <input
            type={showBasicPassword ? 'text' : 'password'}
            class="auth-input"
            data-testid="auth-basic-password"
            value={auth.basic.password}
            oninput={(e) =>
              onChange({
                ...auth,
                basic: { ...auth.basic, password: e.currentTarget.value },
              })}
          />
          <button
            type="button"
            class="reveal-btn"
            data-testid="auth-basic-password-toggle"
            aria-pressed={showBasicPassword}
            onclick={() => (showBasicPassword = !showBasicPassword)}
          >
            {showBasicPassword ? 'Hide' : 'Show'}
          </button>
        </span>
      </label>

      <label class="field-label">
        Charset
        <select
          class="auth-select"
          data-testid="auth-basic-charset"
          value={auth.basic.charset}
          onchange={(e) =>
            onChange({
              ...auth,
              basic: {
                ...auth.basic,
                charset: e.currentTarget.value as BasicAuthCharset,
              },
            })}
        >
          <option value="utf-8">UTF-8</option>
          <option value="iso-8859-1">Latin-1 (ISO-8859-1)</option>
        </select>
      </label>
    </div>
  {:else if auth.type === 'bearer'}
    <div class="auth-grid" data-testid="auth-bearer-fields">
      <label class="field-label">
        Token
        <span class="secret-row">
          <input
            type={showBearerToken ? 'text' : 'password'}
            class="auth-input"
            data-testid="auth-bearer-token"
            value={auth.bearer.token}
            oninput={(e) =>
              onChange({
                ...auth,
                bearer: { ...auth.bearer, token: e.currentTarget.value },
              })}
          />
          <button
            type="button"
            class="reveal-btn"
            data-testid="auth-bearer-token-toggle"
            aria-pressed={showBearerToken}
            onclick={() => (showBearerToken = !showBearerToken)}
          >
            {showBearerToken ? 'Hide' : 'Show'}
          </button>
        </span>
      </label>

      <label class="field-label">
        Prefix
        <input
          type="text"
          class="auth-input"
          data-testid="auth-bearer-prefix"
          placeholder="Bearer"
          value={auth.bearer.prefix}
          oninput={(e) =>
            onChange({
              ...auth,
              bearer: { ...auth.bearer, prefix: e.currentTarget.value },
            })}
        />
      </label>
    </div>
  {:else if auth.type === 'api-key'}
    <div class="auth-grid" data-testid="auth-apikey-fields">
      <label class="field-label">
        Key Name
        <input
          type="text"
          class="auth-input"
          data-testid="auth-apikey-key"
          placeholder="X-API-Key"
          value={auth.apiKey.key}
          oninput={(e) =>
            onChange({
              ...auth,
              apiKey: { ...auth.apiKey, key: e.currentTarget.value },
            })}
        />
      </label>

      <label class="field-label">
        Value
        <span class="secret-row">
          <input
            type={showApiKeyValue ? 'text' : 'password'}
            class="auth-input"
            data-testid="auth-apikey-value"
            value={auth.apiKey.value}
            oninput={(e) =>
              onChange({
                ...auth,
                apiKey: { ...auth.apiKey, value: e.currentTarget.value },
              })}
          />
          <button
            type="button"
            class="reveal-btn"
            data-testid="auth-apikey-value-toggle"
            aria-pressed={showApiKeyValue}
            onclick={() => (showApiKeyValue = !showApiKeyValue)}
          >
            {showApiKeyValue ? 'Hide' : 'Show'}
          </button>
        </span>
      </label>

      <label class="field-label">
        Add to
        <select
          class="auth-select"
          data-testid="auth-apikey-placement"
          value={auth.apiKey.placement}
          onchange={(e) =>
            onChange({
              ...auth,
              apiKey: {
                ...auth.apiKey,
                placement: e.currentTarget.value as ApiKeyPlacement,
              },
            })}
        >
          <option value="header">Header</option>
          <option value="query">Query</option>
          <option value="cookie">Cookie</option>
        </select>
      </label>
    </div>
  {/if}
</div>

<style>
  .auth-tab {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .auth-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: var(--space-2);
  }

  .auth-grid {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    max-width: 480px;
  }

  .field-label {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    font-size: var(--text-xs);
    color: var(--muted);
  }

  .auth-input,
  .auth-select {
    height: var(--control-h);
    background: var(--surface);
    color: var(--fg);
    border: 1px solid var(--border-control);
    border-radius: var(--radius-sm);
    padding: 0 var(--space-2);
    font-family: var(--font-mono);
    font-size: var(--text-xs);
  }

  .secret-row {
    display: flex;
    gap: var(--space-1);
  }

  .secret-row .auth-input {
    flex: 1;
    min-width: 0;
  }

  .reveal-btn {
    background: var(--btn-bg);
    color: var(--btn-fg);
    border: 1px solid var(--btn-border);
    border-radius: var(--radius-sm);
    padding: 0 var(--space-2);
    font-size: var(--text-xs);
    cursor: pointer;
  }

  .reveal-btn:hover {
    background: var(--btn-bg-hover);
  }

  .auth-hint {
    margin: 0;
    color: var(--meta);
    font-size: var(--text-xs);
  }
</style>
