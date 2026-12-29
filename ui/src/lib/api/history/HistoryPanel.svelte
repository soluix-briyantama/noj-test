<script lang="ts">
  import StatusBadge from '../../components/StatusBadge.svelte';
  import { t } from '../../i18n/i18n.svelte';
  import {
    matchesStatusRange,
    parseVerificationRecord,
    type HistoryEntry,
    type StatusRangeFilter,
  } from './types';

  interface Props {
    entries: HistoryEntry[];
    selectedId?: string | null;
    onSelect?: (entry: HistoryEntry) => void;
    onTogglePin?: (entryId: string) => void;
    onReopen?: (entry: HistoryEntry) => void;
    onSaveToCollection?: (entry: HistoryEntry) => void;
    onDelete?: (entryId: string) => void;
    onClearUnpinned?: () => void;
  }

  let {
    entries,
    selectedId = null,
    onSelect,
    onTogglePin,
    onReopen,
    onSaveToCollection,
    onDelete,
    onClearUnpinned,
  }: Props = $props();

  let searchText = $state('');
  let methodFilter = $state('ALL');
  let statusFilter = $state<StatusRangeFilter>('ALL');
  let pinnedOnly = $state(false);

  const METHODS = ['ALL', 'GET', 'POST', 'PUT', 'PATCH', 'DELETE', 'HEAD', 'OPTIONS'];
  const STATUS_RANGES: StatusRangeFilter[] = ['ALL', '2xx', '3xx', '4xx', '5xx', 'error'];

  let filteredEntries = $derived.by(() => {
    const q = searchText.trim().toLowerCase();
    return entries.filter((entry) => {
      if (pinnedOnly && !entry.pinned) return false;
      if (methodFilter !== 'ALL' && entry.method.toUpperCase() !== methodFilter) return false;
      if (!matchesStatusRange(entry.status, statusFilter)) return false;
      if (q && !entry.url.toLowerCase().includes(q) && !entry.method.toLowerCase().includes(q)) {
        return false;
      }
      return true;
    });
  });

  let unpinnedCount = $derived(entries.filter((e) => !e.pinned).length);

  function statusTone(status: number | null): string {
    if (status === null) return 'tone-danger';
    if (status >= 200 && status < 300) return 'tone-success';
    if (status >= 400) return 'tone-danger';
    return 'tone-warn';
  }
</script>

