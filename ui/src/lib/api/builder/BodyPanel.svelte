<script lang="ts">
  import BinaryBodyEditor from './BinaryBodyEditor.svelte';
  import BodyTypeSwitch from './BodyTypeSwitch.svelte';
  import FormDataEditor from './FormDataEditor.svelte';
  import KeyValueEditor from './KeyValueEditor.svelte';
  import type { BodyState, BodyType, FormDataRow, KeyValueRow } from './types';

  interface Props {
    body: BodyState;
    onChange: (next: BodyState) => void;
    onChooseBinaryFile?: () => void;
    onPickFormFile?: (rowId: string) => void;
  }

  let { body, onChange, onChooseBinaryFile, onPickFormFile }: Props = $props();

  let switchWarning = $state<string | null>(null);

  const RAW_CONTENT_TYPES = [
    'text/plain',
    'application/xml',
    'text/html',
    'application/javascript',
  ] as const;

  function hasNonEmptyStructuredContent(type: BodyType, state: BodyState): boolean {
    if (type === 'json') return state.content.json.trim().length > 0;
    if (type === 'urlencoded') {
      return state.content.urlencoded.some((r) => r.key.trim() !== '' || r.value.trim() !== '');
    }
    if (type === 'form-data') {
      return state.content['form-data'].some(
        (r) => r.key.trim() !== '' || r.value.trim() !== '' || r.filePath.trim() !== '',
      );
    }
    return false;
  }

  function handleTypeSwitch(nextType: BodyType): void {
    if (nextType === body.activeType) return;
    if (hasNonEmptyStructuredContent(body.activeType, body)) {
      switchWarning = `Switched from ${body.activeType} to ${nextType}. Previous ${body.activeType} content is kept if you switch back, but will not be sent.`;
    } else {
      switchWarning = null;
    }
    onChange({
      ...body,
      activeType: nextType,
    });
  }

  function updateJson(next: string): void {
    onChange({
      ...body,
      content: { ...body.content, json: next },
    });
  }

  function updateRaw(next: string): void {
    onChange({
      ...body,
      content: { ...body.content, raw: next },
    });
  }

  function updateRawContentType(next: string): void {
    onChange({
      ...body,
      rawContentType: next,
    });
  }

  function updateUrlEncoded(rows: KeyValueRow[]): void {
    onChange({
      ...body,
      content: { ...body.content, urlencoded: rows },
    });
  }

  function updateFormData(rows: FormDataRow[]): void {
    onChange({
      ...body,
      content: { ...body.content, 'form-data': rows },
    });
  }

  function clearBinary(): void {
    onChange({
      ...body,
      content: { ...body.content, binary: { filePath: '' } },
    });
  }
</script>

<div class="body-panel" data-testid="body-panel">
  <BodyTypeSwitch value={body.activeType} onChange={handleTypeSwitch} />

  {#if switchWarning}
    <div class="switch-warning" role="status" data-testid="body-switch-warning">
      <span>{switchWarning}</span>
      <button
        type="button"
        class="dismiss-btn"
        aria-label="Dismiss warning"
        onclick={() => (switchWarning = null)}
      >
        Dismiss
      </button>
    </div>
  {/if}

  {#if body.activeType === 'none'}
    <p class="empty-hint" data-testid="body-none-hint">This request does not have a body.</p>
  {:else if body.activeType === 'json'}
    <textarea
      class="body-textarea"
      data-testid="body-json-input"
      aria-label="JSON request body"
      placeholder={'{\n  "key": "value"\n}'}
      rows={10}
      value={body.content.json}
      oninput={(e) => updateJson(e.currentTarget.value)}
    ></textarea>
  {:else if body.activeType === 'raw'}
    <div class="raw-controls">
      <label class="raw-label">
        Content-Type
        <select
          class="raw-select"
          data-testid="body-raw-content-type"
          value={body.rawContentType}
          onchange={(e) => updateRawContentType(e.currentTarget.value)}
        >
          {#each RAW_CONTENT_TYPES as ct (ct)}
            <option value={ct}>{ct}</option>
          {/each}
        </select>
      </label>
      <textarea
        class="body-textarea"
        data-testid="body-raw-input"
        aria-label="Raw request body"
        rows={10}
        value={body.content.raw}
        oninput={(e) => updateRaw(e.currentTarget.value)}
      ></textarea>
    </div>
  {:else if body.activeType === 'urlencoded'}
    <KeyValueEditor
      rows={body.content.urlencoded}
      onChange={updateUrlEncoded}
      keyPlaceholder="Field"
      valuePlaceholder="Value"
      addLabel="Add parameter"
      listIdPrefix="urlencoded"
      testId="body-urlencoded-editor"
    />
  {:else if body.activeType === 'form-data'}
    <FormDataEditor
      rows={body.content['form-data']}
      onChange={updateFormData}
      onPickFile={onPickFormFile}
    />
  {:else if body.activeType === 'binary'}
    <BinaryBodyEditor
      value={body.content.binary}
      onChooseFile={() => onChooseBinaryFile?.()}
      onClear={clearBinary}
    />
  {/if}
</div>

<style>
  .body-panel {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .switch-warning {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
    padding: var(--space-1) var(--space-2);
    border-radius: var(--radius-sm);
    background: var(--status-healed-bg);
    color: var(--warn);
    font-size: var(--text-xs);
  }

  .dismiss-btn {
    background: transparent;
    color: var(--warn);
    border: 1px solid var(--warn);
    border-radius: var(--radius-sm);
    padding: 2px var(--space-2);
    font-size: var(--text-xs);
    cursor: pointer;
  }

  .empty-hint {
    margin: 0;
    color: var(--meta);
    font-size: var(--text-xs);
  }

  .raw-controls {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .raw-label {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    font-size: var(--text-xs);
    color: var(--muted);
  }

  .raw-select {
    height: var(--control-h);
    background: var(--surface);
    color: var(--fg);
    border: 1px solid var(--border-control);
    border-radius: var(--radius-sm);
    padding: 0 var(--space-2);
    font-size: var(--text-xs);
  }

  .body-textarea {
    width: 100%;
    min-height: 180px;
    background: var(--surface);
    color: var(--fg);
    border: 1px solid var(--border-control);
    border-radius: var(--radius-sm);
    padding: var(--space-2);
    font-family: var(--font-mono);
    font-size: var(--text-xs);
    line-height: var(--leading-code);
    resize: vertical;
  }
</style>
