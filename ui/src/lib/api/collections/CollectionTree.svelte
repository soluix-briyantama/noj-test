<script lang="ts">
  import type { CollectionNode } from './types';

  export type ContextAction =
    | 'new-request'
    | 'new-folder'
    | 'rename'
    | 'duplicate'
    | 'move-to'
    | 'delete';

  interface Props {
    nodes: CollectionNode[];
    selectedId?: string | null;
    dirtyIds?: ReadonlySet<string>;
    onSelect?: (node: CollectionNode) => void;
    onAction?: (action: ContextAction, node: CollectionNode) => void;
    onReorder?: (nodeId: string, direction: 'up' | 'down') => void;
  }

  let {
    nodes,
    selectedId = null,
    dirtyIds,
    onSelect,
    onAction,
    onReorder,
  }: Props = $props();

  let filterText = $state('');
  let collapsed = $state<Record<string, boolean>>({});
  let menuNode = $state<CollectionNode | null>(null);

  function filterNodes(list: CollectionNode[], query: string): CollectionNode[] {
    if (!query) return list;
    const out: CollectionNode[] = [];
    for (const node of list) {
      const selfMatches =
        node.name.toLowerCase().includes(query) ||
        (node.method?.toLowerCase().includes(query) ?? false);
      const filteredChildren = node.children ? filterNodes(node.children, query) : [];
      if (selfMatches) {
        out.push(node);
      } else if (filteredChildren.length > 0) {
        out.push({
          ...node,
          children: filteredChildren,
        });
      }
    }
    return out;
  }

  let visibleNodes = $derived(filterNodes(nodes, filterText.trim().toLowerCase()));

  function toggleCollapse(id: string) {
    collapsed = { ...collapsed, [id]: !collapsed[id] };
  }

  function openMenu(node: CollectionNode, e: MouseEvent) {
    e.preventDefault();
    e.stopPropagation();
    menuNode = node;
  }

  function triggerAction(action: ContextAction) {
    if (!menuNode) return;
    const target = menuNode;
    menuNode = null;
    onAction?.(action, target);
  }

  function handleRowKeydown(node: CollectionNode, e: KeyboardEvent) {
    if (e.altKey && e.key === 'ArrowUp') {
      e.preventDefault();
      onReorder?.(node.id, 'up');
    } else if (e.altKey && e.key === 'ArrowDown') {
      e.preventDefault();
      onReorder?.(node.id, 'down');
    } else if (e.key === 'Escape' && menuNode) {
      e.preventDefault();
      menuNode = null;
    }
  }

  function methodClass(method?: string): string {
    switch (method) {
      case 'GET':
        return 'method-get';
      case 'POST':
        return 'method-post';
      case 'PUT':
      case 'PATCH':
        return 'method-put';
      case 'DELETE':
        return 'method-delete';
      default:
        return 'method-other';
    }
  }
</script>

