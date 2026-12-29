<script lang="ts">
  interface Props {
    headers: Array<[string, string]>;
  }

  let { headers }: Props = $props();

  type SortCol = 'none' | 'name' | 'value';

  let filterText = $state('');
  let sortCol = $state<SortCol>('none');
  let sortDir = $state<'asc' | 'desc'>('asc');

  function toggleSort(col: 'name' | 'value') {
    if (sortCol === col) {
      sortDir = sortDir === 'asc' ? 'desc' : 'asc';
    } else {
      sortCol = col;
      sortDir = 'asc';
    }
  }

  let rows = $derived.by(() => {
    const q = filterText.trim().toLowerCase();
    const indexed = headers.map(([name, value], index) => ({ index, name, value }));
    const filtered = q
      ? indexed.filter((r) => r.name.toLowerCase().includes(q) || r.value.toLowerCase().includes(q))
      : indexed;
    if (sortCol === 'none') return filtered;
    const dir = sortDir === 'asc' ? 1 : -1;
    return [...filtered].sort((a, b) => {
      const av = sortCol === 'name' ? a.name.toLowerCase() : a.value.toLowerCase();
      const bv = sortCol === 'name' ? b.name.toLowerCase() : b.value.toLowerCase();
      if (av < bv) return -dir;
      if (av > bv) return dir;
      return a.index - b.index;
    });
  });
</script>

<section class="headers-table-wrap stack" aria-label="Response Headers">
  <div class="headers-toolbar">
    <input
      type="search"
      aria-label="Filter response headers"
      placeholder="Filter headers…"
      bind:value={filterText}
    />
    <span class="meta tabular">{rows.length} / {headers.length}</span>
  </div>

  {#if rows.length === 0}
    <p class="meta">No matching headers.</p>
  {:else}
    <table class="headers-table mono" data-testid="response-headers-table">
      <thead>
        <tr>
          <th>
            <button type="button" class="sort-btn" onclick={() => toggleSort('name')}>
              Name {sortCol === 'name' ? (sortDir === 'asc' ? '▲' : '▼') : ''}
            </button>
          </th>
          <th>
            <button type="button" class="sort-btn" onclick={() => toggleSort('value')}>
              Value {sortCol === 'value' ? (sortDir === 'asc' ? '▲' : '▼') : ''}
            </button>
          </th>
        </tr>
      </thead>
      <tbody>
        {#each rows as row (row.index)}
          <tr>
            <td class="hdr-name">{row.name}</td>
            <td class="hdr-val">{row.value}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  {/if}
</section>

<style>
  .headers-table-wrap {
    display: grid;
    gap: var(--space-2);
  }
  .headers-toolbar {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }
  .headers-toolbar input {
    flex: 1;
    min-width: 0;
  }
  .headers-table {
    width: 100%;
    border-collapse: collapse;
    font-size: var(--text-xs);
  }
  .headers-table th,
  .headers-table td {
    text-align: left;
    padding: var(--space-1) var(--space-2);
    border-bottom: 1px solid var(--border-soft);
    vertical-align: top;
  }
  .sort-btn {
    background: none;
    border: none;
    padding: 0;
    color: var(--meta);
    font: inherit;
    font-weight: var(--weight-medium);
    cursor: pointer;
  }
  .sort-btn:hover {
    color: var(--fg);
  }
  .hdr-name {
    color: var(--fg-2);
    font-weight: var(--weight-medium);
    width: 34%;
    overflow-wrap: anywhere;
  }
  .hdr-val {
    overflow-wrap: anywhere;
  }
</style>
