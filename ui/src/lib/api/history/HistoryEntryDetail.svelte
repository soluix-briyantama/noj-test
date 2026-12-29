<script lang="ts">
  import StatusBadge from '../../components/StatusBadge.svelte';
  import { t } from '../../i18n/i18n.svelte';
  import ComponentDiffPanel from '../signature/ComponentDiffPanel.svelte';
  import DiagnosticsPanel from '../signature/DiagnosticsPanel.svelte';
  import SignatureDiffView from '../signature/SignatureDiffView.svelte';
  import { formatBytes } from '../types';
  import { maskHistoryHeader, parseVerificationRecord, type HistoryEntry } from './types';

  interface Props {
    entry: HistoryEntry;
  }

  let { entry }: Props = $props();

  let requestLine = $derived(`${entry.method} ${entry.url} ${entry.httpVersion ?? 'HTTP/1.1'}`);
  let verification = $derived(parseVerificationRecord(entry.verificationJson));
</script>

<section class="history-detail" aria-label="History Entry Details" data-testid="history-entry-detail">
  <header class="detail-header">
    <span class="request-line mono" data-testid="history-request-line">{requestLine}</span>
    <div class="summary-pills">
      <span class="pill" data-testid="history-status-pill">Status: {entry.status ?? 'Network Error'}</span>
      <span class="pill">{entry.durationMs} ms</span>
      <span class="pill">{formatBytes(entry.responseBytes)}</span>
    </div>
  </header>

  <div class="block">
    <h3 class="block-title">Sent Request Headers (secrets masked)</h3>
    {#if entry.requestHeaders.length === 0}
      <p class="empty">No request headers.</p>
    {:else}
      <table class="hdr-table mono" data-testid="history-request-headers">
        <tbody>
          {#each entry.requestHeaders as header, idx (`req-${idx}-${header.name}`)}
            <tr>
              <td class="hdr-name">{header.name}</td>
              <td class="hdr-value">{maskHistoryHeader(header)}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
  </div>

  {#if entry.requestBody}
    <div class="block">
      <h3 class="block-title">Sent Request Body</h3>
      <pre class="code-box mono">{entry.requestBody}</pre>
    </div>
  {/if}

  <div class="block">
    <h3 class="block-title">Response Summary</h3>
    {#if entry.responseHeaders.length > 0}
      <table class="hdr-table mono" data-testid="history-response-headers">
        <tbody>
          {#each entry.responseHeaders as header, idx (`res-${idx}-${header.name}`)}
            <tr>
              <td class="hdr-name">{header.name}</td>
              <td class="hdr-value">{maskHistoryHeader(header)}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}

    {#if !entry.responseBodyStored}
      <p class="empty" data-testid="history-body-omitted">
        Response body was not stored per workspace history settings.
      </p>
    {:else if entry.responseBody}
      <pre class="code-box mono">{entry.responseBody}</pre>
    {/if}
  </div>

  {#if verification}
    <div class="block" data-testid="history-verification-detail">
      <div class="verify-head">
        <h3 class="block-title">{t('history.verificationSection')}</h3>
        <StatusBadge
          state={verification.verdict === 'match' ? 'success' : 'error'}
          label={verification.verdict === 'match'
            ? t('history.verificationMatch')
            : t('history.verificationMismatch')}
        />
      </div>

      <div class="summary-pills">
        <span class="pill">{t('history.verificationMode', { mode: verification.mode })}</span>
        {#if verification.verifiedAt}
          <span class="pill">{t('history.verificationAt', { time: verification.verifiedAt })}</span>
        {/if}
      </div>

      <table class="hdr-table mono">
        <tbody>
          <tr>
            <td class="hdr-name">{t('history.verificationComputedSig')}</td>
            <td class="hdr-value">{verification.report.computedSignature}</td>
          </tr>
          {#if verification.report.expectedSignature}
            <tr>
              <td class="hdr-name">{t('history.verificationExpectedSig')}</td>
              <td class="hdr-value">{verification.report.expectedSignature}</td>
            </tr>
          {/if}
        </tbody>
      </table>

      <SignatureDiffView
        stringDiff={verification.report.stringDiff ?? null}
        signatureDiff={verification.report.signatureDiff ?? null}
      />

      <ComponentDiffPanel rows={verification.report.componentDiffs ?? []} />

      <DiagnosticsPanel report={verification.report} probe={verification.probe ?? null} />
    </div>
  {/if}
</section>

<style>
  .history-detail {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    padding: var(--space-4);
    color: var(--fg);
  }

  .detail-header {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    border-bottom: 1px solid var(--border-soft);
    padding-bottom: var(--space-2);
  }

  .request-line {
    font-size: var(--text-xs);
    word-break: break-all;
  }

  .summary-pills {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }

  .pill {
    font-size: var(--text-xs);
    background: var(--surface);
    border: 1px solid var(--border-soft);
    border-radius: var(--radius-pill);
    padding: 2px var(--space-2);
    color: var(--fg-2);
  }

  .block {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .block-title {
    margin: 0;
    font-size: var(--text-xs);
    text-transform: uppercase;
    letter-spacing: var(--tracking-label);
    color: var(--meta);
  }

  .hdr-table {
    width: 100%;
    border-collapse: collapse;
    font-size: var(--text-xs);
  }

  .hdr-table td {
    padding: var(--space-1) var(--space-2);
    border-bottom: 1px solid var(--border-soft);
    vertical-align: top;
  }

  .hdr-name {
    color: var(--muted);
    width: 32%;
  }

  .verify-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
  }

  .hdr-value {
    color: var(--fg);
    word-break: break-all;
  }

  .code-box {
    margin: 0;
    padding: var(--space-2);
    background: var(--bg);
    border: 1px solid var(--border-soft);
    border-radius: var(--radius-sm);
    font-size: var(--text-xs);
    overflow-x: auto;
    white-space: pre-wrap;
  }

  .mono {
    font-family: var(--font-mono);
  }

  .empty {
    margin: 0;
    font-size: var(--text-xs);
    color: var(--meta);
  }
</style>
