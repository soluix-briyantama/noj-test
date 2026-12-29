<script lang="ts">
  import type { ExtractionRule, ExtractionSource, VariableScope } from './types';

  interface Props {
    rules: ExtractionRule[];
    onChange: (rules: ExtractionRule[]) => void;
  }

  let { rules, onChange }: Props = $props();

  const SOURCES: ExtractionSource[] = ['JSONPath', 'Header', 'Regex'];
  const SCOPES: VariableScope[] = ['Local', 'Env', 'Folder', 'Collection', 'Global'];

  function addRule() {
    const next: ExtractionRule = {
      id: `ext-${Date.now()}-${rules.length}`,
      name: '',
      source: 'JSONPath',
      expression: '',
      targetScope: 'Env',
      targetVariable: '',
      enabled: true,
    };
    onChange([...rules, next]);
  }

  function updateRule(id: string, patch: Partial<ExtractionRule>) {
    onChange(rules.map((r) => (r.id === id ? { ...r, ...patch } : r)));
  }

  function removeRule(id: string) {
    onChange(rules.filter((r) => r.id !== id));
  }
</script>

<section class="extraction-editor" aria-label="Response Extraction Rules" data-testid="extraction-rules-editor">
  {#if rules.length === 0}
    <p class="empty">No extraction rules configured.</p>
  {:else}
    <table class="rules-table" data-testid="extraction-rules-table">
      <thead>
        <tr>
          <th>On</th>
          <th>Name</th>
          <th>Source</th>
          <th>Expression</th>
          <th>Target Scope</th>
          <th>Target Variable</th>
          <th></th>
        </tr>
      </thead>
      <tbody>
        {#each rules as rule (rule.id)}
          <tr data-testid={`extraction-row-${rule.id}`}>
            <td>
              <input
                type="checkbox"
                checked={rule.enabled}
                aria-label={`Enable rule ${rule.name || rule.id}`}
                data-testid={`extraction-enabled-${rule.id}`}
                onchange={(e) => updateRule(rule.id, { enabled: e.currentTarget.checked })}
              />
            </td>
            <td>
              <input
                type="text"
                class="input"
                value={rule.name}
                placeholder="Extract token"
                aria-label="Rule name"
                data-testid={`extraction-name-${rule.id}`}
                oninput={(e) => updateRule(rule.id, { name: e.currentTarget.value })}
              />
            </td>
            <td>
              <select
                class="select"
                value={rule.source}
                aria-label="Extraction source"
                data-testid={`extraction-source-${rule.id}`}
                onchange={(e) => updateRule(rule.id, { source: e.currentTarget.value as ExtractionSource })}
              >
                {#each SOURCES as src (src)}
                  <option value={src}>{src}</option>
                {/each}
              </select>
            </td>
            <td>
              <input
                type="text"
                class="input mono"
                value={rule.expression}
                placeholder="$.data.token"
                aria-label="Extraction expression"
                data-testid={`extraction-expr-${rule.id}`}
                oninput={(e) => updateRule(rule.id, { expression: e.currentTarget.value })}
              />
            </td>
            <td>
              <select
                class="select"
                value={rule.targetScope}
                aria-label="Target scope"
                data-testid={`extraction-scope-${rule.id}`}
                onchange={(e) => updateRule(rule.id, { targetScope: e.currentTarget.value as VariableScope })}
              >
                {#each SCOPES as scope (scope)}
                  <option value={scope}>{scope}</option>
                {/each}
              </select>
            </td>
            <td>
              <input
                type="text"
                class="input mono"
                value={rule.targetVariable}
                placeholder="auth_token"
                aria-label="Target variable"
                data-testid={`extraction-target-${rule.id}`}
                oninput={(e) => updateRule(rule.id, { targetVariable: e.currentTarget.value })}
              />
            </td>
            <td>
              <button
                type="button"
                class="btn-icon"
                aria-label={`Remove rule ${rule.name || rule.id}`}
                data-testid={`extraction-remove-${rule.id}`}
                onclick={() => removeRule(rule.id)}
              >
                ×
              </button>
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  {/if}

  <button type="button" class="btn" data-testid="extraction-add-btn" onclick={addRule}>
    + Add extraction rule
  </button>
</section>

<style>
  .extraction-editor {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    padding: var(--space-4);
    color: var(--fg);
  }

  .rules-table {
    width: 100%;
    border-collapse: collapse;
    font-size: var(--text-xs);
  }

  .rules-table th {
    text-align: left;
    color: var(--meta);
    font-weight: var(--weight-medium);
    padding: var(--space-1);
  }

  .rules-table td {
    padding: var(--space-1);
  }

  .input,
  .select {
    width: 100%;
    background: var(--bg);
    color: var(--fg);
    border: 1px solid var(--border-control);
    border-radius: var(--radius-sm);
    padding: var(--space-1) var(--space-2);
    font-size: var(--text-xs);
    box-sizing: border-box;
  }

  .mono {
    font-family: var(--font-mono);
  }

  .btn {
    align-self: flex-start;
    height: 28px;
    padding: 0 var(--space-2);
    border-radius: var(--radius-sm);
    border: 1px solid var(--btn-border);
    background: var(--btn-bg);
    color: var(--btn-fg);
    font-size: var(--text-xs);
    cursor: pointer;
  }

  .btn-icon {
    background: transparent;
    border: none;
    color: var(--muted);
    cursor: pointer;
    font-size: var(--text-sm);
  }

  .empty {
    margin: 0;
    font-size: var(--text-xs);
    color: var(--meta);
  }
</style>
