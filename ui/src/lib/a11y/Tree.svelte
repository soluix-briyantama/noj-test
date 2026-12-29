<script lang="ts" module>
  export interface TreeNode {
    id: string;
    label: string;
    children?: TreeNode[];
    disabled?: boolean;
    meta?: string;
  }

  export interface FlatItem {
    node: TreeNode;
    level: number;
    setSize: number;
    posInSet: number;
    parentId: string | null;
    hasChildren: boolean;
    expanded: boolean;
  }

  export type { FlatItem as TreeFlatItem };
</script>

<script lang="ts">
  import { tick, type Snippet } from 'svelte';

  interface Props {
    nodes: TreeNode[];
    label?: string;
    expandedIds?: string[];
    selectedId?: string | null;
    rowHeight?: number;
    viewportHeight?: number;
    overscan?: number;
    onSelect?: (node: TreeNode) => void;
    onToggle?: (node: TreeNode, expanded: boolean) => void;
    row?: Snippet<[FlatItem]>;
  }

  let {
    nodes,
    label = 'Tree',
    expandedIds = $bindable<string[]>([]),
    selectedId = $bindable<string | null>(null),
    rowHeight = 32,
    viewportHeight = 360,
    overscan = 6,
    onSelect,
    onToggle,
    row,
  }: Props = $props();

  let scrollTop = $state(0);
  let focusedId = $state<string | null>(null);
  let containerEl = $state<HTMLDivElement | null>(null);

  const expandedSet = $derived(new Set(expandedIds));

  const flatItems = $derived.by((): FlatItem[] => {
    const out: FlatItem[] = [];
    const walk = (list: TreeNode[], level: number, parentId: string | null): void => {
      const setSize = list.length;
      for (let i = 0; i < list.length; i += 1) {
        const node = list[i];
        if (!node) continue;
        const hasChildren = Boolean(node.children && node.children.length > 0);
        const expanded = hasChildren && expandedSet.has(node.id);
        out.push({
          node,
          level,
          setSize,
          posInSet: i + 1,
          parentId,
          hasChildren,
          expanded,
        });
        if (expanded && node.children) {
          walk(node.children, level + 1, node.id);
        }
      }
    };
    walk(nodes, 1, null);
    return out;
  });

  const activeId = $derived.by((): string | null => {
    if (focusedId && flatItems.some((item) => item.node.id === focusedId)) return focusedId;
    if (selectedId && flatItems.some((item) => item.node.id === selectedId)) return selectedId;
    return flatItems[0]?.node.id ?? null;
  });

  const totalHeight = $derived(flatItems.length * rowHeight);
  const startIndex = $derived(Math.max(0, Math.floor(scrollTop / rowHeight) - overscan));
  const visibleCount = $derived(Math.ceil(viewportHeight / rowHeight) + overscan * 2);
  const endIndex = $derived(Math.min(flatItems.length, startIndex + visibleCount));
  const visibleItems = $derived(flatItems.slice(startIndex, endIndex));

  function setExpanded(node: TreeNode, nextExpanded: boolean): void {
    expandedIds = nextExpanded
      ? expandedIds.includes(node.id)
        ? expandedIds
        : [...expandedIds, node.id]
      : expandedIds.filter((id) => id !== node.id);
    onToggle?.(node, nextExpanded);
  }

  function selectItem(item: FlatItem): void {
    if (item.node.disabled) return;
    selectedId = item.node.id;
    focusedId = item.node.id;
    onSelect?.(item.node);
  }

  async function focusIndex(index: number): Promise<void> {
    const item = flatItems[index];
    if (!item) return;
    focusedId = item.node.id;

    const itemTop = index * rowHeight;
    const itemBottom = itemTop + rowHeight;
    if (itemTop < scrollTop) {
      scrollTop = itemTop;
      if (containerEl) containerEl.scrollTop = scrollTop;
    } else if (itemBottom > scrollTop + viewportHeight) {
      scrollTop = itemBottom - viewportHeight;
      if (containerEl) containerEl.scrollTop = scrollTop;
    }

    await tick();
    const el = containerEl?.querySelector<HTMLElement>(
      `[data-tree-id="${CSS.escape ? CSS.escape(item.node.id) : item.node.id}"]`,
    );
    el?.focus();
  }

  function handleScroll(event: Event): void {
    const target = event.currentTarget;
    if (target instanceof HTMLElement) {
      scrollTop = target.scrollTop;
    }
  }

  function isEditableTarget(target: EventTarget | null): boolean {
    if (!(target instanceof HTMLElement)) return false;
    const tag = target.tagName;
    return tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT' || target.isContentEditable;
  }

  function handleKeydown(event: KeyboardEvent): void {
    if (flatItems.length === 0) return;

    if (event.altKey && (event.key === 'ArrowUp' || event.key === 'ArrowDown')) {
      return;
    }

    if (isEditableTarget(event.target)) {
      if (event.key === 'Escape' && event.target instanceof HTMLElement) {
        const treeItem = event.target.closest<HTMLElement>('[role="treeitem"]');
        if (treeItem) {
          event.preventDefault();
          treeItem.focus();
        }
      }
      return;
    }

    const currentIndex = flatItems.findIndex((item) => item.node.id === activeId);
    const index = currentIndex >= 0 ? currentIndex : 0;
    const current = flatItems[index];
    if (!current) return;

    switch (event.key) {
      case 'ArrowDown':
        event.preventDefault();
        if (index + 1 < flatItems.length) void focusIndex(index + 1);
        break;
      case 'ArrowUp':
        event.preventDefault();
        if (index > 0) void focusIndex(index - 1);
        break;
      case 'ArrowRight':
        event.preventDefault();
        if (current.hasChildren && !current.expanded) {
          setExpanded(current.node, true);
        } else if (current.hasChildren && current.expanded && index + 1 < flatItems.length) {
          void focusIndex(index + 1);
        }
        break;
      case 'ArrowLeft':
        event.preventDefault();
        if (current.hasChildren && current.expanded) {
          setExpanded(current.node, false);
        } else if (current.parentId) {
          const parentIdx = flatItems.findIndex((item) => item.node.id === current.parentId);
          if (parentIdx >= 0) void focusIndex(parentIdx);
        }
        break;
      case 'Home':
        event.preventDefault();
        void focusIndex(0);
        break;
      case 'End':
        event.preventDefault();
        void focusIndex(flatItems.length - 1);
        break;
      case 'Enter':
      case ' ':
        event.preventDefault();
        selectItem(current);
        break;
    }
  }
