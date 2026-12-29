<script lang="ts">
  import { openFocus, trapTab } from '../../components/dialog';
  import { t } from '../../i18n/i18n.svelte';
  import * as ipc from '../../ipc';
  import type { SignatureKeyMetaDto } from '../../ipc';

  interface Props {
    open: boolean;
    initialKeyName?: string;
    onImported: (meta: SignatureKeyMetaDto) => void;
    onClose: () => void;
  }

  let { open, initialKeyName = '', onImported, onClose }: Props = $props();

  let dialogEl = $state<HTMLDivElement | null>(null);
  let keyName = $state('');
  let pemText = $state('');
  let passphrase = $state('');
  let selectedFilePath = $state<string | null>(null);
  let busy = $state(false);
  let error = $state<string | null>(null);
  let importedMeta = $state<SignatureKeyMetaDto | null>(null);

  $effect(() => {
    if (!open) return;
    keyName = initialKeyName;
    pemText = '';
    passphrase = '';
    selectedFilePath = null;
    error = null;
    importedMeta = null;
  });

  $effect(() => {
    if (!open || !dialogEl) return;
    const restore = openFocus(dialogEl, '[data-testid="pem-key-name-input"]');
    return () => {
      restore();
    };
  });

  function handleKeydown(event: KeyboardEvent): void {
    if (event.key === 'Escape') {
      event.preventDefault();
      handleClose();
      return;
    }
    if (dialogEl) {
      trapTab(dialogEl, event);
    }
  }

  function handleClose(): void {
    // Wipe sensitive inputs before closing.
    pemText = '';
    passphrase = '';
    onClose();
  }

  async function pickPemFile(): Promise<void> {
    error = null;
    try {
      const picked = await ipc.hostPickFile(t('signature.pemPickTitle'), [
        { name: 'PEM Private Key', extensions: ['pem', 'key'] },
      ]);
      if (!picked) return;
      selectedFilePath = picked;
      if (!keyName.trim()) {
        const stem = picked
          .split(/[/\\]/)
          .pop()
          ?.replace(/\.[^.]+$/, '')
          .replace(/[^A-Za-z0-9_-]+/g, '_');
        if (stem) keyName = stem;
      }
      if (picked.includes('-----BEGIN')) {
        pemText = picked;
      }
    } catch (e) {
      error = ipc.normalize(e).message;
    }
  }

  async function submitImport(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    if (busy || !keyName.trim() || !pemText.trim()) return;
    busy = true;
    error = null;
    try {
      const meta = await ipc.signatureKeyImport(
        keyName.trim(),
        pemText,
        passphrase.trim() ? passphrase : null,
      );
      // Immediately clear raw PEM & passphrase from memory; keep only fingerprint metadata.
      pemText = '';
      passphrase = '';
      importedMeta = meta;
      onImported(meta);
    } catch (e) {
      error = ipc.normalize(e).message;
    } finally {
      busy = false;
    }
  }
</script>

