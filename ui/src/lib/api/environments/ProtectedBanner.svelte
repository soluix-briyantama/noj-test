<script lang="ts">
  interface Props {
    environmentName: string;
    isProtected: boolean;
  }

  let { environmentName, isProtected }: Props = $props();
</script>

{#if isProtected}
  <div class="protected-banner" role="alert" data-testid="protected-banner">
    <strong class="badge">PROTECTED</strong>
    <span class="message">
      Active environment <strong>{environmentName}</strong> is protected. Mutating requests (POST, PUT, PATCH, DELETE) require confirmation.
    </span>
  </div>
{/if}

<style>
  .protected-banner {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    background: var(--status-failed-bg);
    border: 1px solid var(--danger);
    border-radius: var(--radius-md);
    padding: var(--space-2) var(--space-3);
    color: var(--fg);
    font-size: var(--text-xs);
  }

  .badge {
    background: var(--danger);
    color: var(--accent-on);
    font-size: var(--text-2xs);
    letter-spacing: var(--tracking-label);
    padding: 2px 6px;
    border-radius: var(--radius-sm);
    flex-shrink: 0;
  }

  .message {
    color: var(--fg);
  }
</style>
