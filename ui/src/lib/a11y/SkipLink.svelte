<script lang="ts">
  interface Props {
    href?: string;
    label?: string;
  }

  let { href = '#main-content', label = 'Skip to main content' }: Props = $props();
</script>

<a class="skip-link" {href}>{label}</a>

<style>
  .skip-link {
    position: fixed;
    top: var(--space-2);
    left: var(--space-2);
    z-index: calc(var(--z-toast, 200) + 10);
    padding: var(--space-2) var(--space-3);
    background: var(--btn-pri-bg, var(--accent));
    color: var(--btn-pri-fg, var(--accent-on));
    border-radius: var(--radius-sm);
    font-size: var(--text-sm);
    font-weight: var(--weight-semibold);
    text-decoration: none;
    clip-path: inset(50%);
    width: 1px;
    height: 1px;
    overflow: hidden;
    white-space: nowrap;
  }

  .skip-link:focus,
  .skip-link:focus-visible {
    clip-path: none;
    width: auto;
    height: auto;
    overflow: visible;
    outline: var(--focus-ring-width, 2px) solid var(--focus-ring-color, var(--focus));
    outline-offset: var(--focus-ring-offset, 2px);
    box-shadow: var(--focus-ring);
  }
</style>