{#if open}
  <div class="sig-modal-backdrop" role="presentation">
    <div
      bind:this={dialogEl}
      class="sig-modal"
      role="dialog"
      aria-modal="true"
      aria-labelledby="pem-import-title"
      tabindex="-1"
      data-testid="pem-import-dialog"
      onkeydown={handleKeydown}
    >
      <h3 id="pem-import-title" class="sig-modal-title">{t('signature.pemDialogTitle')}</h3>

      {#if importedMeta}
        <div class="sig-import-result" data-testid="pem-import-result">
          <p class="sig-modal-desc">{t('signature.pemImportedSuccess')}</p>
          <div class="sig-fingerprint-box mono" data-testid="pem-imported-fingerprint">
            {importedMeta.sha256FingerprintHex}
          </div>
          <p class="sig-meta">
            {t('signature.secretNameLabel')}: <strong class="mono">{importedMeta.secretRef.name}</strong>
          </p>
          <div class="sig-modal-actions">
            <button
              type="button"
              class="sig-btn sig-btn-pri"
              data-testid="pem-import-done"
              onclick={handleClose}
            >
              {t('signature.pemClose')}
            </button>
          </div>
        </div>
      {:else}
        <form class="sig-modal-form" onsubmit={submitImport}>
          <label class="sig-field">
            <span class="sig-label">{t('signature.pemKeyNameLabel')}</span>
            <input
              type="text"
              class="sig-input mono"
              bind:value={keyName}
              placeholder="bi_snap_private_key"
              aria-label={t('signature.pemKeyNameLabel')}
              data-testid="pem-key-name-input"
              required
              disabled={busy}
            />
          </label>

          <div class="sig-pick-row">
            <button
              type="button"
              class="sig-btn"
              data-testid="pem-pick-file-btn"
              disabled={busy}
              onclick={pickPemFile}
            >
              {t('signature.pemPickFile')}
            </button>
            {#if selectedFilePath}
              <span class="sig-meta mono" data-testid="pem-selected-file">
                {t('signature.pemFileSelected', { path: selectedFilePath })}
              </span>
            {/if}
          </div>

          <label class="sig-field">
            <span class="sig-label">{t('signature.pemContentLabel')}</span>
            <textarea
              class="sig-input mono"
              rows="6"
              bind:value={pemText}
              placeholder={t('signature.pemContentPlaceholder')}
              aria-label={t('signature.pemContentLabel')}
              data-testid="pem-content-input"
              required
              disabled={busy}
            ></textarea>
          </label>

          <label class="sig-field">
            <span class="sig-label">{t('signature.pemPassphraseLabel')}</span>
            <input
              type="password"
              class="sig-input"
              bind:value={passphrase}
              autocomplete="off"
              aria-label={t('signature.pemPassphraseLabel')}
              data-testid="pem-passphrase-input"
              disabled={busy}
            />
          </label>

          {#if error}
            <div class="sig-error" role="alert" data-testid="pem-import-error">{error}</div>
          {/if}

          <div class="sig-modal-actions">
            <button
              type="button"
              class="sig-btn"
              data-testid="pem-import-cancel"
              disabled={busy}
              onclick={handleClose}
            >
              {t('signature.pemCancel')}
            </button>
            <button
              type="submit"
              class="sig-btn sig-btn-pri"
              data-testid="pem-import-submit"
              disabled={busy || !keyName.trim() || !pemText.trim()}
            >
              {busy ? t('signature.pemImporting') : t('signature.pemImportSubmit')}
            </button>
          </div>
        </form>
      {/if}
    </div>
  </div>
{/if}

<style>
  .sig-modal-backdrop {
    position: fixed;
    inset: 0;
    z-index: 60;
    background: rgba(0, 0, 0, 0.45);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: var(--space-4);
  }
  .sig-modal {
    width: min(520px, 100%);
    background: var(--panel);
    color: var(--fg);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    padding: var(--space-4);
    display: grid;
    gap: var(--space-3);
  }
  .sig-modal-title {
    margin: 0;
    font-size: var(--text-md, 1rem);
  }
  .sig-modal-desc,
  .sig-meta {
    margin: 0;
    font-size: var(--text-xs);
    color: var(--muted);
  }
  .sig-modal-form,
  .sig-import-result {
    display: grid;
    gap: var(--space-3);
  }
  .sig-field {
    display: grid;
    gap: var(--space-1);
  }
  .sig-label {
    font-size: var(--text-xs);
    color: var(--muted);
  }
  .sig-input {
    width: 100%;
    padding: var(--space-1) var(--space-2);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--bg);
    color: var(--fg);
    font-size: var(--text-xs);
    box-sizing: border-box;
  }
  .sig-pick-row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
  }
  .sig-fingerprint-box {
    padding: var(--space-2);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--bg);
    font-size: var(--text-xs);
    word-break: break-all;
  }
  .sig-error {
    padding: var(--space-2);
    border-radius: var(--radius-sm);
    border: 1px solid var(--err);
    color: var(--err);
    font-size: var(--text-xs);
  }
  .sig-modal-actions {
    display: flex;
    justify-content: flex-end;
    gap: var(--space-2);
  }
  .sig-btn {
    padding: var(--space-1) var(--space-3);
    border: 1px solid var(--btn-border, var(--border));
    border-radius: var(--radius-sm);
    background: var(--btn-bg, var(--panel));
    color: var(--btn-fg, var(--fg));
    font-size: var(--text-xs);
    cursor: pointer;
  }
  .sig-btn-pri {
    background: var(--accent);
    color: var(--accent-fg, #fff);
    border-color: var(--accent);
  }
</style>
