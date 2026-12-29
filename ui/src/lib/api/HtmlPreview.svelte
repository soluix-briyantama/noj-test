<script lang="ts">
  interface Props {
    html: string;
  }

  let { html }: Props = $props();
</script>

<section class="html-preview stack" aria-label="HTML Response Preview" data-testid="html-preview">
  <div class="security-notice" role="note" data-testid="html-sandbox-notice">
    Sandboxed preview: scripts, forms, popups, storage, and navigation are disabled.
  </div>
  <iframe
    class="preview-frame"
    sandbox=""
    title="HTML Response Preview"
    srcdoc={html}
  ></iframe>
</section>

<style>
  .html-preview {
    display: grid;
    gap: var(--space-2);
  }
  .security-notice {
    padding: var(--space-2) var(--space-3);
    border-radius: var(--radius-sm);
    background: var(--surface);
    border: 1px solid var(--border-control);
    color: var(--muted);
    font-size: var(--text-xs);
  }
  .preview-frame {
    width: 100%;
    min-height: 360px;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--panel);
  }
</style>
