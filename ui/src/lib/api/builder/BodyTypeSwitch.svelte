<script lang="ts">
  import type { BodyType } from './types';

  interface Props {
    value: BodyType;
    onChange: (next: BodyType) => void;
    disabled?: boolean;
  }

  let { value, onChange, disabled = false }: Props = $props();

  const BODY_TYPES: ReadonlyArray<{ id: BodyType; label: string }> = [
    { id: 'none', label: 'None' },
    { id: 'json', label: 'JSON' },
    { id: 'raw', label: 'Raw' },
    { id: 'urlencoded', label: 'URL-Encoded' },
    { id: 'form-data', label: 'Form Data' },
    { id: 'binary', label: 'Binary' },
  ];
</script>

<div class="body-type-switch" role="radiogroup" aria-label="Body type" data-testid="body-type-switch">
  {#each BODY_TYPES as opt (opt.id)}
    <button
      type="button"
      role="radio"
      class="type-btn"
      class:active={value === opt.id}
      aria-checked={value === opt.id}
      data-testid={`body-type-${opt.id}`}
      {disabled}
      onclick={() => onChange(opt.id)}
    >
      {opt.label}
    </button>
  {/each}
</div>

<style>
  .body-type-switch {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-1);
  }

  .type-btn {
    background: var(--btn-bg);
    color: var(--btn-fg);
    border: 1px solid var(--btn-border);
    border-radius: var(--radius-sm);
    padding: var(--space-1) var(--space-2);
    font-size: var(--text-xs);
    cursor: pointer;
    min-height: 28px;
  }

  .type-btn.active {
    background: var(--sel);
    color: var(--accent-fg);
    border-color: var(--accent-fg);
    font-weight: var(--weight-medium);
  }

  .type-btn:hover:not(:disabled) {
    background: var(--btn-bg-hover);
  }

  .type-btn:focus-visible {
    outline: none;
    box-shadow: var(--focus-ring);
  }
</style>
