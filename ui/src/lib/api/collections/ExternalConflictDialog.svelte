<script lang="ts">
  interface Props {
    open: boolean;
    filePath: string;
    localContent: string;
    diskContent: string;
    onKeepMine: () => void;
    onTakeFromDisk: () => void;
    onCancel?: () => void;
  }

  let {
    open,
    filePath,
    localContent,
    diskContent,
    onKeepMine,
    onTakeFromDisk,
    onCancel,
  }: Props = $props();

  let showCompare = $state(false);

  let diffRows = $derived.by(() => {
    const localLines = localContent.split(/\r?\n/);
    const diskLines = diskContent.split(/\r?\n/);
    const count = Math.max(localLines.length, diskLines.length);
    return Array.from({ length: count }, (_, i) => {
      const local = localLines[i] ?? '';
      const disk = diskLines[i] ?? '';
      return { line: i + 1, local, disk, changed: local !== disk };
    });
  });

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.preventDefault();
      onCancel?.();
    }
  }
</script>

{#if open}
  <div
    class="scrim"
    role="dialog"
    aria-modal="true"
    aria-labelledby="external-conflict-title"
    data-testid="external-conflict-dialog"
    tabindex="-1"
    onkeydown={handleKeydown}
  >
    <div class="dialog" class:wide={showCompare}>
      <h2 id="external-conflict-title" class="title">External file change detected</h2>
      <p class="body">
        <code class="path" data-testid="external-conflict-path">{filePath}</code> changed on disk
        while you have unsaved edits. Choose which version to keep.
      </p>

      {#if showCompare}
        <div class="compare-grid" data-testid="external-conflict-compare">
          <section
            class="compare-col"
            aria-label="Local unsaved content"
            data-testid="external-conflict-local"
          >
            <h3 class="col-heading">Local (unsaved)</h3>
            <div class="code-box">
              {#each diffRows as row (row.line)}
                <div class="code-line" class:changed={row.changed}>
                  <span class="ln">{row.line}</span>
                  <span class="txt">{row.local}</span>
                </div>
              {/each}
            </div>
          </section>
          <section
            class="compare-col"
            aria-label="On disk content"
            data-testid="external-conflict-disk"
          >
            <h3 class="col-heading">On disk</h3>
            <div class="code-box">
              {#each diffRows as row (row.line)}
                <div class="code-line" class:changed={row.changed}>
                  <span class="ln">{row.line}</span>
                  <span class="txt">{row.disk}</span>
                </div>
              {/each}
            </div>
          </section>
        </div>
      {/if}

      <div class="actions">
        <button
          type="button"
          class="btn"
          aria-pressed={showCompare}
          data-testid="external-conflict-compare-btn"
          onclick={() => (showCompare = !showCompare)}
        >
          Compare
        </button>
        <div class="spacer"></div>
        <button
          type="button"
          class="btn danger"
          data-testid="external-conflict-disk-btn"
          onclick={onTakeFromDisk}
        >
          Take from disk
        </button>
        <button
          type="button"
          class="btn primary"
          data-testid="external-conflict-keep-btn"
          onclick={onKeepMine}
        >
          Keep mine
        </button>
      </div>
    </div>
  </div>
{/if}

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: var(--z-overlay);
    background: var(--scrim);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: var(--space-4);
  }

  .dialog {
    width: min(var(--dialog-w), 100%);
    background: var(--panel);
    color: var(--fg);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    box-shadow: var(--elev-overlay);
    padding: var(--space-5);
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  .dialog.wide {
    width: min(840px, 100%);
  }

  .title {
    margin: 0;
    font-size: var(--text-base);
    font-weight: var(--weight-semibold);
  }

  .body {
    margin: 0;
    font-size: var(--text-sm);
    color: var(--fg-2);
  }

  .path {
    font-family: var(--font-mono);
    font-size: var(--text-xs);
    color: var(--fg);
  }

  .compare-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: var(--space-3);
  }

  .compare-col {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    min-width: 0;
  }

  .col-heading {
    margin: 0;
    font-size: var(--text-xs);
    font-weight: var(--weight-semibold);
    color: var(--fg-2);
  }

  .code-box {
    max-height: 240px;
    overflow: auto;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--bg);
    font-family: var(--font-mono);
    font-size: var(--text-xs);
  }

  .code-line {
    display: grid;
    grid-template-columns: 2.5rem 1fr;
    gap: var(--space-2);
    padding: 1px var(--space-2);
    white-space: pre-wrap;
    word-break: break-all;
  }

  .code-line.changed {
    background: var(--warn-bg, rgba(217, 119, 6, 0.14));
  }

  .ln {
    color: var(--fg-3, var(--fg-2));
    text-align: right;
    user-select: none;
  }

  .actions {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }

  .spacer {
    flex: 1;
  }

  .btn {
    height: var(--control-h);
    padding: 0 var(--space-3);
    border-radius: var(--radius-sm);
    border: 1px solid var(--btn-border);
    background: var(--btn-bg);
    color: var(--btn-fg);
    font-size: var(--text-sm);
    cursor: pointer;
  }

  .btn.primary {
    background: var(--btn-pri-bg);
    border-color: var(--btn-pri-bg);
    color: var(--btn-pri-fg);
  }

  .btn.danger {
    color: var(--danger);
    border-color: var(--danger);
  }
</style>
