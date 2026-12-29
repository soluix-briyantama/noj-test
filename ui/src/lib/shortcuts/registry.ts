export type DefaultShortcutAction =
  | 'send'
  | 'save'
  | 'newTab'
  | 'closeTab'
  | 'reopenTab'
  | 'envSwitcher'
  | 'focusUrl'
  | 'commandPalette';

export const DEFAULT_SHORTCUTS: Readonly<Record<DefaultShortcutAction, string>> = {
  send: 'Ctrl+Enter',
  save: 'Ctrl+S',
  newTab: 'Ctrl+T',
  closeTab: 'Ctrl+W',
  reopenTab: 'Ctrl+Shift+T',
  envSwitcher: 'Ctrl+E',
  focusUrl: 'Ctrl+L',
  commandPalette: 'Ctrl+K',
};

export const SHORTCUT_LABELS: Readonly<Record<DefaultShortcutAction, string>> = {
  send: 'Send request',
  save: 'Save request',
  newTab: 'New tab',
  closeTab: 'Close tab',
  reopenTab: 'Reopen closed tab',
  envSwitcher: 'Switch environment',
  focusUrl: 'Focus URL bar',
  commandPalette: 'Open command palette',
};

const MODIFIER_KEYS: Record<string, true> = {
  Control: true,
  Shift: true,
  Alt: true,
  Meta: true,
};

function normalizeKeyToken(key: string): string {
  if (key === ' ') return 'Space';
  if (key.length === 1) return key.toUpperCase();
  const lower = key.toLowerCase();
  if (lower === 'esc' || lower === 'escape') return 'Escape';
  if (lower === 'enter' || lower === 'return') return 'Enter';
  if (lower === 'tab') return 'Tab';
  if (lower === 'backspace') return 'Backspace';
  if (lower === 'delete') return 'Delete';
  return key.charAt(0).toUpperCase() + key.slice(1);
}

export function normalizeAccelerator(accelerator: string): string {
  const parts = accelerator
    .split('+')
    .map((p) => p.trim())
    .filter(Boolean);

  let ctrl = false;
  let alt = false;
  let shift = false;
  let meta = false;
  let key = '';

  for (const part of parts) {
    const lower = part.toLowerCase();
    if (lower === 'ctrl' || lower === 'control') {
      ctrl = true;
    } else if (lower === 'alt' || lower === 'option') {
      alt = true;
    } else if (lower === 'shift') {
      shift = true;
    } else if (lower === 'meta' || lower === 'cmd' || lower === 'command') {
      meta = true;
    } else {
      key = normalizeKeyToken(part);
    }
  }

  const ordered: string[] = [];
  if (ctrl) ordered.push('Ctrl');
  if (alt) ordered.push('Alt');
  if (shift) ordered.push('Shift');
  if (meta) ordered.push('Meta');
  if (key) ordered.push(key);
  return ordered.join('+');
}

export function eventToAccelerator(e: KeyboardEvent): string | null {
  if (MODIFIER_KEYS[e.key]) return null;
  const parts: string[] = [];
  if (e.ctrlKey) parts.push('Ctrl');
  if (e.altKey) parts.push('Alt');
  if (e.shiftKey) parts.push('Shift');
  if (e.metaKey) parts.push('Meta');
  parts.push(normalizeKeyToken(e.key));
  return parts.join('+');
}

export class ShortcutRegistry {
  private bindings: Record<string, string>;

  constructor(initial?: Record<string, string>) {
    this.bindings = {};
    for (const [action, accel] of Object.entries(DEFAULT_SHORTCUTS)) {
      this.bindings[action] = normalizeAccelerator(accel);
    }
    if (initial) {
      for (const [action, accel] of Object.entries(initial)) {
        this.bindings[action] = normalizeAccelerator(accel);
      }
    }
  }

  getBinding(action: string): string | undefined {
    return this.bindings[action];
  }

  getAll(): Record<string, string> {
    return { ...this.bindings };
  }

  setBinding(action: string, accelerator: string): void {
    const normalized = normalizeAccelerator(accelerator);
    if (!normalized) return;
    this.bindings[action] = normalized;
  }

  resetAll(): void {
    this.bindings = {};
    for (const [action, accel] of Object.entries(DEFAULT_SHORTCUTS)) {
      this.bindings[action] = normalizeAccelerator(accel);
    }
  }

  detectConflicts(): Record<string, string[]> {
    const byAccel = new Map<string, string[]>();
    for (const [action, accel] of Object.entries(this.bindings)) {
      const normalized = normalizeAccelerator(accel);
      const list = byAccel.get(normalized);
      if (list) {
        list.push(action);
      } else {
        byAccel.set(normalized, [action]);
      }
    }

    const conflicts: Record<string, string[]> = {};
    for (const [accel, actions] of byAccel.entries()) {
      if (actions.length > 1) {
        conflicts[accel] = actions;
      }
    }
    return conflicts;
  }

  matchEvent(e: KeyboardEvent): string | null {
    const accel = eventToAccelerator(e);
    if (!accel) return null;
    for (const [action, binding] of Object.entries(this.bindings)) {
      if (normalizeAccelerator(binding) === accel) {
        return action;
      }
    }
    return null;
  }
}
