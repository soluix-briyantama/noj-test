<script lang="ts">
  import { openFocus, trapTab } from '../../components/dialog';
  import { t } from '../../i18n/i18n.svelte';
  import * as ipc from '../../ipc';

  interface VariationDimensionDoc {
    name: string;
    variants: string[];
    count: number;
    description: string;
  }

  interface Props {
    open: boolean;
    onClose: () => void;
  }

  let { open, onClose }: Props = $props();

  let dialogEl = $state<HTMLDivElement | null>(null);
  let dims = $state<VariationDimensionDoc[]>([]);
  let loading = $state(false);
  let error = $state<string | null>(null);

  async function loadDocs(): Promise<void> {
    if (typeof ipc.signatureVariationMatrixDocs !== 'function') return;
    loading = true;
    error = null;
    try {
      dims = await ipc.signatureVariationMatrixDocs();
    } catch (e) {
      error = ipc.normalize(e).message;
    } finally {
      loading = false;
    }
  }

  $effect(() => {
    if (!open) return;
    void loadDocs();
  });

  $effect(() => {
    if (!open || !dialogEl) return;
    const restore = openFocus(dialogEl, '[data-testid="variation-matrix-close"]');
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
      aria-labelledby="variation-matrix-title"
      tabindex="-1"
      data-testid="variation-matrix-modal"
      onkeydown={handleKeydown}
    >
      <div class="sig-modal-head">
        <div>
          <h3 id="variation-matrix-title" class="sig-modal-title">{t('verify.matrixTitle')}</h3>
          <p class="sig-meta">{t('verify.matrixDesc')}</p>
        </div>
        <button
          type="button"
          class="sig-btn"
          data-testid="variation-matrix-close"
          onclick={onClose}
        >
          {t('verify.matrixClose')}
        </button>
      </div>

      {#if error}
        <div class="sig-error" role="alert" data-testid="variation-matrix-error">{error}</div>
      {:else if loading && dims.length === 0}
        <p class="sig-meta">{t('verify.matrixLoading')}</p>
      {:else}
        <table class="sig-table" data-testid="variation-matrix-table">
          <thead>
            <tr>
              <th>{t('verify.matrixColDimension')}</th>
              <th>{t('verify.matrixColCount')}</th>
              <th>{t('verify.matrixColValues')}</th>
            </tr>
          </thead>
          <tbody>
            {#each dims as dim (dim.name)}
              <tr data-testid={`matrix-dim-${dim.name}`}>
                <td>
                  <div class="dim-name">{dim.name}</div>
                  <div class="dim-desc">{dim.description}</div>
                </td>
                <td class="mono">{dim.count}</td>
                <td class="mono">{dim.variants.join(', ')}</td>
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

  .sig-modal-title {
    margin: 0;
    font-size: var(--text-md);
  }

  .sig-meta {
    margin: var(--space-1) 0 0;
    font-size: var(--text-xs);
    color: var(--muted);
  }

  .sig-btn {
    border: 1px solid var(--btn-border);
    background: var(--btn-bg);
    color: var(--btn-fg);
    border-radius: var(--radius-sm);
    padding: var(--space-1) var(--space-2);
    font-size: var(--text-xs);
    cursor: pointer;
  }

  .sig-error {
    padding: var(--space-2);
    border-radius: var(--radius-sm);
    background: color-mix(in srgb, var(--err, #dc2626) 12%, transparent);
    color: var(--err, #dc2626);
    font-size: var(--text-xs);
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
    border-bottom: 1px solid var(--border-soft);
    vertical-align: top;
  }

  .dim-name {
    font-weight: 600;
  }

  .dim-desc {
    color: var(--muted);
    margin-top: 2px;
  }

  .mono {
    font-family: var(--font-mono);
  }
</style>
