<script lang="ts">
  interface Props {
    value: string;
    label?: string;
    mask?: string;
    onCopy?: (value: string) => void;
  }

  let {
    value,
    label = 'Secret value',
    mask = '••••',
    onCopy,
  }: Props = $props();

  let revealed = $state(false);
  let copied = $state(false);
  let containerEl: HTMLSpanElement | undefined = $state();

  function toggleReveal(): void {
    revealed = !revealed;
  }

  function handleFocusOut(event: FocusEvent): void {
    if (!revealed) return;
    const next = event.relatedTarget as Node | null;
    if (!next || !containerEl?.contains(next)) {
      revealed = false;
    }
  }

  function handleBlur(event: FocusEvent): void {
    if (!revealed) return;
    const next = event.relatedTarget as Node | null;
    if (!next || !containerEl?.contains(next)) {
      revealed = false;
    }
  }

  function handleCopy(): void {
    if (onCopy) {
      onCopy(value);
    } else if (typeof navigator !== 'undefined' && navigator.clipboard) {
      void navigator.clipboard.writeText(value);
    }
    copied = true;
    setTimeout(() => {
      copied = false;
    }, 1200);
  }
</script>

<span
  bind:this={containerEl}
  class="masked-value"
  data-testid="masked-value"
  onfocusout={handleFocusOut}
>
  <code class="masked-text" data-testid="masked-value-text" aria-label={label}>
    {revealed ? value : mask}
  </code>
  <button
    type="button"
    class="mv-btn"
    data-testid="masked-value-toggle"
    aria-pressed={revealed}
    aria-label={revealed ? `Hide ${label}` : `Show ${label}`}
    onclick={toggleReveal}
    onblur={handleBlur}
  >
    {revealed ? 'Hide' : 'Show'}
  </button>
  <button
    type="button"
    class="mv-btn"
    data-testid="masked-value-copy"
    aria-label={`Copy ${label}`}
    onclick={handleCopy}
    onblur={handleBlur}
  >
    {copied ? 'Copied' : 'Copy'}
  </button>
</span>

<style>
  .masked-value {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    font-family: var(--font-mono);
    font-size: var(--text-xs);
  }

  .masked-text {
    color: var(--fg);
    background: var(--surface);
    border: 1px solid var(--border-soft);
    border-radius: var(--radius-sm);
    padding: 2px var(--space-2);
    user-select: all;
  }

  .mv-btn {
    background: var(--btn-bg);
    color: var(--btn-fg);
    border: 1px solid var(--btn-border);
    border-radius: var(--radius-sm);
    padding: 2px var(--space-2);
    font-family: var(--font-body);
    font-size: var(--text-xs);
    cursor: pointer;
    min-height: 24px;
  }

  .mv-btn:hover {
    background: var(--btn-bg-hover);
  }

  .mv-btn:focus-visible {
    outline: none;
    box-shadow: var(--focus-ring);
  }
</style>
