<script lang="ts">
  interface Props {
    open: boolean;
    itemName: string;
    dirtyCount?: number;
    onSave: () => void;
    onDiscard: () => void;
    onCancel: () => void;
  }

  let { open, itemName, dirtyCount = 1, onSave, onDiscard, onCancel }: Props = $props();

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
    aria-labelledby="close-guard-title"
    data-testid="close-guard-dialog"
    tabindex="-1"
    onkeydown={handleKeydown}
  >
    <div class="dialog">
      <h2 id="close-guard-title" class="title">Unsaved changes</h2>
      <p class="body">
        {#if dirtyCount > 1}
          You have {dirtyCount} unsaved requests including <strong>{itemName}</strong>. Save before closing?
        {:else}
          <strong>{itemName}</strong> has unsaved changes. Save before closing?
        {/if}
      </p>
      <div class="actions">
        <button type="button" class="btn" data-testid="close-guard-cancel" onclick={onCancel}>
          Cancel
        </button>
        <button type="button" class="btn danger" data-testid="close-guard-discard" onclick={onDiscard}>
          Discard
        </button>
        <button type="button" class="btn primary" data-testid="close-guard-save" onclick={onSave}>
          Save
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

  .body {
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

  .btn.primary {
    background: var(--btn-pri-bg);
    border-color: var(--btn-pri-bg);
    color: var(--btn-pri-fg);
  }

  .btn.danger {
    color: var(--danger);
    border-color: var(--danger);
  }
</style>
