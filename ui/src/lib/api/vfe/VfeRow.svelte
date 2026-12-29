<script lang="ts" module>
  import type { CstPath, SpannedNode } from './vfeCst';

  export interface VfeRowMeta {
    id: string;
    path: CstPath;
    parentPath: CstPath | null;
    index: number;
    siblingCount: number;
    isObjectEntry: boolean;
    keyName: string;
    displayLabel: string;
    isDuplicate: boolean;
    node: SpannedNode;
    depth: number;
  }
</script>

<script lang="ts">
  import { t } from '../../i18n/i18n.svelte';
  import { extractPlaceholders } from '../builder/variableExtension';
  import {
    DEFAULT_VFE_DEPTH_LIMIT,
    getFieldType,
    isValidJsonNumber,
    parsePlaceholderToken,
    type CstFieldType,
    type CstValueInput,
  } from './vfeCst';

  interface Props {
    meta: VfeRowMeta;
    hasChildren: boolean;
    expanded: boolean;
    readonly?: boolean;
    datalistId?: string;
    onToggleExpand: (id: string, next: boolean) => void;
    onRenameKey: (path: CstPath, newKey: string) => void;
    onChangeValue: (path: CstPath, value: CstValueInput) => void;
    onRequestTypeChange: (
      path: CstPath,
      fieldName: string,
      node: SpannedNode,
      targetType: CstFieldType,
    ) => void;
    onAddChild: (path: CstPath, kind: 'object' | 'array') => void;
    onDelete: (path: CstPath) => void;
    onMove: (parentPath: CstPath, fromIndex: number, toIndex: number) => void;
    onDragStartRow: (meta: VfeRowMeta) => void;
    onDropOnRow: (targetMeta: VfeRowMeta) => void;
  }

  let {
    meta,
    hasChildren,
    expanded,
    readonly = false,
    datalistId,
    onToggleExpand,
    onRenameKey,
    onChangeValue,
    onRequestTypeChange,
    onAddChild,
    onDelete,
    onMove,
    onDragStartRow,
    onDropOnRow,
  }: Props = $props();

  let numberDraft = $state<string | null>(null);
  let placeholderDraft = $state<string | null>(null);
  let rawDraft = $state<string | null>(null);

  const fieldType = $derived(getFieldType(meta.node.kind));
  const keyHasVar = $derived(
    meta.isObjectEntry && extractPlaceholders(meta.keyName).length > 0,
  );
  const stringHasVar = $derived(
    meta.node.kind.type === 'string' && extractPlaceholders(meta.node.kind.decoded).length > 0,
  );

  const numberValue = $derived(
    numberDraft !== null ? numberDraft : meta.node.kind.type === 'number' ? meta.node.kind.raw : '',
  );
  const numberInvalid = $derived(
    numberDraft !== null && numberDraft.length > 0 && !isValidJsonNumber(numberDraft),
  );

  const placeholderValue = $derived(
    placeholderDraft !== null
      ? placeholderDraft
      : meta.node.kind.type === 'placeholder'
        ? meta.node.kind.raw
        : '',
  );
  const placeholderInvalid = $derived(
    placeholderDraft !== null && parsePlaceholderToken(placeholderDraft) === null,
  );

  const rawFallbackValue = $derived(
    rawDraft !== null
      ? rawDraft
      : meta.node.kind.type === 'rawFallback'
        ? meta.node.kind.raw
        : '',
  );

  function handleNumberInput(next: string): void {
    numberDraft = next;
    if (isValidJsonNumber(next)) {
      onChangeValue(meta.path, { type: 'number', raw: next });
      numberDraft = null;
    }
  }

  function handleNumberBlur(): void {
    if (numberDraft !== null && isValidJsonNumber(numberDraft)) {
      onChangeValue(meta.path, { type: 'number', raw: numberDraft });
    }
    numberDraft = null;
  }

  function handlePlaceholderInput(next: string): void {
    placeholderDraft = next;
    if (parsePlaceholderToken(next) !== null) {
      onChangeValue(meta.path, { type: 'placeholder', raw: next });
      placeholderDraft = null;
    }
  }

  function handlePlaceholderBlur(): void {
    if (placeholderDraft !== null && parsePlaceholderToken(placeholderDraft) !== null) {
      onChangeValue(meta.path, { type: 'placeholder', raw: placeholderDraft });
    }
    placeholderDraft = null;
  }

  function handleRawFallbackBlur(): void {
    if (rawDraft !== null) {
      onChangeValue(meta.path, { type: 'rawJson', raw: rawDraft });
      rawDraft = null;
    }
  }

  const FIELD_TYPES: CstFieldType[] = [
    'string',
    'number',
    'boolean',
    'null',
    'object',
    'array',
    'placeholder',
  ];
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="vfe-row"
  data-testid="vfe-row-{meta.id}"
  draggable={!readonly && meta.parentPath !== null}
  ondragstart={() => onDragStartRow(meta)}
  ondragover={(e) => {
    if (!readonly && meta.parentPath !== null) e.preventDefault();
  }}
  ondrop={(e) => {
    e.preventDefault();
    onDropOnRow(meta);
  }}
