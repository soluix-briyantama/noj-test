<script lang="ts">
  export interface RedactedLogEntry {
    id: string;
    timestamp: string;
    level: 'info' | 'warn' | 'error';
    message: string;
  }

  interface Props {
    dataDir: string;
    spoolSizeBytes?: number;
    logs?: RedactedLogEntry[];
    busy?: boolean;
    onRelocate?: (newDir: string) => void;
    onCleanSpool?: () => void;
    onRefreshLogs?: () => void;
    onClearLogs?: () => void;
    onDeleteAllData?: () => void;
  }

  let {
    dataDir,
    spoolSizeBytes = 0,
    logs = [],
    busy = false,
    onRelocate,
    onCleanSpool,
    onRefreshLogs,
    onClearLogs,
    onDeleteAllData,
  }: Props = $props();

  let nextDirOverride = $state<string | null>(null);
  let targetDir = $derived(nextDirOverride ?? dataDir);

  let deleteDialogOpen = $state(false);
  let confirmPhrase = $state('');

  let canConfirmDelete = $derived(confirmPhrase === 'DELETE' && !busy);

  function formatBytes(bytes: number): string {
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
    return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  }

  function handleRelocate(): void {
    const trimmed = targetDir.trim();
    if (!trimmed || trimmed === dataDir) return;
    onRelocate?.(trimmed);
  }

  function openDeleteDialog(): void {
    confirmPhrase = '';
    deleteDialogOpen = true;
  }

  function closeDeleteDialog(): void {
    confirmPhrase = '';
    deleteDialogOpen = false;
  }

  function handleConfirmDelete(): void {
    if (!canConfirmDelete) return;
    onDeleteAllData?.();
    closeDeleteDialog();
  }

  function handleDialogKeydown(e: KeyboardEvent): void {
    if (e.key === 'Escape' && !busy) {
      e.preventDefault();
      closeDeleteDialog();
    }
  }
</script>

