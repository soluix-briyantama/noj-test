<script lang="ts">
  import { SECRET_MASK, type ResolvedVariable, type VariableScope } from './types';

  interface Props {
    open: boolean;
    variables: ResolvedVariable[];
    onClose?: () => void;
  }

  let { open, variables, onClose }: Props = $props();

  let query = $state('');

  let filtered = $derived.by(() => {
    const q = query.trim().toLowerCase();
    if (!q) return variables;
    return variables.filter(
      (v) => v.key.toLowerCase().includes(q) || v.scope.toLowerCase().includes(q),
    );
  });

  function scopeClass(scope: VariableScope): string {
    switch (scope) {
      case 'Local':
        return 'scope-local';
      case 'Env':
        return 'scope-env';
      case 'Folder':
        return 'scope-folder';
      case 'Collection':
        return 'scope-collection';
      case 'Global':
        return 'scope-global';
    }
  }
</script>

{#if open}
  <div class="quicklook-popover" role="dialog" aria-label="Effective Variables Quick-Look" data-testid="quicklook-popover">
    <header class="ql-header">
      <strong class="ql-title">Effective Variables</strong>
      {#if onClose}
        <button type="button" class="close-btn" aria-label="Close quick-look" onclick={onClose}>×</button>
      {/if}
    </header>

    <input
      type="search"
      class="ql-search"
      placeholder="Filter variables..."
      aria-label="Filter effective variables"
      data-testid="quicklook-search"
      bind:value={query}
    />

    {#if filtered.length === 0}
      <p class="empty">No effective variables.</p>
    {:else}
      <table class="ql-table" data-testid="quicklook-table">
        <thead>
          <tr>
            <th>Name</th>
            <th>Scope</th>
            <th>Value</th>
          </tr>
        </thead>
        <tbody>
          {#each filtered as v (v.key)}
            <tr data-testid={`quicklook-row-${v.key}`}>
              <td class="mono">{v.key}</td>
              <td>
                <span class={`scope-badge ${scopeClass(v.scope)}`} data-testid={`quicklook-scope-${v.key}`}>
                  {v.scope}
                </span>
              </td>
              <td class="mono" data-testid={`quicklook-value-${v.key}`}>
                {v.secret ? SECRET_MASK : v.value}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
  </div>
{/if}

<style>
  .quicklook-popover {
    width: min(460px, 100%);
    background: var(--surface);
    color: var(--fg);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    box-shadow: var(--elev-overlay);
    padding: var(--space-3);
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .ql-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .ql-title {
    font-size: var(--text-sm);
  }

  .close-btn {
    background: transparent;
    border: none;
    color: var(--muted);
    cursor: pointer;
    font-size: var(--text-base);
  }

  .ql-search {
    height: 28px;
    background: var(--bg);
    color: var(--fg);
    border: 1px solid var(--border-control);
    border-radius: var(--radius-sm);
    padding: 0 var(--space-2);
    font-size: var(--text-xs);
  }

  .ql-table {
    width: 100%;
    border-collapse: collapse;
    font-size: var(--text-xs);
  }

  .ql-table th {
    text-align: left;
    color: var(--meta);
    font-weight: var(--weight-medium);
    padding: var(--space-1);
    border-bottom: 1px solid var(--border-soft);
  }

  .ql-table td {
    padding: var(--space-1);
    border-bottom: 1px solid var(--border-soft);
  }

  .mono {
    font-family: var(--font-mono);
  }

  .scope-badge {
    display: inline-block;
    padding: 1px 6px;
    border-radius: var(--radius-pill);
    font-size: var(--text-2xs);
    font-weight: var(--weight-medium);
    border: 1px solid var(--border-soft);
  }

  .scope-local { background: var(--sel); color: var(--accent-fg); }
  .scope-env { background: var(--status-passed-bg); color: var(--success); }
  .scope-folder { background: var(--status-healed-bg); color: var(--warn); }
  .scope-collection { background: var(--status-running-bg); color: var(--accent-fg); }
  .scope-global { background: var(--status-ignored-bg); color: var(--muted); }

  .empty {
    margin: 0;
    font-size: var(--text-xs);
    color: var(--meta);
  }
</style>
