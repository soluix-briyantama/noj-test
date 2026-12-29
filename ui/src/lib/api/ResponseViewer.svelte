<script lang="ts">
  import BinaryFallback from './BinaryFallback.svelte';
  import HeadersTable from './HeadersTable.svelte';
  import HtmlPreview from './HtmlPreview.svelte';
  import JsonTree from './JsonTree.svelte';
  import JsonView from './JsonView.svelte';
  import MediaPreview from './MediaPreview.svelte';
  import NetworkErrorView from './NetworkErrorView.svelte';
  import RawRequestPanel from './RawRequestPanel.svelte';
  import RawView from './RawView.svelte';
  import ResponseSearchBar from './ResponseSearchBar.svelte';
  import ResponseSizeBar from './ResponseSizeBar.svelte';
  import ResponseStatusBar from './ResponseStatusBar.svelte';
  import TimelinePanel from './TimelinePanel.svelte';
  import {
    evaluateJsonPath,
    evaluateXPath,
    getContentType,
    type NetworkErrorInfo,
    type RawRequestData,
    type SearchMode,
    type TimelineData,
  } from './types';

  export type ResponseTab =
    | 'pretty'
    | 'tree'
    | 'raw'
    | 'preview'
    | 'headers'
    | 'timeline'
    | 'rawRequest';

  interface Props {
    status: number | null;
    reason?: string;
    httpVersion?: string;
    elapsedMs?: number | null;
    headerWireBytes?: number | null;
    wireBodyBytes?: number | null;
    decodedBodyBytes?: number | null;
    headers: Array<[string, string]>;
    body: string;
    rawBytes?: Uint8Array | null;
    mediaUrl?: string | null;
    spooledTotalBytes?: number | null;
    sending?: boolean;
    cancelled?: boolean;
    errorMessage?: string | null;
    networkError?: NetworkErrorInfo | null;
    timeline?: TimelineData | null;
    rawRequest?: RawRequestData | null;
    initialTab?: ResponseTab;
    rawPageSize?: number;
  }

  let {
    status,
    reason = '',
    httpVersion = '',
    elapsedMs = null,
    headerWireBytes = null,
    wireBodyBytes = null,
    decodedBodyBytes = null,
    headers,
    body,
    rawBytes = null,
    mediaUrl = null,
    spooledTotalBytes = null,
    sending = false,
    cancelled = false,
    errorMessage = null,
    networkError = null,
    timeline = null,
    rawRequest = null,
    initialTab = 'pretty',
    rawPageSize = 65536,
  }: Props = $props();

  let selectedTab = $state<ResponseTab | null>(null);
  let activeTab = $derived(selectedTab ?? initialTab);
  let decompressed = $state(true);

  let searchQuery = $state('');
  let searchMode = $state<SearchMode>('text');
  let caseSensitive = $state(false);
  let activeMatchIdx = $state(0);

  const TABS: Array<{ id: ResponseTab; label: string }> = [
    { id: 'pretty', label: 'Pretty' },
    { id: 'tree', label: 'Tree' },
    { id: 'raw', label: 'Raw' },
    { id: 'preview', label: 'Preview' },
    { id: 'headers', label: 'Headers' },
    { id: 'timeline', label: 'Timeline' },
    { id: 'rawRequest', label: 'Raw Request' },
  ];

  let contentType = $derived(getContentType(headers));
  let isHtml = $derived(contentType === 'text/html' || contentType === 'application/xhtml+xml');
  let isMedia = $derived(contentType.startsWith('image/') || contentType === 'application/pdf');
  let isBinary = $derived(
    Boolean(rawBytes) ||
      (contentType !== '' &&
        !contentType.startsWith('text/') &&
        !contentType.includes('json') &&
        !contentType.includes('xml') &&
        !contentType.includes('javascript') &&
        !isMedia),
  );

  let binaryBytes = $derived.by(() => {
    if (rawBytes) return rawBytes;
    return new TextEncoder().encode(body);
  });

  let formattedLines = $derived.by(() => {
    if (!body) return [] as string[];
    try {
      return JSON.stringify(JSON.parse(body), null, 2).split('\n');
    } catch {
      return body.split(/\r?\n/);
    }
  });

  let textMatchLines = $derived.by(() => {
    if (searchMode !== 'text' || !searchQuery) return [] as number[];
    const needle = caseSensitive ? searchQuery : searchQuery.toLowerCase();
    const matches: number[] = [];
    for (let i = 0; i < formattedLines.length; i++) {
      const line = formattedLines[i] ?? '';
      const hay = caseSensitive ? line : line.toLowerCase();
      if (hay.includes(needle)) matches.push(i);
    }
    return matches;
  });

  let safeMatchIdx = $derived(
    textMatchLines.length === 0 ? 0 : activeMatchIdx % textMatchLines.length,
  );
  let activeMatchLine = $derived(
    textMatchLines.length > 0 ? (textMatchLines[safeMatchIdx] ?? null) : null,
  );

  let filterOutput = $derived.by(() => {
    const q = searchQuery.trim();
    if (!q || searchMode === 'text') return null;
    try {
      if (searchMode === 'jsonpath') {
        const parsed: unknown = JSON.parse(body);
        const matches = evaluateJsonPath(parsed, q);
        return { ok: true as const, text: JSON.stringify(matches, null, 2), count: matches.length };
      }
      const matches = evaluateXPath(body, q);
      return { ok: true as const, text: matches.join('\n'), count: matches.length };
    } catch (err) {
      return { ok: false as const, error: err instanceof Error ? err.message : String(err) };
    }
  });

  function prevMatch() {
    if (textMatchLines.length === 0) return;
    activeMatchIdx = (safeMatchIdx - 1 + textMatchLines.length) % textMatchLines.length;
  }

  function nextMatch() {
    if (textMatchLines.length === 0) return;
    activeMatchIdx = (safeMatchIdx + 1) % textMatchLines.length;
  }

  let hasResponse = $derived(
    status !== null || headers.length > 0 || body.length > 0 || Boolean(rawBytes) || Boolean(rawRequest),
  );
