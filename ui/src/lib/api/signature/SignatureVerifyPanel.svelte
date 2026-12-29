<script lang="ts">
  import StatusBadge from '../../components/StatusBadge.svelte';
  import { t } from '../../i18n/i18n.svelte';
  import * as ipc from '../../ipc';
  import type {
    ProbeReportView,
    VerificationHistoryRecord,
    VerificationReportView,
  } from '../history/types';
  import ComponentDiffPanel from './ComponentDiffPanel.svelte';
  import DiagnosticsPanel from './DiagnosticsPanel.svelte';
  import SignatureDiffView from './SignatureDiffView.svelte';
  import type { SignatureProfileSpec } from './types';
  import VariantProbingPanel from './VariantProbingPanel.svelte';

  type VerifyMode = 'signatureOnly' | 'signingString' | 'components';

  interface ComponentInputRow {
    id: number;
    label: string;
    value: string;
  }

  interface Props {
    method: string;
    url: string;
    headers: Array<[string, string]>;
    body: string;
    envName?: string | null;
    spec: SignatureProfileSpec | null;
    latestHistoryId?: string | null;
    autoProbe?: boolean;
  }

  let {
    method,
    url,
    headers,
    body,
    envName = null,
    spec,
    latestHistoryId = null,
    autoProbe = true,
  }: Props = $props();

  let mode = $state<VerifyMode>('signatureOnly');
  let expectedSignature = $state('');
  let expectedSigningString = $state('');
  let nextRowId = 2;
  let componentRows = $state<ComponentInputRow[]>([{ id: 1, label: 'method', value: '' }]);
  let expectedTimestampHint = $state('');
  let showWhitespace = $state(false);

  let busy = $state(false);
  let error = $state<string | null>(null);
  let report = $state<VerificationReportView | null>(null);
  let probeReport = $state<ProbeReportView | null>(null);
  let attachNotice = $state<string | null>(null);

  function addComponentRow(): void {
    componentRows = [...componentRows, { id: nextRowId++, label: '', value: '' }];
  }

  function removeComponentRow(id: number): void {
    componentRows = componentRows.filter((r) => r.id !== id);
  }

  function buildExpectedInput(): unknown {
    if (mode === 'signatureOnly') {
      return {
        type: 'signatureOnly',
        expected_signature: expectedSignature.trim(),
      };
    }
    if (mode === 'signingString') {
      const sig = expectedSignature.trim();
      return {
        type: 'signingString',
        expected_signing_string: expectedSigningString,
        ...(sig ? { expected_signature: sig } : {}),
      };
    }
    const sig = expectedSignature.trim();
    return {
      type: 'components',
      expected_components: componentRows.map((r) => [r.label, r.value]),
      ...(sig ? { expected_signature: sig } : {}),
    };
  }

  async function runVerify(): Promise<void> {
    if (!spec) return;
    busy = true;
    error = null;
    attachNotice = null;
    probeReport = null;
    try {
      const res = await ipc.signatureVerify({
        method,
        url,
        headers,
        body,
        envName,
        spec,
        expected: buildExpectedInput(),
        expectedTimestampHint: expectedTimestampHint.trim() || null,
      });
      report = res as VerificationReportView;
    } catch (e) {
      report = null;
      error = ipc.normalize(e).message;
    } finally {
      busy = false;
    }
  }

  async function attachToHistory(): Promise<void> {
    if (!latestHistoryId || !report) return;
    error = null;
    attachNotice = null;
    const record: VerificationHistoryRecord = {
      schemaVersion: 1,
      verdict: report.verdict,
      mode: report.mode,
      verifiedAt: new Date().toISOString(),
      report,
      probe: probeReport,
    };
    try {
      await ipc.apiHistoryAttachVerification(latestHistoryId, JSON.stringify(record));
      attachNotice = t('verify.attachedHistory');
    } catch (e) {
      error = ipc.normalize(e).message;
    }
  }
</script>

<section
  class="verify-panel"
  aria-label={t('verify.title')}
  data-testid="signature-verify-panel"
