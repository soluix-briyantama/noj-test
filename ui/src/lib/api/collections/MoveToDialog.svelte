<script lang="ts">
  import { collectDescendantIds, flattenContainers, type CollectionNode } from './types';

  interface Props {
    open: boolean;
    sourceId: string;
    sourceName: string;
    nodes: CollectionNode[];
    onConfirm: (targetId: string, clone: boolean) => void;
    onCancel: () => void;
  }

  let { open, sourceId, sourceName, nodes, onConfirm, onCancel }: Props = $props();

  let selectedTargetId = $state<string>('');
  let cloneInstead = $state(false);

  let invalidIds = $derived(collectDescendantIds(nodes, sourceId));
  let containers = $derived(flattenContainers(nodes));

  let canSubmit = $derived(selectedTargetId !== '' && !invalidIds.has(selectedTargetId));

  function handleConfirm() {
    if (!canSubmit) return;
    onConfirm(selectedTargetId, cloneInstead);
  }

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
    aria-labelledby="move-to-title"
    data-testid="move-to-dialog"
    tabindex="-1"
    onkeydown={handleKeydown}
  >
    <div class="dialog">
      <h2 id="move-to-title" class="title">Move "{sourceName}" to…</h2>

      <div class="target-list" role="listbox" aria-label="Destination container">
        {#each containers as target (target.id)}
          {@const disabled = invalidIds.has(target.id)}
          <button
            type="button"
            role="option"
            class="target-item"
            class:selected={selectedTargetId === target.id}
            style:padding-left={`${12 + target.depth * 16}px`}
            aria-selected={selectedTargetId === target.id}
            {disabled}
            data-testid={`move-target-${target.id}`}
            onclick={() => {
              if (!disabled) selectedTargetId = target.id;
            }}
          >
            <span class="kind-tag">{target.kind === 'collection' ? 'COL' : 'DIR'}</span>
            <span class="target-name">{target.name}</span>
            {#if disabled}
              <span class="disabled-note">(unavailable)</span>
            {/if}
          </button>
        {/each}
      </div>

      <label class="clone-toggle">
        <input
          type="checkbox"
          bind:checked={cloneInstead}
          data-testid="move-clone-checkbox"
        />
        <span>Clone instead of move</span>
      </label>

      <div class="actions">
        <button type="button" class="btn" data-testid="move-cancel-btn" onclick={onCancel}>
          Cancel
        </button>
        <button
          type="button"
          class="btn primary"
          disabled={!canSubmit}
          data-testid="move-confirm-btn"
          onclick={handleConfirm}
        >
          {cloneInstead ? 'Clone' : 'Move'}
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

  .target-list {
    max-height: 240px;
    overflow-y: auto;
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--bg);
    display: flex;
    flex-direction: column;
  }

  .target-item {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    height: var(--row-h);
    padding-right: var(--space-3);
    border: none;
    background: transparent;
    color: var(--fg);
    font-size: var(--text-sm);
    text-align: left;
    cursor: pointer;
  }

  .target-item:hover:not(:disabled) {
    background: var(--hover2);
  }

  .target-item.selected {
    background: var(--sel);
    color: var(--accent-fg);
  }

  .target-item:disabled {
    color: var(--meta);
    cursor: not-allowed;
    opacity: 0.6;
  }

  .kind-tag {
    font-family: var(--font-mono);
    font-size: var(--text-2xs);
    color: var(--meta);
  }

  .disabled-note {
    margin-left: auto;
    font-size: var(--text-xs);
    color: var(--meta);
  }

  .clone-toggle {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    font-size: var(--text-sm);
    color: var(--fg-2);
    cursor: pointer;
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

  .btn:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }
</style>
