<script lang="ts">
  import EmptyState from './EmptyState.svelte';

  export type PaletteCategory =
    | 'web-test'
    | 'web-suite'
    | 'web-element'
    | 'api-collection'
    | 'api-request'
    | 'api-environment'
    | 'api-history';

  export interface CommandPaletteItem {
    id: string;
    label: string;
    category: PaletteCategory;
    subtitle?: string;
    keywords?: string[];
  }

  interface Props {
    open: boolean;
    items: CommandPaletteItem[];
    placeholder?: string;
    onSelect: (item: CommandPaletteItem) => void;
    onClose: () => void;
  }

  let {
    open,
    items,
    placeholder = 'Search Web tests, suites, elements, API collections, requests, environments, history…',
    onSelect,
    onClose,
  }: Props = $props();

  const CATEGORY_LABELS: Record<PaletteCategory, string> = {
    'web-test': 'Web Test',
    'web-suite': 'Web Suite',
    'web-element': 'Element',
    'api-collection': 'Collection',
    'api-request': 'Request',
    'api-environment': 'Environment',
    'api-history': 'History',
  };

  let query = $state('');
  let activeIndex = $state(0);

  let filtered = $derived.by(() => {
    const q = query.trim().toLowerCase();
    if (!q) return items;
    return items.filter((item) => {
      if (item.label.toLowerCase().includes(q)) return true;
      if (item.subtitle?.toLowerCase().includes(q)) return true;
      if (CATEGORY_LABELS[item.category].toLowerCase().includes(q)) return true;
      return item.keywords?.some((kw) => kw.toLowerCase().includes(q)) ?? false;
    });
  });

  let clampedIndex = $derived(
    filtered.length === 0 ? 0 : Math.min(activeIndex, filtered.length - 1),
  );

  function handleQueryInput(e: Event): void {
    query = (e.currentTarget as HTMLInputElement).value;
    activeIndex = 0;
  }

  function selectItem(item: CommandPaletteItem): void {
    onSelect(item);
    query = '';
    activeIndex = 0;
    onClose();
  }

  function handleKeydown(e: KeyboardEvent): void {
    if (e.key === 'Escape') {
      e.preventDefault();
      onClose();
      return;
    }
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      if (filtered.length > 0) {
        activeIndex = (clampedIndex + 1) % filtered.length;
      }
      return;
    }
    if (e.key === 'ArrowUp') {
      e.preventDefault();
      if (filtered.length > 0) {
        activeIndex = (clampedIndex - 1 + filtered.length) % filtered.length;
      }
      return;
    }
    if (e.key === 'Enter') {
      e.preventDefault();
      const target = filtered[clampedIndex];
      if (target) {
        selectItem(target);
      }
    }
  }
</script>

{#if open}
  <div class="scrim" data-testid="command-palette-scrim">
    <div
      class="palette"
      role="dialog"
      aria-modal="true"
      aria-label="Command palette"
      data-testid="command-palette"
      tabindex="-1"
      onkeydown={handleKeydown}
    >
      <div class="search-row">
        <input
          type="search"
          class="search-input"
          value={query}
          {placeholder}
          aria-label="Search commands and items"
          aria-autocomplete="list"
          aria-controls="command-palette-list"
          data-testid="command-palette-input"
          oninput={handleQueryInput}
        />
      </div>

      {#if filtered.length === 0}
        <div class="empty-wrap" data-testid="command-palette-empty">
          <EmptyState
            kind="search"
            title="No matching results"
            description={`No Web or API items match "${query.trim()}".`}
          />
        </div>
      {:else}
        <ul
          id="command-palette-list"
          class="results"
          role="listbox"
          aria-label="Search results"
          data-testid="command-palette-list"
        >
          {#each filtered as item, idx (item.id)}
            {@const isSelected = idx === clampedIndex}
            <li
              class="result-item"
              class:selected={isSelected}
              role="option"
              aria-selected={isSelected}
              tabindex="-1"
              data-testid={`palette-item-${item.id}`}
              onclick={() => selectItem(item)}
              onkeydown={(e) => {
                if (e.key === 'Enter' || e.key === ' ') {
                  e.preventDefault();
                  selectItem(item);
                }
              }}
              onmouseenter={() => {
                activeIndex = idx;
              }}
            >
              <span class="category-badge" data-category={item.category}>
                {CATEGORY_LABELS[item.category]}
              </span>
              <span class="item-text">
                <span class="item-label">{item.label}</span>
                {#if item.subtitle}
                  <span class="item-subtitle">{item.subtitle}</span>
                {/if}
              </span>
            </li>
          {/each}
        </ul>
      {/if}
    </div>
  </div>
{/if}

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: var(--z-overlay);
    display: flex;
    align-items: flex-start;
    justify-content: center;
    padding-top: 12vh;
    background: var(--scrim);
  }

  .palette {
    width: min(var(--palette-w), calc(100vw - var(--space-8)));
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    box-shadow: var(--elev-overlay);
    overflow: hidden;
    color: var(--fg);
  }

  .search-row {
    padding: var(--space-3);
    border-bottom: 1px solid var(--border-soft);
  }

  .search-input {
    width: 100%;
    height: var(--control-h);
    padding: 0 var(--space-3);
    border: 1px solid var(--border-control);
    border-radius: var(--radius-sm);
    background: var(--surface);
    color: var(--fg);
    font-size: var(--text-sm);
    box-sizing: border-box;
  }

  .search-input:focus {
    outline: none;
    box-shadow: var(--focus-ring);
  }

  .results {
    list-style: none;
    margin: 0;
    padding: var(--space-2);
    max-height: 360px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .result-item {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-2) var(--space-3);
    border-radius: var(--radius-sm);
    cursor: pointer;
    font-size: var(--text-sm);
  }

  .result-item.selected,
  .result-item:hover {
    background: var(--sel);
  }

  .category-badge {
    flex-shrink: 0;
    padding: 2px var(--space-2);
    border-radius: var(--radius-pill);
    background: var(--surface);
    border: 1px solid var(--border-soft);
    color: var(--accent-fg);
    font-size: var(--text-2xs);
    font-weight: var(--weight-medium);
  }

  .item-text {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .item-label {
    color: var(--fg);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .item-subtitle {
    font-size: var(--text-xs);
    color: var(--muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .empty-wrap {
    padding: var(--space-3);
  }
</style>
