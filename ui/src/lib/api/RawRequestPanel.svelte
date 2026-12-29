<script lang="ts">
  import type { RawRequestData } from './types';

  interface Props {
    request: RawRequestData | null;
  }

  let { request }: Props = $props();

  const SECRET_HEADER_RE = /^(authorization|proxy-authorization|cookie|set-cookie|x-api-key|api-key|x-auth-token|x-access-token)$/i;

  interface ParsedLine {
    id: string;
    index: number;
    prefix: string;
    secretValue: string | null;
    raw: string;
  }

  let revealedIds = $state<Record<string, boolean>>({});

  let parsedLines = $derived.by((): ParsedLine[] => {
    if (!request?.headerText) return [];
    return request.headerText.split(/\r?\n/).map((line, idx) => {
      const colon = line.indexOf(':');
      if (colon > 0) {
        const name = line.slice(0, colon).trim();
        const val = line.slice(colon + 1).trim();
        if (SECRET_HEADER_RE.test(name) && val.length > 0) {
          return {
            id: `hdr-${idx}-${name.toLowerCase()}`,
            index: idx,
            prefix: `${line.slice(0, colon + 1)} `,
            secretValue: val,
            raw: line,
          };
        }
      }
      return { id: `line-${idx}`, index: idx, prefix: line, secretValue: null, raw: line };
    });
  });

  function toggleReveal(id: string) {
    revealedIds = { ...revealedIds, [id]: !revealedIds[id] };
  }

  function maskValue(val: string): string {
    const space = val.indexOf(' ');
    if (space > 0 && space <= 12) {
      return `${val.slice(0, space)} ••••••••`;
    }
    return '••••••••';
  }
</script>

<section class="raw-request-panel stack" aria-label="Raw Request as Sent">
  {#if !request}
    <p class="meta">No sent request captured yet.</p>
  {:else}
    {#if !request.isExactWire}
      <div class="ad2a-banner" role="note" data-testid="ad2a-limitation-banner">
        <strong>HTTP/2 Wire Limitation (AD2a):</strong>
        <span>
          {request.limitationLabel ?? 'HTTP/2 binary frames and HPACK compression are represented as logical HTTP headers rather than raw wire bytes.'}
        </span>
      </div>
    {/if}

    <div class="raw-block mono" data-testid="raw-request-headers">
      {#each parsedLines as line (line.id)}
        <div class="raw-line">
          {#if line.secretValue !== null}
            {@const isRevealed = Boolean(revealedIds[line.id])}
            <span class="line-text">
              {line.prefix}<span data-testid={`secret-val-${line.id}`}>{isRevealed ? line.secretValue : maskValue(line.secretValue)}</span>
            </span>
            <button
              type="button"
              class="btn sm reveal-btn"
              aria-pressed={isRevealed}
              aria-label={isRevealed ? `Hide secret on line ${line.index + 1}` : `Show secret on line ${line.index + 1}`}
              onclick={() => toggleReveal(line.id)}
            >
              {isRevealed ? 'Hide' : 'Show'}
            </button>
          {:else}
            <span class="line-text">{line.raw}</span>
          {/if}
        </div>
      {/each}
    </div>

    {#if request.bodyPreview}
      <div class="raw-body-section">
        <span class="meta">Body</span>
        <pre class="raw-block mono" data-testid="raw-request-body">{request.bodyPreview}</pre>
      </div>
    {/if}

    {#if request.bodyTruncated}
      <div class="truncation-notice" role="status" data-testid="raw-request-truncated">
        Request body preview truncated (exceeds 1 MiB display limit).
      </div>
    {/if}
  {/if}
</section>

<style>
  .raw-request-panel {
    display: grid;
    gap: var(--space-2);
  }
  .ad2a-banner {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-1);
    padding: var(--space-2) var(--space-3);
    border-radius: var(--radius-sm);
    background: var(--status-paused-bg);
    border: 1px solid var(--warn);
    color: var(--fg);
    font-size: var(--text-xs);
  }
  .raw-block {
    padding: var(--space-3);
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    overflow-x: auto;
    display: grid;
    gap: 2px;
  }
  .raw-line {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
    min-height: 22px;
  }
  .line-text {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .reveal-btn {
    flex-shrink: 0;
  }
  .truncation-notice {
    padding: var(--space-2) var(--space-3);
    border-radius: var(--radius-sm);
    background: var(--surface);
    border: 1px solid var(--border-control);
    color: var(--warn);
    font-size: var(--text-xs);
  }
</style>
