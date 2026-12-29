<script lang="ts">
  import {
    SHORTCUT_LABELS,
    ShortcutRegistry,
    eventToAccelerator,
  } from './registry';

  interface Props {
    registry?: ShortcutRegistry;
    labels?: Record<string, string>;
    onChange?: (bindings: Record<string, string>) => void;
  }

  let {
    registry = new ShortcutRegistry(),
    labels = SHORTCUT_LABELS,
    onChange,
  }: Props = $props();

  let revision = $state(0);
  let capturingAction = $state<string | null>(null);

  let entries = $derived.by(() => {
    void revision;
    return Object.entries(registry.getAll());
  });

  let conflicts = $derived.by(() => {
    void revision;
    return registry.detectConflicts();
  });

  let conflictCount = $derived(Object.keys(conflicts).length);

  function startCapture(action: string): void {
    capturingAction = action;
  }

  function handleCaptureKeydown(e: KeyboardEvent, action: string): void {
    e.preventDefault();
    e.stopPropagation();
    if (e.key === 'Escape') {
      capturingAction = null;
      return;
    }
    const accel = eventToAccelerator(e);
    if (!accel) return;
    registry.setBinding(action, accel);
    capturingAction = null;
    revision += 1;
    onChange?.(registry.getAll());
  }

  function handleResetAll(): void {
    registry.resetAll();
    capturingAction = null;
    revision += 1;
    onChange?.(registry.getAll());
  }
</script>

<section class="shortcuts-settings" aria-label="Keyboard shortcuts" data-testid="shortcuts-settings">
  <header class="header">
    <div>
      <h2 class="title">Keyboard Shortcuts</h2>
      <p class="subtitle">Click a binding to rebind it. Press Escape to cancel.</p>
    </div>
    <button
      type="button"
      class="btn"
      data-testid="shortcuts-reset-btn"
      onclick={handleResetAll}
    >
      Reset to defaults
    </button>
  </header>

  {#if conflictCount > 0}
    <div class="conflict-banner" role="alert" data-testid="shortcuts-conflict-banner">
      {conflictCount === 1
        ? '1 shortcut conflict detected.'
        : `${conflictCount} shortcut conflicts detected.`}
    </div>
  {/if}

  <table class="shortcuts-table">
    <thead>
      <tr>
        <th scope="col">Action</th>
        <th scope="col">Binding</th>
        <th scope="col">Status</th>
      </tr>
    </thead>
    <tbody>
      {#each entries as [action, binding] (action)}
        {@const conflictingActions = conflicts[binding] ?? []}
        {@const hasConflict = conflictingActions.length > 1}
        {@const isCapturing = capturingAction === action}
        <tr data-testid={`shortcut-row-${action}`}>
          <td class="action-cell">{labels[action] ?? action}</td>
          <td class="binding-cell">
            {#if isCapturing}
              <input
                type="text"
                readonly
                value="Press keys…"
                aria-label={`Press new shortcut for ${labels[action] ?? action}`}
                class="capture-input"
                data-testid={`shortcut-capture-${action}`}
                onkeydown={(e) => handleCaptureKeydown(e, action)}
                onblur={() => {
                  capturingAction = null;
                }}
              />
            {:else}
              <button
                type="button"
                class="binding-btn"
                data-testid={`shortcut-bind-${action}`}
                onclick={() => startCapture(action)}
              >
                <kbd>{binding}</kbd>
              </button>
            {/if}
          </td>
          <td class="status-cell">
            {#if hasConflict}
              <span
                class="conflict-badge"
                role="status"
                data-testid={`shortcut-conflict-${action}`}
              >
                Conflict with {conflictingActions
                  .filter((id) => id !== action)
                  .map((id) => labels[id] ?? id)
                  .join(', ')}
              </span>
            {:else}
              <span class="ok-label">OK</span>
            {/if}
          </td>
        </tr>
      {/each}
    </tbody>
  </table>
</section>

<style>
  .shortcuts-settings {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    color: var(--fg);
  }

  .header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
  }

  .title {
    margin: 0;
    font-size: var(--text-base);
    font-weight: var(--weight-semibold);
  }

  .subtitle {
    margin: var(--space-1) 0 0;
    font-size: var(--text-xs);
    color: var(--muted);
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

  .btn:hover {
    background: var(--btn-bg-hover);
  }

  .conflict-banner {
    padding: var(--space-2) var(--space-3);
    border-radius: var(--radius-sm);
    border: 1px solid var(--warn);
    background: var(--status-healed-bg);
    color: var(--warn);
    font-size: var(--text-xs);
  }

  .shortcuts-table {
    width: 100%;
    border-collapse: collapse;
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    font-size: var(--text-sm);
  }

  .shortcuts-table th,
  .shortcuts-table td {
    padding: var(--space-2) var(--space-3);
    border-bottom: 1px solid var(--border-soft);
    text-align: left;
  }

  .shortcuts-table th {
    font-size: var(--text-xs);
    color: var(--meta);
    font-weight: var(--weight-medium);
  }

  .binding-btn {
    padding: var(--space-1) var(--space-2);
    border: 1px solid var(--border-control);
    border-radius: var(--radius-sm);
    background: var(--surface);
    color: var(--fg);
    cursor: pointer;
    font-family: var(--font-mono);
    font-size: var(--text-xs);
  }

  .binding-btn:hover {
    background: var(--hover2);
  }

  .capture-input {
    height: 28px;
    padding: 0 var(--space-2);
    border: 1px solid var(--focus);
    border-radius: var(--radius-sm);
    background: var(--surface);
    color: var(--accent-fg);
    font-family: var(--font-mono);
    font-size: var(--text-xs);
  }

  .conflict-badge {
    display: inline-block;
    padding: 2px var(--space-2);
    border-radius: var(--radius-pill);
    background: var(--status-healed-bg);
    color: var(--warn);
    font-size: var(--text-xs);
    font-weight: var(--weight-medium);
  }

  .ok-label {
    font-size: var(--text-xs);
    color: var(--meta);
  }
</style>
