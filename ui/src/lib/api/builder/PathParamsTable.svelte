<script lang="ts">
  import { buildPathPreviewUrl, extractPathParamNames } from './variableExtension';

  interface Props {
    url: string;
    values: Record<string, string>;
    onChange: (values: Record<string, string>) => void;
  }

  let { url, values, onChange }: Props = $props();

  const paramNames = $derived(extractPathParamNames(url));
  const resolvedUrl = $derived(buildPathPreviewUrl(url, values));

  function updateParam(name: string, nextValue: string): void {
    onChange({ ...values, [name]: nextValue });
  }
</script>

<div class="path-params" data-testid="path-params-table">
  {#if paramNames.length === 0}
    <p class="empty-hint" data-testid="path-params-empty">
      No path parameters detected. Add segments like <code>:id</code> to the URL.
    </p>
  {:else}
    <table class="params-table">
      <thead>
        <tr>
          <th>Parameter</th>
          <th>Value</th>
          <th>Encoded preview</th>
        </tr>
      </thead>
      <tbody>
        {#each paramNames as name (name)}
          {@const raw = values[name] ?? ''}
          <tr data-testid={`path-param-row-${name}`}>
            <td class="param-name">:{name}</td>
            <td>
              <input
                type="text"
                class="param-input"
                data-testid={`path-param-input-${name}`}
                aria-label={`Path parameter ${name}`}
                value={raw}
                oninput={(e) => updateParam(name, e.currentTarget.value)}
              />
            </td>
            <td class="encoded-cell" data-testid={`path-param-encoded-${name}`}>
              <code>{encodeURIComponent(raw)}</code>
            </td>
          </tr>
        {/each}
      </tbody>
    </table>

    <div class="url-preview" data-testid="path-params-preview">
      <span class="preview-label">Preview:</span>
      <code class="preview-url">{resolvedUrl}</code>
    </div>
  {/if}
</div>

<style>
  .path-params {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .empty-hint {
    margin: 0;
    color: var(--meta);
    font-size: var(--text-xs);
  }

  .params-table {
    width: 100%;
    border-collapse: collapse;
    font-size: var(--text-xs);
  }

  .params-table th,
  .params-table td {
    text-align: left;
    padding: var(--space-1) var(--space-2);
    border-bottom: 1px solid var(--border-soft);
  }

  .params-table th {
    color: var(--meta);
    font-weight: var(--weight-medium);
  }

  .param-name {
    font-family: var(--font-mono);
    color: var(--accent-fg);
    white-space: nowrap;
  }

  .param-input {
    width: 100%;
    height: var(--control-h);
    background: var(--surface);
    color: var(--fg);
    border: 1px solid var(--border-control);
    border-radius: var(--radius-sm);
    padding: 0 var(--space-2);
    font-family: var(--font-mono);
    font-size: var(--text-xs);
  }

  .encoded-cell {
    font-family: var(--font-mono);
    color: var(--fg-2);
  }

  .url-preview {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    padding: var(--space-1) var(--space-2);
    background: var(--surface);
    border-radius: var(--radius-sm);
    font-size: var(--text-xs);
  }

  .preview-label {
    color: var(--meta);
  }

  .preview-url {
    font-family: var(--font-mono);
    color: var(--fg);
    word-break: break-all;
  }
</style>
