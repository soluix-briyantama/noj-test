<script lang="ts">
  import Tree, { type TreeNode } from '../../a11y/Tree.svelte';
  import { t } from '../../i18n/i18n.svelte';
  import { UndoStack } from '../../state/undo-stack.svelte';
  import { DYNAMIC_VAR_TOKENS } from '../signature/types';
  import {
    applyCstPatch,
    checkTypeChangeLoss,
    parseJsonCstSpanned,
    pathToId,
    searchJsonCst,
    type CstFieldType,
    type CstPatchOp,
    type CstPath,
    type CstValueInput,
    type SpannedNode,
  } from './vfeCst';
  import VfeLenientImportDialog from './VfeLenientImportDialog.svelte';
  import VfeRow, { type VfeRowMeta } from './VfeRow.svelte';
  import VfeToolbar from './VfeToolbar.svelte';
  import VfeTypeConfirmDialog from './VfeTypeConfirmDialog.svelte';

  interface Props {
    value: string;
    onchange: (next: string) => void;
    variables?: string[];
    readonly?: boolean;
    viewportHeight?: number;
  }

  interface PendingLossyChange {
    path: CstPath;
    fieldName: string;
    targetType: CstFieldType;
    reason: string;
  }

  let {
    value,
    onchange,
    variables = [],
    readonly = false,
    viewportHeight = 360,
  }: Props = $props();

  const datalistId = `vfe-vars-${Math.random().toString(36).slice(2, 9)}`;

  const undoStack = new UndoStack<string>(100);

  let searchQuery = $state('');
  let expandedIds = $state<string[]>([]);
  let selectedId = $state<string | null>(null);
  let pendingLossy = $state<PendingLossyChange | null>(null);
  let lenientOpen = $state(false);
  let dragSource = $state<VfeRowMeta | null>(null);

  const parsed = $derived(value.trim().length > 0 ? parseJsonCstSpanned(value) : null);
  const doc = $derived(parsed && parsed.ok ? parsed.doc : null);

  const allSuggestions = $derived.by(() => {
    // eslint-disable-next-line svelte/prefer-svelte-reactivity
    const seen = new Set<string>();
    const out: string[] = [];
    for (const name of variables) {
      const clean = name.trim();
      if (!clean) continue;
      const token = `{{${clean}}}`;
      if (seen.has(token)) continue;
      seen.add(token);
      out.push(token);
    }
    for (const token of DYNAMIC_VAR_TOKENS) {
      if (seen.has(token)) continue;
      seen.add(token);
      out.push(token);
    }
    return out;
  });

  const duplicateIdSet = $derived.by(() => {
    // eslint-disable-next-line svelte/prefer-svelte-reactivity
    const set = new Set<string>();
    if (!doc) return set;
    for (const p of doc.duplicatePaths) {
      set.add(pathToId(p));
    }
    return set;
  });

  const searchMatches = $derived.by(() => {
    const q = searchQuery.trim();
    if (!doc || !q) return null;
    return searchJsonCst(doc, q);
  });

  const searchVisibleIds = $derived.by(() => {
    if (!searchMatches) return null;
    // eslint-disable-next-line svelte/prefer-svelte-reactivity
    const set = new Set<string>();
    for (const path of searchMatches) {
      for (let len = 1; len <= path.length; len += 1) {
        set.add(pathToId(path.slice(0, len)));
      }
      if (path.length === 0) set.add('root');
    }
    return set;
  });

  const treeModel = $derived.by(() => {
    // eslint-disable-next-line svelte/prefer-svelte-reactivity
    const metaById = new Map<string, VfeRowMeta>();
    const allContainerIds: string[] = [];

    if (!doc) {
      return { nodes: [] as TreeNode[], metaById, allContainerIds };
    }

    const buildChildren = (
      node: SpannedNode,
      parentPath: CstPath,
      depth: number,
    ): TreeNode[] => {
      if (node.kind.type === 'object') {
        const entries = node.kind.entries;
        const out: TreeNode[] = [];
        for (let i = 0; i < entries.length; i += 1) {
          const entry = entries[i]!;
          const path: CstPath = [
            ...parentPath,
            { kind: 'objectEntry', index: i, key: entry.decodedKey },
          ];
          const id = pathToId(path);
          if (searchVisibleIds && !searchVisibleIds.has(id)) continue;

          const childNodes =
            entry.value.kind.type === 'object' || entry.value.kind.type === 'array'
              ? buildChildren(entry.value, path, depth + 1)
              : undefined;
          if (childNodes && childNodes.length > 0) {
            allContainerIds.push(id);
          }

          metaById.set(id, {
            id,
            path,
            parentPath,
            index: i,
            siblingCount: entries.length,
            isObjectEntry: true,
            keyName: entry.decodedKey,
            displayLabel: entry.decodedKey || `(empty key #${i})`,
            isDuplicate: duplicateIdSet.has(id),
            node: entry.value,
            depth,
          });

          out.push(
            childNodes
              ? { id, label: entry.decodedKey, children: childNodes }
              : { id, label: entry.decodedKey },
          );
        }
        return out;
      }

      if (node.kind.type === 'array') {
        const items = node.kind.items;
        const out: TreeNode[] = [];
        for (let i = 0; i < items.length; i += 1) {
          const item = items[i]!;
          const path: CstPath = [...parentPath, { kind: 'arrayIndex', index: i }];
          const id = pathToId(path);
          if (searchVisibleIds && !searchVisibleIds.has(id)) continue;

          const childNodes =
            item.kind.type === 'object' || item.kind.type === 'array'
              ? buildChildren(item, path, depth + 1)
              : undefined;
          if (childNodes && childNodes.length > 0) {
            allContainerIds.push(id);
          }

          metaById.set(id, {
            id,
            path,
            parentPath,
            index: i,
            siblingCount: items.length,
            isObjectEntry: false,
            keyName: `[${i}]`,
            displayLabel: `[${i}]`,
            isDuplicate: false,
            node: item,
            depth,
          });

          out.push(
            childNodes ? { id, label: `[${i}]`, children: childNodes } : { id, label: `[${i}]` },
          );
        }
        return out;
      }

      return [];
    };

    if (doc.root.kind.type === 'object' || doc.root.kind.type === 'array') {
      const nodes = buildChildren(doc.root, [], 1);
      return { nodes, metaById, allContainerIds };
    }

    if (searchVisibleIds && !searchVisibleIds.has('root')) {
      return { nodes: [] as TreeNode[], metaById, allContainerIds };
    }

    metaById.set('root', {
      id: 'root',
      path: [],
      parentPath: null,
      index: 0,
      siblingCount: 1,
      isObjectEntry: false,
      keyName: 'root',
      displayLabel: 'root',
      isDuplicate: false,
      node: doc.root,
      depth: 1,
    });
    return {
      nodes: [{ id: 'root', label: 'root' }],
      metaById,
      allContainerIds,
    };
  });

  const effectiveExpandedIds = $derived(
    searchVisibleIds ? treeModel.allContainerIds : expandedIds,
  );

  const rootKind = $derived<'object' | 'array' | 'primitive'>(
    !doc
      ? 'object'
      : doc.root.kind.type === 'array'
        ? 'array'
        : doc.root.kind.type === 'object'
          ? 'object'
          : 'primitive',
  );

  function commitSource(next: string, label: string): void {
    if (next === value) return;
    undoStack.push({ label, undo: value, redo: next });
    onchange(next);
  }

  function runPatch(op: CstPatchOp, label: string): boolean {
    if (readonly) return false;
    const base = value.trim().length === 0 ? '{}' : value;
    const res = applyCstPatch(base, op);
    if (!res.ok) return false;
    commitSource(res.source, label);
    return true;
  }

  function handleUndo(): void {
    if (readonly) return;
    const entry = undoStack.popUndo();
    if (!entry) return;
    undoStack.pushRedoOnly(entry);
    onchange(entry.undo);
  }

  function handleRedo(): void {
    if (readonly) return;
    const entry = undoStack.popRedo();
    if (!entry) return;
    undoStack.pushUndoKeepRedo(entry);
    onchange(entry.redo);
  }

  function handleToggleExpand(id: string, next: boolean): void {
    expandedIds = next
      ? expandedIds.includes(id)
        ? expandedIds
        : [...expandedIds, id]
      : expandedIds.filter((x) => x !== id);
  }

  function handleExpandAll(): void {
    expandedIds = [...treeModel.allContainerIds];
  }

  function handleCollapseAll(): void {
    expandedIds = [];
  }

  function nextUniqueKey(entries: { decodedKey: string }[]): string {
    const existing = new Set(entries.map((e) => e.decodedKey));
    let n = 1;
    while (existing.has(`field_${n}`)) n += 1;
    return `field_${n}`;
  }

  function handleAddRoot(): void {
    if (readonly) return;
    if (!doc) {
      commitSource('{\n  "field_1": ""\n}', 'Add field');
      return;
    }
    if (doc.root.kind.type === 'object') {
      const key = nextUniqueKey(doc.root.kind.entries);
      runPatch(
        {
          op: 'insertObjectEntry',
          parent: [],
          index: doc.root.kind.entries.length,
          key,
          value: { type: 'string', decoded: '' },
        },
        'Add field',
      );
    } else if (doc.root.kind.type === 'array') {
      runPatch(
        {
          op: 'insertArrayItem',
          parent: [],
          index: doc.root.kind.items.length,
          value: { type: 'string', decoded: '' },
        },
        'Add item',
      );
    }
  }

  function handleAddChild(path: CstPath, kind: 'object' | 'array'): void {
    if (readonly || !doc) return;
    const id = pathToId(path);
    const meta = treeModel.metaById.get(id);
    if (!meta) return;
    if (kind === 'object' && meta.node.kind.type === 'object') {
      const key = nextUniqueKey(meta.node.kind.entries);
      const ok = runPatch(
        {
          op: 'insertObjectEntry',
          parent: path,
          index: meta.node.kind.entries.length,
          key,
          value: { type: 'string', decoded: '' },
        },
        'Add child field',
      );
      if (ok && !expandedIds.includes(id)) expandedIds = [...expandedIds, id];
    } else if (kind === 'array' && meta.node.kind.type === 'array') {
      const ok = runPatch(
        {
          op: 'insertArrayItem',
          parent: path,
          index: meta.node.kind.items.length,
          value: { type: 'string', decoded: '' },
        },
        'Add array item',
      );
      if (ok && !expandedIds.includes(id)) expandedIds = [...expandedIds, id];
    }
  }

  function handleRenameKey(path: CstPath, newKey: string): void {
    runPatch({ op: 'renameKey', path, newKey }, 'Rename key');
  }

  function handleChangeValue(path: CstPath, nextVal: CstValueInput): void {
    runPatch({ op: 'setValue', path, value: nextVal }, 'Edit value');
  }

  function handleRequestTypeChange(
    path: CstPath,
    fieldName: string,
    node: SpannedNode,
    targetType: CstFieldType,
  ): void {
    const check = checkTypeChangeLoss(node, targetType);
    if (check.kind === 'safe') {
      runPatch({ op: 'changeType', path, targetType, confirmedLossy: false }, 'Change type');
      return;
    }
    pendingLossy = { path, fieldName, targetType, reason: check.reason };
  }

  function confirmLossyChange(): void {
    if (!pendingLossy) return;
    const { path, targetType } = pendingLossy;
    pendingLossy = null;
    runPatch({ op: 'changeType', path, targetType, confirmedLossy: true }, 'Change type');
  }

  function handleDelete(path: CstPath): void {
    runPatch({ op: 'deleteEntry', path }, 'Delete entry');
  }

  function handleMove(parentPath: CstPath, fromIndex: number, toIndex: number): void {
    if (fromIndex === toIndex) return;
    const ok = runPatch({ op: 'moveEntry', parent: parentPath, fromIndex, toIndex }, 'Reorder');
    if (!ok) return;
    const segPrefix = parentPath.length > 0 ? `${pathToId(parentPath)}/` : '';
    const movedMeta = selectedId ? treeModel.metaById.get(selectedId) : null;
    if (movedMeta) {
      const prefix = movedMeta.isObjectEntry ? 'o:' : 'a:';
      selectedId = `${segPrefix}${prefix}${toIndex}`;
    }
  }

  function handleDropOnRow(targetMeta: VfeRowMeta): void {
    if (!dragSource || !dragSource.parentPath || !targetMeta.parentPath) {
      dragSource = null;
      return;
    }
    if (pathToId(dragSource.parentPath) === pathToId(targetMeta.parentPath)) {
      handleMove(dragSource.parentPath, dragSource.index, targetMeta.index);
    }
    dragSource = null;
  }

  function handleContainerKeydown(event: KeyboardEvent): void {
    if ((event.ctrlKey || event.metaKey) && !event.altKey) {
      const key = event.key.toLowerCase();
      if (key === 'z' && !event.shiftKey && undoStack.canUndo) {
        event.preventDefault();
        handleUndo();
        return;
      }
      if ((key === 'z' && event.shiftKey) || key === 'y') {
        if (undoStack.canRedo) {
          event.preventDefault();
          handleRedo();
          return;
        }
      }
    }

    const target = event.target instanceof HTMLElement ? event.target : null;
    const treeItem = target?.closest<HTMLElement>('[role="treeitem"]') ?? null;
    const activeRowId = treeItem?.getAttribute('data-tree-id') ?? selectedId;
    const meta = activeRowId ? treeModel.metaById.get(activeRowId) : undefined;

    if (event.altKey && (event.key === 'ArrowUp' || event.key === 'ArrowDown')) {
      if (!readonly && meta && meta.parentPath !== null) {
        const delta = event.key === 'ArrowUp' ? -1 : 1;
        const targetIndex = meta.index + delta;
        if (targetIndex >= 0 && targetIndex < meta.siblingCount) {
          event.preventDefault();
          handleMove(meta.parentPath, meta.index, targetIndex);
        }
      }
      return;
    }

    if (target && target === treeItem) {
      if (event.key === 'Enter') {
        const focusTarget =
          treeItem.querySelector<HTMLElement>('[data-vfe-value]') ??
          treeItem.querySelector<HTMLElement>('[data-vfe-key]');
        if (focusTarget) {
          event.preventDefault();
          focusTarget.focus();
        }
      } else if (event.key === 'Delete' && !readonly && meta && meta.parentPath !== null) {
        event.preventDefault();
        handleDelete(meta.path);
      }
    }
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="vfe-root" data-testid="vertical-field-editor" onkeydown={handleContainerKeydown}>
  <VfeToolbar
    {searchQuery}
    onSearchChange={(q) => (searchQuery = q)}
    matchCount={searchMatches ? searchMatches.length : 0}
    canAddRoot={rootKind === 'object' || rootKind === 'array'}
    {rootKind}
    canUndo={undoStack.canUndo}
    canRedo={undoStack.canRedo}
    undoCount={undoStack.undo.length}
    redoCount={undoStack.redo.length}
    duplicateCount={doc ? doc.duplicatePaths.length : 0}
    {readonly}
    onExpandAll={handleExpandAll}
    onCollapseAll={handleCollapseAll}
    onAddRoot={handleAddRoot}
    onUndo={handleUndo}
    onRedo={handleRedo}
    onOpenLenient={() => (lenientOpen = true)}
  />

  <datalist id={datalistId}>
    {#each allSuggestions as item (item)}
      <option value={item}></option>
    {/each}
  </datalist>

  {#if !doc}
    <p class="vfe-empty" data-testid="vfe-empty-doc">{t('vfe.emptyDocument')}</p>
  {:else if treeModel.nodes.length === 0}
    <p class="vfe-empty" data-testid="vfe-empty-container">
      {#if searchQuery.trim().length > 0}
        {t('empty.noResults', { query: searchQuery.trim() })}
      {:else}
        {t('vfe.emptyContainer', { kind: rootKind })}
      {/if}
    </p>
  {:else}
    <Tree
      nodes={treeModel.nodes}
      label={t('vfe.treeLabel')}
      expandedIds={effectiveExpandedIds}
      bind:selectedId
      rowHeight={34}
      {viewportHeight}
      onToggle={(node, expanded) => handleToggleExpand(node.id, expanded)}
    >
      {#snippet row(item)}
        {@const meta = treeModel.metaById.get(item.node.id)}
        {#if meta}
          <VfeRow
            {meta}
            hasChildren={item.hasChildren}
            expanded={item.expanded}
            {readonly}
            {datalistId}
            onToggleExpand={handleToggleExpand}
            onRenameKey={handleRenameKey}
            onChangeValue={handleChangeValue}
            onRequestTypeChange={handleRequestTypeChange}
            onAddChild={handleAddChild}
            onDelete={handleDelete}
            onMove={handleMove}
            onDragStartRow={(m) => (dragSource = m)}
            onDropOnRow={handleDropOnRow}
          />
        {/if}
      {/snippet}
    </Tree>
  {/if}

  <VfeTypeConfirmDialog
    open={pendingLossy !== null}
    fieldName={pendingLossy?.fieldName ?? ''}
    targetType={pendingLossy?.targetType ?? 'string'}
    reason={pendingLossy?.reason ?? ''}
    onConfirm={confirmLossyChange}
    onCancel={() => (pendingLossy = null)}
  />

  <VfeLenientImportDialog
    open={lenientOpen}
    initialText={value}
    onApply={(normalized) => {
      lenientOpen = false;
      commitSource(normalized, 'Normalize lenient JSON');
    }}
    onCancel={() => (lenientOpen = false)}
  />
</div>

<style>
  .vfe-root {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .vfe-empty {
    margin: 0;
    padding: var(--space-3);
    border: 1px dashed var(--border);
    border-radius: var(--radius-sm);
    color: var(--meta);
    font-size: var(--text-xs);
    text-align: center;
  }
</style>
