<script lang="ts">
  interface Props {
    index: number;
    count: number;
    itemLabel?: string;
    onMoveUp: () => void;
    onMoveDown: () => void;
  }

  let {
    index,
    count,
    itemLabel = 'Item',
    onMoveUp,
    onMoveDown,
  }: Props = $props();

  let announcement = $state('');

  const canMoveUp = $derived(index > 0);
  const canMoveDown = $derived(index < count - 1);

  function triggerUp(): void {
    if (!canMoveUp) return;
    onMoveUp();
    announcement = `Moved ${itemLabel} up to position ${index}`;
  }

  function triggerDown(): void {
    if (!canMoveDown) return;
    onMoveDown();
    announcement = `Moved ${itemLabel} down to position ${index + 2}`;
  }

  function handleKeydown(event: KeyboardEvent): void {
    if (!event.altKey) return;
    if (event.key === 'ArrowUp') {
      if (canMoveUp) {
        event.preventDefault();
        triggerUp();
      }
    } else if (event.key === 'ArrowDown') {
      if (canMoveDown) {
        event.preventDefault();
        triggerDown();
      }
    }
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="move-controls" onkeydown={handleKeydown}>
  <button
    type="button"
    class="move-btn"
    disabled={!canMoveUp}
    aria-label="Move {itemLabel} up"
    title="Move up (Alt+Up)"
    onclick={triggerUp}
  >
    Move up
  </button>
  <button
    type="button"
    class="move-btn"
    disabled={!canMoveDown}
    aria-label="Move {itemLabel} down"
    title="Move down (Alt+Down)"
    onclick={triggerDown}
  >
    Move down
  </button>
  <span class="sr-only" role="status" aria-live="polite" aria-atomic="true">
    {announcement}
  </span>
</div>

<style>
  .move-controls {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
  }

  .move-btn {
    min-height: 28px;
    padding: 0 var(--space-2);
    font-size: var(--text-xs);
    border: 1px solid var(--btn-border);
    border-radius: var(--radius-sm);
    background: var(--btn-bg);
    color: var(--btn-fg);
    cursor: pointer;
  }

  .move-btn:hover:not(:disabled) {
    background: var(--btn-bg-hover);
  }

  .move-btn:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  .move-btn:focus-visible {
    outline: var(--focus-ring-width, 2px) solid var(--focus-ring-color, var(--focus));
    outline-offset: var(--focus-ring-offset, 2px);
  }

  .sr-only {
    position: absolute;
    width: 1px;
    height: 1px;
    padding: 0;
    margin: -1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
    border: 0;
  }
</style>
