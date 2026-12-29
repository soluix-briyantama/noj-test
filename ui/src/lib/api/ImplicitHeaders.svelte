<script lang="ts">
  import type { ImplicitHeaderMode, ImplicitHeaderRule } from './types';

  interface Props {
    headers: ImplicitHeaderRule[];
    disabled?: boolean;
  }

  let { headers = $bindable(), disabled = false }: Props = $props();

  const MODES: Array<{ value: ImplicitHeaderMode; label: string }> = [
    { value: 'default', label: 'Default' },
    { value: 'override', label: 'Override' },
    { value: 'suppress', label: 'Suppress' },
  ];

  function setMode(index: number, mode: ImplicitHeaderMode) {
    headers = headers.map((h, idx) => (idx === index ? { ...h, mode } : h));
  }

  function setOverrideValue(index: number, overrideValue: string) {
    headers = headers.map((h, idx) => (idx === index ? { ...h, overrideValue } : h));
  }
</script>

<section class="implicit-headers stack" aria-label="Implicit Engine Headers">
  <p class="meta">Engine-managed headers sent automatically unless overridden or suppressed.</p>
  <table class="implicit-table">
    <thead>
      <tr>
        <th>Header</th>
        <th>State</th>
        <th>Action</th>
        <th>Effective Value</th>
      </tr>
    </thead>
    <tbody>
      {#each headers as rule, i (rule.name)}
        <tr data-testid={`implicit-header-${rule.name.toLowerCase()}`}>
          <td class="mono">{rule.name}</td>
          <td>
            <span class="state-badge" data-mode={rule.mode}>
              {rule.mode === 'override' ? 'Overridden' : rule.mode === 'suppress' ? 'Suppressed' : 'Default'}
            </span>
          </td>
          <td>
            <div class="btn-group" role="group" aria-label={`${rule.name} mode`}>
              {#each MODES as m (m.value)}
                <button
                  type="button"
                  class="btn sm"
                  class:pri={rule.mode === m.value}
                  aria-pressed={rule.mode === m.value}
                  {disabled}
                  onclick={() => setMode(i, m.value)}
                >
                  {m.label}
                </button>
              {/each}
            </div>
          </td>
          <td>
            {#if rule.mode === 'override'}
              <input
                type="text"
                class="mono override-input"
                aria-label={`Override ${rule.name}`}
                placeholder={rule.defaultValue}
                value={rule.overrideValue}
                oninput={(e) => setOverrideValue(i, e.currentTarget.value)}
                {disabled}
              />
            {:else if rule.mode === 'suppress'}
              <span class="meta suppressed-text">Omitted from request</span>
            {:else}
              <span class="mono meta">{rule.defaultValue}</span>
            {/if}
          </td>
        </tr>
      {/each}
    </tbody>
  </table>
</section>

<style>
  .implicit-headers {
    display: grid;
    gap: var(--space-2);
  }
  .implicit-table {
    width: 100%;
    border-collapse: collapse;
    font-size: var(--text-xs);
  }
  .implicit-table th,
  .implicit-table td {
    text-align: left;
    padding: var(--space-2);
    border-bottom: 1px solid var(--border-soft);
    vertical-align: middle;
  }
  .implicit-table th {
    color: var(--meta);
    font-weight: var(--weight-medium);
  }
  .state-badge {
    display: inline-block;
    padding: 2px var(--space-2);
    border-radius: var(--radius-pill);
    font-size: var(--text-2xs);
    font-weight: var(--weight-medium);
    background: var(--surface);
    color: var(--muted);
    border: 1px solid var(--border);
  }
  .state-badge[data-mode='override'] {
    color: var(--accent-fg);
    background: var(--sel);
    border-color: var(--accent);
  }
  .state-badge[data-mode='suppress'] {
    color: var(--warn);
    background: var(--status-paused-bg);
    border-color: var(--warn);
  }
  .override-input {
    width: 100%;
    min-height: 26px;
    padding: 2px var(--space-2);
    background: var(--surface);
    color: var(--fg);
    border: 1px solid var(--border-control);
    border-radius: var(--radius-sm);
  }
  .suppressed-text {
    text-decoration: line-through;
  }
</style>
