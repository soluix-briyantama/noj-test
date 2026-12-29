<script lang="ts">
  interface Props {
    sourceName: string;
    sourceKind?: 'collection' | 'folder';
    overridden?: boolean;
    onRevert?: () => void;
  }

  let { sourceName, sourceKind = 'collection', overridden = false, onRevert }: Props = $props();
</script>

<div class="inheritance-badge" data-testid="inheritance-badge" data-overridden={overridden ? 'true' : 'false'}>
  <span class="pill" class:overridden>
    {#if overridden}
      Overridden (was {sourceKind}: {sourceName})
    {:else}
      Inherited from {sourceName}
    {/if}
  </span>
  {#if overridden && onRevert}
    <button
      type="button"
      class="revert-btn"
      data-testid="revert-inherited-btn"
      onclick={onRevert}
    >
      Revert to inherited
    </button>
  {/if}
</div>

<style>
  .inheritance-badge {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    font-size: var(--text-xs);
  }

  .pill {
    display: inline-flex;
    align-items: center;
    padding: 2px var(--space-2);
    border-radius: var(--radius-pill);
    background: var(--sel);
    color: var(--accent-fg);
    border: 1px solid var(--border-soft);
    font-weight: var(--weight-medium);
  }

  .pill.overridden {
    background: var(--status-healed-bg);
    color: var(--warn);
  }

  .revert-btn {
    background: var(--btn-bg);
    color: var(--btn-fg);
    border: 1px solid var(--btn-border);
    border-radius: var(--radius-sm);
    padding: 2px var(--space-2);
    font-size: var(--text-xs);
    cursor: pointer;
  }

  .revert-btn:hover {
    background: var(--btn-bg-hover);
  }
</style>
