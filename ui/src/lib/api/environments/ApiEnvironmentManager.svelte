<script lang="ts">
  import { SECRET_MASK, type ApiEnvironment, type ApiEnvironmentVariable } from './types';

  interface Props {
    environments: ApiEnvironment[];
    activeEnvironmentId: string;
    onSelectEnvironment: (envId: string) => void;
    onChangeVariables: (envId: string, variables: ApiEnvironmentVariable[]) => void;
  }

  let {
    environments,
    activeEnvironmentId,
    onSelectEnvironment,
    onChangeVariables,
  }: Props = $props();

  let revealedIds = $state<Record<string, boolean>>({});

  let activeEnv = $derived(
    environments.find((env) => env.id === activeEnvironmentId) ?? environments[0] ?? null,
  );

  function addVariable() {
    if (!activeEnv) return;
    const next: ApiEnvironmentVariable = {
      id: `env-var-${Date.now()}-${activeEnv.variables.length}`,
      key: '',
      initialValue: '',
      currentValue: '',
      secret: false,
      enabled: true,
    };
    onChangeVariables(activeEnv.id, [...activeEnv.variables, next]);
  }

  function updateVariable(id: string, patch: Partial<ApiEnvironmentVariable>) {
    if (!activeEnv) return;
    onChangeVariables(
      activeEnv.id,
      activeEnv.variables.map((v) => (v.id === id ? { ...v, ...patch } : v)),
    );
  }

  function removeVariable(id: string) {
    if (!activeEnv) return;
    onChangeVariables(
      activeEnv.id,
      activeEnv.variables.filter((v) => v.id !== id),
    );
  }

  function toggleReveal(id: string) {
    revealedIds = { ...revealedIds, [id]: !revealedIds[id] };
  }
</script>

<section class="env-manager" aria-label="API Environments" data-testid="api-environment-manager">
  <header class="env-toolbar">
    <label class="switcher-label">
      <span>Environment</span>
      <select
        class="select"
        aria-label="Active environment"
        data-testid="env-switcher"
        value={activeEnv?.id ?? ''}
        onchange={(e) => onSelectEnvironment(e.currentTarget.value)}
      >
        {#each environments as env (env.id)}
          <option value={env.id}>
            {env.name}{env.protected ? ' (Protected)' : ''}
          </option>
        {/each}
      </select>
    </label>

    {#if activeEnv?.protected}
      <span class="protected-pill" data-testid="env-protected-pill">Protected</span>
    {/if}
  </header>

  {#if activeEnv}
    <table class="var-table" data-testid="env-variable-table">
      <thead>
        <tr>
          <th>On</th>
          <th>Variable</th>
          <th>Initial value <span class="col-hint">(YAML)</span></th>
          <th>Current value <span class="col-hint">(SQLite)</span></th>
          <th>Secret</th>
          <th></th>
        </tr>
      </thead>
      <tbody>
        {#each activeEnv.variables as variable (variable.id)}
          {@const isMasked = variable.secret && !revealedIds[variable.id]}
          <tr data-testid={`env-var-row-${variable.id}`}>
            <td>
              <input
                type="checkbox"
                checked={variable.enabled}
                aria-label={`Enable ${variable.key || 'variable'}`}
                onchange={(e) => updateVariable(variable.id, { enabled: e.currentTarget.checked })}
              />
            </td>
            <td>
              <input
                type="text"
                class="input"
                value={variable.key}
                placeholder="VARIABLE_NAME"
                aria-label="Variable name"
                oninput={(e) => updateVariable(variable.id, { key: e.currentTarget.value })}
              />
            </td>
            <td>
              <input
                type={isMasked ? 'password' : 'text'}
                class="input"
                value={isMasked ? SECRET_MASK : variable.initialValue}
                readonly={isMasked}
                placeholder="Initial (shared)"
                aria-label={`Initial value for ${variable.key || 'variable'}`}
                data-testid={`env-initial-${variable.id}`}
                oninput={(e) => updateVariable(variable.id, { initialValue: e.currentTarget.value })}
              />
            </td>
            <td>
              <input
                type={isMasked ? 'password' : 'text'}
                class="input"
                value={isMasked ? SECRET_MASK : variable.currentValue}
                readonly={isMasked}
                placeholder="Current (local)"
                aria-label={`Current value for ${variable.key || 'variable'}`}
                data-testid={`env-current-${variable.id}`}
                oninput={(e) => updateVariable(variable.id, { currentValue: e.currentTarget.value })}
              />
            </td>
            <td class="secret-cell">
              <input
                type="checkbox"
                checked={variable.secret}
                aria-label={`Secret toggle for ${variable.key || 'variable'}`}
                data-testid={`env-secret-${variable.id}`}
                onchange={(e) => updateVariable(variable.id, { secret: e.currentTarget.checked })}
              />
              {#if variable.secret}
                <button
                  type="button"
                  class="btn-sm"
                  aria-pressed={Boolean(revealedIds[variable.id])}
                  data-testid={`env-reveal-${variable.id}`}
                  onclick={() => toggleReveal(variable.id)}
                >
                  {revealedIds[variable.id] ? 'Hide' : 'Show'}
                </button>
              {/if}
            </td>
            <td>
              <button
                type="button"
                class="btn-icon"
                aria-label={`Remove ${variable.key || 'variable'}`}
                data-testid={`env-remove-${variable.id}`}
                onclick={() => removeVariable(variable.id)}
              >
                ×
              </button>
            </td>
          </tr>
        {/each}
      </tbody>
    </table>

    <button type="button" class="btn" data-testid="env-add-var" onclick={addVariable}>
      + Add variable
    </button>
  {:else}
    <p class="empty">No environments configured.</p>
  {/if}
</section>

<style>
  .env-manager {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    padding: var(--space-4);
    color: var(--fg);
  }

  .env-toolbar {
    display: flex;
    align-items: center;
    gap: var(--space-3);
  }

  .switcher-label {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    font-size: var(--text-xs);
    color: var(--muted);
  }

  .select,
  .input {
    background: var(--bg);
    color: var(--fg);
    border: 1px solid var(--border-control);
    border-radius: var(--radius-sm);
    padding: var(--space-1) var(--space-2);
    font-size: var(--text-xs);
  }

  .input {
    width: 100%;
    font-family: var(--font-mono);
    box-sizing: border-box;
  }

  .protected-pill {
    font-size: var(--text-xs);
    padding: 2px var(--space-2);
    border-radius: var(--radius-pill);
    background: var(--status-failed-bg);
    color: var(--danger);
    border: 1px solid var(--danger);
    font-weight: var(--weight-medium);
  }

  .var-table {
    width: 100%;
    border-collapse: collapse;
    font-size: var(--text-xs);
  }

  .var-table th {
    text-align: left;
    color: var(--meta);
    font-weight: var(--weight-medium);
    padding: var(--space-1);
  }

  .var-table td {
    padding: var(--space-1);
  }

  .col-hint {
    font-weight: var(--weight-regular);
    color: var(--meta);
  }

  .secret-cell {
    display: flex;
    align-items: center;
    gap: var(--space-1);
  }

  .btn,
  .btn-sm {
    border: 1px solid var(--btn-border);
    background: var(--btn-bg);
    color: var(--btn-fg);
    border-radius: var(--radius-sm);
    font-size: var(--text-xs);
    cursor: pointer;
  }

  .btn {
    align-self: flex-start;
    height: 28px;
    padding: 0 var(--space-2);
  }

  .btn-sm {
    height: 22px;
    padding: 0 6px;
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
