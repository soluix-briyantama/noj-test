<script lang="ts">
  import StatusBadge from '../../components/StatusBadge.svelte';
  import { t } from '../../i18n/i18n.svelte';
  import { formatVisibleWhitespace, type ComponentDiffRow } from '../history/types';

  interface Props {
    rows: ComponentDiffRow[];
    showWhitespace?: boolean;
  }

  let { rows, showWhitespace = false }: Props = $props();

  function renderText(text: string): string {
    return showWhitespace ? formatVisibleWhitespace(text) : text;
  }
</script>

{#if rows.length > 0}
  <section
    class="comp-diff-section"
    aria-label={t('verify.componentDiffTitle')}
    data-testid="component-diff-panel"
  >
    <h4 class="comp-diff-title">{t('verify.componentDiffTitle')}</h4>
    <div class="comp-table-wrap">
      <table class="comp-table" data-testid="component-diff-table">
        <thead>
          <tr>
            <th>{t('verify.componentColIndex')}</th>
            <th>{t('verify.componentColLabel')}</th>
            <th>{t('verify.componentColExpected')}</th>
            <th>{t('verify.componentColActual')}</th>
            <th>{t('verify.componentColStatus')}</th>
          </tr>
        </thead>
        <tbody>
          {#each rows as row (`comp-${row.index}-${row.label}`)}
            <tr
              class:row-diverging={!row.equal}
              class:row-first-diverging={row.firstDiverging}
              data-testid={`component-diff-row-${row.index}`}
            >
              <td class="mono">{row.index + 1}</td>
              <td>
                <span class="comp-label">{row.label}</span>
                {#if row.firstDiverging}
                  <span class="first-badge" data-testid="component-first-diverging">
                    {t('verify.componentFirstDiverging')}
                  </span>
                {/if}
              </td>
              <td class="mono cell-val">
                {#if row.diff && !row.equal}
                  {#each row.diff.spans as span, idx (`ce-${row.index}-${idx}`)}
                    {#if span.kind !== 'added'}
                      <span class={`diff-${span.kind}`}>{renderText(span.text)}</span>
                    {/if}
                  {/each}
                {:else}
                  {renderText(row.expected ?? '')}
                {/if}
              </td>
              <td class="mono cell-val">
                {#if row.diff && !row.equal}
                  {#each row.diff.spans as span, idx (`ca-${row.index}-${idx}`)}
                    {#if span.kind !== 'removed'}
                      <span class={`diff-${span.kind}`}>{renderText(span.text)}</span>
                    {/if}
                  {/each}
                {:else}
                  {renderText(row.actual ?? '')}
                {/if}
              </td>
              <td>
                <StatusBadge
                  state={row.equal ? 'success' : 'error'}
                  label={row.equal ? t('verify.componentMatch') : t('verify.componentMismatch')}
                />
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  </section>
{/if}

<style>
  .comp-diff-section {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    border: 1px solid var(--border-soft);
    border-radius: var(--radius-md);
    padding: var(--space-3);
    background: var(--surface);
  }

  .comp-diff-title {
    margin: 0;
    font-size: var(--text-xs);
    text-transform: uppercase;
    letter-spacing: var(--tracking-label);
    color: var(--meta);
  }

  .comp-table-wrap {
    overflow-x: auto;
  }

  .comp-table {
    width: 100%;
    border-collapse: collapse;
    font-size: var(--text-xs);
  }

  .comp-table th,
  .comp-table td {
    text-align: left;
    padding: var(--space-1) var(--space-2);
    border-bottom: 1px solid var(--border-soft);
    vertical-align: top;
  }

  .comp-table th {
    color: var(--muted);
    font-weight: 600;
  }

  .row-diverging {
    background: color-mix(in srgb, var(--err, #dc2626) 6%, transparent);
  }

  .row-first-diverging {
    outline: 1px solid color-mix(in srgb, var(--err, #dc2626) 45%, transparent);
  }

  .comp-label {
    font-weight: 600;
    margin-right: var(--space-1);
  }

  .first-badge {
    display: inline-block;
    font-size: 11px;
    padding: 1px 6px;
    border-radius: var(--radius-pill);
    background: color-mix(in srgb, var(--warn, #d97706) 20%, transparent);
    color: var(--warn, #d97706);
    font-weight: 600;
  }

  .cell-val {
    white-space: pre-wrap;
    word-break: break-all;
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
