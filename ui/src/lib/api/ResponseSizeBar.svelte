<script lang="ts">
  import { formatBytes } from './types';

  interface Props {
    headerWireBytes?: number | null;
    wireBodyBytes?: number | null;
    decodedBodyBytes?: number | null;
    decompressed?: boolean;
  }

  let {
    headerWireBytes = null,
    wireBodyBytes = null,
    decodedBodyBytes = null,
    decompressed = $bindable(true),
  }: Props = $props();

  let hasAnySize = $derived(
    headerWireBytes !== null || wireBodyBytes !== null || decodedBodyBytes !== null,
  );
  let totalWire = $derived((headerWireBytes ?? 0) + (wireBodyBytes ?? 0));
  let isCompressed = $derived(
    wireBodyBytes !== null && decodedBodyBytes !== null && wireBodyBytes !== decodedBodyBytes,
  );
</script>

{#if hasAnySize}
  <div class="size-bar" aria-label="Response Size Breakdown" data-testid="response-size-bar">
    {#if headerWireBytes !== null}
      <span class="meta tabular">Headers: <strong class="mono">{formatBytes(headerWireBytes)}</strong></span>
    {/if}
    {#if wireBodyBytes !== null}
      <span class="meta tabular">Wire body: <strong class="mono">{formatBytes(wireBodyBytes)}</strong></span>
    {/if}
    {#if decodedBodyBytes !== null}
      <span class="meta tabular">Decoded: <strong class="mono">{formatBytes(decodedBodyBytes)}</strong></span>
    {/if}
    {#if headerWireBytes !== null && wireBodyBytes !== null}
      <span class="meta tabular">Total wire: <strong class="mono">{formatBytes(totalWire)}</strong></span>
    {/if}
    {#if isCompressed}
      <button
        type="button"
        class="btn sm"
        aria-pressed={decompressed}
        onclick={() => (decompressed = !decompressed)}
      >
        {decompressed ? 'View: Decompressed' : 'View: Wire'}
      </button>
    {/if}
  </div>
{/if}

<style>
  .size-bar {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    flex-wrap: wrap;
    font-size: var(--text-xs);
  }
</style>
