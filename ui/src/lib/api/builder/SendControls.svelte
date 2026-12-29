<script lang="ts">
  interface Props {
    inFlight: boolean;
    elapsedMs?: number;
    disabled?: boolean;
    unresolvedVariables?: readonly string[];
    onSend: () => void;
    onCancel: () => void;
  }

  let {
    inFlight,
    elapsedMs = 0,
    disabled = false,
    unresolvedVariables = [],
    onSend,
    onCancel,
  }: Props = $props();

  let dialogOpen = $state(false);

  function handleSendClick(): void {
    if (disabled || inFlight) return;
    if (unresolvedVariables.length > 0) {
      dialogOpen = true;
      return;
    }
    onSend();
  }

  function confirmSendAnyway(): void {
    dialogOpen = false;
    onSend();
  }

  function closeDialog(): void {
    dialogOpen = false;
  }
</script>

<div class="send-controls" data-testid="send-controls">
  {#if inFlight}
    <div class="inflight-group" data-testid="inflight-group">
      <span class="spinner" aria-hidden="true" data-testid="send-spinner"></span>
      <span class="elapsed" data-testid="elapsed-ms">{elapsedMs} ms</span>
      <button
        type="button"
        class="cancel-btn"
        data-testid="cancel-btn"
        onclick={onCancel}
      >
        Cancel
      </button>
    </div>
  {:else}
    <button
      type="button"
      class="send-btn"
      data-testid="send-btn"
      {disabled}
      onclick={handleSendClick}
    >
      Send
    </button>
  {/if}

  {#if dialogOpen}
    <div class="dialog-backdrop" data-testid="unresolved-dialog-backdrop">
      <div
        class="dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="unresolved-dialog-title"
        data-testid="unresolved-dialog"
      >
        <h3 id="unresolved-dialog-title" class="dialog-title">Unresolved placeholders</h3>
        <p class="dialog-body">
          The following variables are not defined in the active environment:
        </p>
        <ul class="unresolved-list" data-testid="unresolved-dialog-list">
          {#each unresolvedVariables as name (name)}
            <li><code>{`{{${name}}}`}</code></li>
          {/each}
        </ul>
        <div class="dialog-actions">
          <button
            type="button"
            class="cancel-btn"
            data-testid="dialog-cancel-btn"
            onclick={closeDialog}
          >
            Cancel
          </button>
          <button
            type="button"
            class="send-btn"
            data-testid="send-anyway-btn"
            onclick={confirmSendAnyway}
          >
            Send anyway
          </button>
        </div>
      </div>
    </div>
  {/if}
</div>

<style>
  .send-controls {
    display: inline-flex;
    align-items: center;
  }

  .inflight-group {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
  }

  .spinner {
    width: 14px;
    height: 14px;
    border: 2px solid var(--border-control);
    border-top-color: var(--accent-fg);
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
  }

  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }

  .elapsed {
    font-family: var(--font-mono);
    font-size: var(--text-xs);
    color: var(--muted);
    min-width: 52px;
  }

  .send-btn {
    height: var(--control-h);
    background: var(--btn-pri-bg);
    color: var(--btn-pri-fg);
    border: 1px solid transparent;
    border-radius: var(--radius-sm);
    padding: 0 var(--space-3);
    font-size: var(--text-xs);
    font-weight: var(--weight-medium);
    cursor: pointer;
  }

  .send-btn:hover:not(:disabled) {
    background: var(--btn-pri-bg-hover);
  }

  .send-btn:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }

  .cancel-btn {
    height: var(--control-h);
    background: var(--btn-bg);
    color: var(--btn-fg);
    border: 1px solid var(--btn-border);
    border-radius: var(--radius-sm);
    padding: 0 var(--space-3);
    font-size: var(--text-xs);
    cursor: pointer;
  }

  .cancel-btn:hover {
    background: var(--btn-bg-hover);
  }

  .dialog-backdrop {
    position: fixed;
    inset: 0;
    z-index: var(--z-overlay);
    background: var(--scrim);
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .dialog {
    width: min(var(--dialog-w), 90vw);
    background: var(--panel);
    color: var(--fg);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    box-shadow: var(--elev-overlay);
    padding: var(--space-4);
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .dialog-title {
    margin: 0;
    font-size: var(--text-base);
    font-weight: var(--weight-semibold);
  }

  .dialog-body {
    margin: 0;
    font-size: var(--text-sm);
    color: var(--muted);
  }

  .unresolved-list {
    margin: 0;
    padding-left: var(--space-4);
    font-family: var(--font-mono);
    font-size: var(--text-xs);
    color: var(--warn);
  }

  .dialog-actions {
    display: flex;
    justify-content: flex-end;
    gap: var(--space-2);
  }
</style>
