<script lang="ts">
  interface Props {
    text: string;
    searchQuery?: string;
    caseSensitive?: boolean;
    activeLine?: number | null;
    viewportHeight?: number;
  }

  let {
    text,
    searchQuery = '',
    caseSensitive = false,
    activeLine = null,
    viewportHeight = 420,
  }: Props = $props();

  const ROW_HEIGHT = 20;
  const OVERSCAN = 10;

  let scrollTop = $state(0);
  let containerEl = $state<HTMLDivElement | null>(null);

  let lines = $derived.by(() => {
    if (!text) return [] as string[];
    try {
      const parsed: unknown = JSON.parse(text);
      return JSON.stringify(parsed, null, 2).split('\n');
    } catch {
      return text.split(/\r?\n/);
    }
  });

  let totalHeight = $derived(lines.length * ROW_HEIGHT);
  let startIndex = $derived(Math.max(0, Math.floor(scrollTop / ROW_HEIGHT) - OVERSCAN));
  let endIndex = $derived(
    Math.min(lines.length, Math.ceil((scrollTop + viewportHeight) / ROW_HEIGHT) + OVERSCAN),
  );
  let visibleRows = $derived.by(() => {
    const out: Array<{ index: number; content: string }> = [];
    for (let i = startIndex; i < endIndex; i++) {
      out.push({ index: i, content: lines[i] ?? '' });
    }
    return out;
  });

  $effect(() => {
    if (activeLine !== null && containerEl) {
      const targetTop = Math.max(0, activeLine * ROW_HEIGHT - Math.floor(viewportHeight / 2));
      containerEl.scrollTop = targetTop;
      scrollTop = targetTop;
    }
  });

  function onScroll(e: Event) {
    scrollTop = (e.currentTarget as HTMLDivElement).scrollTop;
  }

  interface Segment {
    text: string;
    match: boolean;
  }

  function splitSegments(line: string, query: string, matchCase: boolean): Segment[] {
    if (!query) return [{ text: line, match: false }];
    const haystack = matchCase ? line : line.toLowerCase();
    const needle = matchCase ? query : query.toLowerCase();
    if (!needle) return [{ text: line, match: false }];
    const segments: Segment[] = [];
    let pos = 0;
    let idx = haystack.indexOf(needle, pos);
    while (idx !== -1) {
      if (idx > pos) segments.push({ text: line.slice(pos, idx), match: false });
      segments.push({ text: line.slice(idx, idx + needle.length), match: true });
      pos = idx + needle.length;
      idx = haystack.indexOf(needle, pos);
    }
    if (pos < line.length) segments.push({ text: line.slice(pos), match: false });
    return segments.length ? segments : [{ text: line, match: false }];
  }
</script>

<div
  class="json-viewport mono"
  style={`height: ${viewportHeight}px;`}
  bind:this={containerEl}
  onscroll={onScroll}
  data-testid="json-view"
  aria-label="Pretty JSON Response"
>
  {#if lines.length === 0}
    <p class="meta empty-msg">Empty response body.</p>
  {:else}
    <div class="json-spacer" style={`height: ${totalHeight}px;`}>
      <div
        class="json-window"
        style={`transform: translateY(${startIndex * ROW_HEIGHT}px);`}
      >
        {#each visibleRows as row (row.index)}
          <div
            class="json-row"
            class:active-line={activeLine === row.index}
            style={`height: ${ROW_HEIGHT}px;`}
            data-testid="json-row"
          >
            <span class="line-no tabular">{row.index + 1}</span>
            <span class="line-code">
              {#each splitSegments(row.content, searchQuery, caseSensitive) as seg, sIdx (`${row.index}-${sIdx}`)}
                {#if seg.match}<mark>{seg.text}</mark>{:else}{seg.text}{/if}
              {/each}
            </span>
          </div>
        {/each}
      </div>
    </div>
  {/if}
</div>

<style>
  .json-viewport {
    position: relative;
    overflow: auto;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
  }
  .empty-msg {
    padding: var(--space-3);
  }
  .json-spacer {
    position: relative;
    width: 100%;
  }
  .json-window {
    position: absolute;
    top: 0;
    left: 0;
    right: 0;
  }
  .json-row {
    display: flex;
    align-items: center;
    white-space: pre;
    padding: 0 var(--space-2);
    line-height: 20px;
  }
  .json-row.active-line {
    background: var(--sel);
  }
  .line-no {
    min-width: 48px;
    padding-right: var(--space-3);
    text-align: right;
    color: var(--meta);
    user-select: none;
    flex-shrink: 0;
  }
  .line-code {
    color: var(--fg-2);
  }
  mark {
    background: var(--warn);
    color: var(--bg);
    border-radius: 2px;
    padding: 0 1px;
  }
</style>
