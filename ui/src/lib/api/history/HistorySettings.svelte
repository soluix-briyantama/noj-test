<script lang="ts">
  interface Props {
    doNotStoreResponseBodies: boolean;
    onToggle: (value: boolean) => void;
    retentionSummary?: string;
  }

  let {
    doNotStoreResponseBodies,
    onToggle,
    retentionSummary = '1,000 entries / 30 days / 500 MB',
  }: Props = $props();
</script>

<section class="history-settings" aria-label="History Settings" data-testid="history-settings">
  <label class="toggle-row">
    <input
      type="checkbox"
      checked={doNotStoreResponseBodies}
      data-testid="history-no-body-toggle"
      onchange={(e) => onToggle(e.currentTarget.checked)}
    />
    <span>Do not store response bodies in history</span>
  </label>

  <div class="retention-box" data-testid="history-retention-summary">
    <span class="retention-label">Retention policy</span>
    <span class="retention-value">{retentionSummary}</span>
  </div>
</section>

<style>
  .history-settings {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    padding: var(--space-4);
    color: var(--fg);
  }

  .toggle-row {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    font-size: var(--text-sm);
    cursor: pointer;
  }

  .retention-box {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: var(--space-2);
    background: var(--bg);
    border: 1px solid var(--border-soft);
    border-radius: var(--radius-sm);
    padding: var(--space-2) var(--space-3);
    font-size: var(--text-xs);
  }

  .retention-label {
    color: var(--meta);
  }

  .retention-value {
    font-family: var(--font-mono);
    color: var(--fg-2);
  }
</style>
