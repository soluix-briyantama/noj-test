<script lang="ts">
  import { classifyNetworkError, type NetworkErrorInfo } from './types';

  interface Props {
    message: string;
    error?: NetworkErrorInfo | null;
  }

  let { message, error = null }: Props = $props();

  let info = $derived(error ?? classifyNetworkError(message));
</script>

<section class="network-error" role="alert" data-testid="network-error-view">
  <div class="error-head">
    <span class="error-category" data-testid="network-error-category">{info.category}</span>
    <span class="error-title">Request Failed</span>
  </div>
  <p class="error-message mono">{info.message}</p>
  {#if info.hints.length > 0}
    <div class="hints">
      <span class="meta">Suggested checks</span>
      <ul>
        {#each info.hints as hint, i (`hint-${i}`)}
          <li>{hint}</li>
        {/each}
      </ul>
    </div>
  {/if}
</section>

<style>
  .network-error {
    display: grid;
    gap: var(--space-2);
    padding: var(--space-3);
    background: var(--status-failed-bg);
    border: 1px solid var(--danger);
    border-radius: var(--radius-md);
  }
  .error-head {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    flex-wrap: wrap;
  }
  .error-category {
    display: inline-block;
    padding: 2px var(--space-2);
    border-radius: var(--radius-pill);
    background: var(--surface);
    border: 1px solid var(--danger);
    color: var(--danger);
    font-size: var(--text-2xs);
    font-weight: var(--weight-semibold);
  }
  .error-title {
    font-weight: var(--weight-semibold);
    color: var(--fg);
  }
  .error-message {
    color: var(--fg-2);
    overflow-wrap: anywhere;
  }
  .hints {
    display: grid;
    gap: var(--space-1);
  }
  .hints ul {
    margin: 0;
    padding-left: var(--space-5);
    display: grid;
    gap: 2px;
    font-size: var(--text-xs);
    color: var(--fg-2);
  }
</style>
