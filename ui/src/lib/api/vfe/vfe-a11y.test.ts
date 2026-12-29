import { flushSync, mount, tick, unmount } from 'svelte';
import { SvelteMap } from 'svelte/reactivity';
import { afterEach, beforeEach, describe, expect, test, vi, type Mock } from 'vitest';

import BodyPanel from '../builder/BodyPanel.svelte';
import { createDefaultBodyState, type BodyState } from '../builder/types';
import VerticalFieldEditor from './VerticalFieldEditor.svelte';

let mounted: Record<string, unknown> | null = null;
let fetchSpy: Mock;

function cleanup(): void {
  if (mounted) {
    unmount(mounted);
    mounted = null;
  }
  document.body.innerHTML = '';
}

function getAccessibleName(el: HTMLElement): string {
  const ariaLabel = el.getAttribute('aria-label')?.trim();
  if (ariaLabel) return ariaLabel;

  const labelledBy = el.getAttribute('aria-labelledby')?.trim();
  if (labelledBy) {
    const text = labelledBy
      .split(/\s+/)
      .map((id) => document.getElementById(id)?.textContent?.trim() ?? '')
      .join(' ')
      .trim();
    if (text) return text;
  }

  if (el.id) {
    const explicitLabel = document.querySelector(`label[for="${el.id}"]`)?.textContent?.trim();
    if (explicitLabel) return explicitLabel;
  }

  const wrappingLabel = el.closest('label')?.textContent?.trim();
  if (wrappingLabel) return wrappingLabel;

  if (el.tagName === 'BUTTON') {
    const text = el.textContent?.trim();
    if (text) return text;
  }

  const title = el.getAttribute('title')?.trim();
  if (title) return title;

  return '';
}

function assertAllControlsHaveAccessibleNames(root: ParentNode, context: string): void {
  const controls = root.querySelectorAll<HTMLElement>(
    'button, input:not([type="hidden"]), select, textarea',
  );
  expect(controls.length, `${context}: expected at least one interactive control`).toBeGreaterThan(0);
  for (const control of controls) {
    const name = getAccessibleName(control);
    expect(
      name.length,
      `${context}: control <${control.tagName.toLowerCase()} data-testid="${control.getAttribute('data-testid') ?? ''}"> lacks an accessible name`,
    ).toBeGreaterThan(0);
  }
}

function mountControlledVfe(initialValue: string, variables: string[] = []) {
  const box = new SvelteMap<string, string>([['value', initialValue]]);
  const props = {
    get value(): string {
      return box.get('value') ?? '';
    },
    onchange(next: string): void {
      box.set('value', next);
    },
    variables,
  };
  mounted = mount(VerticalFieldEditor, {
    target: document.body,
    props,
  });
  flushSync();
  return {
    getValue: () => box.get('value') ?? '',
  };
}

function mountControlledBodyPanel(initialJson: string) {
  const initialBody: BodyState = {
    ...createDefaultBodyState(),
    activeType: 'json',
    content: {
      ...createDefaultBodyState().content,
      json: initialJson,
    },
  };
  const box = new SvelteMap<string, BodyState>([['body', initialBody]]);
  const props = {
    get body(): BodyState {
      return box.get('body')!;
    },
    onChange(next: BodyState): void {
      box.set('body', next);
    },
    variables: ['req_id', 'api_token'],
  };
  mounted = mount(BodyPanel, {
    target: document.body,
    props,
  });
  flushSync();
  return {
    getBody: () => box.get('body')!,
    setJson: (nextJson: string) => {
      const cur = box.get('body')!;
      box.set('body', { ...cur, content: { ...cur.content, json: nextJson } });
      flushSync();
    },
  };
}

beforeEach(() => {
  fetchSpy = vi.fn(() => Promise.reject(new Error('Offline audit: external fetch is forbidden')));
  vi.stubGlobal('fetch', fetchSpy);
});

