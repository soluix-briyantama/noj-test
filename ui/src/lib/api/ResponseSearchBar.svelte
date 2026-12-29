<script lang="ts">
  import type { SearchMode } from './types';

  interface Props {
    query: string;
    mode: SearchMode;
    caseSensitive: boolean;
    matchCount?: number;
    activeMatchIndex?: number;
    onPrev?: () => void;
    onNext?: () => void;
  }

  let {
    query = $bindable(''),
    mode = $bindable<SearchMode>('text'),
    caseSensitive = $bindable(false),
    matchCount = 0,
    activeMatchIndex = 0,
    onPrev,
    onNext,
  }: Props = $props();

  const MODES: Array<{ value: SearchMode; label: string; placeholder: string }> = [
    { value: 'text', label: 'Text', placeholder: 'Search response text…' },
    { value: 'jsonpath', label: 'JSONPath', placeholder: 'Filter JSONPath (e.g. $.items[*].name)' },
    { value: 'xpath', label: 'XPath', placeholder: 'Filter XPath (e.g. //item/title)' },
  ];

  let activePlaceholder = $derived(
    MODES.find((m) => m.value === mode)?.placeholder ?? 'Search response…',
  );
</script>

<div class="search-bar" role="search" aria-label="Search or filter response" data-testid="response-search-bar">
  <select aria-label="Search mode" bind:value={mode}>
    {#each MODES as m (m.value)}
      <option value={m.value}>{m.label}</option>
    {/each}
  </select>

  <input
    type="search"
    class="mono search-input"
    aria-label="Search response"
    placeholder={activePlaceholder}
    bind:value={query}
  />

  {#if mode === 'text'}
    <button
      type="button"
      class="btn sm"
      class:pri={caseSensitive}
      aria-pressed={caseSensitive}
      aria-label="Match case"
      onclick={() => (caseSensitive = !caseSensitive)}
    >
      Aa
    </button>

    <span class="meta tabular match-count" data-testid="search-match-count">
      {#if !query}
        0 matches
      {:else if matchCount === 0}
        0 matches
      {:else}
        {activeMatchIndex + 1} / {matchCount}
      {/if}
    </span>

    <button
      type="button"
      class="btn sm"
      aria-label="Previous match"
      disabled={matchCount === 0}
      onclick={() => onPrev?.()}
    >
      Prev
    </button>
    <button
      type="button"
      class="btn sm"
      aria-label="Next match"
      disabled={matchCount === 0}
      onclick={() => onNext?.()}
    >
      Next
    </button>
  {/if}
</div>

<style>
  .search-bar {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    flex-wrap: wrap;
  }
  .search-input {
    flex: 1;
    min-width: 180px;
  }
  .match-count {
    min-width: 68px;
    text-align: center;
  }
</style>
