import type { EditCommand } from '../ipc';

export type Entry<T = EditCommand> = { label: string; undo: T; redo: T };

// ponytail: cap 200 entries, raise if users hit it
const CAP = 200;

export class UndoStack<T = EditCommand> {
  private readonly cap: number;

  undo = $state.raw<Entry<T>[]>([]);
  redo = $state.raw<Entry<T>[]>([]);

  canUndo = $derived(this.undo.length > 0);
  canRedo = $derived(this.redo.length > 0);
  nextUndoLabel = $derived(this.undo.at(-1)?.label ?? '');
  nextRedoLabel = $derived(this.redo.at(-1)?.label ?? '');

  constructor(cap = CAP) {
    this.cap = cap;
  }

  private capped(list: Entry<T>[], e: Entry<T>): Entry<T>[] {
    return [...list, e].slice(-this.cap);
  }

  /** A new edit: clears redo. */
  push(e: Entry<T>): void {
    this.undo = this.capped(this.undo, e);
    this.redo = [];
  }
  popUndo(): Entry<T> | undefined {
    const e = this.undo.at(-1);
    if (e) this.undo = this.undo.slice(0, -1);
    return e;
  }
  popRedo(): Entry<T> | undefined {
    const e = this.redo.at(-1);
    if (e) this.redo = this.redo.slice(0, -1);
    return e;
  }
  /** After a successful redo, or to restore an entry whose undo failed. */
  pushUndoKeepRedo(e: Entry<T>): void {
    this.undo = this.capped(this.undo, e);
  }
  /** After a successful undo, or to restore an entry whose redo failed. */
  pushRedoOnly(e: Entry<T>): void {
    this.redo = this.capped(this.redo, e);
  }
  clear(): void {
    this.undo = [];
    this.redo = [];
  }
}
