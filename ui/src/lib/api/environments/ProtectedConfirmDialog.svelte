<script lang="ts">
  import { isMutatingMethod } from './types';

  interface Props {
    open: boolean;
    environmentName: string;
    method: string;
    url: string;
    onConfirm: () => void;
    onCancel: () => void;
  }

  let { open, environmentName, method, url, onConfirm, onCancel }: Props = $props();

  let shouldBlock = $derived(open && isMutatingMethod(method));

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.preventDefault();
      onCancel();
    }
  }
</script>

{#if shouldBlock}
  <div
    class="scrim"
    role="dialog"
    aria-modal="true"
    aria-labelledby="protected-confirm-title"
    data-testid="protected-confirm-dialog"
    tabindex="-1"
    onkeydown={handleKeydown}
  >
    <div class="dialog">
      <h2 id="protected-confirm-title" class="title">
        Confirm {method.toUpperCase()} to protected environment
      </h2>
      <p class="body">
        You are about to send a mutating <strong>{method.toUpperCase()}</strong> request to protected environment
        <strong>{environmentName}</strong>:
      </p>
      <code class="url-box" data-testid="protected-confirm-url">{url}</code>
      <div class="actions">
        <button type="button" class="btn" data-testid="protected-cancel-btn" onclick={onCancel}>
          Cancel
        </button>
        <button type="button" class="btn danger" data-testid="protected-confirm-btn" onclick={onConfirm}>
          Send {method.toUpperCase()}
        </button>
      </div>
    </div>
  </div>
{/if}

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: var(--z-overlay);
    background: var(--scrim);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: var(--space-4);
  }

  .dialog {
    width: min(var(--dialog-w), 100%);
    background: var(--panel);
    color: var(--fg);
    border: 1px solid var(--danger);
    border-radius: var(--radius-lg);
    box-shadow: var(--elev-overlay);
    padding: var(--space-5);
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .title {
    margin: 0;
    font-size: var(--text-base);
    font-weight: var(--weight-semibold);
    color: var(--danger);
  }

  .body {
    margin: 0;
    font-size: var(--text-sm);
    color: var(--fg-2);
  }

  .url-box {
    display: block;
    font-family: var(--font-mono);
    font-size: var(--text-xs);
    background: var(--bg);
    border: 1px solid var(--border-soft);
    border-radius: var(--radius-sm);
    padding: var(--space-2);
    word-break: break-all;
  }

  .actions {
    display: flex;
    justify-content: flex-end;
    gap: var(--space-2);
  }

  .btn {
    height: var(--control-h);
    padding: 0 var(--space-3);
    border-radius: var(--radius-sm);
    border: 1px solid var(--btn-border);
    background: var(--btn-bg);
    color: var(--btn-fg);
    font-size: var(--text-sm);
    cursor: pointer;
  }

  .btn.danger {
    background: var(--danger);
    border-color: var(--danger);
    color: var(--accent-on);
  }
</style>