>
  {#if hasChildren}
    <button
      type="button"
      class="vfe-twist-btn"
      data-testid="vfe-toggle-{meta.id}"
      aria-label={expanded
        ? t('a11y.collapseNode', { name: meta.displayLabel })
        : t('a11y.expandNode', { name: meta.displayLabel })}
      onclick={() => onToggleExpand(meta.id, !expanded)}
    >
      {expanded ? '▾' : '▸'}
    </button>
  {:else}
    <span class="vfe-twist-spacer" aria-hidden="true"></span>
  {/if}

  {#if meta.isObjectEntry}
    <input
      type="text"
      class="vfe-key-input"
      data-vfe-key
      data-testid="vfe-key-{meta.id}"
      aria-label={t('vfe.keyInputLabel', { name: meta.displayLabel })}
      list={datalistId}
      disabled={readonly}
      value={meta.keyName}
      onchange={(e) => onRenameKey(meta.path, e.currentTarget.value)}
    />
    {#if keyHasVar}
      <span class="vfe-badge vfe-badge-var">{t('vfe.variableBadge')}</span>
    {/if}
    {#if meta.isDuplicate}
      <span class="vfe-badge vfe-badge-warn" data-testid="vfe-dup-badge-{meta.id}">
        {t('vfe.duplicateBadge')}
      </span>
    {/if}
  {:else}
    <span class="vfe-index-label" data-testid="vfe-index-{meta.id}">{meta.displayLabel}</span>
  {/if}

  {#if meta.node.kind.type === 'rawFallback'}
    <span class="vfe-badge vfe-badge-warn" data-testid="vfe-depth-badge-{meta.id}">
      {t('vfe.depthLimitBadge', { limit: DEFAULT_VFE_DEPTH_LIMIT })}
    </span>
    <textarea
      class="vfe-raw-fallback"
      data-vfe-value
      data-testid="vfe-raw-fallback-{meta.id}"
      aria-label={t('vfe.rawFallbackLabel', { depth: meta.node.kind.depth })}
      rows={1}
      disabled={readonly}
      value={rawFallbackValue}
      oninput={(e) => (rawDraft = e.currentTarget.value)}
      onblur={handleRawFallbackBlur}
    ></textarea>
  {:else}
    <select
      class="vfe-type-select"
      data-testid="vfe-type-{meta.id}"
      aria-label={t('vfe.typeSelectLabel', { name: meta.displayLabel })}
      disabled={readonly}
      value={fieldType ?? 'string'}
      onchange={(e) =>
        onRequestTypeChange(
          meta.path,
          meta.displayLabel,
          meta.node,
          e.currentTarget.value as CstFieldType,
        )}
    >
      {#each FIELD_TYPES as ft (ft)}
        <option value={ft}>{ft}</option>
      {/each}
    </select>

    <div class="vfe-value-cell">
      {#if meta.node.kind.type === 'string'}
        <input
          type="text"
          class="vfe-value-input"
          data-vfe-value
          data-testid="vfe-value-{meta.id}"
          aria-label={t('vfe.valueInputLabel', { name: meta.displayLabel })}
          list={datalistId}
          disabled={readonly}
          value={meta.node.kind.decoded}
          oninput={(e) =>
            onChangeValue(meta.path, { type: 'string', decoded: e.currentTarget.value })}
        />
        {#if stringHasVar}
          <span class="vfe-badge vfe-badge-var">{t('vfe.variableBadge')}</span>
        {/if}
      {:else if meta.node.kind.type === 'number'}
        <input
          type="text"
          inputmode="decimal"
          class="vfe-value-input vfe-mono"
          class:invalid={numberInvalid}
          data-vfe-value
          data-testid="vfe-value-{meta.id}"
          aria-label={t('vfe.valueInputLabel', { name: meta.displayLabel })}
          aria-invalid={numberInvalid ? 'true' : undefined}
          title={numberInvalid ? t('vfe.invalidNumberHint') : undefined}
          disabled={readonly}
          value={numberValue}
          oninput={(e) => handleNumberInput(e.currentTarget.value)}
          onblur={handleNumberBlur}
        />
      {:else if meta.node.kind.type === 'boolean'}
        <label class="vfe-bool-toggle">
          <input
            type="checkbox"
            role="switch"
            data-vfe-value
            data-testid="vfe-value-{meta.id}"
            aria-label={t('vfe.booleanToggleLabel', { name: meta.displayLabel })}
            disabled={readonly}
            checked={meta.node.kind.value}
            onchange={(e) =>
              onChangeValue(meta.path, { type: 'boolean', value: e.currentTarget.checked })}
          />
          <span class="vfe-mono">{meta.node.kind.value ? 'true' : 'false'}</span>
        </label>
      {:else if meta.node.kind.type === 'null'}
        <span class="vfe-null-pill" data-testid="vfe-value-{meta.id}">null</span>
      {:else if meta.node.kind.type === 'placeholder'}
        <input
          type="text"
          class="vfe-value-input vfe-mono"
          class:invalid={placeholderInvalid}
          data-vfe-value
          data-testid="vfe-value-{meta.id}"
          aria-label={t('vfe.valueInputLabel', { name: meta.displayLabel })}
          aria-invalid={placeholderInvalid ? 'true' : undefined}
          title={placeholderInvalid ? t('vfe.invalidPlaceholderHint') : undefined}
          list={datalistId}
          disabled={readonly}
          value={placeholderValue}
          oninput={(e) => handlePlaceholderInput(e.currentTarget.value)}
          onblur={handlePlaceholderBlur}
        />
        <span class="vfe-badge vfe-badge-var">{t('vfe.variableBadge')}</span>
      {:else if meta.node.kind.type === 'object'}
        <span class="vfe-container-meta" data-testid="vfe-value-{meta.id}">
          {`{${meta.node.kind.entries.length}}`}
        </span>
        {#if !readonly}
          <button
            type="button"
            class="vfe-icon-btn"
            data-testid="vfe-add-child-{meta.id}"
            aria-label={t('vfe.addChild', { name: meta.displayLabel })}
            onclick={() => onAddChild(meta.path, 'object')}
          >
            +
          </button>
        {/if}
      {:else if meta.node.kind.type === 'array'}
        <span class="vfe-container-meta" data-testid="vfe-value-{meta.id}">
          {`[${meta.node.kind.items.length}]`}
        </span>
        {#if !readonly}
          <button
            type="button"
            class="vfe-icon-btn"
            data-testid="vfe-add-child-{meta.id}"
            aria-label={t('vfe.addChild', { name: meta.displayLabel })}
            onclick={() => onAddChild(meta.path, 'array')}
          >
            +
          </button>
        {/if}
      {/if}
    </div>
  {/if}

  {#if !readonly && meta.parentPath !== null}
    <div class="vfe-row-actions">
      <button
        type="button"
        class="vfe-icon-btn"
        data-testid="vfe-move-up-{meta.id}"
        aria-label={t('vfe.moveUp', { name: meta.displayLabel })}
        disabled={meta.index === 0}
        onclick={() => onMove(meta.parentPath!, meta.index, meta.index - 1)}
      >
        ↑
      </button>
      <button
        type="button"
        class="vfe-icon-btn"
        data-testid="vfe-move-down-{meta.id}"
        aria-label={t('vfe.moveDown', { name: meta.displayLabel })}
        disabled={meta.index >= meta.siblingCount - 1}
        onclick={() => onMove(meta.parentPath!, meta.index, meta.index + 1)}
      >
        ↓
      </button>
      <button
        type="button"
        class="vfe-icon-btn vfe-icon-btn-danger"
        data-testid="vfe-delete-{meta.id}"
        aria-label={t('vfe.deleteRow', { name: meta.displayLabel })}
        onclick={() => onDelete(meta.path)}
      >
        ×
      </button>
    </div>
  {/if}
</div>

<style>
  .vfe-row {
    display: flex;
    align-items: center;
    gap: var(--space-1);
    width: 100%;
    min-width: 0;
  }

  .vfe-twist-btn {
    width: 20px;
    height: 22px;
    padding: 0;
    border: none;
    background: transparent;
    color: var(--muted);
    cursor: pointer;
    flex-shrink: 0;
  }

  .vfe-twist-spacer {
    width: 20px;
    flex-shrink: 0;
  }

  .vfe-key-input {
    width: 140px;
    min-width: 80px;
    height: 24px;
    padding: 0 var(--space-1);
    background: var(--surface);
    color: var(--fg);
    border: 1px solid var(--border-control);
    border-radius: var(--radius-sm);
    font-family: var(--font-mono);
    font-size: var(--text-xs);
  }

  .vfe-index-label {
    min-width: 44px;
    font-family: var(--font-mono);
    font-size: var(--text-xs);
    color: var(--meta);
    flex-shrink: 0;
  }

  .vfe-type-select {
    height: 24px;
    padding: 0 var(--space-1);
    background: var(--surface);
    color: var(--fg);
    border: 1px solid var(--border-control);
    border-radius: var(--radius-sm);
    font-size: var(--text-xs);
    flex-shrink: 0;
  }

  .vfe-value-cell {
    display: flex;
    align-items: center;
    gap: var(--space-1);
    flex: 1;
    min-width: 0;
  }

  .vfe-value-input {
    flex: 1;
    min-width: 60px;
    height: 24px;
    padding: 0 var(--space-1);
    background: var(--surface);
    color: var(--fg);
    border: 1px solid var(--border-control);
    border-radius: var(--radius-sm);
    font-size: var(--text-xs);
  }

  .vfe-value-input.invalid {
    border-color: var(--fail);
  }

  .vfe-mono {
    font-family: var(--font-mono);
  }

  .vfe-bool-toggle {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    font-size: var(--text-xs);
    color: var(--fg);
  }

  .vfe-null-pill,
  .vfe-container-meta {
    font-family: var(--font-mono);
    font-size: var(--text-xs);
    color: var(--meta);
    padding: 0 var(--space-1);
  }

  .vfe-raw-fallback {
    flex: 1;
    min-width: 100px;
    height: 24px;
    padding: 2px var(--space-1);
    background: var(--surface);
    color: var(--fg);
    border: 1px solid var(--border-control);
    border-radius: var(--radius-sm);
    font-family: var(--font-mono);
    font-size: var(--text-xs);
    resize: none;
  }

  .vfe-badge {
    font-size: 10px;
    padding: 1px 5px;
    border-radius: var(--radius-sm);
    white-space: nowrap;
    flex-shrink: 0;
  }

  .vfe-badge-var {
    background: var(--sel);
    color: var(--accent);
  }

  .vfe-badge-warn {
    background: var(--status-healed-bg);
    color: var(--warn);
  }

  .vfe-row-actions {
    display: flex;
    align-items: center;
    gap: 2px;
    flex-shrink: 0;
  }

  .vfe-icon-btn {
    width: 22px;
    height: 22px;
    padding: 0;
    border: 1px solid var(--border-control);
    border-radius: var(--radius-sm);
    background: var(--surface);
    color: var(--fg);
    font-size: var(--text-xs);
    line-height: 1;
    cursor: pointer;
    flex-shrink: 0;
  }

  .vfe-icon-btn:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }

  .vfe-icon-btn-danger:hover:not(:disabled) {
    color: var(--fail);
    border-color: var(--fail);
  }
</style>