>
  {#if !spec}
    <p class="verify-empty" data-testid="verify-no-spec">{t('verify.noActiveSpec')}</p>
  {:else}
    <div class="verify-mode-bar" role="tablist" aria-label={t('verify.modeLabel')}>
      <button
        type="button"
        role="tab"
        class="mode-btn"
        class:active={mode === 'signatureOnly'}
        aria-selected={mode === 'signatureOnly'}
        data-testid="verify-mode-signatureOnly"
        onclick={() => (mode = 'signatureOnly')}
      >
        {t('verify.modeSignatureOnly')}
      </button>
      <button
        type="button"
        role="tab"
        class="mode-btn"
        class:active={mode === 'signingString'}
        aria-selected={mode === 'signingString'}
        data-testid="verify-mode-signingString"
        onclick={() => (mode = 'signingString')}
      >
        {t('verify.modeSigningString')}
      </button>
      <button
        type="button"
        role="tab"
        class="mode-btn"
        class:active={mode === 'components'}
        aria-selected={mode === 'components'}
        data-testid="verify-mode-components"
        onclick={() => (mode = 'components')}
      >
        {t('verify.modeComponents')}
      </button>
    </div>

    <div class="verify-inputs">
      {#if mode === 'signatureOnly'}
        <label class="verify-field">
          <span class="verify-label">{t('verify.expectedSignatureLabel')}</span>
          <input
            type="text"
            class="verify-input mono"
            aria-label={t('verify.expectedSignatureLabel')}
            placeholder={t('verify.expectedSignaturePlaceholder')}
            data-testid="verify-expected-sig"
            bind:value={expectedSignature}
          />
        </label>
      {:else if mode === 'signingString'}
        <label class="verify-field">
          <span class="verify-label">{t('verify.expectedSigningStringLabel')}</span>
          <textarea
            class="verify-textarea mono"
            rows="4"
            aria-label={t('verify.expectedSigningStringLabel')}
            placeholder={t('verify.expectedSigningStringPlaceholder')}
            data-testid="verify-expected-string"
            bind:value={expectedSigningString}
          ></textarea>
        </label>
        <label class="verify-field">
          <span class="verify-label">{t('verify.expectedSignatureOptional')}</span>
          <input
            type="text"
            class="verify-input mono"
            aria-label={t('verify.expectedSignatureOptional')}
            placeholder={t('verify.expectedSignaturePlaceholder')}
            data-testid="verify-expected-sig"
            bind:value={expectedSignature}
          />
        </label>
      {:else}
        <div class="comp-inputs">
          <span class="verify-label">{t('verify.expectedComponentsLabel')}</span>
          {#each componentRows as row, idx (row.id)}
            <div class="comp-input-row">
              <input
                type="text"
                class="verify-input"
                aria-label={t('verify.componentLabelAria', { index: idx + 1 })}
                placeholder={t('verify.componentLabelPlaceholder')}
                data-testid={`verify-comp-label-${idx}`}
                bind:value={row.label}
              />
              <input
                type="text"
                class="verify-input mono"
                aria-label={t('verify.componentValueAria', { index: idx + 1 })}
                placeholder={t('verify.componentValuePlaceholder')}
                data-testid={`verify-comp-value-${idx}`}
                bind:value={row.value}
              />
              <button
                type="button"
                class="verify-btn"
                aria-label={t('verify.removeComponentRow', { index: idx + 1 })}
                data-testid={`verify-comp-remove-${idx}`}
                disabled={componentRows.length <= 1}
                onclick={() => removeComponentRow(row.id)}
              >
                ×
              </button>
            </div>
          {/each}
          <button
            type="button"
            class="verify-btn"
            data-testid="verify-comp-add"
            onclick={addComponentRow}
          >
            {t('verify.addComponentRow')}
          </button>
        </div>
        <label class="verify-field">
          <span class="verify-label">{t('verify.expectedSignatureOptional')}</span>
          <input
            type="text"
            class="verify-input mono"
            aria-label={t('verify.expectedSignatureOptional')}
            placeholder={t('verify.expectedSignaturePlaceholder')}
            data-testid="verify-expected-sig"
            bind:value={expectedSignature}
          />
        </label>
      {/if}

      <label class="verify-field">
        <span class="verify-label">{t('verify.expectedTimestampLabel')}</span>
        <input
          type="text"
          class="verify-input mono"
          aria-label={t('verify.expectedTimestampLabel')}
          placeholder={t('verify.expectedTimestampPlaceholder')}
          data-testid="verify-timestamp-hint"
          bind:value={expectedTimestampHint}
        />
      </label>

      <div class="verify-actions">
        <button
          type="button"
          class="verify-btn verify-btn-primary"
          data-testid="verify-submit-btn"
          disabled={busy}
          onclick={() => void runVerify()}
        >
          {busy ? t('verify.verifying') : t('verify.verifyButton')}
        </button>

        {#if report}
          <span data-testid="verify-verdict-badge">
            <StatusBadge
              state={report.verdict === 'match' ? 'success' : 'error'}
              label={report.verdict === 'match'
                ? t('verify.verdictMatch')
                : t('verify.verdictMismatch')}
            />
          </span>
        {/if}

        {#if latestHistoryId && report}
          <button
            type="button"
            class="verify-btn"
            data-testid="verify-attach-history-btn"
            onclick={() => void attachToHistory()}
          >
            {t('verify.attachHistory')}
          </button>
        {/if}
      </div>
    </div>

    {#if attachNotice}
      <div class="verify-notice" role="status" data-testid="verify-attach-notice">
        {attachNotice}
      </div>
    {/if}

    {#if error}
      <div class="verify-error" role="alert" data-testid="verify-error">{error}</div>
    {/if}

    {#if report}
      <SignatureDiffView
        stringDiff={report.stringDiff ?? null}
        signatureDiff={report.signatureDiff ?? null}
        bind:showWhitespace
      />

      <ComponentDiffPanel rows={report.componentDiffs} {showWhitespace} />

      {#if report.verdict === 'mismatch' && mode === 'signatureOnly' && expectedSignature.trim()}
        <VariantProbingPanel
          {method}
          {url}
          {headers}
          {body}
          {envName}
          {spec}
          expectedSignature={expectedSignature.trim()}
          {autoProbe}
          onReportChange={(r) => (probeReport = r)}
        />
      {/if}

      <DiagnosticsPanel {report} probe={probeReport} />
    {/if}
  {/if}
</section>

<style>
  .verify-panel {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .verify-empty {
    margin: 0;
    font-size: var(--text-xs);
    color: var(--muted);
  }

  .verify-mode-bar {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-1);
    border-bottom: 1px solid var(--border-soft);
    padding-bottom: var(--space-2);
  }

  .mode-btn {
    border: 1px solid var(--btn-border);
    background: var(--btn-bg);
    color: var(--btn-fg);
    border-radius: var(--radius-sm);
    padding: 4px var(--space-2);
    font-size: var(--text-xs);
    cursor: pointer;
  }

  .mode-btn.active {
    border-color: var(--accent);
    color: var(--accent);
    font-weight: 600;
  }

  .verify-inputs {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .verify-field {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .verify-label {
    font-size: var(--text-xs);
    color: var(--fg-2);
  }

  .verify-input,
  .verify-textarea {
    background: var(--bg);
    color: var(--fg);
    border: 1px solid var(--border-control);
    border-radius: var(--radius-sm);
    padding: 6px var(--space-2);
    font-size: var(--text-xs);
  }

  .comp-inputs {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }

  .comp-input-row {
    display: grid;
    grid-template-columns: 1fr 2fr auto;
    gap: var(--space-1);
  }

  .verify-actions {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    flex-wrap: wrap;
  }

  .verify-btn {
    border: 1px solid var(--btn-border);
    background: var(--btn-bg);
    color: var(--btn-fg);
    border-radius: var(--radius-sm);
    padding: 4px var(--space-2);
    font-size: var(--text-xs);
    cursor: pointer;
    width: fit-content;
  }

  .verify-btn-primary {
    border-color: var(--accent);
    color: var(--accent);
    font-weight: 600;
  }

  .verify-notice {
    padding: var(--space-2);
    border-radius: var(--radius-sm);
    background: color-mix(in srgb, var(--ok, #16a34a) 12%, transparent);
    color: var(--ok, #16a34a);
    font-size: var(--text-xs);
  }

  .verify-error {
    padding: var(--space-2);
    border-radius: var(--radius-sm);
    background: color-mix(in srgb, var(--err, #dc2626) 12%, transparent);
    color: var(--err, #dc2626);
    font-size: var(--text-xs);
  }

  .mono {
    font-family: var(--font-mono);
  }
</style>
