<script lang="ts">
  import { t } from '../../i18n/i18n.svelte';
  import VerticalFieldEditor from '../vfe/VerticalFieldEditor.svelte';
  import {
    normalizeLenientJson,
    parseJsonCstSpanned,
    type JsonCstError,
  } from '../vfe/vfeCst';
  import VfeLenientImportDialog from '../vfe/VfeLenientImportDialog.svelte';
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
    variables?: string[];
  }

  let { body, onChange, onChooseBinaryFile, onPickFormFile, variables = [] }: Props = $props();

  let switchWarning = $state<string | null>(null);
  let jsonMode = $state<'raw' | 'fields'>('raw');
  let jsonSwitchError = $state<JsonCstError | null>(null);
  let lenientDialogOpen = $state(false);

  const canOfferLenientFix = $derived.by(() => {
    if (!jsonSwitchError) return false;
    const check = normalizeLenientJson(body.content.json);
    return (
      check.ok &&
      (check.result.strippedComments > 0 || check.result.strippedTrailingCommas > 0)
    );
  });

  function switchJsonMode(nextMode: 'raw' | 'fields'): void {
    if (nextMode === jsonMode) return;
    if (nextMode === 'raw') {
      jsonSwitchError = null;
      jsonMode = 'raw';
      return;
    }
    const text = body.content.json;
    if (text.trim().length === 0) {
      jsonSwitchError = null;
      jsonMode = 'fields';
      return;
    }
    const parsed = parseJsonCstSpanned(text);
    if (!parsed.ok) {
      jsonSwitchError = parsed.error;
      return;
    }
    jsonSwitchError = null;
    jsonMode = 'fields';
  }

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
    if (jsonSwitchError) jsonSwitchError = null;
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
    <div
      class="json-mode-tabs"
      role="tablist"
      aria-label={t('vfe.modeTablistLabel')}
      data-testid="body-json-mode-tabs"
    >
      <button
        type="button"
        role="tab"
        class="json-mode-tab"
        class:active={jsonMode === 'raw'}
        aria-selected={jsonMode === 'raw'}
        data-testid="body-json-mode-raw"
        onclick={() => switchJsonMode('raw')}
      >
        {t('vfe.modeRaw')}
      </button>
      <button
        type="button"
        role="tab"
        class="json-mode-tab"
        class:active={jsonMode === 'fields'}
        aria-selected={jsonMode === 'fields'}
        data-testid="body-json-mode-fields"
        onclick={() => switchJsonMode('fields')}
      >
        {t('vfe.modeFields')}
      </button>
    </div>

    {#if jsonSwitchError}
      <div class="json-error-banner" role="alert" data-testid="body-json-parse-error">
        <span>
          {t('vfe.invalidJsonTitle', {
            line: jsonSwitchError.line,
            column: jsonSwitchError.column,
          })}: {jsonSwitchError.message}
        </span>
        {#if canOfferLenientFix}
          <button
            type="button"
            class="lenient-btn"
            data-testid="body-json-lenient-btn"
            onclick={() => (lenientDialogOpen = true)}
          >
            {t('vfe.normalizeLenientAction')}
          </button>
        {/if}
      </div>
    {/if}

    {#if jsonMode === 'raw'}
      <textarea
        class="body-textarea"
        data-testid="body-json-input"
        aria-label="JSON request body"
        placeholder={'{\n  "key": "value"\n}'}
        rows={10}
        value={body.content.json}
        oninput={(e) => updateJson(e.currentTarget.value)}
      ></textarea>
    {:else}
      <VerticalFieldEditor
        value={body.content.json}
        onchange={updateJson}
        {variables}
      />
    {/if}

    <VfeLenientImportDialog
      open={lenientDialogOpen}
      initialText={body.content.json}
      onApply={(normalized) => {
        lenientDialogOpen = false;
        jsonSwitchError = null;
        updateJson(normalized);
        jsonMode = 'fields';
      }}
      onCancel={() => (lenientDialogOpen = false)}
    />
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

  .json-mode-tabs {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    padding: 2px;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--surface);
    align-self: flex-start;
  }

  .json-mode-tab {
    height: 24px;
    padding: 0 var(--space-2);
    border: none;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--muted);
    font-size: var(--text-xs);
    cursor: pointer;
  }

  .json-mode-tab.active {
    background: var(--sel);
    color: var(--fg);
    font-weight: var(--weight-medium);
  }

  .json-error-banner {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
    padding: var(--space-2);
    border: 1px solid var(--fail);
    border-radius: var(--radius-sm);
    background: var(--status-fail-bg, rgba(220, 38, 38, 0.1));
    color: var(--fail);
    font-size: var(--text-xs);
  }

  .lenient-btn {
    height: 24px;
    padding: 0 var(--space-2);
    border: 1px solid var(--fail);
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--fail);
    font-size: var(--text-xs);
    cursor: pointer;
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
