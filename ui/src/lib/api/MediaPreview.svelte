<script lang="ts">
  import { formatBytes } from './types';

  interface Props {
    contentType: string;
    srcUrl?: string | null;
    bytes?: Uint8Array | null;
    byteSize?: number | null;
  }

  let { contentType, srcUrl = null, bytes = null, byteSize = null }: Props = $props();

  let naturalWidth = $state<number | null>(null);
  let naturalHeight = $state<number | null>(null);
  let objectUrl = $state<string | null>(null);

  let isImage = $derived(contentType.startsWith('image/'));
  let isPdf = $derived(contentType === 'application/pdf');
  let resolvedSize = $derived(byteSize ?? bytes?.byteLength ?? null);
  let effectiveUrl = $derived(srcUrl ?? objectUrl);

  $effect(() => {
    if (srcUrl || !bytes) {
      objectUrl = null;
      return;
    }
    const copy = new Uint8Array(bytes.byteLength);
    copy.set(bytes);
    const url = URL.createObjectURL(new Blob([copy], { type: contentType || 'application/octet-stream' }));
    objectUrl = url;
    return () => {
      URL.revokeObjectURL(url);
    };
  });

  function onImageLoad(e: Event) {
    const img = e.currentTarget as HTMLImageElement;
    naturalWidth = img.naturalWidth || null;
    naturalHeight = img.naturalHeight || null;
  }
</script>

<section class="media-preview stack" aria-label="Media Response Preview" data-testid="media-preview">
  <div class="media-meta row">
    <span class="meta">Type: <strong class="mono">{contentType}</strong></span>
    {#if resolvedSize !== null}
      <span class="meta tabular">Size: <strong class="mono">{formatBytes(resolvedSize)}</strong></span>
    {/if}
    {#if isImage && naturalWidth !== null && naturalHeight !== null}
      <span class="meta tabular">Dimensions: <strong class="mono">{naturalWidth} × {naturalHeight}</strong></span>
    {/if}
  </div>

  {#if !effectiveUrl}
    <p class="meta">No inline media payload available for preview.</p>
  {:else if isImage}
    <div class="image-stage">
      <img
        src={effectiveUrl}
        alt={`Response image (${contentType})`}
        onload={onImageLoad}
      />
    </div>
  {:else if isPdf}
    <object
      class="pdf-frame"
      data={effectiveUrl}
      type="application/pdf"
      aria-label="PDF Response Preview"
    >
      <iframe
        class="pdf-frame"
        src={effectiveUrl}
        title="PDF Response Preview"
      ></iframe>
    </object>
  {:else}
    <p class="meta">Unsupported media type: {contentType}</p>
  {/if}
</section>

<style>
  .media-preview {
    display: grid;
    gap: var(--space-2);
  }
  .media-meta {
    display: flex;
    gap: var(--space-4);
    flex-wrap: wrap;
    padding: var(--space-2) var(--space-3);
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
  }
  .image-stage {
    padding: var(--space-3);
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    display: flex;
    justify-content: center;
    overflow: auto;
  }
  .image-stage img {
    max-width: 100%;
    max-height: 420px;
    object-fit: contain;
  }
  .pdf-frame {
    width: 100%;
    min-height: 420px;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
  }
</style>
