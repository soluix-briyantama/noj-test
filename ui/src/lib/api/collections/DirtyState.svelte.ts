import { SvelteSet } from 'svelte/reactivity';
import type { DraftEntry } from './types';

export class DirtyState {
  private ids = new SvelteSet<string>();
  private draftsList = $state<DraftEntry[]>([]);

  readonly dirtyIds: ReadonlySet<string> = this.ids;
  readonly count = $derived(this.ids.size);
  readonly hasDirty = $derived(this.ids.size > 0);
  readonly drafts = $derived(this.draftsList);

  isDirty(id: string): boolean {
    return this.ids.has(id);
  }

  markDirty(id: string): void {
    this.ids.add(id);
  }

  markClean(id: string): void {
    this.ids.delete(id);
  }

  clear(): void {
    this.ids.clear();
  }

  setDrafts(entries: DraftEntry[]): void {
    this.draftsList = [...entries];
  }

  dismissDraft(requestId: string): void {
    this.draftsList = this.draftsList.filter((d) => d.requestId !== requestId);
  }
}

export function createDirtyState(initialDirtyIds: string[] = [], initialDrafts: DraftEntry[] = []): DirtyState {
  const state = new DirtyState();
  for (const id of initialDirtyIds) state.markDirty(id);
  if (initialDrafts.length > 0) state.setDrafts(initialDrafts);
  return state;
}