</script>

<div
  bind:this={containerEl}
  class="tree-viewport"
  role="tree"
  tabindex="-1"
  aria-label={label}
  style:max-height="{viewportHeight}px"
  onscroll={handleScroll}
  onkeydown={handleKeydown}
>
  <div class="tree-spacer" style:height="{totalHeight}px">
    <div class="tree-window" style:transform="translateY({startIndex * rowHeight}px)">
      {#each visibleItems as item (item.node.id)}
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <div
          class="tree-item"
          class:selected={selectedId === item.node.id}
          class:disabled={item.node.disabled}
          role="treeitem"
          tabindex={activeId === item.node.id ? 0 : -1}
          aria-level={item.level}
          aria-setsize={item.setSize}
          aria-posinset={item.posInSet}
          aria-selected={selectedId === item.node.id}
          aria-expanded={item.hasChildren ? item.expanded : undefined}
          aria-disabled={item.node.disabled ? 'true' : undefined}
          data-tree-id={item.node.id}
          style:height="{rowHeight}px"
          style:padding-inline-start="{(item.level - 1) * 16 + 8}px"
          onclick={(event) => {
            if (!row) {
              if (item.hasChildren) setExpanded(item.node, !item.expanded);
              selectItem(item);
              return;
            }
            if (
              event.target instanceof HTMLElement &&
              event.target.closest('button, input, select, textarea, a')
            ) {
              selectedId = item.node.id;
              focusedId = item.node.id;
              return;
            }
            selectItem(item);
          }}
          onfocus={() => {
            focusedId = item.node.id;
          }}
        >
          {#if row}
            {@render row(item)}
          {:else}
            <span class="tree-twist" aria-hidden="true">
              {#if item.hasChildren}
                {item.expanded ? '▾' : '▸'}
              {/if}
            </span>
            <span class="tree-label">{item.node.label}</span>
            {#if item.node.meta}
              <span class="tree-meta">{item.node.meta}</span>
            {/if}
          {/if}
        </div>
      {/each}
    </div>
  </div>
</div>

<style>
  .tree-viewport {
    overflow-y: auto;
    position: relative;
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--panel);
  }

  .tree-spacer {
    position: relative;
    width: 100%;
  }

  .tree-window {
    position: absolute;
    inset-inline: 0;
    top: 0;
  }

  .tree-item {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    padding-inline-end: var(--space-2);
    cursor: pointer;
    user-select: none;
    color: var(--fg);
    font-size: var(--text-sm);
  }

  .tree-item:hover {
    background: var(--hover2);
  }

  .tree-item.selected {
    background: var(--sel);
    color: var(--fg);
    font-weight: var(--weight-medium);
  }

  .tree-item.disabled {
    color: var(--meta);
    cursor: not-allowed;
  }

  .tree-item:focus-visible {
    outline: var(--focus-ring-width, 2px) solid var(--focus-ring-color, var(--focus));
    outline-offset: -2px;
  }

  .tree-twist {
    width: 14px;
    text-align: center;
    color: var(--muted);
    flex-shrink: 0;
  }

  .tree-label {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    flex: 1;
    min-width: 0;
  }

  .tree-meta {
    color: var(--meta);
    font-size: var(--text-xs);
    font-family: var(--font-mono);
    flex-shrink: 0;
  }
</style>