<section class="lifecycle-settings" aria-label="Data lifecycle settings" data-testid="data-lifecycle-settings">
  <div class="card">
    <h3 class="card-title">Data Directory</h3>
    <p class="hint">
      Current path: <code data-testid="current-data-dir">{dataDir}</code>
    </p>
    <div class="row">
      <input
        type="text"
        class="input"
        aria-label="New data directory path"
        value={targetDir}
        disabled={busy}
        data-testid="relocate-dir-input"
        oninput={(e) => {
          nextDirOverride = (e.currentTarget as HTMLInputElement).value;
        }}
      />
      <button
        type="button"
        class="btn"
        disabled={busy || !targetDir.trim() || targetDir.trim() === dataDir}
        data-testid="relocate-dir-btn"
        onclick={handleRelocate}
      >
        Relocate
      </button>
    </div>
  </div>

  <div class="card">
    <h3 class="card-title">Response Spool</h3>
    <div class="row space-between">
      <span class="hint" data-testid="spool-size">
        Cached response payloads: {formatBytes(spoolSizeBytes)}
      </span>
      <button
        type="button"
        class="btn"
        disabled={busy}
        data-testid="clean-spool-btn"
        onclick={() => onCleanSpool?.()}
      >
        Clean response spool
      </button>
    </div>
  </div>

  <div class="card">
    <div class="row space-between">
      <h3 class="card-title">Local Redacted Logs</h3>
      <div class="row">
        <button
          type="button"
          class="btn"
          disabled={busy}
          data-testid="logs-refresh-btn"
          onclick={() => onRefreshLogs?.()}
        >
          Refresh
        </button>
        <button
          type="button"
          class="btn"
          disabled={busy || logs.length === 0}
          data-testid="logs-clear-btn"
          onclick={() => onClearLogs?.()}
        >
          Clear
        </button>
      </div>
    </div>

    {#if logs.length === 0}
      <p class="hint" data-testid="logs-empty">No redacted app or crash logs recorded.</p>
    {:else}
      <ul class="log-list" data-testid="logs-list">
        {#each logs as entry (entry.id)}
          <li class="log-row" data-level={entry.level}>
            <span class="log-time">{entry.timestamp}</span>
            <span class="log-level">{entry.level}</span>
            <span class="log-msg">{entry.message}</span>
          </li>
        {/each}
      </ul>
    {/if}
  </div>

  <div class="card danger-card">
    <h3 class="card-title danger-title">Danger Zone</h3>
    <div class="row space-between">
      <p class="hint">
        Permanently erase all local workspaces, collections, history, secrets, and logs.
      </p>
      <button
        type="button"
        class="btn danger"
        disabled={busy}
        data-testid="open-delete-all-btn"
        onclick={openDeleteDialog}
      >
        Delete all local data
      </button>
    </div>
  </div>
</section>

{#if deleteDialogOpen}
  <div class="scrim" data-testid="delete-all-scrim">
    <div
      class="dialog"
      role="dialog"
      aria-modal="true"
      aria-labelledby="delete-all-title"
      data-testid="delete-all-dialog"
      tabindex="-1"
      onkeydown={handleDialogKeydown}
    >
      <h2 id="delete-all-title" class="dialog-title">Delete all local data?</h2>
      <p class="hint">
        This action cannot be undone. Type <strong>DELETE</strong> to confirm.
      </p>
      <input
        type="text"
        class="input"
        aria-label="Type DELETE to confirm"
        placeholder="DELETE"
        bind:value={confirmPhrase}
        disabled={busy}
        data-testid="delete-confirm-input"
      />
      <div class="dialog-actions">
        <button
          type="button"
          class="btn"
          disabled={busy}
          data-testid="cancel-delete-all-btn"
          onclick={closeDeleteDialog}
        >
          Cancel
        </button>
        <button
          type="button"
          class="btn danger"
          disabled={!canConfirmDelete}
          data-testid="confirm-delete-all-btn"
          onclick={handleConfirmDelete}
        >
          Delete all local data
        </button>
      </div>
    </div>
  </div>
{/if}

<style>
  .lifecycle-settings {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    color: var(--fg);
  }

  .card {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    padding: var(--space-4);
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
  }

  .danger-card {
    border-color: var(--danger);
  }

  .card-title {
    margin: 0;
    font-size: var(--text-sm);
    font-weight: var(--weight-semibold);
  }

  .danger-title {
    color: var(--danger);
  }

  .hint {
    margin: 0;
    font-size: var(--text-xs);
    color: var(--muted);
  }

  .row {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }

  .space-between {
    justify-content: space-between;
  }

  .input {
    flex: 1;
    height: var(--control-h);
    padding: 0 var(--space-3);
    border: 1px solid var(--border-control);
    border-radius: var(--radius-sm);
    background: var(--surface);
    color: var(--fg);
    font-family: var(--font-mono);
    font-size: var(--text-xs);
  }

  .btn {
    height: var(--control-h);
    padding: 0 var(--space-3);
    border: 1px solid var(--btn-border);
    border-radius: var(--radius-sm);
    background: var(--btn-bg);
    color: var(--btn-fg);
    font-size: var(--text-xs);
    cursor: pointer;
    white-space: nowrap;
  }

  .btn:hover:not(:disabled) {
    background: var(--btn-bg-hover);
  }

  .btn.danger {
    border-color: var(--danger);
    background: var(--status-failed-bg);
    color: var(--danger);
  }

  .btn:disabled {
    opacity: 0.45;
    cursor: default;
  }

  .log-list {
    list-style: none;
    margin: 0;
    padding: var(--space-2);
    max-height: 200px;
    overflow-y: auto;
    background: var(--surface);
    border: 1px solid var(--border-soft);
    border-radius: var(--radius-sm);
    font-family: var(--font-mono);
    font-size: var(--text-xs);
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }

  .log-row {
    display: grid;
    grid-template-columns: auto auto 1fr;
    gap: var(--space-2);
  }

  .log-time {
    color: var(--meta);
  }

  .log-level {
    text-transform: uppercase;
    color: var(--accent-fg);
  }

  .log-row[data-level='warn'] .log-level {
    color: var(--warn);
  }

  .log-row[data-level='error'] .log-level {
    color: var(--danger);
  }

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
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .dialog-title {
    margin: 0;
    font-size: var(--text-base);
    font-weight: var(--weight-semibold);
  }

  .dialog-actions {
    display: flex;
    justify-content: flex-end;
    gap: var(--space-2);
  }
</style>
