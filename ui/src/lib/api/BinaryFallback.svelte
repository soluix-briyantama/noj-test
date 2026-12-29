<script lang="ts">
  import { downloadBlob, formatBytes, formatHexPreview } from './types';

  interface Props {
    bytes: Uint8Array;
    contentType?: string;
    totalBytes?: number | null;
    filename?: string;
  }

  let {
    bytes,
    contentType = 'application/octet-stream',
    totalBytes = null,
    filename = 'response.bin',
  }: Props = $props();

  let effectiveSize = $derived(totalBytes ?? bytes.byteLength);
  let hexLines = $derived(formatHexPreview(bytes, 256));

  function saveBinary() {
    const copy = new Uint8Array(bytes.byteLength);
    copy.set(bytes);
    downloadBlob(copy, filename, contentType);
  }
</script>

<section class="binary-fallback stack" aria-label="Binary Response Fallback" data-testid="binary-fallback">
  <div class="binary-head">
    <div class="binary-meta">
      <span class="meta">Binary response (<strong class="mono">{contentType}</strong>)</span>
      <span class="meta tabular">Size: <strong class="mono">{formatBytes(effectiveSize)}</strong></span>
    </div>
    <button type="button" class="btn sm pri" onclick={saveBinary}>Save to file</button>
  </div>

  <div class="hex-wrap">
    <span class="meta">Hex preview (first {Math.min(bytes.byteLength, 256)} bytes)</span>
    <pre class="hex-pre mono" data-testid="binary-hex-preview">{hexLines.join('\n')}</pre>
  </div>
</section>

<style>
  .binary-fallback {
    display: grid;
    gap: var(--space-2);
  }
  .binary-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
    flex-wrap: wrap;
    padding: var(--space-2) var(--space-3);
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
  }
  .binary-meta {
    display: flex;
    gap: var(--space-3);
    flex-wrap: wrap;
  }
  .hex-wrap {
    display: grid;
    gap: var(--space-1);
  }
  .hex-pre {
    padding: var(--space-3);
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    overflow-x: auto;
    white-space: pre;
  }
</style>
