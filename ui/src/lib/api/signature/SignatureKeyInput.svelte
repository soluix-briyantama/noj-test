<script lang="ts">
  import { t } from '../../i18n/i18n.svelte';
  import type { SecretRef } from './types';

  interface Props {
    secretRef: SecretRef;
    mode: 'hmac' | 'rsa';
    secretNames?: string[];
    fingerprint?: string | null;
    disabled?: boolean;
    onChange: (next: SecretRef) => void;
    onOpenPemImport?: (() => void) | undefined;
  }

  let {
    secretRef,
    mode,
    secretNames = [],
    fingerprint = null,
    disabled = false,
    onChange,
    onOpenPemImport,
  }: Props = $props();

  const datalistId = `sig-secret-names-${Math.random().toString(36).slice(2, 8)}`;

  function handleNameInput(event: Event): void {
    const name = (event.currentTarget as HTMLInputElement).value;
    onChange({ ...secretRef, name });
  }

  function handleScopeInput(event: Event): void {
    const raw = (event.currentTarget as HTMLInputElement).value.trim();
    const next: SecretRef = { name: secretRef.name };
    if (raw) next.scope = raw;
    onChange(next);
  }
</script>

<div class="sig-key-input" data-testid="sig-key-input">
  <div class="sig-key-row">
    <label class="sig-field">
      <span class="sig-label">{t('signature.secretNameLabel')}</span>
      <input
        type="text"
        class="sig-input mono"
        list={datalistId}
        value={secretRef.name}
        placeholder={mode === 'rsa' ? 'bi_snap_private_key' : 'signing_secret'}
        aria-label={t('signature.secretNameLabel')}
        data-testid="sig-secret-name"
        {disabled}
        oninput={handleNameInput}
      />
    </label>

    <label class="sig-field sig-scope-field">
      <span class="sig-label">{t('signature.secretScopeLabel')}</span>
      <input
        type="text"
        class="sig-input mono"
        value={secretRef.scope ?? ''}
        placeholder={mode === 'rsa' ? 'sig' : 'env'}
        aria-label={t('signature.secretScopeLabel')}
        data-testid="sig-secret-scope"
        {disabled}
        oninput={handleScopeInput}
      />
    </label>

    {#if mode === 'rsa' && onOpenPemImport}
      <div class="sig-pem-action">
        <button
          type="button"
          class="sig-btn"
          data-testid="sig-import-pem-btn"
          {disabled}
          onclick={onOpenPemImport}
        >
          {t('signature.importPemButton')}
        </button>
      </div>
    {/if}
  </div>

  <datalist id={datalistId}>
    {#each secretNames as name (name)}
      <option value={name}></option>
    {/each}
  </datalist>

  <div class="sig-key-meta">
    <span class="sig-masked-badge" data-testid="sig-secret-masked-notice">
      •••••••• {t('signature.secretVaultNotice')}
    </span>
    {#if mode === 'rsa' && fingerprint}
      <span class="sig-fingerprint mono" data-testid="sig-rsa-fingerprint">
        {t('signature.pemFingerprintLabel')}: {fingerprint}
      </span>
    {/if}
  </div>
</div>

<style>
  .sig-key-input {
    display: grid;
    gap: var(--space-2);
  }
  .sig-key-row {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    align-items: flex-end;
  }
  .sig-field {
    display: grid;
    gap: var(--space-1);
    flex: 1 1 180px;
  }
  .sig-scope-field {
    flex: 0 1 120px;
  }
  .sig-label {
    font-size: var(--text-xs);
    color: var(--muted);
  }
  .sig-input {
    padding: var(--space-1) var(--space-2);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--bg);
    color: var(--fg);
    font-size: var(--text-xs);
  }
  .sig-pem-action {
    display: flex;
    align-items: flex-end;
  }
  .sig-btn {
    padding: var(--space-1) var(--space-2);
    border: 1px solid var(--btn-border, var(--border));
    border-radius: var(--radius-sm);
    background: var(--btn-bg, var(--panel));
    color: var(--btn-fg, var(--fg));
    font-size: var(--text-xs);
    cursor: pointer;
  }
  .sig-btn:hover:not(:disabled) {
    background: var(--btn-bg-hover, var(--sel));
  }
  .sig-key-meta {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-3);
    font-size: var(--text-xs);
    color: var(--muted);
  }
  .sig-fingerprint {
    color: var(--fg);
    word-break: break-all;
  }
</style>
