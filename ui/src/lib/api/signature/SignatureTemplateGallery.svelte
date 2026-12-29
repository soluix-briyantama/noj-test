<script lang="ts">
  import { openFocus, trapTab } from '../../components/dialog';
  import { t } from '../../i18n/i18n.svelte';
  import * as ipc from '../../ipc';
  import type { SignatureTemplateDto } from '../../ipc';
  import { cloneSignatureSpec, type SignatureProfileSpec } from './types';

  interface Props {
    open: boolean;
    onSelect: (spec: SignatureProfileSpec, template: SignatureTemplateDto) => void;
    onClose: () => void;
  }

  let { open, onSelect, onClose }: Props = $props();

  let dialogEl = $state<HTMLDivElement | null>(null);
  let templates = $state<SignatureTemplateDto[]>([]);
  let loading = $state(false);
  let error = $state<string | null>(null);

  async function loadTemplates(): Promise<void> {
    loading = true;
    error = null;
    try {
      templates = await ipc.signatureTemplateList();
    } catch (e) {
      error = ipc.normalize(e).message;
    } finally {
      loading = false;
    }
  }

  $effect(() => {
    if (!open) return;
    void loadTemplates();
  });

  $effect(() => {
    if (!open || !dialogEl) return;
    const restore = openFocus(dialogEl, '[data-testid="sig-template-close"]');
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

  function pickTemplate(tpl: SignatureTemplateDto): void {
    const editableCopy = cloneSignatureSpec(tpl.spec as SignatureProfileSpec);
    onSelect(editableCopy, tpl);
    onClose();
  }
</script>

{#if open}
  <div class="sig-modal-backdrop" role="presentation">
    <div
      bind:this={dialogEl}
      class="sig-modal"
      role="dialog"
      aria-modal="true"
      aria-labelledby="sig-tpl-title"
      tabindex="-1"
      data-testid="sig-template-gallery"
      onkeydown={handleKeydown}
    >
      <div class="sig-modal-head">
        <div>
          <h3 id="sig-tpl-title" class="sig-modal-title">{t('signature.templateModalTitle')}</h3>
          <p class="sig-meta">{t('signature.templateModalDesc')}</p>
        </div>
        <button
          type="button"
          class="sig-btn"
          data-testid="sig-template-close"
          onclick={onClose}
        >
          {t('signature.templateClose')}
        </button>
      </div>

      {#if loading}
        <p class="sig-meta">{t('signature.templateLoading')}</p>
      {:else if error}
        <div class="sig-error" role="alert">{error}</div>
      {:else}
        <div class="sig-tpl-grid">
          {#each templates as tpl (tpl.id)}
            <article class="sig-tpl-card" data-testid={`sig-template-card-${tpl.id}`}>
              <h4 class="sig-tpl-name">{tpl.name}</h4>
              <p class="sig-tpl-desc">{tpl.description}</p>
              <button
                type="button"
                class="sig-btn sig-btn-pri"
                data-testid={`sig-template-use-${tpl.id}`}
                onclick={() => pickTemplate(tpl)}
              >
                {t('signature.templateUse')}
              </button>
            </article>
          {/each}
        </div>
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
    width: min(680px, 100%);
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
    font-size: var(--text-md, 1rem);
  }
  .sig-meta {
    margin: var(--space-1) 0 0;
    font-size: var(--text-xs);
    color: var(--muted);
  }
  .sig-tpl-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(240px, 1fr));
    gap: var(--space-3);
  }
  .sig-tpl-card {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    padding: var(--space-3);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--bg);
  }
  .sig-tpl-name {
    margin: 0;
    font-size: var(--text-sm);
  }
  .sig-tpl-desc {
    margin: 0;
    flex: 1;
    font-size: var(--text-xs);
    color: var(--muted);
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
    align-self: flex-start;
  }
  .sig-btn-pri {
    background: var(--accent);
    color: var(--accent-fg, #fff);
    border-color: var(--accent);
  }
</style>
