<script lang="ts">
  import { t } from '../../i18n/i18n.svelte';
  import { formatVisibleWhitespace, type CharDiff } from '../history/types';

  interface Props {
    stringDiff?: CharDiff | null;
    signatureDiff?: CharDiff | null;
    showWhitespace?: boolean;
  }

  let {
    stringDiff = null,
    signatureDiff = null,
    showWhitespace = $bindable(false),
  }: Props = $props();

  function renderText(text: string): string {
    return showWhitespace ? formatVisibleWhitespace(text) : text;
  }
</script>

{#if stringDiff || signatureDiff}
  <section class="diff-section" aria-label={t('verify.diffTitle')} data-testid="signature-diff-view">
    <div class="diff-header">
      <h4 class="diff-title">{t('verify.diffTitle')}</h4>
      <label class="diff-toggle">
        <input
          type="checkbox"
          bind:checked={showWhitespace}
          data-testid="diff-whitespace-toggle"
        />
        <span>{t('verify.diffShowWhitespace')}</span>
      </label>
    </div>

    {#if stringDiff}
      <div class="diff-block" data-testid="diff-signing-string">
        <div class="diff-block-title">{t('verify.diffSigningString')}</div>
        {#if stringDiff.equal}
          <p class="diff-equal-msg">{t('verify.diffNoDiff')}</p>
        {:else}
          <div class="diff-side-by-side">
            <div class="diff-pane">
              <span class="diff-pane-label">{t('verify.diffExpected')}</span>
              <pre class="diff-code mono" data-testid="diff-string-expected">{#each stringDiff.spans as span, idx (`se-${idx}`)}{#if span.kind !== 'added'}<span class={`diff-span diff-${span.kind}`}>{renderText(span.text)}</span>{/if}{/each}</pre>
            </div>
            <div class="diff-pane">
              <span class="diff-pane-label">{t('verify.diffActual')}</span>
              <pre class="diff-code mono" data-testid="diff-string-actual">{#each stringDiff.spans as span, idx (`sa-${idx}`)}{#if span.kind !== 'removed'}<span class={`diff-span diff-${span.kind}`}>{renderText(span.text)}</span>{/if}{/each}</pre>
            </div>
          </div>
        {/if}
      </div>
    {/if}

    {#if signatureDiff}
      <div class="diff-block" data-testid="diff-signature">
        <div class="diff-block-title">{t('verify.diffSignature')}</div>
        {#if signatureDiff.equal}
          <p class="diff-equal-msg">{t('verify.diffNoDiff')}</p>
        {:else}
          <div class="diff-side-by-side">
            <div class="diff-pane">
              <span class="diff-pane-label">{t('verify.diffExpected')}</span>
              <pre class="diff-code mono" data-testid="diff-sig-expected">{#each signatureDiff.spans as span, idx (`ge-${idx}`)}{#if span.kind !== 'added'}<span class={`diff-span diff-${span.kind}`}>{renderText(span.text)}</span>{/if}{/each}</pre>
            </div>
            <div class="diff-pane">
              <span class="diff-pane-label">{t('verify.diffActual')}</span>
              <pre class="diff-code mono" data-testid="diff-sig-actual">{#each signatureDiff.spans as span, idx (`ga-${idx}`)}{#if span.kind !== 'removed'}<span class={`diff-span diff-${span.kind}`}>{renderText(span.text)}</span>{/if}{/each}</pre>
            </div>
          </div>
        {/if}
      </div>
    {/if}
  </section>
{/if}

<style>
  .diff-section {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    border: 1px solid var(--border-soft);
    border-radius: var(--radius-md);
    padding: var(--space-3);
    background: var(--surface);
  }

  .diff-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
    flex-wrap: wrap;
  }

  .diff-title {
    margin: 0;
    font-size: var(--text-xs);
    text-transform: uppercase;
    letter-spacing: var(--tracking-label);
    color: var(--meta);
  }

  .diff-toggle {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    font-size: var(--text-xs);
    color: var(--fg-2);
    cursor: pointer;
  }

  .diff-block {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .diff-block-title {
    font-size: var(--text-xs);
    font-weight: 600;
    color: var(--fg);
  }

  .diff-equal-msg {
    margin: 0;
    font-size: var(--text-xs);
    color: var(--muted);
  }

  .diff-side-by-side {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
    gap: var(--space-2);
  }

  .diff-pane {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
  }

  .diff-pane-label {
    font-size: 11px;
    color: var(--muted);
  }

  .diff-code {
    margin: 0;
    padding: var(--space-2);
    background: var(--bg);
    border: 1px solid var(--border-soft);
    border-radius: var(--radius-sm);
    font-size: var(--text-xs);
    white-space: pre-wrap;
    word-break: break-all;
    max-height: 180px;
    overflow: auto;
  }

  .diff-removed {
    background: color-mix(in srgb, var(--err, #dc2626) 22%, transparent);
    color: var(--err, #dc2626);
    text-decoration: underline;
  }

  .diff-added {
    background: color-mix(in srgb, var(--ok, #16a34a) 22%, transparent);
    color: var(--ok, #16a34a);
    font-weight: 600;
  }

  .mono {
    font-family: var(--font-mono);
  }
</style>
