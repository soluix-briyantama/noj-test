<script lang="ts">
  import type { RequestTab } from './tabs.svelte';

  interface Props {
    tabs: RequestTab[];
    activeId: string | null;
    onSelect: (id: string) => void;
    onClose: (id: string) => void;
    onPin?: (id: string) => void;
    onPromote?: (id: string) => void;
    onMove?: (fromIdx: number, toIdx: number) => void;
    onNewTab?: () => void;
  }

  let {
    tabs,
    activeId,
    onSelect,
    onClose,
    onPin,
    onPromote,
    onMove,
    onNewTab,
  }: Props = $props();

  function handleAuxClick(e: MouseEvent, id: string): void {
    if (e.button === 1) {
      e.preventDefault();
      onClose(id);
    }
  }

  function handleTabKeydown(e: KeyboardEvent, idx: number, tab: RequestTab): void {
    if (e.altKey && e.key === 'ArrowLeft') {
      e.preventDefault();
      if (idx > 0) onMove?.(idx, idx - 1);
      return;
    }
    if (e.altKey && e.key === 'ArrowRight') {
      e.preventDefault();
      if (idx < tabs.length - 1) onMove?.(idx, idx + 1);
      return;
    }
    if (e.key === 'ArrowLeft' && idx > 0) {
      const prev = tabs[idx - 1];
      if (prev) {
        e.preventDefault();
        onSelect(prev.id);
      }
    } else if (e.key === 'ArrowRight' && idx < tabs.length - 1) {
      const next = tabs[idx + 1];
      if (next) {
        e.preventDefault();
        onSelect(next.id);
      }
    } else if (e.key === 'Enter' && tab.preview) {
      onPromote?.(tab.id);
    }
  }
</script>

<div class="tab-bar" role="tablist" aria-label="Request tabs" data-testid="tab-bar">
  {#each tabs as tab, idx (tab.id)}
    {@const isActive = tab.id === activeId}
    <div
      class="tab"
      class:active={isActive}
      class:pinned={tab.pinned}
      role="tab"
      aria-selected={isActive}
      tabindex={isActive ? 0 : -1}
      data-testid={`tab-${tab.id}`}
      data-preview={tab.preview ? 'true' : 'false'}
      data-pinned={tab.pinned ? 'true' : 'false'}
      onclick={() => onSelect(tab.id)}
      ondblclick={() => {
        if (tab.preview) onPromote?.(tab.id);
      }}
      onauxclick={(e) => handleAuxClick(e, tab.id)}
      onkeydown={(e) => handleTabKeydown(e, idx, tab)}
    >
      {#if tab.pinned}
        <span class="pin-icon" aria-label="Pinned tab" data-testid={`pin-icon-${tab.id}`}>📌</span>
      {/if}

      <span class="method-badge" data-method={tab.method} data-testid={`tab-method-${tab.id}`}>
        {tab.method}
      </span>

      <span class="tab-title" class:preview={tab.preview} data-testid={`tab-title-${tab.id}`}>
        {tab.title}
      </span>

      {#if tab.dirty}
        <span class="dirty-dot" aria-label="Unsaved changes" data-testid={`dirty-dot-${tab.id}`}></span>
      {/if}

      <span class="tab-controls">
        {#if onMove}
          <button
            type="button"
            class="icon-btn"
            aria-label="Move left"
            title="Move left"
            disabled={idx === 0}
            data-testid={`tab-move-left-${tab.id}`}
            onclick={(e) => {
              e.stopPropagation();
              onMove(idx, idx - 1);
            }}
          >
            ←
          </button>
          <button
            type="button"
            class="icon-btn"
            aria-label="Move right"
            title="Move right"
            disabled={idx === tabs.length - 1}
            data-testid={`tab-move-right-${tab.id}`}
            onclick={(e) => {
              e.stopPropagation();
              onMove(idx, idx + 1);
            }}
          >
            →
          </button>
        {/if}

        {#if onPin}
          <button
            type="button"
            class="icon-btn"
            aria-label={tab.pinned ? 'Unpin tab' : 'Pin tab'}
            title={tab.pinned ? 'Unpin tab' : 'Pin tab'}
            data-testid={`tab-pin-${tab.id}`}
            onclick={(e) => {
              e.stopPropagation();
              onPin(tab.id);
            }}
          >
            {tab.pinned ? '★' : '☆'}
          </button>
        {/if}

        <button
          type="button"
          class="icon-btn close-btn"
          aria-label={`Close ${tab.title}`}
          title="Close tab"
          data-testid={`tab-close-${tab.id}`}
          onclick={(e) => {
            e.stopPropagation();
            onClose(tab.id);
          }}
        >
          ×
        </button>
      </span>
    </div>
  {/each}

  {#if onNewTab}
    <button
      type="button"
      class="new-tab-btn"
      aria-label="New tab"
      title="New tab"
      data-testid="new-tab-btn"
      onclick={onNewTab}
    >
      +
    </button>
  {/if}
</div>

<style>
  .tab-bar {
    display: flex;
    align-items: stretch;
    gap: 2px;
    background: var(--panel);
    border-bottom: 1px solid var(--border);
    padding: 0 var(--space-2);
    overflow-x: auto;
    min-height: var(--row-h);
  }

  .tab {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    padding: var(--space-1) var(--space-2);
    background: transparent;
    color: var(--muted);
    border: 1px solid transparent;
    border-bottom: 2px solid transparent;
    border-radius: var(--radius-sm) var(--radius-sm) 0 0;
    cursor: pointer;
    user-select: none;
    white-space: nowrap;
    font-size: var(--text-xs);
    transition: background var(--motion-fast) var(--ease-standard);
  }

  .tab:hover {
    background: var(--hover2);
    color: var(--fg);
  }

  .tab.active {
    background: var(--surface);
    color: var(--fg);
    border-bottom-color: var(--accent);
  }

  .tab:focus-visible {
    outline: none;
    box-shadow: var(--focus-ring);
  }

  .method-badge {
    font-family: var(--font-mono);
    font-size: var(--text-2xs);
    font-weight: var(--weight-semibold);
    color: var(--accent-fg);
    letter-spacing: var(--tracking-label);
  }

  .method-badge[data-method='GET'] {
    color: var(--success);
  }

  .method-badge[data-method='POST'] {
    color: var(--warn);
  }

  .method-badge[data-method='DELETE'] {
    color: var(--danger);
  }

  .tab-title {
    max-width: 180px;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .tab-title.preview {
    font-style: italic;
  }

  .pin-icon {
    font-size: var(--text-2xs);
  }

  .dirty-dot {
    width: 7px;
    height: 7px;
    border-radius: var(--radius-pill);
    background: var(--warn);
    flex-shrink: 0;
  }

  .tab-controls {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    margin-left: var(--space-1);
  }

  .icon-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 20px;
    height: 20px;
    padding: 0 3px;
    border: none;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--muted);
    cursor: pointer;
    font-size: var(--text-xs);
  }

  .icon-btn:hover:not(:disabled) {
    background: var(--hover2);
    color: var(--fg);
  }

  .icon-btn:disabled {
    opacity: 0.35;
    cursor: default;
  }

  .new-tab-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 28px;
    padding: 0 var(--space-2);
    background: transparent;
    border: none;
    color: var(--muted);
    cursor: pointer;
    font-size: var(--text-sm);
  }

  .new-tab-btn:hover {
    color: var(--fg);
    background: var(--hover2);
  }
</style>