afterEach(() => {
  cleanup();
  expect(fetchSpy).toHaveBeenCalledTimes(0);
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe('VFE WCAG 2.2 AA & OP-22 Reference Flows', () => {
  test('Flow 1: BodyPanel Raw JSON <-> Fields switch, invalid JSON alert with Line/Column, and lenient normalization', () => {
    const lenientInput = '{\n  // trailing comment\n  "amount": 1.00,\n}';
    const { getBody, setJson } = mountControlledBodyPanel(lenientInput);

    const tablist = document.querySelector<HTMLElement>('[data-testid="body-json-mode-tabs"]');
    const rawTab = document.querySelector<HTMLButtonElement>('[data-testid="body-json-mode-raw"]');
    const fieldsTab = document.querySelector<HTMLButtonElement>(
      '[data-testid="body-json-mode-fields"]',
    );
    expect(tablist?.getAttribute('role')).toBe('tablist');
    expect(rawTab?.getAttribute('aria-selected')).toBe('true');
    expect(fieldsTab?.getAttribute('aria-selected')).toBe('false');

    // Attempt switch with comments + trailing comma: blocked with alert & lenient fix button
    fieldsTab!.click();
    flushSync();

    expect(fieldsTab?.getAttribute('aria-selected')).toBe('false');
    const alert = document.querySelector<HTMLElement>('[data-testid="body-json-parse-error"]');
    expect(alert).not.toBeNull();
    expect(alert?.getAttribute('role')).toBe('alert');
    expect(alert?.textContent).toMatch(/Line \d+, Column \d+/);

    const lenientBtn = document.querySelector<HTMLButtonElement>(
      '[data-testid="body-json-lenient-btn"]',
    );
    expect(lenientBtn).not.toBeNull();
    expect(lenientBtn?.textContent).toContain('Normalize lenient JSON');
    assertAllControlsHaveAccessibleNames(document.body, 'Flow 1 invalid lenient JSON');

    // Hard syntax error without comments/trailing commas must not offer lenient normalization
    setJson('{"broken": }');
    fieldsTab!.click();
    flushSync();
    const hardAlert = document.querySelector<HTMLElement>('[data-testid="body-json-parse-error"]');
    expect(hardAlert?.getAttribute('role')).toBe('alert');
    expect(hardAlert?.textContent).toMatch(/Line 1, Column \d+/);
    expect(document.querySelector('[data-testid="body-json-lenient-btn"]')).toBeNull();

    // Restore lenient input, open lenient dialog, apply, and switch into Fields view
    setJson(lenientInput);
    fieldsTab!.click();
    flushSync();
    document.querySelector<HTMLButtonElement>('[data-testid="body-json-lenient-btn"]')!.click();
    flushSync();

    const lenientDialog = document.querySelector<HTMLElement>('[data-testid="vfe-lenient-dialog"]');
    expect(lenientDialog?.getAttribute('role')).toBe('dialog');
    assertAllControlsHaveAccessibleNames(document.body, 'Flow 1 lenient dialog');

    document.querySelector<HTMLButtonElement>('[data-testid="vfe-lenient-apply"]')!.click();
    flushSync();

    expect(fieldsTab?.getAttribute('aria-selected')).toBe('true');
    expect(document.querySelector('[data-testid="vertical-field-editor"]')).not.toBeNull();
    expect(getBody().content.json).toContain('"amount": 1.00');
    assertAllControlsHaveAccessibleNames(document.body, 'Flow 1 fields mode');

    // Switch back to Raw JSON
    rawTab!.click();
    flushSync();
    expect(rawTab?.getAttribute('aria-selected')).toBe('true');
    expect(document.querySelector('[data-testid="body-json-input"]')).not.toBeNull();
  });

  test('Flow 2: edits string, big-int, trailing-zero decimal, and {{placeholder}} without coercion', () => {
    const initial =
      '{"title": "hello", "bigId": 9007199254740993, "price": 1.00, "token": {{api_token}}}';
    const { getValue } = mountControlledVfe(initial, ['api_token']);

    const titleInput = document.querySelector<HTMLInputElement>('[data-testid="vfe-value-o:0"]')!;
    const bigIdInput = document.querySelector<HTMLInputElement>('[data-testid="vfe-value-o:1"]')!;
    const priceInput = document.querySelector<HTMLInputElement>('[data-testid="vfe-value-o:2"]')!;
    const tokenInput = document.querySelector<HTMLInputElement>('[data-testid="vfe-value-o:3"]')!;

    expect(bigIdInput.value).toBe('9007199254740993');
    expect(priceInput.value).toBe('1.00');
    expect(tokenInput.value).toBe('{{api_token}}');

    titleInput.value = '123';
    titleInput.dispatchEvent(new Event('input', { bubbles: true }));
    flushSync();

    bigIdInput.value = '9007199254740995';
    bigIdInput.dispatchEvent(new Event('input', { bubbles: true }));
    flushSync();

    priceInput.value = '2.50';
    priceInput.dispatchEvent(new Event('input', { bubbles: true }));
    flushSync();

    tokenInput.value = '{{$nonce}}';
    tokenInput.dispatchEvent(new Event('input', { bubbles: true }));
    flushSync();

    expect(getValue()).toBe(
      '{"title": "123", "bigId": 9007199254740995, "price": 2.50, "token": {{$nonce}}}',
    );
    assertAllControlsHaveAccessibleNames(document.body, 'Flow 2 typed edits');
  });

  test('Flow 3: add sibling/child key, add array item, inline rename, delete, and non-blocking duplicate badge', () => {
    const initial = '{"obj": {"a": 1}, "arr": ["x"], "dup": 1, "dup": 2}';
    const { getValue } = mountControlledVfe(initial);

    // Duplicate warning banner & badges are visible and non-blocking
    const dupBanner = document.querySelector<HTMLElement>('[data-testid="vfe-duplicate-banner"]');
    expect(dupBanner).not.toBeNull();
    expect(dupBanner?.getAttribute('role')).toBe('status');
    expect(document.querySelector('[data-testid="vfe-dup-badge-o:2"]')).not.toBeNull();
    expect(document.querySelector('[data-testid="vfe-dup-badge-o:3"]')).not.toBeNull();

    // Add root sibling key
    document.querySelector<HTMLButtonElement>('[data-testid="vfe-add-root"]')!.click();
    flushSync();
    expect(getValue()).toContain('"field_1": ""');

    // Add child key to object
    document.querySelector<HTMLButtonElement>('[data-testid="vfe-add-child-o:0"]')!.click();
    flushSync();
    expect(getValue()).toContain('"a": 1');
    expect(getValue()).toContain('"field_1": ""');
    expect(document.querySelector('[data-testid="vfe-row-o:0/o:1"]')).not.toBeNull();

    // Add item to array
    document.querySelector<HTMLButtonElement>('[data-testid="vfe-add-child-o:1"]')!.click();
    flushSync();
    expect(document.querySelector('[data-testid="vfe-row-o:1/a:1"]')).not.toBeNull();

    // Inline rename root sibling key o:4
    const keyInput = document.querySelector<HTMLInputElement>('[data-testid="vfe-key-o:4"]')!;
    keyInput.value = 'renamedKey';
    keyInput.dispatchEvent(new Event('change', { bubbles: true }));
    flushSync();
    expect(getValue()).toContain('"renamedKey": ""');

    // Delete renamed root sibling key o:4
    document.querySelector<HTMLButtonElement>('[data-testid="vfe-delete-o:4"]')!.click();
    flushSync();
    expect(getValue()).not.toContain('"renamedKey"');

    // Duplicates remain intact and non-blocking
    expect(document.querySelector('[data-testid="vfe-duplicate-banner"]')).not.toBeNull();
    assertAllControlsHaveAccessibleNames(document.body, 'Flow 3 structural edits');
  });

  test('Flow 4: reorder rows with Alt+ArrowDown / Alt+ArrowUp and Move Up / Move Down buttons (SC 2.5.7)', () => {
    const initial = '{"first": 1, "second": 2, "third": 3}';
    const { getValue } = mountControlledVfe(initial);

    const row0 = document.querySelector<HTMLElement>('[data-tree-id="o:0"]')!;
    row0.focus();
    row0.dispatchEvent(
      new KeyboardEvent('keydown', { key: 'ArrowDown', altKey: true, bubbles: true }),
    );
    flushSync();
    expect(getValue()).toBe('{"second": 2, "first": 1, "third": 3}');

    const row1 = document.querySelector<HTMLElement>('[data-tree-id="o:1"]')!;
    row1.focus();
    row1.dispatchEvent(
      new KeyboardEvent('keydown', { key: 'ArrowUp', altKey: true, bubbles: true }),
    );
    flushSync();
    expect(getValue()).toBe('{"first": 1, "second": 2, "third": 3}');

    // Explicit Move Down / Move Up buttons
    const moveUpFirst = document.querySelector<HTMLButtonElement>('[data-testid="vfe-move-up-o:0"]')!;
    const moveDownLast = document.querySelector<HTMLButtonElement>(
      '[data-testid="vfe-move-down-o:2"]',
    )!;
    expect(moveUpFirst.disabled).toBe(true);
    expect(moveDownLast.disabled).toBe(true);

    document.querySelector<HTMLButtonElement>('[data-testid="vfe-move-down-o:0"]')!.click();
    flushSync();
    expect(getValue()).toBe('{"second": 2, "first": 1, "third": 3}');

    document.querySelector<HTMLButtonElement>('[data-testid="vfe-move-up-o:1"]')!.click();
    flushSync();
    expect(getValue()).toBe('{"first": 1, "second": 2, "third": 3}');

    assertAllControlsHaveAccessibleNames(document.body, 'Flow 4 reorder');
  });

  test('Flow 5: lossy type change opens role="dialog", traps focus, cancels on Escape, and confirms on Confirm', () => {
    const initial = '{"nested": {"k": "v"}}';
    const { getValue } = mountControlledVfe(initial);

    const typeSelect = document.querySelector<HTMLSelectElement>('[data-testid="vfe-type-o:0"]')!;
    typeSelect.value = 'string';
    typeSelect.dispatchEvent(new Event('change', { bubbles: true }));
    flushSync();

    const dialog = document.querySelector<HTMLElement>('[data-testid="vfe-lossy-dialog"]');
    expect(dialog).not.toBeNull();
    expect(dialog?.getAttribute('role')).toBe('dialog');
    expect(dialog?.getAttribute('aria-modal')).toBe('true');

    const cancelBtn = document.querySelector<HTMLButtonElement>('[data-testid="vfe-lossy-cancel"]')!;
    const confirmBtn = document.querySelector<HTMLButtonElement>(
      '[data-testid="vfe-lossy-confirm"]',
    )!;
    expect(document.activeElement).toBe(cancelBtn);

    // Focus trap: Shift+Tab from first button wraps to last button
    const shiftTab = new KeyboardEvent('keydown', {
      key: 'Tab',
      shiftKey: true,
      bubbles: true,
      cancelable: true,
    });
    cancelBtn.dispatchEvent(shiftTab);
    expect(shiftTab.defaultPrevented).toBe(true);
    expect(document.activeElement).toBe(confirmBtn);

    // Focus trap: Tab from last button wraps back to first button
    const forwardTab = new KeyboardEvent('keydown', {
      key: 'Tab',
      bubbles: true,
      cancelable: true,
    });
    confirmBtn.dispatchEvent(forwardTab);
    expect(forwardTab.defaultPrevented).toBe(true);
    expect(document.activeElement).toBe(cancelBtn);

    assertAllControlsHaveAccessibleNames(document.body, 'Flow 5 lossy confirm dialog');

    // Escape cancels cleanly without mutating JSON
    dialog!.dispatchEvent(
      new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }),
    );
    flushSync();
    expect(document.querySelector('[data-testid="vfe-lossy-dialog"]')).toBeNull();
    expect(getValue()).toBe(initial);

    // Trigger again and confirm
    const typeSelectAgain = document.querySelector<HTMLSelectElement>(
      '[data-testid="vfe-type-o:0"]',
    )!;
    typeSelectAgain.value = 'string';
    typeSelectAgain.dispatchEvent(new Event('change', { bubbles: true }));
    flushSync();

    document.querySelector<HTMLButtonElement>('[data-testid="vfe-lossy-confirm"]')!.click();
    flushSync();
    expect(document.querySelector('[data-testid="vfe-lossy-dialog"]')).toBeNull();
    expect(getValue()).toBe('{"nested": ""}');
  });

  test('Flow 6: 10,000-node virtualized tree maintains ARIA integrity across scroll positions', async () => {
    const groups: string[] = [];
    for (let g = 0; g < 100; g += 1) {
      const leaves: string[] = [];
      for (let i = 0; i < 100; i += 1) {
        leaves.push(`"leaf_${i}": ${i}`);
      }
      groups.push(`"g_${g}": {${leaves.join(', ')}}`);
    }
    const bigJson = `{${groups.join(', ')}}`;

    mountControlledVfe(bigJson);
    await tick();

    document.querySelector<HTMLButtonElement>('[data-testid="vfe-expand-all"]')!.click();
    await tick();

    const tree = document.querySelector<HTMLElement>('[role="tree"]');
    expect(tree).not.toBeNull();
    expect((tree?.getAttribute('aria-label') ?? '').trim().length).toBeGreaterThan(0);

    const offsets = [0, 50_000, 170_000, 340_000];
    for (const offset of offsets) {
      tree!.scrollTop = offset;
      tree!.dispatchEvent(new Event('scroll'));
      await tick();

      const items = [...document.querySelectorAll<HTMLElement>('[role="treeitem"]')];
      expect(items.length).toBeGreaterThan(0);
      expect(items.length).toBeLessThan(60);

      let zeroTabindexCount = 0;
      for (const item of items) {
        const level = Number(item.getAttribute('aria-level'));
        const setSize = Number(item.getAttribute('aria-setsize'));
        const posInSet = Number(item.getAttribute('aria-posinset'));

        expect(Number.isInteger(level) && level >= 1).toBe(true);
        expect(Number.isInteger(setSize) && setSize >= 1).toBe(true);
        expect(Number.isInteger(posInSet) && posInSet >= 1 && posInSet <= setSize).toBe(true);

        if (level === 1) {
          expect(item.getAttribute('aria-expanded')).toBe('true');
        } else {
          expect(item.hasAttribute('aria-expanded')).toBe(false);
        }

        const tabIndex = item.getAttribute('tabindex');
        expect(tabIndex === '0' || tabIndex === '-1').toBe(true);
        if (tabIndex === '0') zeroTabindexCount += 1;
      }

      expect(zeroTabindexCount).toBeLessThanOrEqual(1);
      assertAllControlsHaveAccessibleNames(document.body, `Flow 6 scroll offset ${offset}`);
    }
  });
});
