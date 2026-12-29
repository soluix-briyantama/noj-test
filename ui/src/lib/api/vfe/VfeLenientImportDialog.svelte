<script lang="ts">
  import { openFocus, trapTab } from '../../components/dialog';
  import { t } from '../../i18n/i18n.svelte';
  import { normalizeLenientJson } from './vfeCst';

  interface Props {
    open: boolean;
    initialText: string;
    onApply: (normalized: string) => void;
    onCancel: () => void;
  }

  let { open, initialText, onApply, onCancel }: Props = $props();

  let dialogEl = $state<HTMLDivElement | null>(null);
  let draft = $state('');

  $effect(() => {
    if (!open) return;
    draft = initialText;
  });

  $effect(() => {
    if (!open || !dialogEl) return;
    const restore = openFocus(dialogEl, '[data-testid="vfe-lenient-input"]');
    return () => {
      restore();
    };
  });

  const analysis = $derived(normalizeLenientJson(draft));

  function handleKeydown(event: KeyboardEvent): void {
    if (event.key === 'Escape') {
      event.preventDefault();
      onCancel();
      return;
    }
    if (dialogEl) {
      trapTab(dialogEl, event);
    }
  }

  function handleApply(): void {
    if (!analysis.ok) return;
    onApply(analysis.result.normalized);
  }
</script>

{#if open}
  <div class="vfe-modal-backdrop" role="presentation">
    <div
      bind:this={dialogEl}
      class="vfe-modal"
      role="dialog"
      aria-modal="true"
      aria-labelledby="vfe-lenient-title"
      tabindex="-1"
      data-testid="vfe-lenient-dialog"
      onkeydown={handleKeydown}
    >
      <h3 id="vfe-lenient-title" class="vfe-modal-title">{t('vfe.lenientDialogTitle')}</h3>
      <p class="vfe-modal-desc">{t('vfe.lenientDialogDesc')}</p>

      <textarea
        class="vfe-lenient-textarea"
        data-testid="vfe-lenient-input"
        aria-label={t('vfe.lenientInputLabel')}
        rows={8}
        value={draft}
        oninput={(e) => (draft = e.currentTarget.value)}
      ></textarea>

      {#if analysis.ok}
        <p class="vfe-lenient-status" role="status" data-testid="vfe-lenient-summary">
          {#if analysis.result.strippedComments > 0 || analysis.result.strippedTrailingCommas > 0}
            {t('vfe.lenientSummary', {
              comments: analysis.result.strippedComments,
              commas: analysis.result.strippedTrailingCommas,
            })}
          {:else}
            {t('vfe.lenientNoChanges')}
          {/if}
        </p>
      {:else}
        <p class="vfe-lenient-error" role="alert" data-testid="vfe-lenient-error">
          {t('vfe.lenientError', {
            line: analysis.error.line,
            column: analysis.error.column,
            message: analysis.error.message,
          })}
        </p>
      {/if}

      <div class="vfe-modal-actions">
        <button
          type="button"
          class="vfe-btn"
          data-testid="vfe-lenient-cancel"
          onclick={onCancel}
        >
          {t('vfe.lenientCancel')}
        </button>
        <button
          type="button"
          class="vfe-btn vfe-btn-primary"
          data-testid="vfe-lenient-apply"
          disabled={!analysis.ok}
          onclick={handleApply}
        >
          {t('vfe.lenientApply')}
        </button>
      </div>
    </div>
  </div>
{/if}

<style>
  .vfe-modal-backdrop {
    position: fixed;
    inset: 0;
    z-index: 60;
    background: rgba(0, 0, 0, 0.45);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: var(--space-4);
  }

  .vfe-modal {
    width: min(560px, 100%);
    background: var(--panel);
    color: var(--fg);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    padding: var(--space-4);
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .vfe-modal-title {
    margin: 0;
    font-size: var(--text-md);
    font-weight: var(--weight-semibold);
  }

  .vfe-modal-desc {
    margin: 0;
    font-size: var(--text-xs);
    color: var(--muted);
  }

  .vfe-lenient-textarea {
    width: 100%;
    min-height: 160px;
    background: var(--surface);
    color: var(--fg);
    border: 1px solid var(--border-control);
    border-radius: var(--radius-sm);
    padding: var(--space-2);
    font-family: var(--font-mono);
    font-size: var(--text-xs);
    resize: vertical;
  }

  .vfe-lenient-status {
    margin: 0;
    font-size: var(--text-xs);
    color: var(--muted);
  }

  .vfe-lenient-error {
    margin: 0;
    font-size: var(--text-xs);
    color: var(--fail);
  }

  .vfe-modal-actions {
    display: flex;
    justify-content: flex-end;
    gap: var(--space-2);
    margin-top: var(--space-1);
  }

  .vfe-btn {
    height: var(--control-h);
    padding: 0 var(--space-3);
    border-radius: var(--radius-sm);
    border: 1px solid var(--border-control);
    background: var(--surface);
    color: var(--fg);
    font-size: var(--text-xs);
    cursor: pointer;
  }

  .vfe-btn:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }

  .vfe-btn-primary {
    background: var(--accent);
    border-color: var(--accent);
    color: var(--accent-fg, #fff);
  }
</style>
