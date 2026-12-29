<script lang="ts">
  import type { DraftEntry } from './types';

  interface Props {
    drafts: DraftEntry[];
    onRecover: (requestId: string) => void;
    onDiscard: (requestId: string) => void;
  }

  let { drafts, onRecover, onDiscard }: Props = $props();
</script>

{#if drafts.length > 0}
  <div class="recovery-banner" role="status" data-testid="draft-recovery-banner">
    <div class="banner-header">
      <strong class="banner-title">Recovered unsaved drafts ({drafts.length})</strong>
      <span class="banner-meta">Saved automatically before the last session ended.</span>
    </div>
    <ul class="draft-list">
      {#each drafts as draft (draft.requestId)}
        <li class="draft-row" data-testid={`draft-row-${draft.requestId}`}>
          <div class="draft-info">
            <span class="draft-name">{draft.requestName}</span>
            <span class="draft-time">{draft.savedAt}</span>
          </div>
          <div class="draft-actions">
            <button
              type="button"
              class="btn primary"
              data-testid={`draft-recover-${draft.requestId}`}
              onclick={() => onRecover(draft.requestId)}
            >
              Recover
            </button>
            <button
              type="button"
              class="btn"
              data-testid={`draft-discard-${draft.requestId}`}
              onclick={() => onDiscard(draft.requestId)}
            >
              Discard
            </button>
          </div>
        </li>
      {/each}
    </ul>
  </div>
{/if}

<style>
  .recovery-banner {
    background: var(--status-healed-bg);
    border: 1px solid var(--warn);
    border-radius: var(--radius-md);
    padding: var(--space-3);
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    color: var(--fg);
  }

  .banner-header {
    display: flex;
    align-items: baseline;
    gap: var(--space-2);
    flex-wrap: wrap;
  }

  .banner-title {
    color: var(--warn);
    font-size: var(--text-sm);
  }

  .banner-meta {
    color: var(--muted);
    font-size: var(--text-xs);
  }

  .draft-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .draft-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
    background: var(--panel);
    border: 1px solid var(--border-soft);
    border-radius: var(--radius-sm);
    padding: var(--space-2) var(--space-3);
  }

  .draft-info {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .draft-name {
    font-size: var(--text-sm);
    font-weight: var(--weight-medium);
  }

  .draft-time {
    font-size: var(--text-xs);
    color: var(--meta);
  }

  .draft-actions {
    display: flex;
    gap: var(--space-2);
  }

  .btn {
    height: 28px;
    padding: 0 var(--space-2);
    border-radius: var(--radius-sm);
    border: 1px solid var(--btn-border);
    background: var(--btn-bg);
    color: var(--btn-fg);
    font-size: var(--text-xs);
    cursor: pointer;
  }

  .btn.primary {
    background: var(--btn-pri-bg);
    border-color: var(--btn-pri-bg);
    color: var(--btn-pri-fg);
  }
</style>
