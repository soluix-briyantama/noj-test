export type Theme = 'dark' | 'light' | 'system';
export type ResolvedTheme = 'dark' | 'light';

const STORAGE_KEY = 'nodra-theme';
const MEDIA_QUERY = '(prefers-color-scheme: dark)';

let current = $state<Theme>('dark');
let resolved = $state<ResolvedTheme>('dark');
let mediaQuery: MediaQueryList | null = null;
let mediaListener: ((event: MediaQueryListEvent) => void) | null = null;

function readStored(): Theme {
  try {
    const raw = typeof localStorage !== 'undefined' ? localStorage.getItem(STORAGE_KEY) : null;
    if (raw === 'light' || raw === 'dark' || raw === 'system') return raw;
    return 'dark';
  } catch {
    return 'dark';
  }
}

function detectSystemTheme(): ResolvedTheme {
  if (typeof window !== 'undefined' && typeof window.matchMedia === 'function') {
    return window.matchMedia(MEDIA_QUERY).matches ? 'dark' : 'light';
  }
  return 'dark';
}

function applyResolved(nextResolved: ResolvedTheme): void {
  resolved = nextResolved;
  if (typeof document !== 'undefined') {
    document.documentElement.dataset.theme = nextResolved;
  }
}

function detachMediaListener(): void {
  if (mediaQuery && mediaListener) {
    mediaQuery.removeEventListener('change', mediaListener);
  }
  mediaQuery = null;
  mediaListener = null;
}

function attachMediaListener(): void {
  detachMediaListener();
  if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return;
  const mq = window.matchMedia(MEDIA_QUERY);
  const listener = (event: MediaQueryListEvent): void => {
    if (current === 'system') {
      applyResolved(event.matches ? 'dark' : 'light');
    }
  };
  mq.addEventListener('change', listener);
  mediaQuery = mq;
  mediaListener = listener;
}

function applyTheme(next: Theme): void {
  current = next;
  if (next === 'system') {
    applyResolved(detectSystemTheme());
    attachMediaListener();
  } else {
    detachMediaListener();
    applyResolved(next);
  }
}

export const theme = {
  get current(): Theme {
    return current;
  },
  get resolved(): ResolvedTheme {
    return resolved;
  },
  init(): void {
    applyTheme(readStored());
  },
  set(next: Theme): void {
    applyTheme(next);
    try {
      if (typeof localStorage !== 'undefined') localStorage.setItem(STORAGE_KEY, next);
    } catch {
      // Ignore storage quota or private-mode errors.
    }
  },
  toggle(): void {
    this.set(resolved === 'dark' ? 'light' : 'dark');
  },
  dispose(): void {
    detachMediaListener();
  },
};
