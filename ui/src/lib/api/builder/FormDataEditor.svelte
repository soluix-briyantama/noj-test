<script lang="ts">
  import type { FormDataFieldMode, FormDataRow } from './types';

  interface Props {
    rows: readonly FormDataRow[];
    onChange: (rows: FormDataRow[]) => void;
    onPickFile?: ((rowId: string) => void) | undefined;
  }

  let { rows, onChange, onPickFile }: Props = $props();

  let nextId = 1;

  function updateRow(index: number, patch: Partial<FormDataRow>): void {
    onChange(rows.map((r, i) => (i === index ? { ...r, ...patch } : r)));
  }

  function addRow(): void {
    onChange([
      ...rows,
      {
        id: `fd-${Date.now()}-${nextId++}`,
        key: '',
        mode: 'text',
        value: '',
        filePath: '',
        contentType: '',
        enabled: true,
      },
    ]);
  }

  function removeRow(index: number): void {
    onChange(rows.filter((_, i) => i !== index));
  }
</script>

<div class="form-data-editor" data-testid="form-data-editor">
  <table class="fd-table">
    <thead>
      <tr>
        <th class="col-check">On</th>
        <th>Key</th>
        <th class="col-mode">Type</th>
        <th>Value / File</th>
        <th>Content-Type</th>
        <th class="col-actions">Actions</th>
      </tr>
    </thead>
    <tbody>
      {#each rows as row, index (row.id)}
        <tr class:disabled-row={!row.enabled} data-testid={`form-data-row-${index}`}>
          <td class="col-check">
            <input
              type="checkbox"
              checked={row.enabled}
              aria-label={`Enable field ${index + 1}`}
              onchange={(e) => updateRow(index, { enabled: e.currentTarget.checked })}
            />
          </td>
          <td>
            <input
              type="text"
              class="fd-input"
              placeholder="Field name"
              aria-label={`Field name ${index + 1}`}
              value={row.key}
              oninput={(e) => updateRow(index, { key: e.currentTarget.value })}
            />
          </td>
          <td class="col-mode">
            <select
              class="fd-select"
              aria-label={`Field mode ${index + 1}`}
              value={row.mode}
              onchange={(e) =>
                updateRow(index, { mode: e.currentTarget.value as FormDataFieldMode })}
            >
              <option value="text">Text</option>
              <option value="file">File</option>
            </select>
          </td>
          <td>
            {#if row.mode === 'file'}
              <div class="file-cell">
                <input
                  type="text"
                  class="fd-input"
                  placeholder="path/to/file"
                  aria-label={`File path ${index + 1}`}
                  value={row.filePath}
                  oninput={(e) => updateRow(index, { filePath: e.currentTarget.value })}
                />
                <button
                  type="button"
                  class="fd-btn"
                  data-testid={`form-data-pick-${index}`}
                  onclick={() => onPickFile?.(row.id)}
                >
                  Pick file
                </button>
              </div>
            {:else}
              <input
                type="text"
                class="fd-input"
                placeholder="Value"
                aria-label={`Field value ${index + 1}`}
                value={row.value}
                oninput={(e) => updateRow(index, { value: e.currentTarget.value })}
              />
            {/if}
          </td>
          <td>
            <input
              type="text"
              class="fd-input"
              placeholder="auto"
              aria-label={`Content-Type override ${index + 1}`}
              value={row.contentType ?? ''}
              oninput={(e) => updateRow(index, { contentType: e.currentTarget.value })}
            />
          </td>
          <td class="col-actions">
            <button
              type="button"
              class="fd-btn"
              aria-label={`Delete field ${index + 1}`}
              onclick={() => removeRow(index)}
            >
              Delete
            </button>
          </td>
        </tr>
      {/each}
    </tbody>
  </table>

  <button type="button" class="fd-btn add-btn" data-testid="form-data-add" onclick={addRow}>
    + Add field
  </button>
</div>

<style>
  .form-data-editor {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .fd-table {
    width: 100%;
    border-collapse: collapse;
    font-size: var(--text-xs);
  }

  .fd-table th,
  .fd-table td {
    padding: var(--space-1);
    border-bottom: 1px solid var(--border-soft);
    text-align: left;
  }

  .fd-table th {
    color: var(--meta);
    font-weight: var(--weight-medium);
  }

  .col-check {
    width: 32px;
    text-align: center;
  }

  .col-mode {
    width: 84px;
  }

  .col-actions {
    width: 1%;
    white-space: nowrap;
  }

  .disabled-row {
    opacity: 0.55;
  }

  .fd-input,
  .fd-select {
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

  .file-cell {
    display: flex;
    gap: var(--space-1);
    align-items: center;
  }

  .fd-btn {
    background: var(--btn-bg);
    color: var(--btn-fg);
    border: 1px solid var(--btn-border);
    border-radius: var(--radius-sm);
    padding: var(--space-1) var(--space-2);
    font-size: var(--text-xs);
    cursor: pointer;
    white-space: nowrap;
  }

  .fd-btn:hover {
    background: var(--btn-bg-hover);
  }

  .add-btn {
    align-self: flex-start;
  }
</style>
