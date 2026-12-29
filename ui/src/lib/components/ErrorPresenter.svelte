<script lang="ts" module>
  const SENSITIVE_HEADER_RE =
    /^(\s*(?:authorization|proxy-authorization|cookie|set-cookie|x-api-key|api-key|x-auth-token|x-access-token)\s*:\s*)(.+)$/gim;
  const AUTH_SCHEME_RE = /\b(Bearer|Basic)\s+[A-Za-z0-9\-._~+/=]+/gi;
  const SECRET_KV_RE =
    /((?:"?(?:password|passwd|secret|token|api_?key|access_?token|refresh_?token|private_?key)"?)\s*[:=]\s*)(?:"[^"\n]*"|[^\s,&\n}]+)/gi;

  export function redactSensitiveDetails(input: string): string {
    return input
      .replace(SENSITIVE_HEADER_RE, '$1[REDACTED]')
      .replace(AUTH_SCHEME_RE, '$1 [REDACTED]')
      .replace(SECRET_KV_RE, '$1[REDACTED]');
  }
</script>

<script lang="ts">
  interface Props {
    code: string;
    title: string;
    cause: string;
    remediation?: string[];
    details?: string | Record<string, unknown>;
    onCopy?: (redacted: string) => void;
  }

  let {
    code,
    title,
    cause,
    remediation = [],
    details,
    onCopy,
  }: Props = $props();

  let copied = $state(false);
  let copyTimer: ReturnType<typeof setTimeout> | null = null;

  function buildRedactedPayload(): string {
    const lines = [
      `Code: ${code}`,
      `Title: ${title}`,
      `Cause: ${cause}`,
    ];
    if (remediation.length > 0) {
      lines.push('Remediation:');
      for (const [idx, step] of remediation.entries()) {
        lines.push(`  ${idx + 1}. ${step}`);
      }
    }
    if (details !== undefined) {
      const raw = typeof details === 'string' ? details : JSON.stringify(details, null, 2);
      lines.push('Details:', raw);
    }
    return redactSensitiveDetails(lines.join('\n'));
  }

  async function handleCopy(): Promise<void> {
    const payload = buildRedactedPayload();
    try {
      if (typeof navigator !== 'undefined' && navigator.clipboard?.writeText) {
        await navigator.clipboard.writeText(payload);
      }
    } catch {
      // Clipboard may be unavailable in restricted contexts; still notify callback.
    }
    copied = true;
    onCopy?.(payload);
    if (copyTimer) clearTimeout(copyTimer);
    copyTimer = setTimeout(() => {
      copied = false;
    }, 2000);
  }
</script>

<section class="error-presenter" role="alert" aria-labelledby="err-title-{code}">
  <header class="err-header">
    <span class="err-code" data-testid="error-code">{code}</span>
    <h3 class="err-title" id="err-title-{code}">{title}</h3>
    <button type="button" class="err-copy" onclick={handleCopy}>
      {copied ? 'Copied' : 'Copy details'}
    </button>
  </header>

  <div class="err-section">
    <span class="err-label">Cause</span>
    <p class="err-cause">{cause}</p>
  </div>

  {#if remediation.length > 0}
    <div class="err-section">
      <span class="err-label">Remediation</span>
      <ol class="err-steps">
        {#each remediation as step, idx (idx)}
          <li>{step}</li>
        {/each}
      </ol>
    </div>
  {/if}

  <span class="sr-only" role="status" aria-live="polite">
    {copied ? 'Error details copied to clipboard' : ''}
  </span>
</section>

<style>
  .error-presenter {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    padding: var(--space-4);
    border: 1px solid var(--danger);
    border-inline-start-width: 4px;
    border-radius: var(--radius-md);
    background: color-mix(in srgb, var(--danger) 8%, var(--panel));
    color: var(--fg);
  }

  .err-header {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    flex-wrap: wrap;
  }

  .err-code {
    display: inline-flex;
    align-items: center;
    padding: 2px var(--space-2);
    border-radius: var(--radius-sm);
    background: color-mix(in srgb, var(--danger) 16%, transparent);
    border: 1px solid var(--danger);
    color: var(--danger);
    font-family: var(--font-mono);
    font-size: var(--text-xs);
    font-weight: var(--weight-semibold);
  }

  .err-title {
    margin: 0;
    flex: 1;
    min-width: 0;
    font-size: var(--text-sm);
    font-weight: var(--weight-semibold);
    color: var(--fg);
  }

  .err-copy {
    min-height: 28px;
    padding: 0 var(--space-2);
    font-size: var(--text-xs);
    border: 1px solid var(--btn-border);
    border-radius: var(--radius-sm);
    background: var(--btn-bg);
    color: var(--btn-fg);
    cursor: pointer;
  }

  .err-copy:hover {
    background: var(--btn-bg-hover);
  }

  .err-copy:focus-visible {
    outline: var(--focus-ring-width, 2px) solid var(--focus-ring-color, var(--focus));
    outline-offset: var(--focus-ring-offset, 2px);
  }

  .err-section {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }

  .err-label {
    font-size: var(--text-2xs);
    font-weight: var(--weight-semibold);
    text-transform: uppercase;
    letter-spacing: var(--tracking-label);
    color: var(--meta);
  }

  .err-cause {
    margin: 0;
    font-size: var(--text-sm);
    color: var(--fg-2);
  }

  .err-steps {
    margin: 0;
    padding-inline-start: var(--space-5);
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    font-size: var(--text-sm);
    color: var(--fg-2);
  }

  .sr-only {
    position: absolute;
    width: 1px;
    height: 1px;
    padding: 0;
    margin: -1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
    border: 0;
  }
</style>
