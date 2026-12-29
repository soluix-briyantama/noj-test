<script lang="ts">
  import MoveControls from '../../components/MoveControls.svelte';
  import type { KeyValueRow } from './types';

  interface Props {
    rows: readonly KeyValueRow[];
    onChange: (rows: KeyValueRow[]) => void;
    keyPlaceholder?: string;
    valuePlaceholder?: string;
    descriptionPlaceholder?: string;
    showDescription?: boolean;
    addLabel?: string;
    keySuggestions?: readonly string[];
    getValueSuggestions?: (key: string) => readonly string[];
    listIdPrefix?: string;
    testId?: string;
  }

  let {
    rows,
    onChange,
    keyPlaceholder = 'Key',
    valuePlaceholder = 'Value',
    descriptionPlaceholder = 'Description',
    showDescription = true,
    addLabel = 'Add row',
    keySuggestions = [],
    getValueSuggestions,
    listIdPrefix = 'kv',
    testId = 'key-value-editor',
  }: Props = $props();

  let nextIdCounter = 1;

  function updateRow(index: number, patch: Partial<KeyValueRow>): void {
    const next = rows.map((row, i) => (i === index ? { ...row, ...patch } : row));
    onChange(next);
  }

  function addRow(): void {
    const id = `${listIdPrefix}-row-${Date.now()}-${nextIdCounter++}`;
    onChange([...rows, { id, key: '', value: '', description: '', enabled: true }]);
  }

  function removeRow(index: number): void {
    onChange(rows.filter((_, i) => i !== index));
  }

  function moveRow(from: number, to: number): void {
    if (to < 0 || to >= rows.length) return;
    const next = [...rows];
    const [moved] = next.splice(from, 1);
    if (!moved) return;
    next.splice(to, 0, moved);
    onChange(next);
  }

  const keyListId = $derived(`${listIdPrefix}-keys-datalist`);
</script>

<div class="kv-editor" data-testid={testId}>
  {#if keySuggestions.length > 0}
    <datalist id={keyListId} data-testid={`${testId}-key-suggestions`}>
      {#each keySuggestions as suggestion (suggestion)}
        <option value={suggestion}></option>
      {/each}
    </datalist>
  {/if}

  <table class="kv-table">
    <thead>
      <tr>
        <th class="col-check">On</th>
        <th>{keyPlaceholder}</th>
        <th>{valuePlaceholder}</th>
        {#if showDescription}
          <th>{descriptionPlaceholder}</th>
        {/if}
        <th class="col-actions">Actions</th>
      </tr>
    </thead>
    <tbody>
      {#each rows as row, index (row.id)}
        {@const valueSuggestions = getValueSuggestions ? getValueSuggestions(row.key) : []}
        {@const valueListId = `${listIdPrefix}-val-${row.id}`}
        <tr class:disabled-row={!row.enabled} data-testid={`${testId}-row-${index}`}>
          <td class="col-check">
            <input
              type="checkbox"
              checked={row.enabled}
              aria-label={`Enable row ${index + 1}`}
              onchange={(e) => updateRow(index, { enabled: e.currentTarget.checked })}
            />
          </td>
          <td>
            <input
              type="text"
              class="kv-input"
              placeholder={keyPlaceholder}
              list={keySuggestions.length > 0 ? keyListId : undefined}
              value={row.key}
              aria-label={`${keyPlaceholder} ${index + 1}`}
              oninput={(e) => updateRow(index, { key: e.currentTarget.value })}
            />
          </td>
          <td>
            <input
              type="text"
              class="kv-input"
              placeholder={valuePlaceholder}
              list={valueSuggestions.length > 0 ? valueListId : undefined}
              value={row.value}
              aria-label={`${valuePlaceholder} ${index + 1}`}
              oninput={(e) => updateRow(index, { value: e.currentTarget.value })}
            />
            {#if valueSuggestions.length > 0}
              <datalist id={valueListId}>
                {#each valueSuggestions as suggestion (suggestion)}
                  <option value={suggestion}></option>
                {/each}
              </datalist>
            {/if}
          </td>
          {#if showDescription}
            <td>
              <input
                type="text"
                class="kv-input"
                placeholder={descriptionPlaceholder}
                value={row.description ?? ''}
                aria-label={`${descriptionPlaceholder} ${index + 1}`}
                oninput={(e) => updateRow(index, { description: e.currentTarget.value })}
              />
            </td>
          {/if}
          <td class="col-actions">
            <div class="row-actions">
              <MoveControls
                {index}
                count={rows.length}
                itemLabel={row.key || `row ${index + 1}`}
                onMoveUp={() => moveRow(index, index - 1)}
                onMoveDown={() => moveRow(index, index + 1)}
              />
              <button
                type="button"
                class="del-btn"
                aria-label={`Delete row ${index + 1}`}
                onclick={() => removeRow(index)}
              >
                Delete
              </button>
            </div>
          </td>
        </tr>
      {/each}
    </tbody>
  </table>

  <button type="button" class="add-btn" data-testid={`${testId}-add`} onclick={addRow}>
    + {addLabel}
  </button>
</div>

<style>
  .kv-editor {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .kv-table {
    width: 100%;
    border-collapse: collapse;
    font-size: var(--text-xs);
  }

  .kv-table th,
  .kv-table td {
    padding: var(--space-1);
    border-bottom: 1px solid var(--border-soft);
    text-align: left;
  }

  .kv-table th {
    color: var(--meta);
    font-weight: var(--weight-medium);
  }

  .col-check {
    width: 32px;
    text-align: center;
  }

  .col-actions {
    width: 1%;
    white-space: nowrap;
  }

  .disabled-row {
    opacity: 0.55;
  }

  .kv-input {
    width: 100%;
    height: var(--control-h);
    background: var(--surface);
    color: var(--fg);
    border: 1px solid var(--border-control);
    border-radius: var(--radius-sm);
    padding: 0 var(--space-2);
    font-family: var(--font-mono);
    font-size: var(--text-xs);
  }

  .row-actions {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
  }

  .del-btn,
  .add-btn {
    background: var(--btn-bg);
    color: var(--btn-fg);
    border: 1px solid var(--btn-border);
    border-radius: var(--radius-sm);
    padding: var(--space-1) var(--space-2);
    font-size: var(--text-xs);
    cursor: pointer;
  }

  .add-btn {
    align-self: flex-start;
  }

  .del-btn:hover,
  .add-btn:hover {
    background: var(--btn-bg-hover);
  }
</style>
