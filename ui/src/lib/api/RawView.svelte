<script lang="ts">
  import { downloadBlob, formatBytes } from './types';

  interface Props {
    content: string;
    pageSize?: number;
    spooledTotalBytes?: number | null;
    contentType?: string;
    onLoadPage?: (offset: number, length: number) => Promise<string> | string;
  }

  let {
    content,
    pageSize = 65536,
    spooledTotalBytes = null,
    contentType = 'text/plain',
    onLoadPage,
  }: Props = $props();

  let pageIndex = $state(0);
  let loadedPageText = $state<string | null>(null);
  let copyStatus = $state<string | null>(null);

  let totalBytes = $derived(spooledTotalBytes ?? content.length);
  let totalPages = $derived(Math.max(1, Math.ceil(totalBytes / Math.max(1, pageSize))));
  let safePage = $derived(Math.min(pageIndex, totalPages - 1));
  let startByte = $derived(safePage * pageSize);
  let endByte = $derived(Math.min(totalBytes, startByte + pageSize));
  let isSpooled = $derived(totalBytes > 5 * 1024 * 1024 || spooledTotalBytes !== null);

  let displayedText = $derived.by(() => {
    if (onLoadPage && loadedPageText !== null) return loadedPageText;
    if (totalPages === 1) return content;
    return content.slice(startByte, endByte);
  });

  async function goToPage(next: number) {
    const clamped = Math.max(0, Math.min(next, totalPages - 1));
    pageIndex = clamped;
    if (onLoadPage) {
      loadedPageText = await onLoadPage(clamped * pageSize, pageSize);
    }
  }

  async function copyBody() {
    try {
      await navigator.clipboard?.writeText(displayedText);
      copyStatus = 'Copied';
    } catch {
      copyStatus = 'Copy failed';
    }
  }

  function saveFile() {
    const ext = contentType.includes('json') ? 'json' : contentType.includes('html') ? 'html' : contentType.includes('xml') ? 'xml' : 'txt';
    downloadBlob(content || displayedText, `response.${ext}`, contentType || 'text/plain');
  }
</script>

<section class="raw-view stack" aria-label="Raw Response Body" data-testid="raw-view">
  <div class="raw-toolbar">
    <div class="btn-group">
      {#if totalPages > 1}
        <button
          type="button"
          class="btn sm"
          disabled={safePage === 0}
          onclick={() => goToPage(safePage - 1)}
        >
          Prev
        </button>
        <button
          type="button"
          class="btn sm"
          disabled={safePage >= totalPages - 1}
          onclick={() => goToPage(safePage + 1)}
        >
          Next
        </button>
      {/if}
      <span class="meta tabular" data-testid="raw-byte-range">
        {#if totalBytes === 0}
          0 B
        {:else}
          Bytes {startByte + 1}–{endByte} of {totalBytes} ({formatBytes(totalBytes)}) · Page {safePage + 1} / {totalPages}
        {/if}
      </span>
      {#if isSpooled}
        <span class="spooled-badge">Spooled</span>
      {/if}
    </div>

    <div class="btn-group">
      {#if copyStatus}
        <span class="meta" role="status">{copyStatus}</span>
      {/if}
      <button type="button" class="btn sm" onclick={copyBody} disabled={!displayedText}>Copy</button>
      <button type="button" class="btn sm" onclick={saveFile} disabled={!displayedText}>Save to file</button>
    </div>
  </div>

  <pre class="raw-pre mono" data-testid="response-body">{displayedText}</pre>
</section>

<style>
  .raw-view {
    display: grid;
    gap: var(--space-2);
  }
  .raw-toolbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
    flex-wrap: wrap;
  }
  .spooled-badge {
    padding: 1px var(--space-2);
    border-radius: var(--radius-pill);
    font-size: var(--text-2xs);
    color: var(--accent-fg);
    background: var(--sel);
    border: 1px solid var(--accent);
  }
  .raw-pre {
    padding: var(--space-3);
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    max-height: 420px;
    overflow: auto;
  }
</style>
