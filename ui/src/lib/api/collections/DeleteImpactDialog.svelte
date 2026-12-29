<script lang="ts">
  interface Props {
    open: boolean;
    targetName: string;
    targetKind: 'collection' | 'folder' | 'request';
    folderCount: number;
    requestCount: number;
    onConfirm: () => void;
    onCancel: () => void;
  }

  let {
    open,
    targetName,
    targetKind,
    folderCount,
    requestCount,
    onConfirm,
    onCancel,
  }: Props = $props();

  let folderLabel = $derived(folderCount === 1 ? '1 folder' : `${folderCount} folders`);
  let requestLabel = $derived(requestCount === 1 ? '1 request' : `${requestCount} requests`);

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.preventDefault();
      onCancel();
    }
  }
</script>

{#if open}
  <div
    class="scrim"
    role="dialog"
    aria-modal="true"
    aria-labelledby="delete-impact-title"
    data-testid="delete-impact-dialog"
    tabindex="-1"
    onkeydown={handleKeydown}
  >
    <div class="dialog">
      <h2 id="delete-impact-title" class="title">Delete {targetKind} "{targetName}"?</h2>
      <p class="impact" data-testid="delete-impact-summary">
        This will permanently remove <strong>{folderLabel}, {requestLabel}</strong>.
      </p>
      <div class="actions">
        <button type="button" class="btn" data-testid="delete-cancel-btn" onclick={onCancel}>
          Cancel
        </button>
        <button type="button" class="btn danger" data-testid="delete-confirm-btn" onclick={onConfirm}>
          Delete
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
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    box-shadow: var(--elev-overlay);
    padding: var(--space-5);
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  .title {
    margin: 0;
    font-size: var(--text-base);
    font-weight: var(--weight-semibold);
  }

  .impact {
    margin: 0;
    font-size: var(--text-sm);
    color: var(--fg-2);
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

  .btn:hover {
    background: var(--btn-bg-hover);
  }

  .btn.danger {
    background: var(--danger);
    border-color: var(--danger);
    color: var(--accent-on);
  }
</style>
