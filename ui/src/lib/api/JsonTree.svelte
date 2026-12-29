<script lang="ts">
  interface Props {
    text: string;
  }

  let { text }: Props = $props();

  interface TreeRow {
    path: string;
    keyLabel: string;
    depth: number;
    expandable: boolean;
    summary: string;
    valueText: string;
    valueKind: 'object' | 'array' | 'string' | 'number' | 'boolean' | 'null';
  }

  let collapsedPaths = $state<Record<string, boolean>>({});
  let copiedNotice = $state<string | null>(null);

  let parseResult = $derived.by(() => {
    if (!text.trim()) return { ok: false as const, error: 'Empty body' };
    try {
      return { ok: true as const, value: JSON.parse(text) as unknown };
    } catch {
      return { ok: false as const, error: 'Response body is not valid JSON.' };
    }
  });

  function allContainerPaths(val: unknown, path = '$', acc: string[] = []): string[] {
    if (val && typeof val === 'object') {
      acc.push(path);
      if (Array.isArray(val)) {
        val.forEach((item, idx) => allContainerPaths(item, `${path}[${idx}]`, acc));
      } else {
        for (const [k, v] of Object.entries(val as Record<string, unknown>)) {
          const childPath = /^[A-Za-z_$][A-Za-z0-9_$]*$/.test(k) ? `${path}.${k}` : `${path}[${JSON.stringify(k)}]`;
          allContainerPaths(v, childPath, acc);
        }
      }
    }
    return acc;
  }

  let visibleRows = $derived.by((): TreeRow[] => {
    if (!parseResult.ok) return [];
    const rows: TreeRow[] = [];
    const walk = (val: unknown, path: string, keyLabel: string, depth: number) => {
      if (val === null) {
        rows.push({ path, keyLabel, depth, expandable: false, summary: 'null', valueText: 'null', valueKind: 'null' });
        return;
      }
      if (Array.isArray(val)) {
        rows.push({
          path,
          keyLabel,
          depth,
          expandable: val.length > 0,
          summary: `Array(${val.length})`,
          valueText: JSON.stringify(val),
          valueKind: 'array',
        });
        if (!collapsedPaths[path]) {
          val.forEach((item, idx) => walk(item, `${path}[${idx}]`, `[${idx}]`, depth + 1));
        }
        return;
      }
      if (typeof val === 'object') {
        const entries = Object.entries(val as Record<string, unknown>);
        rows.push({
          path,
          keyLabel,
          depth,
          expandable: entries.length > 0,
          summary: `{${entries.length}}`,
          valueText: JSON.stringify(val),
          valueKind: 'object',
        });
        if (!collapsedPaths[path]) {
          for (const [k, v] of entries) {
            const childPath = /^[A-Za-z_$][A-Za-z0-9_$]*$/.test(k) ? `${path}.${k}` : `${path}[${JSON.stringify(k)}]`;
            walk(v, childPath, k, depth + 1);
          }
        }
        return;
      }
      const kind = typeof val === 'string' ? 'string' : typeof val === 'number' ? 'number' : 'boolean';
      const formatted = typeof val === 'string' ? JSON.stringify(val) : String(val);
      rows.push({ path, keyLabel, depth, expandable: false, summary: formatted, valueText: typeof val === 'string' ? val : formatted, valueKind: kind });
    };
    walk(parseResult.value, '$', '$', 0);
    return rows;
  });

  function toggleNode(path: string) {
    collapsedPaths = { ...collapsedPaths, [path]: !collapsedPaths[path] };
  }

  function expandAll() {
    collapsedPaths = {};
  }

  function collapseAll() {
    if (!parseResult.ok) return;
    const next: Record<string, boolean> = {};
    for (const p of allContainerPaths(parseResult.value)) next[p] = true;
    collapsedPaths = next;
  }

  async function copyText(val: string, label: string) {
    try {
      await navigator.clipboard?.writeText(val);
      copiedNotice = `Copied ${label}`;
    } catch {
      copiedNotice = `Copy failed`;
    }
  }
</script>

<section class="json-tree stack" aria-label="JSON Tree View" data-testid="json-tree">
  {#if !parseResult.ok}
    <p class="meta">{parseResult.error}</p>
  {:else}
    <div class="tree-toolbar">
      <div class="btn-group">
        <button type="button" class="btn sm" onclick={expandAll}>Expand all</button>
        <button type="button" class="btn sm" onclick={collapseAll}>Collapse all</button>
      </div>
      {#if copiedNotice}
        <span class="meta" role="status">{copiedNotice}</span>
      {/if}
    </div>

    <div class="tree-rows mono" role="tree">
      {#each visibleRows as row (row.path)}
        {@const isCollapsed = Boolean(collapsedPaths[row.path])}
        <div
          class="tree-row"
          role="treeitem"
          aria-selected={false}
          aria-expanded={row.expandable ? !isCollapsed : undefined}
          style={`padding-left: ${row.depth * 16 + 8}px;`}
          data-testid={`tree-node-${row.path}`}
        >
          <span class="tree-main">
            {#if row.expandable}
              <button
                type="button"
                class="toggle-btn"
                aria-label={isCollapsed ? `Expand ${row.path}` : `Collapse ${row.path}`}
                onclick={() => toggleNode(row.path)}
              >
                {isCollapsed ? '▸' : '▾'}
              </button>
            {:else}
              <span class="toggle-spacer" aria-hidden="true"></span>
            {/if}
            <span class="node-key">{row.keyLabel}:</span>
            <span class="node-val" data-kind={row.valueKind}>{row.summary}</span>
          </span>
          <span class="node-actions">
            <button
              type="button"
              class="btn sm"
              aria-label={`Copy path ${row.path}`}
              onclick={() => copyText(row.path, row.path)}
            >
              Copy path
            </button>
            <button
              type="button"
              class="btn sm"
              aria-label={`Copy value at ${row.path}`}
              onclick={() => copyText(row.valueText, 'value')}
            >
              Copy value
            </button>
          </span>
        </div>
      {/each}
    </div>
  {/if}
</section>

<style>
  .json-tree {
    display: grid;
    gap: var(--space-2);
  }
  .tree-toolbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
    flex-wrap: wrap;
  }
  .tree-rows {
    max-height: 420px;
    overflow: auto;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    padding: var(--space-1) 0;
  }
  .tree-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
    padding-right: var(--space-2);
    min-height: 26px;
  }
  .tree-row:hover {
    background: var(--hover);
  }
  .tree-main {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    min-width: 0;
  }
  .toggle-btn {
    width: 18px;
    height: 18px;
    padding: 0;
    border: none;
    background: none;
    color: var(--muted);
    cursor: pointer;
    flex-shrink: 0;
  }
  .toggle-spacer {
    width: 18px;
    display: inline-block;
    flex-shrink: 0;
  }
  .node-key {
    color: var(--fg);
    font-weight: var(--weight-medium);
  }
  .node-val[data-kind='string'] { color: var(--success); }
  .node-val[data-kind='number'] { color: var(--accent-fg); }
  .node-val[data-kind='boolean'] { color: var(--warn); }
  .node-val[data-kind='null'] { color: var(--meta); }
  .node-val[data-kind='object'],
  .node-val[data-kind='array'] { color: var(--muted); }
  .node-actions {
    display: inline-flex;
    gap: var(--space-1);
    flex-shrink: 0;
  }
</style>
