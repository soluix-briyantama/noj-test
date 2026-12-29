<script lang="ts">
  import { t } from '../../i18n/i18n.svelte';
  import * as ipc from '../../ipc';
  import type { ProbeReportView } from '../history/types';
  import type { SignatureProfileSpec } from './types';
  import VariationMatrixModal from './VariationMatrixModal.svelte';

  interface Props {
    method: string;
    url: string;
    headers: Array<[string, string]>;
    body: string;
    envName?: string | null;
    spec: SignatureProfileSpec;
    expectedSignature: string;
    autoProbe?: boolean;
    onReportChange?: (report: ProbeReportView | null) => void;
  }

  let {
    method,
    url,
    headers,
    body,
    envName = null,
    spec,
    expectedSignature,
    autoProbe = true,
    onReportChange,
  }: Props = $props();

  let attemptLimit = $state(1200);
  let limitDraft = $state(1200);
  let running = $state(false);
  let activeProbeId = $state<string | null>(null);
  let attempted = $state(0);
  let total = $state(1200);
  let report = $state<ProbeReportView | null>(null);
  let error = $state<string | null>(null);
  let matrixOpen = $state(false);

  let lastAutoKey = '';

  $effect(() => {
    if (typeof ipc.signatureProbeLimitGet !== 'function') return;
    void ipc
      .signatureProbeLimitGet()
      .then((val) => {
        if (typeof val === 'number' && val >= 1) {
          attemptLimit = val;
          limitDraft = val;
          total = val;
        }
      })
      .catch(() => {
        // Keep default 1200 if settings read fails.
      });
  });

  $effect(() => {
    if (!autoProbe || !expectedSignature.trim()) return;
    const key = `${method}|${url}|${expectedSignature.trim()}`;
    if (key === lastAutoKey) return;
    lastAutoKey = key;
    void startProbe();
  });

  async function saveLimit(): Promise<void> {
    const clamped = Math.max(1, Math.min(10000, Math.round(Number(limitDraft) || 1200)));
    limitDraft = clamped;
    attemptLimit = clamped;
    if (typeof ipc.signatureProbeLimitSet !== 'function') return;
    try {
      const saved = await ipc.signatureProbeLimitSet(clamped);
      attemptLimit = saved;
      limitDraft = saved;
    } catch (e) {
      error = ipc.normalize(e).message;
    }
  }

  async function startProbe(): Promise<void> {
    if (!expectedSignature.trim() || typeof ipc.signatureProbeStart !== 'function') return;
    running = true;
    error = null;
    report = null;
    onReportChange?.(null);
    attempted = 0;
    total = attemptLimit;
    try {
      const probeId = await ipc.signatureProbeStart(
        {
          method,
          url,
          headers,
          body,
          envName,
          spec,
          expectedSignature: expectedSignature.trim(),
          limit: attemptLimit,
        },
        (ev) => {
          if (ev.kind === 'progress') {
            attempted = ev.attempted;
            total = ev.total;
          } else if (ev.kind === 'done') {
            running = false;
            activeProbeId = null;
            attempted = ev.report.attempted;
            total = ev.report.limit;
            report = ev.report as ProbeReportView;
            onReportChange?.(report);
          } else if (ev.kind === 'error') {
            running = false;
            activeProbeId = null;
            error = ev.message;
          }
        },
      );
      if (running) {
        activeProbeId = probeId;
      }
    } catch (e) {
      running = false;
      activeProbeId = null;
      error = ipc.normalize(e).message;
    }
  }

  async function cancelProbe(): Promise<void> {
    if (!activeProbeId || typeof ipc.signatureProbeCancel !== 'function') return;
    try {
      await ipc.signatureProbeCancel(activeProbeId);
    } catch (e) {
      error = ipc.normalize(e).message;
    }
  }

  const progressPct = $derived(total > 0 ? Math.min(100, Math.round((attempted / total) * 100)) : 0);
</script>

