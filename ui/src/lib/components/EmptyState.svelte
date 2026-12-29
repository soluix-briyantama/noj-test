<script lang="ts">
  export type EmptyStateKind = 'workspace' | 'collections' | 'history' | 'search';

  interface Props {
    kind: EmptyStateKind;
    title: string;
    description: string;
    ctaLabel?: string;
    onCta?: () => void;
  }

  let { kind, title, description, ctaLabel, onCta }: Props = $props();

  const ICON_GLYPH: Record<EmptyStateKind, string> = {
    workspace: '◫',
    collections: '▤',
    history: '◷',
    search: '⌕',
  };
</script>

<div class="empty-state" data-testid="empty-state" data-kind={kind}>
  <div class="icon" aria-hidden="true">{ICON_GLYPH[kind]}</div>
  <h3 class="title" data-testid="empty-state-title">{title}</h3>
  <p class="description" data-testid="empty-state-description">{description}</p>
  {#if ctaLabel && onCta}
    <button type="button" class="cta-btn" data-testid="empty-state-cta" onclick={onCta}>
      {ctaLabel}
    </button>
  {/if}
</div>

<style>
  .empty-state {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    text-align: center;
    gap: var(--space-2);
    padding: var(--space-8) var(--space-6);
    border: 1px dashed var(--border);
    border-radius: var(--radius-md);
    background: var(--panel);
    color: var(--fg);
  }

  .icon {
    font-size: var(--text-xl);
    color: var(--meta);
    line-height: 1;
  }

  .title {
    margin: 0;
    font-size: var(--text-sm);
    font-weight: var(--weight-semibold);
    color: var(--fg);
  }

  .description {
    margin: 0;
    max-width: 360px;
    font-size: var(--text-xs);
    color: var(--muted);
    line-height: var(--leading-body);
  }

  .cta-btn {
    margin-top: var(--space-2);
    height: var(--control-h);
    padding: 0 var(--space-4);
    border: none;
    border-radius: var(--radius-sm);
    background: var(--btn-pri-bg);
    color: var(--btn-pri-fg);
    font-size: var(--text-xs);
    font-weight: var(--weight-medium);
    cursor: pointer;
  }

  .cta-btn:hover {
    background: var(--btn-pri-bg-hover);
  }

  .cta-btn:focus-visible {
    outline: none;
    box-shadow: var(--focus-ring);
  }
</style>