<section class="history-panel" aria-label="Request History" data-testid="history-panel">
  <div class="filter-bar">
    <input
      type="search"
      class="input"
      placeholder="Search history..."
      aria-label="Search history"
      data-testid="history-search-input"
      bind:value={searchText}
    />
    <select class="select" aria-label="Filter by method" data-testid="history-method-filter" bind:value={methodFilter}>
      {#each METHODS as m (m)}
        <option value={m}>{m}</option>
      {/each}
    </select>
    <select class="select" aria-label="Filter by status" data-testid="history-status-filter" bind:value={statusFilter}>
      {#each STATUS_RANGES as r (r)}
        <option value={r}>{r === 'ALL' ? 'All status' : r}</option>
      {/each}
    </select>
    <button
      type="button"
      class="btn"
      class:active={pinnedOnly}
      aria-pressed={pinnedOnly}
      data-testid="history-pinned-toggle"
      onclick={() => (pinnedOnly = !pinnedOnly)}
    >
      Pinned only
    </button>
    <button
      type="button"
      class="btn danger"
      disabled={unpinnedCount === 0}
      data-testid="history-clear-unpinned"
      onclick={() => onClearUnpinned?.()}
    >
      Clear unpinned ({unpinnedCount})
    </button>
  </div>

  {#if filteredEntries.length === 0}
    <p class="empty" data-testid="history-empty">No history entries match the current filters.</p>
  {:else}
    <div class="entry-header" aria-hidden="false" data-testid="history-column-headers">
      <span class="col-method">Method</span>
      <span class="col-status">Status</span>
      <span class="col-url">URL</span>
      <span class="col-verification" data-testid="history-col-verification">
        {t('history.colVerification')}
      </span>
      <span class="col-meta">Time</span>
    </div>
    <ul class="entry-list" data-testid="history-list">
      {#each filteredEntries as entry (entry.id)}
        {@const verification = parseVerificationRecord(entry.verificationJson)}
        <li
          class="entry-row"
          class:selected={selectedId === entry.id}
          data-testid={`history-entry-${entry.id}`}
        >
          <button
            type="button"
            class="entry-main"
            onclick={() => onSelect?.(entry)}
          >
            <span class="method">{entry.method}</span>
            <span class={`status ${statusTone(entry.status)}`}>
              {entry.status ?? 'ERR'}
            </span>
            <span class="url">{entry.url}</span>
            <span class="verification-cell" data-testid={`history-verification-${entry.id}`}>
              {#if verification}
                <StatusBadge
                  state={verification.verdict === 'match' ? 'success' : 'error'}
                  label={verification.verdict === 'match'
                    ? t('history.verificationMatch')
                    : t('history.verificationMismatch')}
                />
              {/if}
            </span>
            <span class="meta">{entry.durationMs} ms</span>
            <span class="meta">{entry.timestamp}</span>
          </button>

          <div class="entry-actions">
            <button
              type="button"
              class="btn-sm"
              aria-pressed={entry.pinned}
              data-testid={`history-pin-${entry.id}`}
              onclick={() => onTogglePin?.(entry.id)}
            >
              {entry.pinned ? 'Unpin' : 'Pin'}
            </button>
            <button
              type="button"
              class="btn-sm"
              data-testid={`history-reopen-${entry.id}`}
              onclick={() => onReopen?.(entry)}
            >
              Reopen
            </button>
            <button
              type="button"
              class="btn-sm"
              data-testid={`history-save-${entry.id}`}
              onclick={() => onSaveToCollection?.(entry)}
            >
              Save
            </button>
            <button
              type="button"
              class="btn-sm danger"
              data-testid={`history-delete-${entry.id}`}
              onclick={() => onDelete?.(entry.id)}
            >
              Delete
            </button>
          </div>
        </li>
      {/each}
    </ul>
  {/if}
</section>

<style>
  .history-panel {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    padding: var(--space-3);
    color: var(--fg);
  }

  .filter-bar {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    align-items: center;
  }

  .input,
  .select {
    height: var(--control-h);
    background: var(--bg);
    color: var(--fg);
    border: 1px solid var(--border-control);
    border-radius: var(--radius-sm);
    padding: 0 var(--space-2);
    font-size: var(--text-xs);
  }

  .input {
    flex: 1;
    min-width: 160px;
  }

  .btn,
  .btn-sm {
    border: 1px solid var(--btn-border);
    background: var(--btn-bg);
    color: var(--btn-fg);
    border-radius: var(--radius-sm);
    font-size: var(--text-xs);
    cursor: pointer;
  }

  .btn {
    height: var(--control-h);
    padding: 0 var(--space-2);
  }

  .btn-sm {
    height: 24px;
    padding: 0 var(--space-2);
  }

  .btn.active {
    background: var(--sel);
    color: var(--accent-fg);
    border-color: var(--accent-fg);
  }

  .btn.danger,
  .btn-sm.danger {
    color: var(--danger);
  }

  .btn:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }

  .entry-header {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    padding: 0 var(--space-2);
    font-size: 11px;
    font-weight: 600;
    color: var(--meta);
    text-transform: uppercase;
    letter-spacing: var(--tracking-label);
  }

  .col-method { min-width: 48px; }
  .col-status { min-width: 34px; }
  .col-url { flex: 1; }
  .col-verification { min-width: 96px; }
  .col-meta { min-width: 140px; text-align: right; }

  .verification-cell {
    min-width: 96px;
    display: inline-flex;
    align-items: center;
  }

  .entry-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }

  .entry-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
    padding: var(--space-1) var(--space-2);
    border-radius: var(--radius-sm);
    border: 1px solid var(--border-soft);
    background: var(--bg);
  }

  .entry-row.selected {
    background: var(--sel);
    border-color: var(--accent-fg);
  }

  .entry-main {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    flex: 1;
    min-width: 0;
    background: transparent;
    border: none;
    color: inherit;
    text-align: left;
    cursor: pointer;
    font-size: var(--text-xs);
  }

  .method {
    font-family: var(--font-mono);
    font-weight: var(--weight-semibold);
    min-width: 48px;
  }

  .status {
    font-family: var(--font-mono);
    font-weight: var(--weight-semibold);
    min-width: 34px;
  }

  .tone-success { color: var(--success); }
  .tone-warn { color: var(--warn); }
  .tone-danger { color: var(--danger); }

  .url {
    flex: 1;
    font-family: var(--font-mono);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .meta {
    color: var(--meta);
    white-space: nowrap;
  }

  .entry-actions {
    display: flex;
    gap: var(--space-1);
    flex-shrink: 0;
  }

  .empty {
    margin: var(--space-2) 0;
    font-size: var(--text-xs);
    color: var(--meta);
  }
</style>
