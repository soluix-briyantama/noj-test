<script lang="ts">
  import type { VariableSuggestion } from './types';
  import {
    extractPlaceholders,
    filterVariables,
    findUnresolvedPlaceholders,
    getAutocompleteContext,
    insertVariableCompletion,
    lookupVariablePreview,
  } from './variableExtension';

  interface Props {
    value: string;
    variables?: readonly VariableSuggestion[];
    placeholder?: string;
    disabled?: boolean;
    onChange: (value: string) => void;
    onSubmit?: () => void;
  }

  let {
    value,
    variables = [],
    placeholder = 'https://api.example.com/v1/resource',
    disabled = false,
    onChange,
    onSubmit,
  }: Props = $props();

  let inputEl: HTMLInputElement | undefined = $state();
  let cursorPos = $state(0);
  let dismissed = $state(false);
  let activeIndex = $state(0);
  let focused = $state(false);
  let hovered = $state(false);

  const autocompleteCtx = $derived(getAutocompleteContext(value, cursorPos));
  const filteredVars = $derived(
    autocompleteCtx ? filterVariables(variables, autocompleteCtx.query) : [],
  );
  const showAutocomplete = $derived(
    !dismissed && autocompleteCtx !== null && filteredVars.length > 0,
  );
  const unresolvedNames = $derived(findUnresolvedPlaceholders(value, variables));
  const resolvedPreviews = $derived(
    extractPlaceholders(value)
      .map((name) => lookupVariablePreview(name, variables))
      .filter((item): item is NonNullable<typeof item> => item !== null),
  );
  const showTooltip = $derived((focused || hovered) && resolvedPreviews.length > 0 && !showAutocomplete);

  const readinessError = $derived.by(() => {
    const trimmed = value.trim();
    if (!trimmed) return 'Enter a request URL';
    if (
      !trimmed.startsWith('http://') &&
      !trimmed.startsWith('https://') &&
      !trimmed.startsWith('{{')
    ) {
      return 'URL should start with http://, https://, or a {{variable}}';
    }
    return null;
  });

  function syncCursor(el: HTMLInputElement): void {
    cursorPos = el.selectionStart ?? el.value.length;
  }

  function handleInput(event: Event): void {
    const el = event.currentTarget as HTMLInputElement;
    dismissed = false;
    activeIndex = 0;
    syncCursor(el);
    onChange(el.value);
  }

  function selectVariable(name: string): void {
    if (!autocompleteCtx) return;
    const { value: nextValue, nextCursor } = insertVariableCompletion(value, autocompleteCtx, name);
    dismissed = true;
    activeIndex = 0;
    onChange(nextValue);
    cursorPos = nextCursor;
    queueMicrotask(() => {
      if (inputEl) {
        inputEl.focus();
        inputEl.setSelectionRange(nextCursor, nextCursor);
      }
    });
  }

  function handleKeydown(event: KeyboardEvent): void {
    if (showAutocomplete) {
      if (event.key === 'ArrowDown') {
        event.preventDefault();
        activeIndex = (activeIndex + 1) % filteredVars.length;
        return;
      }
      if (event.key === 'ArrowUp') {
        event.preventDefault();
        activeIndex = (activeIndex - 1 + filteredVars.length) % filteredVars.length;
        return;
      }
      if (event.key === 'Enter' || event.key === 'Tab') {
        const chosen = filteredVars[activeIndex];
        if (chosen) {
          event.preventDefault();
          selectVariable(chosen.name);
        }
        return;
      }
      if (event.key === 'Escape') {
        event.preventDefault();
        dismissed = true;
        return;
      }
    } else if (event.key === 'Enter' && onSubmit) {
      event.preventDefault();
      onSubmit();
    }
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="url-input-wrap"
  data-testid="url-input-wrap"
  onmouseenter={() => (hovered = true)}
  onmouseleave={() => (hovered = false)}
>
  <div class="url-field-row">
    <input
      bind:this={inputEl}
      type="text"
      class="url-field"
      class:has-warning={unresolvedNames.length > 0}
      data-testid="url-input"
      role="combobox"
      aria-label="Request URL"
      aria-autocomplete="list"
      aria-expanded={showAutocomplete}
      aria-controls={showAutocomplete ? 'url-var-listbox' : undefined}
      {placeholder}
      {value}
      {disabled}
      oninput={handleInput}
      onkeydown={handleKeydown}
      onkeyup={(e) => syncCursor(e.currentTarget)}
      onclick={(e) => syncCursor(e.currentTarget)}
      onfocus={(e) => {
        focused = true;
        syncCursor(e.currentTarget);
      }}
      onblur={() => {
        focused = false;
      }}
    />

    {#if unresolvedNames.length > 0}
      <span
        class="unresolved-badge"
        data-testid="unresolved-badge"
        title={`Unresolved variables: ${unresolvedNames.join(', ')}`}
      >
        {unresolvedNames.length} unresolved: {unresolvedNames.join(', ')}
      </span>
    {/if}
  </div>

  {#if readinessError}
    <p class="readiness-hint" data-testid="url-readiness">{readinessError}</p>
  {/if}

  {#if showAutocomplete}
    <ul
      id="url-var-listbox"
      class="var-listbox"
      role="listbox"
      aria-label="Variable suggestions"
      data-testid="variable-autocomplete"
    >
      {#each filteredVars as item, idx (item.name)}
        <li
          role="option"
          aria-selected={idx === activeIndex}
          class="var-option"
          class:active={idx === activeIndex}
          data-testid={`var-option-${item.name}`}
          onmousedown={(e) => {
            e.preventDefault();
            selectVariable(item.name);
          }}
        >
          <span class="var-name">{`{{${item.name}}}`}</span>
          <span class="var-origin">{item.origin}</span>
          <span class="var-val">{item.isSecret ? '••••' : item.value}</span>
        </li>
      {/each}
    </ul>
  {/if}

  {#if showTooltip}
    <div class="var-tooltip" role="tooltip" data-testid="variable-preview-tooltip">
      {#each resolvedPreviews as preview (preview.name)}
        <div class="tooltip-row">
          <code class="tooltip-name">{`{{${preview.name}}}`}</code>
          <span class="tooltip-val">{preview.displayValue}</span>
          <span class="tooltip-origin">{preview.origin}</span>
        </div>
      {/each}
    </div>
  {/if}
</div>

<style>
  .url-input-wrap {
    position: relative;
    flex: 1;
    min-width: 0;
  }

  .url-field-row {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }

  .url-field {
    flex: 1;
    min-width: 0;
    height: var(--control-h);
    background: var(--surface);
    color: var(--fg);
    border: 1px solid var(--border-control);
    border-radius: var(--radius-sm);
    padding: 0 var(--space-2);
    font-family: var(--font-mono);
    font-size: var(--text-xs);
  }

  .url-field.has-warning {
    border-color: var(--warn);
  }

  .url-field:focus-visible {
    outline: none;
    box-shadow: var(--focus-ring);
  }

  .unresolved-badge {
    display: inline-flex;
    align-items: center;
    padding: 2px var(--space-2);
    border-radius: var(--radius-pill);
    background: var(--status-healed-bg);
    color: var(--warn);
    font-size: var(--text-xs);
    white-space: nowrap;
  }

  .readiness-hint {
    margin: var(--space-1) 0 0;
    font-size: var(--text-xs);
    color: var(--meta);
  }

  .var-listbox,
  .var-tooltip {
    position: absolute;
    left: 0;
    right: 0;
    top: calc(var(--control-h) + var(--space-1));
    z-index: var(--z-menu);
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    box-shadow: var(--elev-overlay);
    padding: var(--space-1);
    margin: 0;
    list-style: none;
  }

  .var-option {
    display: grid;
    grid-template-columns: auto auto 1fr;
    gap: var(--space-2);
    align-items: center;
    padding: var(--space-1) var(--space-2);
    border-radius: var(--radius-sm);
    cursor: pointer;
    font-size: var(--text-xs);
  }

  .var-option.active,
  .var-option:hover {
    background: var(--sel);
  }

  .var-name,
  .tooltip-name {
    font-family: var(--font-mono);
    color: var(--accent-fg);
  }

  .var-origin,
  .tooltip-origin {
    color: var(--meta);
    font-size: var(--text-2xs);
  }

  .var-val,
  .tooltip-val {
    font-family: var(--font-mono);
    color: var(--fg-2);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    text-align: right;
  }

  .tooltip-row {
    display: grid;
    grid-template-columns: auto 1fr auto;
    gap: var(--space-2);
    align-items: center;
    padding: 2px var(--space-2);
    font-size: var(--text-xs);
  }
</style>
