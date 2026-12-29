import { mount, tick, unmount } from 'svelte';
import { SvelteMap } from 'svelte/reactivity';
import { afterEach, describe, expect, test } from 'vitest';

import VerticalFieldEditor from './VerticalFieldEditor.svelte';
import { applyCstPatch, parseJsonCstSpanned } from './vfeCst';

let mounted: Record<string, unknown> | null = null;

function cleanup(): void {
  if (mounted) {
    unmount(mounted);
    mounted = null;
  }
  document.body.innerHTML = '';
}

afterEach(() => {
  cleanup();
});

function percentile(values: number[], p: number): number {
  const sorted = [...values].sort((a, b) => a - b);
  const idx = Math.min(sorted.length - 1, Math.max(0, Math.ceil((sorted.length * p) / 100) - 1));
  return sorted[idx] ?? 0;
}

function buildFlatJson(fieldCount: number): string {
  const lines: string[] = ['{'];
  for (let i = 0; i < fieldCount; i += 1) {
    const comma = i < fieldCount - 1 ? ',' : '';
    const key = `field_${String(i).padStart(4, '0')}`;
    lines.push(`  "${key}": "value_${i}"${comma}`);
  }
  lines.push('}');
  return lines.join('\n');
}

function buildNestedTreeJson(groupCount: number, itemsPerGroup: number): string {
  const groups: string[] = [];
  for (let g = 0; g < groupCount; g += 1) {
    const items: string[] = [];
    for (let i = 0; i < itemsPerGroup; i += 1) {
      items.push(`"item_${String(i).padStart(2, '0')}": ${g * itemsPerGroup + i}`);
    }
    groups.push(`  "group_${String(g).padStart(2, '0')}": {${items.join(', ')}}`);
  }
  return `{\n${groups.join(',\n')}\n}`;
}

function mountControlledVfe(initialValue: string, viewportHeight = 360) {
  const box = new SvelteMap<string, string>([['value', initialValue]]);
  const props = {
    get value(): string {
      return box.get('value') ?? '';
    },
    onchange(next: string): void {
      box.set('value', next);
    },
    viewportHeight,
  };
  mounted = mount(VerticalFieldEditor, {
    target: document.body,
    props,
  });
  return {
    getValue: () => box.get('value') ?? '',
  };
}

describe('VFE Lossless Golden Parity & Performance Benchmarks (AR3.13)', () => {
  test('golden vector: preserves big-int, trailing-zero decimal, duplicate keys, placeholder, and CRLF', () => {
    const goldenInput =
      '{"id": 9007199254740993, "price": 1.00, "dup": 1, "dup": 2, "dyn": {{req_id}}, "name": "old"}\r\n';
    const expectedOutput =
      '{"id": 9007199254740993, "price": 1.00, "dup": 1, "dup": 2, "dyn": {{req_id}}, "name": "new"}\r\n';

    const parsed = parseJsonCstSpanned(goldenInput);
    expect(parsed.ok).toBe(true);
    if (!parsed.ok) return;
    expect(parsed.doc.duplicatePaths).toHaveLength(2);

    const patched = applyCstPatch(goldenInput, {
      op: 'setValue',
      path: [{ kind: 'objectEntry', index: 5, key: 'name' }],
      value: { type: 'string', decoded: 'new' },
    });

    expect(patched.ok).toBe(true);
    if (!patched.ok) return;
    expect(patched.source).toBe(expectedOutput);
    expect(patched.duplicatePaths).toHaveLength(2);
  });

  test('AR3.13a: 1,000-field flat JSON single-field edit p95 < 100 ms', async () => {
    const json = buildFlatJson(1_000);
    const { getValue } = mountControlledVfe(json);
    await tick();

    const durations: number[] = [];
    for (let i = 0; i < 20; i += 1) {
      const rowIdx = i % 5;
      const input = document.querySelector<HTMLInputElement>(
        `[data-testid="vfe-value-o:${rowIdx}"]`,
      );
      expect(input, `expected visible input for o:${rowIdx}`).not.toBeNull();

      const nextVal = `updated_${i}`;
      const start = performance.now();
      input!.value = nextVal;
      input!.dispatchEvent(new Event('input', { bubbles: true }));
      await tick();
      durations.push(performance.now() - start);
    }

    const p95 = percentile(durations, 95);

    expect(getValue()).toContain('"field_0004": "updated_19"');
    expect(p95).toBeLessThan(100);
  });

  test('AR3.13b: 10,000-node nested tree virtual scroll mounts < 60 treeitems and updates <= 33.3 ms', async () => {
    // 100 groups x 100 leaves = 10,100 tree nodes when expanded
    const json = buildNestedTreeJson(100, 100);
    mountControlledVfe(json, 360);
    await tick();

    const expandAllBtn = document.querySelector<HTMLButtonElement>('[data-testid="vfe-expand-all"]');
    expect(expandAllBtn).not.toBeNull();
    expandAllBtn!.click();
    await tick();

    const treeEl = document.querySelector<HTMLElement>('[role="tree"]');
    expect(treeEl).not.toBeNull();

    const totalNodes = 100 + 100 * 100;
    const rowHeight = 34;
    const maxScroll = Math.max(0, totalNodes * rowHeight - 360);

    // Verify virtualization window bound at far-apart jump offsets (top, mid, bottom)
    for (const jumpOffset of [0, Math.floor(maxScroll / 2), maxScroll]) {
      treeEl!.scrollTop = jumpOffset;
      treeEl!.dispatchEvent(new Event('scroll'));
      await tick();
      const jumpItems = document.querySelectorAll<HTMLElement>('[role="treeitem"]');
      expect(jumpItems.length).toBeGreaterThan(0);
      expect(jumpItems.length).toBeLessThan(60);
    }

    // Measure 15 consecutive smooth-scroll frames (2 rows / 68px per frame) from mid-tree
    const baseOffset = Math.floor(maxScroll / 2);
    treeEl!.scrollTop = baseOffset;
    treeEl!.dispatchEvent(new Event('scroll'));
    await tick();

    const steps = 15;
    const stepPx = rowHeight * 2;
    const durations: number[] = [];
    const firstIds: string[] = [];

    for (let i = 1; i <= steps; i += 1) {
      const offset = Math.min(maxScroll, baseOffset + i * stepPx);
      const start = performance.now();
      treeEl!.scrollTop = offset;
      treeEl!.dispatchEvent(new Event('scroll'));
      await tick();
      durations.push(performance.now() - start);

      const items = document.querySelectorAll<HTMLElement>('[role="treeitem"]');
      expect(items.length).toBeGreaterThan(0);
      expect(items.length).toBeLessThan(60);

      firstIds.push(items[0]?.getAttribute('data-tree-id') ?? '');
    }

    const p95 = percentile(durations, 95);
    const median = percentile(durations, 50);

    // Scrolling must actually advance the virtualized window across frames
    expect(new Set(firstIds).size).toBeGreaterThan(10);
    expect(median).toBeLessThanOrEqual(33.3);
    expect(p95).toBeLessThanOrEqual(33.3);
  });
});
