<script lang="ts">
  export type VaultDialogMode = 'setup' | 'unlock' | 'backup' | 'restore';

  interface Props {
    open: boolean;
    mode: VaultDialogMode;
    busy?: boolean;
    error?: string | null;
    onSubmit: (passphrase: string) => void;
    onCancel: () => void;
  }

  let {
    open,
    mode,
    busy = false,
    error = null,
    onSubmit,
    onCancel,
  }: Props = $props();

  const MIN_PASSPHRASE_LENGTH = 8;

  const MODE_META: Record<
    VaultDialogMode,
    { title: string; submitLabel: string; requireConfirm: boolean }
  > = {
    setup: {
      title: 'Set up secrets vault',
      submitLabel: 'Create vault',
      requireConfirm: true,
    },
    unlock: {
      title: 'Unlock secrets vault',
      submitLabel: 'Unlock',
      requireConfirm: false,
    },
    backup: {
      title: 'Export encrypted backup',
      submitLabel: 'Export backup',
      requireConfirm: true,
    },
    restore: {
      title: 'Restore encrypted backup',
      submitLabel: 'Restore backup',
      requireConfirm: false,
    },
  };

  let passphrase = $state('');
  let confirmPassphrase = $state('');
  let showPassphrase = $state(false);
  let validationError = $state<string | null>(null);

  let meta = $derived(MODE_META[mode]);
  let displayError = $derived(validationError ?? error);

  function validate(): string | null {
    if (passphrase.length < MIN_PASSPHRASE_LENGTH) {
      return `Passphrase must be at least ${MIN_PASSPHRASE_LENGTH} characters.`;
    }
    if (meta.requireConfirm && passphrase !== confirmPassphrase) {
      return 'Passphrases do not match.';
    }
    return null;
  }

  function handleSubmit(e: SubmitEvent): void {
    e.preventDefault();
    const err = validate();
    if (err) {
      validationError = err;
      return;
    }
    validationError = null;
    onSubmit(passphrase);
  }

  function handleKeydown(e: KeyboardEvent): void {
    if (e.key === 'Escape' && !busy) {
      e.preventDefault();
      onCancel();
    }
  }
</script>

{#if open}
  <div class="scrim" data-testid="vault-dialog-scrim">
    <div
      class="dialog"
      role="dialog"
      aria-modal="true"
      aria-labelledby="vault-dialog-title"
      data-testid="vault-dialog"
      data-mode={mode}
      tabindex="-1"
      onkeydown={handleKeydown}
    >
      <h2 id="vault-dialog-title" class="title">{meta.title}</h2>

      <form class="form" onsubmit={handleSubmit}>
        <label class="field">
          <span class="label">Passphrase</span>
          <div class="input-row">
            <input
              type={showPassphrase ? 'text' : 'password'}
              class="input"
              bind:value={passphrase}
              oninput={() => {
                validationError = null;
              }}
              autocomplete={meta.requireConfirm ? 'new-password' : 'current-password'}
              disabled={busy}
              data-testid="vault-passphrase-input"
            />
            <button
              type="button"
              class="toggle-btn"
              aria-pressed={showPassphrase}
              data-testid="vault-toggle-mask"
              onclick={() => {
                showPassphrase = !showPassphrase;
              }}
            >
              {showPassphrase ? 'Hide' : 'Show'}
            </button>
          </div>
        </label>

        {#if meta.requireConfirm}
          <label class="field">
            <span class="label">Confirm passphrase</span>
            <input
              type={showPassphrase ? 'text' : 'password'}
              class="input"
              bind:value={confirmPassphrase}
              oninput={() => {
                validationError = null;
              }}
              autocomplete="new-password"
              disabled={busy}
              data-testid="vault-confirm-input"
            />
          </label>
        {/if}

        {#if displayError}
          <p class="error" role="alert" data-testid="vault-error">{displayError}</p>
        {/if}

        <div class="actions">
          <button
            type="button"
            class="btn"
            disabled={busy}
            data-testid="vault-cancel-btn"
            onclick={onCancel}
          >
            Cancel
          </button>
          <button
            type="submit"
            class="btn pri"
            disabled={busy}
            data-testid="vault-submit-btn"
          >
            {meta.submitLabel}
          </button>
        </div>
      </form>
    </div>
  </div>
{/if}

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: var(--z-overlay);
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--scrim);
  }

  .dialog {
    width: min(var(--dialog-w), calc(100vw - var(--space-8)));
    padding: var(--space-5);
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    box-shadow: var(--elev-overlay);
    color: var(--fg);
  }

  .title {
    margin: 0 0 var(--space-4);
    font-size: var(--text-base);
    font-weight: var(--weight-semibold);
  }

  .form {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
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

  .input-row {
    display: flex;
    gap: var(--space-2);
  }

  .input {
    flex: 1;
    height: var(--control-h);
    padding: 0 var(--space-3);
    border: 1px solid var(--border-control);
    border-radius: var(--radius-sm);
    background: var(--surface);
    color: var(--fg);
    font-size: var(--text-sm);
  }

  .input:focus {
    outline: none;
    box-shadow: var(--focus-ring);
  }

  .toggle-btn,
  .btn {
    height: var(--control-h);
    padding: 0 var(--space-3);
    border: 1px solid var(--btn-border);
    border-radius: var(--radius-sm);
    background: var(--btn-bg);
    color: var(--btn-fg);
    font-size: var(--text-xs);
    cursor: pointer;
  }

  .toggle-btn:hover,
  .btn:hover:not(:disabled) {
    background: var(--btn-bg-hover);
  }

  .btn.pri {
    border-color: transparent;
    background: var(--btn-pri-bg);
    color: var(--btn-pri-fg);
  }

  .btn.pri:hover:not(:disabled) {
    background: var(--btn-pri-bg-hover);
  }

  .error {
    margin: 0;
    padding: var(--space-2) var(--space-3);
    border-radius: var(--radius-sm);
    background: var(--status-failed-bg);
    color: var(--danger);
    font-size: var(--text-xs);
  }

  .actions {
    display: flex;
    justify-content: flex-end;
    gap: var(--space-2);
    margin-top: var(--space-2);
  }
</style>
