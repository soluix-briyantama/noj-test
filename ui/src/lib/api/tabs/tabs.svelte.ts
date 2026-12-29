export interface RequestTab {
  id: string;
  title: string;
  method: string;
  requestId?: string | undefined;
  preview: boolean;
  pinned: boolean;
  dirty: boolean;
}

export interface OpenTabInput {
  id: string;
  title: string;
  method?: string | undefined;
  requestId?: string | undefined;
  dirty?: boolean | undefined;
  pinned?: boolean | undefined;
}

export interface SerializedTabSession {
  tabs: RequestTab[];
  activeId: string | null;
  closedStack: RequestTab[];
}

export const MAX_CLOSED_STACK = 20;

function normalizeTab(input: OpenTabInput, preview: boolean): RequestTab {
  const pinned = input.pinned ?? false;
  const dirty = input.dirty ?? false;
  return {
    id: input.id,
    title: input.title,
    method: (input.method ?? 'GET').toUpperCase(),
    requestId: input.requestId,
    preview: pinned || dirty ? false : preview,
    pinned,
    dirty,
  };
}

function isRequestTab(value: unknown): value is RequestTab {
  if (!value || typeof value !== 'object') return false;
  const v = value as Record<string, unknown>;
  return (
    typeof v.id === 'string' &&
    typeof v.title === 'string' &&
    typeof v.method === 'string' &&
    typeof v.preview === 'boolean' &&
    typeof v.pinned === 'boolean' &&
    typeof v.dirty === 'boolean'
  );
}

export class TabStore {
  tabs = $state<RequestTab[]>([]);
  activeId = $state<string | null>(null);
  closedStack = $state<RequestTab[]>([]);

  readonly activeTab = $derived(this.tabs.find((t) => t.id === this.activeId) ?? null);
  readonly canReopen = $derived(this.closedStack.length > 0);

  constructor(initial?: Partial<SerializedTabSession>) {
    if (initial?.tabs) {
      this.tabs = initial.tabs.map((t) => ({ ...t }));
    }
    if (initial?.closedStack) {
      this.closedStack = initial.closedStack.slice(-MAX_CLOSED_STACK).map((t) => ({ ...t }));
    }
    if (initial?.activeId && this.tabs.some((t) => t.id === initial.activeId)) {
      this.activeId = initial.activeId;
    } else {
      this.activeId = this.tabs[0]?.id ?? null;
    }
  }

  private pushClosed(tab: RequestTab): void {
    const next = [...this.closedStack, { ...tab, preview: false }];
    this.closedStack = next.length > MAX_CLOSED_STACK ? next.slice(-MAX_CLOSED_STACK) : next;
  }

  openTab(input: OpenTabInput): RequestTab {
    const existingIdx = this.tabs.findIndex((t) => t.id === input.id);
    const existing = existingIdx !== -1 ? this.tabs[existingIdx] : undefined;
    if (existing) {
      const updated: RequestTab = {
        ...existing,
        title: input.title,
        method: input.method ? input.method.toUpperCase() : existing.method,
        requestId: input.requestId ?? existing.requestId,
        preview: false,
      };
      this.tabs = this.tabs.map((t, idx) => (idx === existingIdx ? updated : t));
      this.activeId = updated.id;
      return updated;
    }

    const tab = normalizeTab(input, false);
    if (tab.pinned) {
      const insertAt = this.tabs.filter((t) => t.pinned).length;
      this.tabs = [...this.tabs.slice(0, insertAt), tab, ...this.tabs.slice(insertAt)];
    } else {
      this.tabs = [...this.tabs, tab];
    }
    this.activeId = tab.id;
    return tab;
  }

  openPreviewTab(input: OpenTabInput): RequestTab {
    const existing = this.tabs.find((t) => t.id === input.id);
    if (existing) {
      this.activeId = existing.id;
      return existing;
    }

    const tab = normalizeTab(input, true);
    const previewIdx = this.tabs.findIndex((t) => t.preview && !t.pinned);
    if (previewIdx !== -1) {
      this.tabs = this.tabs.map((t, idx) => (idx === previewIdx ? tab : t));
    } else {
      this.tabs = [...this.tabs, tab];
    }
    this.activeId = tab.id;
    return tab;
  }

  promotePreview(id: string): void {
    this.tabs = this.tabs.map((t) => (t.id === id && t.preview ? { ...t, preview: false } : t));
  }

