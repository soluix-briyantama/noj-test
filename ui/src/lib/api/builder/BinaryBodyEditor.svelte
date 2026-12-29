<script lang="ts">
  import type { BinaryBodyState } from './types';

  interface Props {
    value: BinaryBodyState;
    onChooseFile: () => void;
    onClear: () => void;
  }

  let { value, onChooseFile, onClear }: Props = $props();

  const isNonPortablePath = $derived.by(() => {
    const p = value.filePath.trim();
    if (!p) return false;
    return /^[A-Za-z]:[\\/]/.test(p) || p.startsWith('\\\\') || p.startsWith('/');
  });

  const warningMessage = $derived.by(() => {
    if (value.missing) {
      return `File not found: ${value.filePath}`;
    }
    if (isNonPortablePath) {
      return 'Absolute file path is not portable across machines. Prefer a workspace-relative path.';
    }
    return null;
  });
</script>

<div class="binary-editor" data-testid="binary-body-editor">
  <div class="binary-row">
    <code class="binary-path" data-testid="binary-file-path">
      {value.filePath || 'No file selected'}
    </code>
    <button
      type="button"
      class="bin-btn"
      data-testid="binary-choose-btn"
      onclick={onChooseFile}
    >
      Choose file
    </button>
    <button
      type="button"
      class="bin-btn"
      data-testid="binary-clear-btn"
      disabled={!value.filePath}
      onclick={onClear}
    >
      Clear
    </button>
  </div>

  {#if warningMessage}
    <p class="binary-warning" role="alert" data-testid="binary-path-warning">
      {warningMessage}
    </p>
  {/if}
</div>

<style>
  .binary-editor {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .binary-row {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }

  .binary-path {
    flex: 1;
    min-width: 0;
    padding: var(--space-1) var(--space-2);
    background: var(--surface);
    border: 1px solid var(--border-soft);
    border-radius: var(--radius-sm);
    font-family: var(--font-mono);
    font-size: var(--text-xs);
    color: var(--fg-2);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .bin-btn {
    background: var(--btn-bg);
    color: var(--btn-fg);
    border: 1px solid var(--btn-border);
    border-radius: var(--radius-sm);
    padding: var(--space-1) var(--space-2);
    font-size: var(--text-xs);
    cursor: pointer;
  }

  .bin-btn:hover:not(:disabled) {
    background: var(--btn-bg-hover);
  }

  .bin-btn:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }

  .binary-warning {
    margin: 0;
    padding: var(--space-1) var(--space-2);
    border-radius: var(--radius-sm);
    background: var(--status-healed-bg);
    color: var(--warn);
    font-size: var(--text-xs);
  }
</style>
