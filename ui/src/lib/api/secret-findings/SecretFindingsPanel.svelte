<script lang="ts">
  export type FindingSeverity = 'high' | 'medium' | 'low';

  export interface SecretFinding {
    id: string;
    ruleId: string;
    label: string;
    severity: FindingSeverity;
    maskedPreview: string;
    suggestedName?: string;
  }

  interface Props {
    findings: SecretFinding[];
    onMarkSecret: (finding: SecretFinding, secretName: string) => void;
    onDismiss?: (findingId: string) => void;
  }

  let { findings, onMarkSecret, onDismiss }: Props = $props();

  let editedNames = $state<Record<string, string>>({});

  function defaultNameFor(finding: SecretFinding): string {
    if (finding.suggestedName) return finding.suggestedName;
    return finding.ruleId
      .toUpperCase()
      .replace(/[^A-Z0-9]+/g, '_')
      .replace(/^_|_$/g, '');
  }

  function nameFor(finding: SecretFinding): string {
    return editedNames[finding.id] ?? defaultNameFor(finding);
  }

  function handleNameInput(id: string, e: Event): void {
    editedNames = {
      ...editedNames,
      [id]: (e.currentTarget as HTMLInputElement).value,
    };
  }

  function handleMark(finding: SecretFinding): void {
    const trimmed = nameFor(finding).trim();
    if (!trimmed) return;
    onMarkSecret(finding, trimmed);
  }
</script>

<section class="findings-panel" aria-label="Secret findings" data-testid="secret-findings-panel">
  <header class="header">
    <h2 class="title">Detected Secrets</h2>
    <span class="count" data-testid="findings-count">{findings.length}</span>
  </header>

  {#if findings.length === 0}
    <p class="empty" data-testid="findings-empty">No potential secrets detected.</p>
  {:else}
    <ul class="list">
      {#each findings as finding (finding.id)}
        {@const currentName = nameFor(finding)}
        <li class="item" data-testid={`finding-row-${finding.id}`}>
          <div class="meta-row">
            <span
              class="severity"
              data-severity={finding.severity}
              data-testid={`finding-severity-${finding.id}`}
            >
              {finding.severity}
            </span>
            <strong class="label">{finding.label}</strong>
            <code class="rule-id">{finding.ruleId}</code>
          </div>

          <div class="preview-row">
            <code class="preview" data-testid={`finding-preview-${finding.id}`}>
              {finding.maskedPreview}
            </code>
          </div>

          <div class="action-row">
            <input
              type="text"
              class="name-input"
              aria-label={`Secret name for ${finding.label}`}
              value={currentName}
              oninput={(e) => handleNameInput(finding.id, e)}
              data-testid={`finding-name-${finding.id}`}
            />
            <button
              type="button"
              class="btn pri"
              disabled={!currentName.trim()}
              data-testid={`mark-secret-${finding.id}`}
              onclick={() => handleMark(finding)}
            >
              Mark as secret
            </button>
            {#if onDismiss}
              <button
                type="button"
                class="btn"
                data-testid={`dismiss-finding-${finding.id}`}
                onclick={() => onDismiss(finding.id)}
              >
                Dismiss
              </button>
            {/if}
          </div>
        </li>
      {/each}
    </ul>
  {/if}
</section>

<style>
  .findings-panel {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    padding: var(--space-4);
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    color: var(--fg);
  }

  .header {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }

  .title {
    margin: 0;
    font-size: var(--text-sm);
    font-weight: var(--weight-semibold);
  }

  .count {
    padding: 1px var(--space-2);
    border-radius: var(--radius-pill);
    background: var(--surface);
    color: var(--muted);
    font-size: var(--text-xs);
  }

  .empty {
    margin: 0;
    font-size: var(--text-xs);
    color: var(--muted);
  }

  .list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .item {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    padding: var(--space-3);
    background: var(--surface);
    border: 1px solid var(--border-soft);
    border-radius: var(--radius-sm);
  }

  .meta-row {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    flex-wrap: wrap;
  }

  .severity {
    padding: 1px var(--space-2);
    border-radius: var(--radius-pill);
    font-size: var(--text-2xs);
    font-weight: var(--weight-semibold);
    text-transform: uppercase;
  }

  .severity[data-severity='high'] {
    background: var(--status-failed-bg);
    color: var(--danger);
  }

  .severity[data-severity='medium'] {
    background: var(--status-healed-bg);
    color: var(--warn);
  }

  .severity[data-severity='low'] {
    background: var(--status-skipped-bg);
    color: var(--muted);
  }

  .label {
    font-size: var(--text-sm);
    font-weight: var(--weight-medium);
  }

  .rule-id {
    font-family: var(--font-mono);
    font-size: var(--text-xs);
    color: var(--meta);
  }

  .preview-row {
    font-family: var(--font-mono);
    font-size: var(--text-xs);
    color: var(--fg-2);
  }

  .preview {
    padding: 2px var(--space-2);
    background: var(--panel);
    border-radius: var(--radius-sm);
  }

  .action-row {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }

  .name-input {
    flex: 1;
    height: var(--control-h);
    padding: 0 var(--space-2);
    border: 1px solid var(--border-control);
    border-radius: var(--radius-sm);
    background: var(--panel);
    color: var(--fg);
    font-family: var(--font-mono);
    font-size: var(--text-xs);
  }

  .btn {
    height: var(--control-h);
    padding: 0 var(--space-3);
    border: 1px solid var(--btn-border);
    border-radius: var(--radius-sm);
    background: var(--btn-bg);
    color: var(--btn-fg);
    font-size: var(--text-xs);
    cursor: pointer;
  }

  .btn.pri {
    border-color: transparent;
    background: var(--btn-pri-bg);
    color: var(--btn-pri-fg);
  }

  .btn.pri:hover:not(:disabled) {
    background: var(--btn-pri-bg-hover);
  }

  .btn:disabled {
    opacity: 0.45;
    cursor: default;
  }
</style>
