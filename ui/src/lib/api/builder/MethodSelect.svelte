<script lang="ts">
  import {
    STANDARD_HTTP_METHODS,
    isStandardMethod,
    validateHttpMethod,
  } from './types';

  interface Props {
    value: string;
    onChange: (method: string) => void;
    onValidityChange?: (valid: boolean) => void;
    disabled?: boolean;
  }

  let { value, onChange, onValidityChange, disabled = false }: Props = $props();

  const CUSTOM_SENTINEL = '__CUSTOM__';

  let customMode = $state(false);
  let customDraft = $state('');

  const isCustomActive = $derived(customMode || (value !== '' && !isStandardMethod(value)));
  const selectValue = $derived(isCustomActive ? CUSTOM_SENTINEL : value || 'GET');
  const displayedCustom = $derived(customMode ? customDraft : isStandardMethod(value) ? '' : value);
  const validationError = $derived(
    isCustomActive ? validateHttpMethod(displayedCustom) : null,
  );

  function handleSelectChange(event: Event): void {
    const next = (event.currentTarget as HTMLSelectElement).value;
    if (next === CUSTOM_SENTINEL) {
      customMode = true;
      customDraft = isStandardMethod(value) ? '' : value;
      onValidityChange?.(validateHttpMethod(customDraft) === null);
    } else {
      customMode = false;
      customDraft = '';
      onChange(next);
      onValidityChange?.(true);
    }
  }

  function handleCustomInput(event: Event): void {
    const next = (event.currentTarget as HTMLInputElement).value;
    customMode = true;
    customDraft = next;
    const err = validateHttpMethod(next);
    onValidityChange?.(err === null);
    if (err === null) {
      onChange(next);
    }
  }
</script>

<div class="method-select" data-testid="method-select">
  <select
    class="method-dropdown"
    data-testid="method-dropdown"
    aria-label="HTTP method"
    value={selectValue}
    {disabled}
    onchange={handleSelectChange}
  >
    {#each STANDARD_HTTP_METHODS as method (method)}
      <option value={method}>{method}</option>
    {/each}
    <option value={CUSTOM_SENTINEL}>Custom…</option>
  </select>

  {#if isCustomActive}
    <input
      type="text"
      class="custom-input"
      class:invalid={validationError !== null}
      data-testid="custom-method-input"
      aria-label="Custom HTTP method"
      aria-invalid={validationError !== null}
      placeholder="e.g. PURGE"
      value={displayedCustom}
      {disabled}
      oninput={handleCustomInput}
    />
  {/if}

  {#if validationError}
    <span class="method-error" role="alert" data-testid="method-error">
      {validationError}
    </span>
  {/if}
</div>

<style>
  .method-select {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    flex-wrap: wrap;
  }

  .method-dropdown,
  .custom-input {
    height: var(--control-h);
    background: var(--surface);
    color: var(--fg);
    border: 1px solid var(--border-control);
    border-radius: var(--radius-sm);
    padding: 0 var(--space-2);
    font-family: var(--font-mono);
    font-size: var(--text-xs);
    font-weight: var(--weight-semibold);
  }

  .custom-input {
    width: 112px;
  }

  .custom-input.invalid {
    border-color: var(--danger);
  }

  .method-dropdown:focus-visible,
  .custom-input:focus-visible {
    outline: none;
    box-shadow: var(--focus-ring);
  }

  .method-error {
    color: var(--danger);
    font-size: var(--text-xs);
  }
</style>
