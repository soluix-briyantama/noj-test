<script lang="ts">
  import MarkdownDescription from '../collections/MarkdownDescription.svelte';

  interface Props {
    content: string;
    onChange: (content: string) => void;
  }

  let { content, onChange }: Props = $props();

  let previewMode = $state(false);
</script>

<div class="docs-tab" data-testid="docs-tab">
  <div class="docs-toolbar">
    <button
      type="button"
      class="mode-btn"
      class:active={!previewMode}
      data-testid="docs-edit-btn"
      aria-pressed={!previewMode}
      onclick={() => (previewMode = false)}
    >
      Edit
    </button>
    <button
      type="button"
      class="mode-btn"
      class:active={previewMode}
      data-testid="docs-preview-btn"
      aria-pressed={previewMode}
      onclick={() => (previewMode = true)}
    >
      Preview
    </button>
  </div>

  {#if previewMode}
    <div class="docs-preview" data-testid="docs-preview">
      <MarkdownDescription {content} emptyText="No documentation yet." />
    </div>
  {:else}
    <textarea
      class="docs-editor"
      data-testid="docs-textarea"
      aria-label="Request documentation (Markdown)"
      placeholder="Write request documentation in Markdown..."
      rows={10}
      value={content}
      oninput={(e) => onChange(e.currentTarget.value)}
    ></textarea>
  {/if}
</div>

<style>
  .docs-tab {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .docs-toolbar {
    display: flex;
    gap: var(--space-1);
  }

  .mode-btn {
    background: var(--btn-bg);
    color: var(--btn-fg);
    border: 1px solid var(--btn-border);
    border-radius: var(--radius-sm);
    padding: var(--space-1) var(--space-2);
    font-size: var(--text-xs);
    cursor: pointer;
  }

  .mode-btn.active {
    background: var(--sel);
    color: var(--accent-fg);
    border-color: var(--accent-fg);
  }

  .docs-editor {
    width: 100%;
    min-height: 180px;
    background: var(--surface);
    color: var(--fg);
    border: 1px solid var(--border-control);
    border-radius: var(--radius-sm);
    padding: var(--space-2);
    font-family: var(--font-mono);
    font-size: var(--text-xs);
    line-height: var(--leading-code);
    resize: vertical;
  }

  .docs-preview {
    padding: var(--space-3);
    background: var(--surface);
    border: 1px solid var(--border-soft);
    border-radius: var(--radius-sm);
    min-height: 180px;
  }
</style>
