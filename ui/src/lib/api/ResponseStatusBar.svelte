<script lang="ts">
  interface Props {
    status: number | null;
    reason?: string;
    httpVersion?: string;
    elapsedMs?: number | null;
    sending?: boolean;
    cancelled?: boolean;
  }

  let {
    status,
    reason = '',
    httpVersion = '',
    elapsedMs = null,
    sending = false,
    cancelled = false,
  }: Props = $props();

  let statusClass = $derived.by(() => {
    if (status === null) return 'neutral';
    if (status >= 200 && status < 300) return 'ok';
    if (status >= 300 && status < 400) return 'redirect';
    if (status >= 400 && status < 500) return 'client-err';
    return 'server-err';
  });
</script>

<div class="status-bar" aria-label="Response Status">
  {#if sending}
    <span class="meta" role="status">Sending…</span>
  {:else if cancelled}
    <span class="status-badge neutral" role="status">Cancelled</span>
  {:else if status !== null}
    <span class="status-badge mono tabular" data-tone={statusClass} data-testid="response-status">
      {status}{reason ? ` ${reason}` : ''}
    </span>
    {#if httpVersion}
      <span class="meta mono">{httpVersion}</span>
    {/if}
    {#if elapsedMs !== null}
      <span class="meta tabular">{elapsedMs} ms</span>
    {/if}
  {/if}
</div>

<style>
  .status-bar {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    flex-wrap: wrap;
  }
  .status-badge {
    display: inline-flex;
    align-items: center;
    padding: 2px var(--space-2);
    border-radius: var(--radius-pill);
    font-weight: var(--weight-semibold);
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--fg);
  }
  .status-badge[data-tone='ok'] {
    color: var(--success);
    background: var(--status-passed-bg);
    border-color: var(--success);
  }
  .status-badge[data-tone='redirect'] {
    color: var(--accent-fg);
    background: var(--sel);
    border-color: var(--accent);
  }
  .status-badge[data-tone='client-err'] {
    color: var(--warn);
    background: var(--status-paused-bg);
    border-color: var(--warn);
  }
  .status-badge[data-tone='server-err'] {
    color: var(--danger);
    background: var(--status-failed-bg);
    border-color: var(--danger);
  }
</style>
