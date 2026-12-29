<script lang="ts">
  import { t } from '../../i18n/i18n.svelte';

  interface Props {
    searchQuery: string;
    onSearchChange: (query: string) => void;
    matchCount: number;
    canAddRoot: boolean;
    rootKind: 'object' | 'array' | 'primitive';
    canUndo: boolean;
    canRedo: boolean;
    undoCount: number;
    redoCount: number;
    duplicateCount: number;
    readonly?: boolean;
    onExpandAll: () => void;
    onCollapseAll: () => void;
    onAddRoot: () => void;
    onUndo: () => void;
    onRedo: () => void;
    onOpenLenient: () => void;
  }

  let {
    searchQuery,
    onSearchChange,
    matchCount,
    canAddRoot,
    rootKind,
    canUndo,
    canRedo,
    undoCount,
    redoCount,
    duplicateCount,
    readonly = false,
    onExpandAll,
    onCollapseAll,
    onAddRoot,
    onUndo,
    onRedo,
    onOpenLenient,
  }: Props = $props();
</script>

<div class="vfe-toolbar-wrap">
  <div class="vfe-toolbar" role="toolbar" aria-label={t('vfe.toolbarLabel')}>
    <div class="vfe-search-box">
      <input
        type="search"
        class="vfe-search-input"
        data-testid="vfe-search-input"
        aria-label={t('vfe.searchLabel')}
        placeholder={t('vfe.searchPlaceholder')}
        value={searchQuery}
        oninput={(e) => onSearchChange(e.currentTarget.value)}
      />
      {#if searchQuery.trim().length > 0}
        <span class="vfe-match-count" data-testid="vfe-search-count">
          {t('vfe.searchMatches', { count: matchCount })}
        </span>
      {/if}
    </div>

    <div class="vfe-toolbar-actions">
      <button
        type="button"
        class="vfe-tool-btn"
        data-testid="vfe-expand-all"
        onclick={onExpandAll}
      >
        {t('vfe.expandAll')}
      </button>
      <button
        type="button"
        class="vfe-tool-btn"
        data-testid="vfe-collapse-all"
        onclick={onCollapseAll}
      >
        {t('vfe.collapseAll')}
      </button>

      {#if canAddRoot && !readonly}
        <button
          type="button"
          class="vfe-tool-btn vfe-tool-btn-primary"
          data-testid="vfe-add-root"
          onclick={onAddRoot}
        >
          {rootKind === 'array' ? t('vfe.addItem') : t('vfe.addField')}
        </button>
      {/if}

      {#if !readonly}
        <button
          type="button"
          class="vfe-tool-btn"
          data-testid="vfe-undo-btn"
          disabled={!canUndo}
          onclick={onUndo}
        >
          {t('vfe.undo')} ({undoCount})
        </button>
        <button
          type="button"
          class="vfe-tool-btn"
          data-testid="vfe-redo-btn"
          disabled={!canRedo}
          onclick={onRedo}
        >
          {t('vfe.redo')} ({redoCount})
        </button>
        <button
          type="button"
          class="vfe-tool-btn"
          data-testid="vfe-lenient-open"
          onclick={onOpenLenient}
        >
          {t('vfe.lenientImport')}
        </button>
      {/if}
    </div>
  </div>

  {#if duplicateCount > 0}
    <div class="vfe-dup-banner" role="status" data-testid="vfe-duplicate-banner">
      {t('vfe.duplicateWarning', { count: duplicateCount })}
    </div>
  {/if}
</div>

<style>
  .vfe-toolbar-wrap {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }

  .vfe-toolbar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
  }

  .vfe-search-box {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    flex: 1 1 180px;
    min-width: 140px;
  }

  .vfe-search-input {
    width: 100%;
    height: var(--control-h);
    background: var(--surface);
    color: var(--fg);
    border: 1px solid var(--border-control);
    border-radius: var(--radius-sm);
    padding: 0 var(--space-2);
    font-size: var(--text-xs);
  }

  .vfe-match-count {
    font-size: var(--text-xs);
    color: var(--meta);
    white-space: nowrap;
  }

  .vfe-toolbar-actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-1);
  }

  .vfe-tool-btn {
    height: var(--control-h);
    padding: 0 var(--space-2);
    background: var(--surface);
    color: var(--fg);
    border: 1px solid var(--border-control);
    border-radius: var(--radius-sm);
    font-size: var(--text-xs);
    cursor: pointer;
  }

  .vfe-tool-btn:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  .vfe-tool-btn-primary {
    border-color: var(--accent);
    color: var(--accent);
  }

  .vfe-dup-banner {
    padding: var(--space-1) var(--space-2);
    border-radius: var(--radius-sm);
    background: var(--status-healed-bg);
    color: var(--warn);
    font-size: var(--text-xs);
  }
</style>