</script>

<section class="card stack response-viewer" aria-label="Response">
  <div class="viewer-head">
    <h2>Response</h2>
    <ResponseStatusBar {status} {reason} {httpVersion} {elapsedMs} {sending} {cancelled} />
  </div>

  <ResponseSizeBar
    {headerWireBytes}
    {wireBodyBytes}
    {decodedBodyBytes}
    bind:decompressed
  />

  {#if errorMessage}
    <NetworkErrorView message={errorMessage} error={networkError} />
  {/if}

  {#if hasResponse}
    <div class="tab-bar" role="tablist" aria-label="Response Views">
      {#each TABS as tab (tab.id)}
        <button
          type="button"
          role="tab"
          class="tab-btn"
          aria-selected={activeTab === tab.id}
          onclick={() => (selectedTab = tab.id)}
        >
          {tab.label}
          {#if tab.id === 'headers' && headers.length > 0}
            <span class="tab-count tabular">{headers.length}</span>
          {/if}
        </button>
      {/each}
    </div>

    {#if activeTab === 'pretty' || activeTab === 'raw'}
      <ResponseSearchBar
        bind:query={searchQuery}
        bind:mode={searchMode}
        bind:caseSensitive
        matchCount={textMatchLines.length}
        activeMatchIndex={safeMatchIdx}
        onPrev={prevMatch}
        onNext={nextMatch}
      />
    {/if}

    {#if filterOutput}
      <div class="filter-result" data-testid="filter-result">
        {#if filterOutput.ok}
          <span class="meta">Filter matched {filterOutput.count} result(s)</span>
          <pre class="mono">{filterOutput.text}</pre>
        {:else}
          <p class="error" role="alert">{filterOutput.error}</p>
        {/if}
      </div>
    {/if}

    <div role="tabpanel" hidden={activeTab !== 'pretty'}>
      {#if activeTab === 'pretty'}
        <JsonView
          text={body}
          searchQuery={searchMode === 'text' ? searchQuery : ''}
          {caseSensitive}
          activeLine={activeMatchLine}
        />
      {/if}
    </div>

    <div role="tabpanel" hidden={activeTab !== 'tree'}>
      {#if activeTab === 'tree'}
        <JsonTree text={body} />
      {/if}
    </div>

    <div role="tabpanel" hidden={activeTab !== 'raw'}>
      <RawView
        content={body}
        pageSize={rawPageSize}
        {spooledTotalBytes}
        {contentType}
      />
    </div>

    <div role="tabpanel" hidden={activeTab !== 'preview'}>
      {#if activeTab === 'preview'}
        {#if isHtml}
          <HtmlPreview html={body} />
        {:else if isMedia}
          <MediaPreview
            {contentType}
            srcUrl={mediaUrl}
            bytes={rawBytes}
            byteSize={decodedBodyBytes ?? wireBodyBytes}
          />
        {:else if isBinary}
          <BinaryFallback
            bytes={binaryBytes}
            {contentType}
            totalBytes={decodedBodyBytes ?? wireBodyBytes}
          />
        {:else}
          <p class="meta">No rich preview available for {contentType || 'this content type'}. Use Pretty, Tree, or Raw view.</p>
        {/if}
      {/if}
    </div>

    <div role="tabpanel" hidden={activeTab !== 'headers'}>
      <HeadersTable {headers} />
    </div>

    <div role="tabpanel" hidden={activeTab !== 'timeline'}>
      {#if activeTab === 'timeline'}
        <TimelinePanel {timeline} />
      {/if}
    </div>

    <div role="tabpanel" hidden={activeTab !== 'rawRequest'}>
      {#if activeTab === 'rawRequest'}
        <RawRequestPanel request={rawRequest} />
      {/if}
    </div>
  {:else if !sending && !errorMessage && !cancelled}
    <p class="meta">Enter a URL and click Send to inspect the response.</p>
  {/if}
</section>

<style>
  .response-viewer {
    display: grid;
    gap: var(--space-3);
  }
  .viewer-head {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    flex-wrap: wrap;
  }
  .tab-bar {
    display: flex;
    gap: var(--space-1);
    border-bottom: 1px solid var(--border);
    flex-wrap: wrap;
  }
  .tab-btn {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    padding: var(--space-2) var(--space-3);
    background: none;
    border: none;
    border-bottom: 2px solid transparent;
    color: var(--muted);
    font: inherit;
    font-size: var(--text-xs);
    font-weight: var(--weight-medium);
    cursor: pointer;
  }
  .tab-btn:hover {
    color: var(--fg);
  }
  .tab-btn[aria-selected='true'] {
    color: var(--fg);
    border-bottom-color: var(--accent);
  }
  .tab-count {
    padding: 0 5px;
    border-radius: var(--radius-pill);
    background: var(--surface);
    color: var(--meta);
    font-size: var(--text-2xs);
  }
  .filter-result {
    display: grid;
    gap: var(--space-1);
    padding: var(--space-2) var(--space-3);
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
  }
</style>