{#snippet renderList(items: CollectionNode[], depth: number)}
  {#each items as node (node.id)}
    {@const isContainer = node.kind === 'collection' || node.kind === 'folder'}
    {@const isCollapsed = Boolean(collapsed[node.id]) && filterText.trim() === ''}
    {@const isDirty = dirtyIds?.has(node.id) ?? false}
    <div
      class="tree-row"
      class:selected={selectedId === node.id}
      style:padding-left={`${8 + depth * 14}px`}
      role="treeitem"
      aria-selected={selectedId === node.id}
      aria-expanded={isContainer ? !isCollapsed : undefined}
      tabindex="0"
      data-testid={`tree-node-${node.id}`}
      onclick={() => onSelect?.(node)}
      oncontextmenu={(e) => openMenu(node, e)}
      onkeydown={(e) => handleRowKeydown(node, e)}
    >
      {#if isContainer}
        <button
          type="button"
          class="twisty"
          aria-label={isCollapsed ? `Expand ${node.name}` : `Collapse ${node.name}`}
          onclick={(e) => {
            e.stopPropagation();
            toggleCollapse(node.id);
          }}
        >
          {isCollapsed ? '▸' : '▾'}
        </button>
      {:else if node.method}
        <span class={`method-badge ${methodClass(node.method)}`} data-testid={`method-badge-${node.id}`}>
          {node.method}
        </span>
      {/if}

      <span class="node-name">{node.name}</span>

      {#if isDirty}
        <span class="dirty-dot" title="Unsaved changes" aria-label="Unsaved changes">●</span>
      {/if}

      <button
        type="button"
        class="menu-trigger"
        aria-label={`Actions for ${node.name}`}
        data-testid={`tree-menu-btn-${node.id}`}
        onclick={(e) => openMenu(node, e)}
      >
        ⋯
      </button>
    </div>

    {#if isContainer && !isCollapsed && node.children && node.children.length > 0}
      {@render renderList(node.children, depth + 1)}
    {/if}
  {/each}
{/snippet}

<aside class="collection-tree" aria-label="API Collections" data-testid="collection-tree">
  <div class="tree-toolbar">
    <input
      type="search"
      class="filter-input"
      placeholder="Filter collections..."
      aria-label="Filter collections"
      data-testid="collection-filter-input"
      bind:value={filterText}
    />
  </div>

  <div class="tree-body" role="tree">
    {#if visibleNodes.length === 0}
      <p class="empty">No matching items.</p>
    {:else}
      {@render renderList(visibleNodes, 0)}
    {/if}
  </div>

  {#if menuNode}
    <div class="context-menu" role="menu" aria-label={`Actions for ${menuNode.name}`} data-testid="collection-context-menu">
      <button type="button" role="menuitem" data-testid="ctx-new-request" onclick={() => triggerAction('new-request')}>
        New request
      </button>
      <button type="button" role="menuitem" data-testid="ctx-new-folder" onclick={() => triggerAction('new-folder')}>
        New folder
      </button>
      <button type="button" role="menuitem" data-testid="ctx-rename" onclick={() => triggerAction('rename')}>
        Rename
      </button>
      <button type="button" role="menuitem" data-testid="ctx-duplicate" onclick={() => triggerAction('duplicate')}>
        Duplicate
      </button>
      <button type="button" role="menuitem" data-testid="ctx-move-to" onclick={() => triggerAction('move-to')}>
        Move to...
      </button>
      <button type="button" role="menuitem" class="danger" data-testid="ctx-delete" onclick={() => triggerAction('delete')}>
        Delete
      </button>
    </div>
  {/if}
</aside>

<style>
  .collection-tree {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    padding: var(--space-2);
    color: var(--fg);
  }

  .filter-input {
    width: 100%;
    height: var(--control-h);
    background: var(--bg);
    color: var(--fg);
    border: 1px solid var(--border-control);
    border-radius: var(--radius-sm);
    padding: 0 var(--space-2);
    font-size: var(--text-xs);
    box-sizing: border-box;
  }

  .tree-body {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .tree-row {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-height: 28px;
    padding-right: var(--space-2);
    border-radius: var(--radius-sm);
    cursor: pointer;
    font-size: var(--text-xs);
  }

  .tree-row:hover {
    background: var(--hover2);
  }

  .tree-row.selected {
    background: var(--sel);
    color: var(--accent-fg);
  }

  .twisty {
    background: transparent;
    border: none;
    color: var(--muted);
    cursor: pointer;
    padding: 0 2px;
    font-size: var(--text-xs);
  }

  .method-badge {
    font-family: var(--font-mono);
    font-size: var(--text-2xs);
    font-weight: var(--weight-semibold);
    min-width: 42px;
    text-align: center;
    padding: 1px 4px;
    border-radius: var(--radius-sm);
    background: var(--surface);
  }

  .method-get { color: var(--success); }
  .method-post { color: var(--accent-fg); }
  .method-put { color: var(--warn); }
  .method-delete { color: var(--danger); }
  .method-other { color: var(--muted); }

  .node-name {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .dirty-dot {
    color: var(--warn);
    font-size: 10px;
  }

  .menu-trigger {
    background: transparent;
    border: none;
    color: var(--meta);
    cursor: pointer;
    padding: 0 var(--space-1);
    border-radius: var(--radius-sm);
  }

  .menu-trigger:hover {
    background: var(--hover2);
    color: var(--fg);
  }

  .empty {
    margin: var(--space-2);
    font-size: var(--text-xs);
    color: var(--meta);
  }

  .context-menu {
    position: absolute;
    right: var(--space-2);
    top: 44px;
    z-index: var(--z-menu);
    min-width: 160px;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    box-shadow: var(--elev-overlay);
    padding: var(--space-1);
    display: flex;
    flex-direction: column;
  }

  .context-menu button {
    background: transparent;
    border: none;
    color: var(--fg);
    text-align: left;
    padding: var(--space-1) var(--space-2);
    border-radius: var(--radius-sm);
    font-size: var(--text-xs);
    cursor: pointer;
  }

  .context-menu button:hover {
    background: var(--hover2);
  }

  .context-menu button.danger {
    color: var(--danger);
  }
</style>
