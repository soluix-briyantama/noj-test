<script lang="ts">
  import { openFocus, trapTab } from '../../components/dialog';
  import { t } from '../../i18n/i18n.svelte';
  import type { CstFieldType } from './vfeCst';

  interface Props {
    open: boolean;
    fieldName: string;
    targetType: CstFieldType;
    reason: string;
    onConfirm: () => void;
    onCancel: () => void;
  }

  let { open, fieldName, targetType, reason, onConfirm, onCancel }: Props = $props();

  let dialogEl = $state<HTMLDivElement | null>(null);

  $effect(() => {
    if (!open || !dialogEl) return;
    const restore = openFocus(dialogEl, '[data-testid="vfe-lossy-cancel"]');
    return () => {
      restore();
    };
  });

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
</script>

{#if open}
  <div class="vfe-modal-backdrop" role="presentation">
    <div
      bind:this={dialogEl}
      class="vfe-modal"
      role="dialog"
      aria-modal="true"
      aria-labelledby="vfe-lossy-title"
      tabindex="-1"
      data-testid="vfe-lossy-dialog"
      onkeydown={handleKeydown}
    >
      <h3 id="vfe-lossy-title" class="vfe-modal-title">{t('vfe.lossyDialogTitle')}</h3>
      <p class="vfe-modal-body">
        {t('vfe.lossyDialogBody', {
          field: fieldName,
          targetType,
          reason,
        })}
      </p>
      <div class="vfe-modal-actions">
        <button
          type="button"
          class="vfe-btn"
          data-testid="vfe-lossy-cancel"
          onclick={onCancel}
        >
          {t('vfe.lossyCancel')}
        </button>
        <button
          type="button"
          class="vfe-btn vfe-btn-danger"
          data-testid="vfe-lossy-confirm"
          onclick={onConfirm}
        >
          {t('vfe.lossyConfirm')}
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
    width: min(440px, 100%);
    background: var(--panel);
    color: var(--fg);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    padding: var(--space-4);
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .vfe-modal-title {
    margin: 0;
    font-size: var(--text-md);
    font-weight: var(--weight-semibold);
  }

  .vfe-modal-body {
    margin: 0;
    font-size: var(--text-sm);
    color: var(--muted);
    line-height: 1.45;
  }

  .vfe-modal-actions {
    display: flex;
    justify-content: flex-end;
    gap: var(--space-2);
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

  .vfe-btn-danger {
    background: var(--fail);
    border-color: var(--fail);
    color: #fff;
  }
</style>
