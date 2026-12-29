<script lang="ts">
  import type { TimelineData } from './types';

  interface Props {
    timeline: TimelineData | null;
  }

  let { timeline }: Props = $props();

  interface WaterfallRow {
    id: string;
    label: string;
    ms: number;
    offsetPct: number;
    widthPct: number;
    tone: string;
  }

  let totalMs = $derived.by(() => {
    if (!timeline) return 0;
    const p = timeline.phases;
    return p.dnsMs + p.connectMs + p.tlsMs + p.ttfbMs + p.downloadMs;
  });

  let rows = $derived.by((): WaterfallRow[] => {
    if (!timeline) return [];
    const p = timeline.phases;
    const items: Array<{ id: string; label: string; ms: number; tone: string }> = [
      { id: 'dns', label: 'DNS', ms: p.dnsMs, tone: 'dns' },
      { id: 'connect', label: 'Connect', ms: p.connectMs, tone: 'connect' },
      { id: 'tls', label: 'TLS', ms: p.tlsMs, tone: 'tls' },
      { id: 'ttfb', label: 'TTFB', ms: p.ttfbMs, tone: 'ttfb' },
      { id: 'download', label: 'Download', ms: p.downloadMs, tone: 'download' },
    ];
    const denom = Math.max(totalMs, 1);
    let cursor = 0;
    return items.map((item) => {
      const offsetPct = (cursor / denom) * 100;
      const widthPct = item.ms > 0 ? Math.max((item.ms / denom) * 100, 1.5) : 0;
      cursor += item.ms;
      return { ...item, offsetPct, widthPct };
    });
  });
</script>

<section class="timeline-panel stack" aria-label="Request Timeline">
  {#if !timeline}
    <p class="meta">No timing data captured yet.</p>
  {:else}
    <div class="protocol-meta row" data-testid="timeline-protocol">
      <span class="meta">HTTP: <strong class="mono">{timeline.httpVersion || 'Unknown'}</strong></span>
      {#if timeline.tlsVersion}
        <span class="meta">TLS: <strong class="mono">{timeline.tlsVersion}</strong></span>
      {/if}
      {#if timeline.cipherSuite}
        <span class="meta">Cipher: <strong class="mono">{timeline.cipherSuite}</strong></span>
      {/if}
      <span class="meta tabular">Total: <strong>{totalMs.toFixed(1)} ms</strong></span>
    </div>

    <div class="waterfall" role="list" aria-label="Socket timing phases">
      {#each rows as row (row.id)}
        <div class="waterfall-row" role="listitem" data-testid={`phase-${row.id}`}>
          <span class="phase-label">{row.label}</span>
          <div class="bar-track" aria-hidden="true">
            {#if row.widthPct > 0}
              <div
                class="bar-fill"
                data-tone={row.tone}
                style={`left: ${row.offsetPct.toFixed(2)}%; width: ${row.widthPct.toFixed(2)}%;`}
              ></div>
            {/if}
          </div>
          <span class="mono tabular phase-ms">{row.ms.toFixed(1)} ms</span>
        </div>
      {/each}
    </div>

    {#if timeline.redirects.length > 0}
      <div class="redirects stack" data-testid="timeline-redirects">
        <h3>Redirect Hops ({timeline.redirects.length})</h3>
        <ol class="redirect-list">
          {#each timeline.redirects as hop, i (`${i}-${hop.url}`)}
            <li class="redirect-item mono">
              <span class="hop-status">{hop.status}</span>
              <span class="hop-url">{hop.url}</span>
              <span class="meta tabular">{hop.elapsedMs} ms</span>
            </li>
          {/each}
        </ol>
      </div>
    {/if}
  {/if}
</section>

<style>
  .timeline-panel {
    display: grid;
    gap: var(--space-3);
  }
  .protocol-meta {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-4);
    padding: var(--space-2) var(--space-3);
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
  }
  .waterfall {
    display: grid;
    gap: var(--space-2);
  }
  .waterfall-row {
    display: grid;
    grid-template-columns: 90px minmax(0, 1fr) 76px;
    align-items: center;
    gap: var(--space-2);
    font-size: var(--text-xs);
  }
  .phase-label {
    color: var(--fg-2);
    font-weight: var(--weight-medium);
  }
  .bar-track {
    position: relative;
    height: 12px;
    background: var(--surface);
    border: 1px solid var(--border-soft);
    border-radius: var(--radius-pill);
    overflow: hidden;
  }
  .bar-fill {
    position: absolute;
    top: 0;
    bottom: 0;
    border-radius: var(--radius-pill);
    background: var(--accent);
  }
  .bar-fill[data-tone='dns'] { background: var(--accent-fg); }
  .bar-fill[data-tone='connect'] { background: var(--warn); }
  .bar-fill[data-tone='tls'] { background: var(--accent); }
  .bar-fill[data-tone='ttfb'] { background: var(--success); }
  .bar-fill[data-tone='download'] { background: var(--fg-2); }
  .phase-ms {
    text-align: right;
    color: var(--muted);
  }
  .redirect-list {
    margin: 0;
    padding-left: var(--space-5);
    display: grid;
    gap: var(--space-1);
  }
  .redirect-item {
    display: flex;
    gap: var(--space-2);
    align-items: baseline;
    flex-wrap: wrap;
  }
  .hop-status {
    color: var(--accent-fg);
    font-weight: var(--weight-semibold);
  }
  .hop-url {
    overflow-wrap: anywhere;
  }
</style>
