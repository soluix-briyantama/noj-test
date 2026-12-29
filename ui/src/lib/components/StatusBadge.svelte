<script lang="ts" module>
  export type HttpStatusClass = '1xx' | '2xx' | '3xx' | '4xx' | '5xx';
  export type SemanticState = 'success' | 'warning' | 'error' | 'info' | 'pending';
</script>

<script lang="ts">
  interface Props {
    status?: number | HttpStatusClass;
    state?: SemanticState;
    label?: string;
  }

  type Tone = 'info' | 'success' | 'redirect' | 'warning' | 'error' | 'pending';

  let { status, state, label }: Props = $props();

  interface BadgeMeta {
    tone: Tone;
    icon: 'info' | 'check' | 'redirect' | 'warn' | 'error' | 'pending';
    text: string;
  }

  function resolveHttpClass(code: number | HttpStatusClass): HttpStatusClass {
    if (typeof code === 'string') return code;
    if (code >= 100 && code < 200) return '1xx';
    if (code >= 200 && code < 300) return '2xx';
    if (code >= 300 && code < 400) return '3xx';
    if (code >= 400 && code < 500) return '4xx';
    return '5xx';
  }

  const HTTP_TEXT: Record<HttpStatusClass, string> = {
    '1xx': 'Info',
    '2xx': 'OK',
    '3xx': 'Redirect',
    '4xx': 'Client Error',
    '5xx': 'Server Error',
  };

  const STATE_META: Record<SemanticState, BadgeMeta> = {
    success: { tone: 'success', icon: 'check', text: 'Success' },
    warning: { tone: 'warning', icon: 'warn', text: 'Warning' },
    error: { tone: 'error', icon: 'error', text: 'Error' },
    info: { tone: 'info', icon: 'info', text: 'Info' },
    pending: { tone: 'pending', icon: 'pending', text: 'Pending' },
  };

  const meta = $derived.by((): BadgeMeta => {
    if (status !== undefined) {
      const cls = resolveHttpClass(status);
      const defaultText = typeof status === 'number'
        ? `${status} ${HTTP_TEXT[cls]}`
        : `${cls} ${HTTP_TEXT[cls]}`;
      const text = label ?? defaultText;
      switch (cls) {
        case '1xx':
          return { tone: 'info', icon: 'info', text };
        case '2xx':
          return { tone: 'success', icon: 'check', text };
        case '3xx':
          return { tone: 'redirect', icon: 'redirect', text };
        case '4xx':
          return { tone: 'warning', icon: 'warn', text };
        case '5xx':
          return { tone: 'error', icon: 'error', text };
      }
    }

    const base = STATE_META[state ?? 'info'];
    return { ...base, text: label ?? base.text };
  });
</script>

<span class="status-badge tone-{meta.tone}" data-tone={meta.tone}>
  <svg
    class="status-icon"
    viewBox="0 0 16 16"
    width="12"
    height="12"
    fill="none"
    stroke="currentColor"
    stroke-width="1.75"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
  >
    {#if meta.icon === 'check'}
      <circle cx="8" cy="8" r="6.5" />
      <path d="M5.2 8.2l1.9 1.9 3.8-4.1" />
    {:else if meta.icon === 'warn'}
      <path d="M8 2.2L14.2 13H1.8L8 2.2z" />
      <path d="M8 6.3v3.2" />
      <circle cx="8" cy="11.3" r="0.6" fill="currentColor" stroke="none" />
    {:else if meta.icon === 'error'}
      <circle cx="8" cy="8" r="6.5" />
      <path d="M5.5 5.5l5 5M10.5 5.5l-5 5" />
    {:else if meta.icon === 'redirect'}
      <circle cx="8" cy="8" r="6.5" />
      <path d="M5.5 8h5M8.5 5.5L11 8l-2.5 2.5" />
    {:else if meta.icon === 'pending'}
      <circle cx="8" cy="8" r="6.5" stroke-dasharray="3 2.5" />
      <path d="M8 5v3.2l2 1.2" />
    {:else}
      <circle cx="8" cy="8" r="6.5" />
      <path d="M8 7.2v3.6" />
      <circle cx="8" cy="5.1" r="0.6" fill="currentColor" stroke="none" />
    {/if}
  </svg>
  <span class="status-text">{meta.text}</span>
</span>

<style>
  .status-badge {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    padding: 2px var(--space-2);
    border-radius: var(--radius-pill);
    border: 1px solid currentColor;
    font-size: var(--text-xs);
    font-weight: var(--weight-medium);
    font-variant-numeric: tabular-nums;
    line-height: 1.3;
    white-space: nowrap;
  }

  .status-icon {
    flex-shrink: 0;
  }

  .tone-success {
    color: var(--success);
    background: color-mix(in srgb, var(--success) 12%, transparent);
  }

  .tone-warning {
    color: var(--warn);
    background: color-mix(in srgb, var(--warn) 12%, transparent);
  }

  .tone-error {
    color: var(--danger);
    background: color-mix(in srgb, var(--danger) 12%, transparent);
  }

  .tone-info,
  .tone-redirect {
    color: var(--info);
    background: color-mix(in srgb, var(--info) 12%, transparent);
  }

  .tone-pending {
    color: var(--muted);
    background: color-mix(in srgb, var(--muted) 12%, transparent);
  }
</style>
