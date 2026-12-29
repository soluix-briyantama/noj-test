<script lang="ts">
  import { openFocus, trapTab } from '../../components/dialog';
  import StatusBadge from '../../components/StatusBadge.svelte';
  import { t } from '../../i18n/i18n.svelte';
  import * as ipc from '../../ipc';
  import type { SelfTestVectorResultDto } from '../../ipc';

  interface Props {
    open: boolean;
    onClose: () => void;
  }

  let { open, onClose }: Props = $props();

  let dialogEl = $state<HTMLDivElement | null>(null);
  let results = $state<SelfTestVectorResultDto[]>([]);
  let loading = $state(false);
  let error = $state<string | null>(null);

  const passedCount = $derived(results.filter((r) => r.passed).length);

  async function runVectors(): Promise<void> {
    loading = true;
    error = null;
    try {
      results = await ipc.signatureSelfTest();
    } catch (e) {
      error = ipc.normalize(e).message;
    } finally {
      loading = false;
    }
  }

  $effect(() => {
    if (!open) return;
    void runVectors();
  });

  $effect(() => {
    if (!open || !dialogEl) return;
    const restore = openFocus(dialogEl, '[data-testid="sig-selftest-close"]');
    return () => {
      restore();
    };
  });

  function handleKeydown(event: KeyboardEvent): void {
    if (event.key === 'Escape') {
      event.preventDefault();
      onClose();
      return;
    }
    if (dialogEl) {
      trapTab(dialogEl, event);
    }
  }
</script>

{#if open}
  <div class="sig-modal-backdrop" role="presentation">
    <div
      bind:this={dialogEl}
      class="sig-modal"
      role="dialog"
      aria-modal="true"
      aria-labelledby="sig-selftest-title"
      tabindex="-1"
      data-testid="sig-selftest-modal"
      onkeydown={handleKeydown}
    >
      <div class="sig-modal-head">
        <div>
          <h3 id="sig-selftest-title" class="sig-modal-title">{t('signature.selfTestModalTitle')}</h3>
          <p class="sig-meta">{t('signature.selfTestModalDesc')}</p>
        </div>
        <div class="sig-head-actions">
          <button
            type="button"
            class="sig-btn"
            data-testid="sig-selftest-rerun"
            disabled={loading}
            onclick={() => void runVectors()}
          >
            {loading ? t('signature.selfTestRunning') : t('signature.selfTestRerun')}
          </button>
          <button
            type="button"
            class="sig-btn"
            data-testid="sig-selftest-close"
            onclick={onClose}
          >
            {t('signature.selfTestClose')}
          </button>
        </div>
      </div>

      {#if error}
        <div class="sig-error" role="alert" data-testid="sig-selftest-error">{error}</div>
      {:else if loading && results.length === 0}
        <p class="sig-meta">{t('signature.selfTestRunning')}</p>
      {:else}
        <p class="sig-summary" data-testid="sig-selftest-summary">
          {t('signature.selfTestSummary', { passed: passedCount, total: results.length })}
        </p>

        <table class="sig-table" data-testid="sig-selftest-table">
          <thead>
            <tr>
              <th>{t('signature.selfTestColVector')}</th>
              <th>{t('signature.selfTestColStandard')}</th>
              <th>{t('signature.selfTestColStatus')}</th>
            </tr>
          </thead>
          <tbody>
            {#each results as vec (vec.id)}
              <tr data-testid={`sig-selftest-row-${vec.id}`}>
                <td>
                  <div>{vec.name}</div>
                  {#if !vec.passed}
                    <div class="sig-fail-detail mono">
                      {vec.error ?? `expected ${vec.expected}, got ${vec.actual}`}
                    </div>
                  {/if}
                </td>
                <td>{vec.standard}</td>
                <td>
                  <StatusBadge
                    state={vec.passed ? 'success' : 'error'}
                    label={vec.passed ? t('signature.selfTestPass') : t('signature.selfTestFail')}
                  />
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      {/if}
    </div>
  </div>
{/if}

<style>
  .sig-modal-backdrop {
    position: fixed;
    inset: 0;
    z-index: 60;
    background: rgba(0, 0, 0, 0.45);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: var(--space-4);
  }
  .sig-modal {
    width: min(740px, 100%);
    max-height: 85vh;
    overflow: auto;
    background: var(--panel);
    color: var(--fg);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    padding: var(--space-4);
    display: grid;
    gap: var(--space-3);
  }
  .sig-modal-head {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: var(--space-3);
  }
  .sig-head-actions {
    display: flex;
    gap: var(--space-2);
  }
  .sig-modal-title {
    margin: 0;
    font-size: var(--text-md, 1rem);
  }
  .sig-meta,
  .sig-summary {
    margin: var(--space-1) 0 0;
    font-size: var(--text-xs);
    color: var(--muted);
  }
  .sig-table {
    width: 100%;
    border-collapse: collapse;
    font-size: var(--text-xs);
  }
  .sig-table th,
  .sig-table td {
    text-align: left;
    padding: var(--space-2);
    border-bottom: 1px solid var(--border);
    vertical-align: top;
  }
  .sig-fail-detail {
    margin-top: var(--space-1);
    color: var(--err);
    word-break: break-all;
  }
  .sig-error {
    padding: var(--space-2);
    border: 1px solid var(--err);
    border-radius: var(--radius-sm);
    color: var(--err);
    font-size: var(--text-xs);
  }
  .sig-btn {
    padding: var(--space-1) var(--space-3);
    border: 1px solid var(--btn-border, var(--border));
    border-radius: var(--radius-sm);
    background: var(--btn-bg, var(--panel));
    color: var(--btn-fg, var(--fg));
    font-size: var(--text-xs);
    cursor: pointer;
  }
</style>
