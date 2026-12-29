<script lang="ts">
  import { parseMarkdown, type InlineToken } from './markdown';

  interface Props {
    content: string;
    emptyText?: string;
  }

  let { content, emptyText = 'No description.' }: Props = $props();

  let blocks = $derived(parseMarkdown(content));
</script>

{#snippet renderTokens(tokens: InlineToken[])}
  {#each tokens as token, idx (idx)}
    {#if token.type === 'strong'}
      <strong>{token.text}</strong>
    {:else if token.type === 'em'}
      <em>{token.text}</em>
    {:else if token.type === 'code'}
      <code class="md-code">{token.text}</code>
    {:else if token.type === 'link'}
      <a class="md-link" href={token.href} target="_blank" rel="noopener noreferrer">{token.text}</a>
    {:else}
      {token.text}
    {/if}
  {/each}
{/snippet}

<div class="markdown-body" data-testid="markdown-description">
  {#if blocks.length === 0}
    <p class="md-empty">{emptyText}</p>
  {:else}
    {#each blocks as block, bIdx (bIdx)}
      {#if block.type === 'heading'}
        {#if block.level === 1}
          <h1 class="md-h1">{@render renderTokens(block.tokens)}</h1>
        {:else if block.level === 2}
          <h2 class="md-h2">{@render renderTokens(block.tokens)}</h2>
        {:else if block.level === 3}
          <h3 class="md-h3">{@render renderTokens(block.tokens)}</h3>
        {:else if block.level === 4}
          <h4 class="md-h4">{@render renderTokens(block.tokens)}</h4>
        {:else if block.level === 5}
          <h5 class="md-h5">{@render renderTokens(block.tokens)}</h5>
        {:else}
          <h6 class="md-h6">{@render renderTokens(block.tokens)}</h6>
        {/if}
      {:else if block.type === 'ul'}
        <ul class="md-list">
          {#each block.items as item, iIdx (iIdx)}
            <li>{@render renderTokens(item)}</li>
          {/each}
        </ul>
      {:else if block.type === 'ol'}
        <ol class="md-list">
          {#each block.items as item, iIdx (iIdx)}
            <li>{@render renderTokens(item)}</li>
          {/each}
        </ol>
      {:else}
        <p class="md-p">{@render renderTokens(block.tokens)}</p>
      {/if}
    {/each}
  {/if}
</div>

<style>
  .markdown-body {
    color: var(--fg);
    font-family: var(--font-body);
    font-size: var(--text-sm);
    line-height: var(--leading-body);
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .md-empty {
    color: var(--meta);
    margin: 0;
    font-style: italic;
  }

  .md-h1,
  .md-h2,
  .md-h3,
  .md-h4,
  .md-h5,
  .md-h6 {
    margin: 0;
    color: var(--fg);
    font-weight: var(--weight-semibold);
  }

  .md-h1 { font-size: var(--text-lg); }
  .md-h2 { font-size: var(--text-base); }
  .md-h3, .md-h4, .md-h5, .md-h6 { font-size: var(--text-sm); }

  .md-p {
    margin: 0;
  }

  .md-list {
    margin: 0;
    padding-left: var(--space-5);
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }

  .md-code {
    font-family: var(--font-mono);
    font-size: var(--text-xs);
    background: var(--surface);
    border: 1px solid var(--border-soft);
    border-radius: var(--radius-sm);
    padding: 1px 4px;
  }

  .md-link {
    color: var(--accent-fg);
    text-decoration: underline;
  }
</style>