  setDirty(id: string, dirty: boolean): void {
    this.tabs = this.tabs.map((t) =>
      t.id === id ? { ...t, dirty, preview: dirty ? false : t.preview } : t,
    );
  }

  setActive(id: string): void {
    if (this.tabs.some((t) => t.id === id)) {
      this.activeId = id;
    }
  }

  closeTab(id: string): RequestTab | null {
    const idx = this.tabs.findIndex((t) => t.id === id);
    const removed = idx !== -1 ? this.tabs[idx] : undefined;
    if (!removed) return null;

    this.tabs = this.tabs.filter((_, i) => i !== idx);
    this.pushClosed(removed);

    if (this.activeId === id) {
      this.activeId = this.tabs[Math.min(idx, this.tabs.length - 1)]?.id ?? null;
    }
    return removed;
  }

  reopenLastClosed(): RequestTab | null {
    const restored = this.closedStack[this.closedStack.length - 1];
    if (!restored) return null;
    this.closedStack = this.closedStack.slice(0, -1);

    const existing = this.tabs.find((t) => t.id === restored.id);
    if (existing) {
      this.activeId = existing.id;
      return existing;
    }

    const tab: RequestTab = { ...restored, preview: false };
    if (tab.pinned) {
      const insertAt = this.tabs.filter((t) => t.pinned).length;
      this.tabs = [...this.tabs.slice(0, insertAt), tab, ...this.tabs.slice(insertAt)];
    } else {
      this.tabs = [...this.tabs, tab];
    }
    this.activeId = tab.id;
    return tab;
  }

  togglePin(id: string): void {
    const current = this.tabs.find((t) => t.id === id);
    if (!current) return;

    const toggled: RequestTab = {
      ...current,
      pinned: !current.pinned,
      preview: !current.pinned ? false : current.preview,
    };
    const without = this.tabs.filter((t) => t.id !== id);
    const pinnedTabs = without.filter((t) => t.pinned);
    const unpinnedTabs = without.filter((t) => !t.pinned);

    this.tabs = [...pinnedTabs, toggled, ...unpinnedTabs];
  }

  moveTab(fromIdx: number, toIdx: number): void {
    if (
      fromIdx === toIdx ||
      fromIdx < 0 ||
      toIdx < 0 ||
      fromIdx >= this.tabs.length ||
      toIdx >= this.tabs.length
    ) {
      return;
    }
    const next = [...this.tabs];
    const [moved] = next.splice(fromIdx, 1);
    if (!moved) return;
    next.splice(toIdx, 0, moved);
    this.tabs = next;
  }

  closeOthers(keepId: string): void {
    if (!this.tabs.some((t) => t.id === keepId)) return;
    const kept: RequestTab[] = [];
    for (const tab of this.tabs) {
      if (tab.id === keepId || tab.pinned) {
        kept.push(tab);
      } else {
        this.pushClosed(tab);
      }
    }
    this.tabs = kept;
    this.activeId = keepId;
  }

  serializeSession(): string {
    const payload: SerializedTabSession = {
      tabs: this.tabs.map((t) => ({ ...t })),
      activeId: this.activeId,
      closedStack: this.closedStack.map((t) => ({ ...t })),
    };
    return JSON.stringify(payload);
  }

  restoreSession(raw: string): boolean {
    try {
      const parsed: unknown = JSON.parse(raw);
      if (!parsed || typeof parsed !== 'object') return false;
      const data = parsed as Record<string, unknown>;
      if (!Array.isArray(data.tabs)) return false;
      const validTabs = data.tabs.filter(isRequestTab).map((t) => ({ ...t }));
      const validClosed = Array.isArray(data.closedStack)
        ? data.closedStack.filter(isRequestTab).slice(-MAX_CLOSED_STACK).map((t) => ({ ...t }))
        : [];
      const activeId =
        typeof data.activeId === 'string' && validTabs.some((t) => t.id === data.activeId)
          ? data.activeId
          : (validTabs[0]?.id ?? null);

      this.tabs = validTabs;
      this.closedStack = validClosed;
      this.activeId = activeId;
      return true;
    } catch {
      return false;
    }
  }
}

export function createTabStore(initial?: Partial<SerializedTabSession>): TabStore {
  return new TabStore(initial);
}
