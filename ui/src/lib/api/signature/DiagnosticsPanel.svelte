<script lang="ts">
  import { t } from '../../i18n/i18n.svelte';
  import * as ipc from '../../ipc';
  import type { ProbeReportView, VerificationReportView } from '../history/types';

  interface Props {
    report: VerificationReportView;
    probe?: ProbeReportView | null;
  }

  let { report, probe = null }: Props = $props();

  let copied = $state(false);
  let copyError = $state<string | null>(null);

  async function handleCopyDiff(): Promise<void> {
    copyError = null;
    copied = false;
    try {
      const text = await ipc.signatureDiffCopyText(report, probe);
      await ipc.hostClipboardWrite(text);
      copied = true;
    } catch (e) {
      copyError = ipc.normalize(e).message;
    }
  }
</script>

<section
  class="diag-panel"
  aria-label={t('verify.diagnosticsTitle')}
  data-testid="diagnostics-panel"
>
  <div class="diag-header">
    <h4 class="diag-title">{t('verify.diagnosticsTitle')}</h4>
    <div class="diag-actions">
      <button
        type="button"
        class="diag-btn"
        data-testid="copy-diff-btn"
        onclick={() => void handleCopyDiff()}
      >
        {t('verify.copyDiffButton')}
      </button>
      {#if copied}
        <span class="diag-copied" role="status" data-testid="copy-diff-status">
          {t('verify.copyDiffCopied')}
        </span>
      {/if}
    </div>
  </div>

  {#if copyError}
    <div class="diag-error" role="alert" data-testid="copy-diff-error">{copyError}</div>
  {/if}

  {#if report.clockSkew}
    <div class="skew-banner" role="status" data-testid="verify-clock-skew">
      <strong>{t('verify.clockSkewTitle')}</strong>
      <span class="mono">
        {t('verify.clockSkewDetail', {
          delta: report.clockSkew.deltaSeconds,
          expected: report.clockSkew.expectedRaw,
          actual: report.clockSkew.actualRaw,
        })}
      </span>
    </div>
  {/if}

  {#if report.checklist.length > 0}
    <div class="checklist-wrap" data-testid="verify-checklist">
      <h5 class="checklist-title">{t('verify.checklistTitle')}</h5>
      <ul class="checklist-list">
        {#each report.checklist as item (`chk-${item.kind}-${item.title}`)}
          <li class="checklist-item" data-testid={`checklist-item-${item.kind}`}>
            <div class="item-title">{item.title}</div>
            <div class="item-evidence mono">{item.evidence}</div>
          </li>
        {/each}
      </ul>
    </div>
  {/if}
</section>

<style>
  .diag-panel {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    border: 1px solid var(--border-soft);
    border-radius: var(--radius-md);
    padding: var(--space-3);
    background: var(--surface);
  }

  .diag-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: var(--space-2);
    flex-wrap: wrap;
  }

  .diag-title,
  .checklist-title {
    margin: 0;
    font-size: var(--text-xs);
    text-transform: uppercase;
    letter-spacing: var(--tracking-label);
    color: var(--meta);
  }

  .diag-actions {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }

  .diag-btn {
    border: 1px solid var(--btn-border);
    background: var(--btn-bg);
    color: var(--btn-fg);
    border-radius: var(--radius-sm);
    padding: 4px var(--space-2);
    font-size: var(--text-xs);
    cursor: pointer;
  }

  .diag-copied {
    font-size: var(--text-xs);
    color: var(--ok, #16a34a);
    font-weight: 600;
  }

  .diag-error {
    padding: var(--space-2);
    border-radius: var(--radius-sm);
    background: color-mix(in srgb, var(--err, #dc2626) 12%, transparent);
    color: var(--err, #dc2626);
    font-size: var(--text-xs);
  }

  .skew-banner {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: var(--space-2);
    border-radius: var(--radius-sm);
    border: 1px solid color-mix(in srgb, var(--warn, #d97706) 45%, transparent);
    background: color-mix(in srgb, var(--warn, #d97706) 12%, transparent);
    font-size: var(--text-xs);
    color: var(--fg);
  }

  .checklist-wrap {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }

  .checklist-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }

  .checklist-item {
    padding: var(--space-2);
    border: 1px solid var(--border-soft);
    border-radius: var(--radius-sm);
    background: var(--bg);
    font-size: var(--text-xs);
  }

  .item-title {
    font-weight: 600;
    color: var(--fg);
  }

  .item-evidence {
    color: var(--muted);
    margin-top: 2px;
    word-break: break-word;
  }

  .mono {
    font-family: var(--font-mono);
  }
</style>
