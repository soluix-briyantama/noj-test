<script lang="ts">
  import type { Snippet } from 'svelte';

  export type SplitOrientation = 'horizontal' | 'vertical';

  interface Props {
    orientation?: SplitOrientation;
    ratio?: number;
    minRatio?: number;
    maxRatio?: number;
    step?: number;
    storageKey?: string;
    showOrientationToggle?: boolean;
    label?: string;
    first?: Snippet;
    second?: Snippet;
    onRatioChange?: (ratio: number) => void;
    onOrientationChange?: (orientation: SplitOrientation) => void;
  }

  let {
    orientation = $bindable<SplitOrientation>('horizontal'),
    ratio = $bindable<number>(0.5),
    minRatio = 0.15,
    maxRatio = 0.85,
    step = 0.05,
    storageKey,
    showOrientationToggle = true,
    label = 'Resize panes',
    first,
    second,
    onRatioChange,
    onOrientationChange,
  }: Props = $props();

  let containerEl = $state<HTMLDivElement | null>(null);
  let dragging = $state(false);

  function clamp(value: number): number {
    return Math.min(maxRatio, Math.max(minRatio, Math.round(value * 1000) / 1000));
  }

  function persistRatio(next: number): void {
    if (!storageKey) return;
    try {
      if (typeof localStorage !== 'undefined') {
        localStorage.setItem(storageKey, String(next));
      }
    } catch {
      // Ignore storage quota or private-mode errors.
    }
  }

  function updateRatio(next: number): void {
    const clamped = clamp(next);
    if (clamped === ratio) return;
    ratio = clamped;
    persistRatio(clamped);
    onRatioChange?.(clamped);
  }

  $effect(() => {
    if (!storageKey) return;
    try {
      if (typeof localStorage === 'undefined') return;
      const raw = localStorage.getItem(storageKey);
      if (raw !== null) {
        const parsed = Number.parseFloat(raw);
        if (Number.isFinite(parsed)) {
          ratio = clamp(parsed);
        }
      }
    } catch {
      // Ignore storage access errors.
    }
  });

  function toggleOrientation(): void {
    const next: SplitOrientation = orientation === 'horizontal' ? 'vertical' : 'horizontal';
    orientation = next;
    onOrientationChange?.(next);
  }

  function handleSeparatorKeydown(event: KeyboardEvent): void {
    const delta = event.shiftKey ? step * 2 : step;
    if (orientation === 'horizontal') {
      if (event.key === 'ArrowLeft') {
        event.preventDefault();
        updateRatio(ratio - delta);
      } else if (event.key === 'ArrowRight') {
        event.preventDefault();
        updateRatio(ratio + delta);
      }
    } else {
      if (event.key === 'ArrowUp') {
        event.preventDefault();
        updateRatio(ratio - delta);
      } else if (event.key === 'ArrowDown') {
        event.preventDefault();
        updateRatio(ratio + delta);
      }
    }

    if (event.key === 'Home') {
      event.preventDefault();
      updateRatio(minRatio);
    } else if (event.key === 'End') {
      event.preventDefault();
      updateRatio(maxRatio);
    } else if (event.key === 'Enter') {
      event.preventDefault();
      updateRatio(0.5);
    }
  }

  function startDrag(event: MouseEvent): void {
    if (event.button !== 0 || !containerEl) return;
    event.preventDefault();
    dragging = true;

    const handleMove = (moveEvent: MouseEvent): void => {
      if (!containerEl) return;
      const rect = containerEl.getBoundingClientRect();
      if (orientation === 'horizontal' && rect.width > 0) {
        updateRatio((moveEvent.clientX - rect.left) / rect.width);
      } else if (orientation === 'vertical' && rect.height > 0) {
        updateRatio((moveEvent.clientY - rect.top) / rect.height);
      }
    };

    const handleUp = (): void => {
      dragging = false;
      window.removeEventListener('mousemove', handleMove);
      window.removeEventListener('mouseup', handleUp);
    };

    window.addEventListener('mousemove', handleMove);
    window.addEventListener('mouseup', handleUp);
  }

  const pct = $derived(Math.round(ratio * 100));
  const minPct = $derived(Math.round(minRatio * 100));
  const maxPct = $derived(Math.round(maxRatio * 100));
</script>

<div class="split-root" class:vertical={orientation === 'vertical'} class:dragging>
  {#if showOrientationToggle}
    <div class="split-toolbar">
      <button
        type="button"
        class="split-toggle"
        aria-label={orientation === 'horizontal' ? 'Switch to vertical split' : 'Switch to horizontal split'}
        onclick={toggleOrientation}
      >
        {orientation === 'horizontal' ? 'Vertical split' : 'Horizontal split'}
      </button>
    </div>
  {/if}

  <div
    bind:this={containerEl}
    class="split-grid"
    data-orientation={orientation}
    style:--split-first="{pct}%"
  >
    <div class="split-pane split-first">
      {@render first?.()}
    </div>

    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <div
      class="split-separator"
      role="separator"
      tabindex="0"
      aria-label={label}
      aria-orientation={orientation === 'horizontal' ? 'vertical' : 'horizontal'}
      aria-valuenow={pct}
      aria-valuemin={minPct}
      aria-valuemax={maxPct}
      onkeydown={handleSeparatorKeydown}
      onmousedown={startDrag}
    >
      <span class="split-grip" aria-hidden="true"></span>
    </div>

    <div class="split-pane split-second">
      {@render second?.()}
    </div>
  </div>
</div>

<style>
  .split-root {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    height: 100%;
  }

  .split-toolbar {
    display: flex;
    justify-content: flex-end;
    padding: var(--space-1) var(--space-2);
    border-bottom: 1px solid var(--border);
    background: var(--panel);
  }

  .split-toggle {
    font-size: var(--text-xs);
    padding: var(--space-1) var(--space-2);
    border: 1px solid var(--btn-border);
    border-radius: var(--radius-sm);
    background: var(--btn-bg);
    color: var(--btn-fg);
    cursor: pointer;
  }

  .split-toggle:hover {
    background: var(--btn-bg-hover);
  }

  .split-grid {
    flex: 1;
    min-width: 0;
    min-height: 0;
    display: grid;
    grid-template-columns: minmax(0, var(--split-first)) 8px minmax(0, 1fr);
    grid-template-rows: minmax(0, 1fr);
  }

  .split-root.vertical .split-grid {
    grid-template-columns: minmax(0, 1fr);
    grid-template-rows: minmax(0, var(--split-first)) 8px minmax(0, 1fr);
  }

  .split-pane {
    min-width: 0;
    min-height: 0;
    overflow: auto;
  }

  .split-separator {
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--border-soft);
    cursor: col-resize;
    user-select: none;
    touch-action: none;
  }

  .split-root.vertical .split-separator {
    cursor: row-resize;
  }

  .split-separator:hover,
  .split-root.dragging .split-separator {
    background: var(--hover2);
  }

  .split-separator:focus-visible {
    outline: var(--focus-ring-width, 2px) solid var(--focus-ring-color, var(--focus));
    outline-offset: -2px;
    background: var(--sel);
  }

  .split-grip {
    width: 2px;
    height: 24px;
    border-radius: var(--radius-pill);
    background: var(--border-control);
  }

  .split-root.vertical .split-grip {
    width: 24px;
    height: 2px;
  }
</style>