<section class="probe-panel" aria-label={t('verify.probeTitle')} data-testid="variant-probing-panel">
  <div class="probe-header">
    <div>
      <h4 class="probe-title">{t('verify.probeTitle')}</h4>
      <p class="probe-desc">{t('verify.probeDesc')}</p>
    </div>
    <div class="probe-actions">
      <button
        type="button"
        class="probe-btn"
        data-testid="probe-view-matrix-btn"
        onclick={() => (matrixOpen = true)}
      >
        {t('verify.probeViewMatrix')}
      </button>
      {#if running}
        <button
          type="button"
          class="probe-btn probe-btn-danger"
          data-testid="probe-cancel-btn"
          onclick={() => void cancelProbe()}
        >
          {t('verify.probeCancel')}
        </button>
      {:else}
        <button
          type="button"
          class="probe-btn probe-btn-primary"
          data-testid="probe-start-btn"
          disabled={!expectedSignature.trim()}
          onclick={() => void startProbe()}
        >
          {t('verify.probeStart')}
        </button>
      {/if}
    </div>
  </div>

  <div class="probe-limit-row">
    <label class="limit-field">
      <span>{t('verify.probeAttemptLimitLabel')}</span>
      <input
        type="number"
        min="1"
        max="10000"
        class="limit-input mono"
        aria-label={t('verify.probeAttemptLimitLabel')}
        data-testid="probe-limit-input"
        bind:value={limitDraft}
        disabled={running}
      />
    </label>
    <button
      type="button"
      class="probe-btn"
      data-testid="probe-limit-save-btn"
      disabled={running}
      onclick={() => void saveLimit()}
    >
      {t('verify.probeSaveLimit')}
    </button>
  </div>

  {#if running || report}
    <div class="probe-progress-wrap">
      <div
        class="probe-bar"
        role="progressbar"
        aria-label={t('verify.probeTitle')}
        aria-valuemin={0}
        aria-valuemax={total}
        aria-valuenow={attempted}
        data-testid="probe-progressbar"
      >
        <div class="probe-bar-fill" style={`width: ${progressPct}%`}></div>
      </div>
      <span class="probe-progress-text mono" data-testid="probe-progress-text">
        {t('verify.probeProgress', { attempted, limit: total })}
      </span>
    </div>
  {/if}

  {#if error}
    <div class="probe-error" role="alert" data-testid="probe-error">{error}</div>
  {/if}

  {#if report}
    {#if report.matches.length > 0}
      <div class="probe-matches" data-testid="probe-matches">
        <p class="probe-summary" role="status">
          {t('verify.probeMatchesFound', { count: report.matches.length })}
        </p>
        <ul class="match-list">
          {#each report.matches as match, idx (`pm-${idx}`)}
            <li class="match-card" data-testid={`probe-match-${idx}`}>
              <span class="distance-pill">{t('verify.probeDistance', { distance: match.distance })}</span>
              <ul class="delta-list">
                {#each match.differingDimensions as delta (`${delta.dimension}-${delta.matched}`)}
                  <li class="delta-item mono">
                    <strong>{delta.dimension}</strong>: {delta.baseline} → {delta.matched}
                  </li>
                {/each}
              </ul>
            </li>
          {/each}
        </ul>
      </div>
    {:else if report.cancelled}
      <p class="probe-notice" role="status" data-testid="probe-cancelled-notice">
        {t('verify.probeCancelled', { attempted: report.attempted })}
      </p>
    {:else if report.limitReached}
      <p class="probe-notice" role="status" data-testid="probe-limit-reached">
        {t('verify.probeLimitReached', { limit: report.limit })}
      </p>
    {:else}
      <p class="probe-notice" role="status" data-testid="probe-no-match">
        {t('verify.probeNoMatch', { attempted: report.attempted })}
      </p>
    {/if}
  {/if}

  <VariationMatrixModal open={matrixOpen} onClose={() => (matrixOpen = false)} />
</section>

<style>
  .probe-panel {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    border: 1px solid var(--border-soft);
    border-radius: var(--radius-md);
    padding: var(--space-3);
    background: var(--surface);
  }

  .probe-header {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: var(--space-2);
    flex-wrap: wrap;
  }

  .probe-title {
    margin: 0;
    font-size: var(--text-xs);
    text-transform: uppercase;
    letter-spacing: var(--tracking-label);
    color: var(--meta);
  }

  .probe-desc {
    margin: 2px 0 0;
    font-size: var(--text-xs);
    color: var(--muted);
  }

  .probe-actions {
    display: flex;
    gap: var(--space-2);
    flex-wrap: wrap;
  }

  .probe-limit-row {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    flex-wrap: wrap;
  }

  .limit-field {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    font-size: var(--text-xs);
    color: var(--fg-2);
  }

  .limit-input {
    width: 96px;
    padding: 4px var(--space-2);
    background: var(--bg);
    color: var(--fg);
    border: 1px solid var(--border-control);
    border-radius: var(--radius-sm);
    font-size: var(--text-xs);
  }

  .probe-btn {
    border: 1px solid var(--btn-border);
    background: var(--btn-bg);
    color: var(--btn-fg);
    border-radius: var(--radius-sm);
    padding: 4px var(--space-2);
    font-size: var(--text-xs);
    cursor: pointer;
  }

  .probe-btn-primary {
    border-color: var(--accent);
    color: var(--accent);
  }

  .probe-btn-danger {
    border-color: var(--err, #dc2626);
    color: var(--err, #dc2626);
  }

  .probe-progress-wrap {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }

  .probe-bar {
    flex: 1;
    height: 8px;
    background: var(--bg);
    border: 1px solid var(--border-soft);
    border-radius: var(--radius-pill);
    overflow: hidden;
  }

  .probe-bar-fill {
    height: 100%;
    background: var(--accent);
    transition: width 120ms linear;
  }

  .probe-progress-text {
    font-size: var(--text-xs);
    color: var(--muted);
    white-space: nowrap;
  }

  .probe-error {
    padding: var(--space-2);
    border-radius: var(--radius-sm);
    background: color-mix(in srgb, var(--err, #dc2626) 12%, transparent);
    color: var(--err, #dc2626);
    font-size: var(--text-xs);
  }

  .probe-summary,
  .probe-notice {
    margin: 0;
    font-size: var(--text-xs);
    color: var(--fg-2);
  }

  .match-list,
  .delta-list {
    list-style: none;
    margin: var(--space-1) 0 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .match-card {
    padding: var(--space-2);
    border: 1px solid var(--border-soft);
    border-radius: var(--radius-sm);
    background: var(--bg);
  }

  .distance-pill {
    display: inline-block;
    font-size: 11px;
    font-weight: 600;
    padding: 1px 8px;
    border-radius: var(--radius-pill);
    background: color-mix(in srgb, var(--ok, #16a34a) 18%, transparent);
    color: var(--ok, #16a34a);
  }

  .delta-item {
    font-size: var(--text-xs);
    color: var(--fg);
  }

  .mono {
    font-family: var(--font-mono);
  }
</style>
