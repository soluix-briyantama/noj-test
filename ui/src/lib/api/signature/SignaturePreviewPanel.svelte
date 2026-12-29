<script lang="ts">
  import { t } from '../../i18n/i18n.svelte';
  import * as ipc from '../../ipc';
  import type { SignaturePreviewDto } from '../../ipc';
  import type { SignatureProfileSpec } from './types';

  interface Props {
    method: string;
    url: string;
    headers: Array<[string, string]>;
    bodyJson?: string | null;
    bodyRaw?: string | null;
    envName?: string | null;
    profileId?: string | null;
    spec?: SignatureProfileSpec | null;
    debounceMs?: number;
  }

  let {
    method,
    url,
    headers,
    bodyJson = null,
    bodyRaw = null,
    envName = null,
    profileId = null,
    spec = null,
    debounceMs = 200,
  }: Props = $props();

  let preview = $state<SignaturePreviewDto | null>(null);
  let loading = $state(false);
  let error = $state<string | null>(null);
  let copied = $state(false);
  let seq = 0;

  const hasBodyPlacement = $derived(
    (spec?.placements.some((p) => p.type === 'bodyJsonField') ?? false) ||
      preview?.hashedBody != null ||
      preview?.finalBody != null,
  );

  async function runPreview(): Promise<void> {
    if (!spec && !profileId) {
      preview = null;
      error = null;
      return;
    }
    const callSeq = ++seq;
    loading = true;
    error = null;
    try {
      const result = await ipc.signaturePreview({
        method,
        url: url.trim() || 'https://example.invalid/',
        headers,
        bodyJson: bodyJson ?? null,
        bodyRaw: bodyRaw ?? null,
        envName: envName ?? null,
        profileId: spec ? null : (profileId ?? null),
        spec: spec ?? null,
      });
      if (callSeq === seq) {
        preview = result;
      }
    } catch (e) {
      if (callSeq === seq) {
        preview = null;
        error = ipc.normalize(e).message;
      }
    } finally {
      if (callSeq === seq) {
        loading = false;
      }
    }
  }

  $effect(() => {
    // Track reactive dependencies for debounced live preview.
    void method;
    void url;
    void headers;
    void bodyJson;
    void bodyRaw;
    void envName;
    void profileId;
    void spec;
    if (!spec && !profileId) {
      preview = null;
      error = null;
      return;
    }
    const handle = setTimeout(() => {
      void runPreview();
    }, debounceMs);
    return () => clearTimeout(handle);
  });

  async function copySignature(): Promise<void> {
    if (!preview?.signature) return;
    try {
      await ipc.hostClipboardWrite(preview.signature);
      copied = true;
      setTimeout(() => {
        copied = false;
      }, 1500);
    } catch (e) {
      error = ipc.normalize(e).message;
    }
  }
</script>

<section class="sig-preview" aria-label={t('signature.previewSection')} data-testid="sig-preview-panel">
  <div class="sig-preview-head">
    <h4 class="sig-preview-title">{t('signature.previewSection')}</h4>
    <button
      type="button"
      class="sig-btn"
      data-testid="sig-preview-refresh"
      disabled={loading || (!spec && !profileId)}
      onclick={() => void runPreview()}
    >
      {loading ? t('signature.previewLoading') : t('signature.previewRefresh')}
    </button>
  </div>

  {#if error}
    <div class="sig-error" role="alert" data-testid="sig-preview-error">{error}</div>
  {:else if !preview}
    <p class="sig-meta" data-testid="sig-preview-empty">
      {loading ? t('signature.previewLoading') : t('signature.previewEmpty')}
    </p>
  {:else}
    {#if preview.components.length > 0}
      <div class="sig-preview-block">
        <span class="sig-label">{t('signature.previewComponentsTitle')}</span>
        <table class="sig-comp-table" data-testid="sig-preview-components">
          <thead>
            <tr>
              <th>{t('signature.previewColComponent')}</th>
              <th>{t('signature.previewColRaw')}</th>
              <th>{t('signature.previewColTransformed')}</th>
            </tr>
          </thead>
          <tbody>
            {#each preview.components as comp (comp.index)}
              <tr>
                <td>{comp.label ?? `#${comp.index + 1}`}</td>
                <td class="mono">{comp.rawValue}</td>
                <td class="mono">{comp.transformedValue}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    {/if}

    <div class="sig-preview-block">
      <span class="sig-label">{t('signature.previewSigningString')}</span>
      <pre class="sig-pre mono" data-testid="sig-preview-signing-string">{preview.signingString}</pre>
    </div>

    {#if hasBodyPlacement && (preview.hashedBody != null || preview.finalBody != null)}
      <div class="sig-body-split" data-testid="sig-preview-body-split">
        <div class="sig-preview-block">
          <span class="sig-label">{t('signature.previewHashedBody')}</span>
          <pre class="sig-pre mono" data-testid="sig-preview-hashed-body">{preview.hashedBody ?? ''}</pre>
        </div>
        <div class="sig-preview-block">
          <span class="sig-label">{t('signature.previewFinalBody')}</span>
          <pre class="sig-pre mono" data-testid="sig-preview-final-body">{preview.finalBody ?? ''}</pre>
        </div>
      </div>
    {/if}

    <div class="sig-preview-block">
      <div class="sig-sig-head">
        <span class="sig-label">{t('signature.previewSignature')}</span>
        <button
          type="button"
          class="sig-btn"
          data-testid="sig-preview-copy"
          onclick={() => void copySignature()}
        >
          {copied ? t('signature.previewCopied') : t('signature.previewCopy')}
        </button>
      </div>
      <code class="sig-output mono" data-testid="sig-preview-signature">{preview.signature}</code>
    </div>
  {/if}
</section>

<style>
  .sig-preview {
    display: grid;
    gap: var(--space-3);
    padding: var(--space-3);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--bg);
  }
  .sig-preview-head,
  .sig-sig-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
  }
  .sig-preview-title {
    margin: 0;
    font-size: var(--text-xs);
    font-weight: var(--weight-semibold, 600);
  }
  .sig-preview-block {
    display: grid;
    gap: var(--space-1);
  }
  .sig-label,
  .sig-meta {
    font-size: var(--text-xs);
    color: var(--muted);
    margin: 0;
  }
  .sig-comp-table {
    width: 100%;
    border-collapse: collapse;
    font-size: var(--text-xs);
  }
  .sig-comp-table th,
  .sig-comp-table td {
    text-align: left;
    padding: var(--space-1) var(--space-2);
    border-bottom: 1px solid var(--border);
    word-break: break-word;
  }
  .sig-pre,
  .sig-output {
    margin: 0;
    padding: var(--space-2);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--panel);
    font-size: var(--text-xs);
    white-space: pre-wrap;
    word-break: break-all;
  }
  .sig-body-split {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
    gap: var(--space-3);
  }
  .sig-error {
    padding: var(--space-2);
    border: 1px solid var(--err);
    border-radius: var(--radius-sm);
    color: var(--err);
    font-size: var(--text-xs);
  }
  .sig-btn {
    padding: var(--space-1) var(--space-2);
    border: 1px solid var(--btn-border, var(--border));
    border-radius: var(--radius-sm);
    background: var(--btn-bg, var(--panel));
    color: var(--btn-fg, var(--fg));
    font-size: var(--text-xs);
    cursor: pointer;
  }
</style>
