import type { Action } from 'svelte/action';

export interface RovingFocusOptions {
  selector?: string;
  orientation?: 'vertical' | 'horizontal' | 'both';
  loop?: boolean;
}

const DEFAULT_SELECTOR =
  '[data-roving-item], [role="menuitem"], [role="option"], [role="tab"], [role="treeitem"], button:not(:disabled)';

export const rovingFocus: Action<HTMLElement, RovingFocusOptions | undefined> = (
  node,
  initialOptions,
) => {
  let options: Required<RovingFocusOptions> = {
    selector: initialOptions?.selector ?? DEFAULT_SELECTOR,
    orientation: initialOptions?.orientation ?? 'vertical',
    loop: initialOptions?.loop ?? true,
  };

  function getItems(): HTMLElement[] {
    return Array.from(node.querySelectorAll<HTMLElement>(options.selector)).filter(
      (el) => !el.hasAttribute('disabled') && el.getAttribute('aria-disabled') !== 'true',
    );
  }

  function syncTabIndices(active?: HTMLElement): void {
    const items = getItems();
    if (items.length === 0) return;
    const target = active && items.includes(active)
      ? active
      : items.find((el) => el.tabIndex === 0) ?? items[0];
    for (const item of items) {
      item.tabIndex = item === target ? 0 : -1;
    }
  }

  function moveFocus(nextIndex: number, items: HTMLElement[]): void {
    const target = items[nextIndex];
    if (!target) return;
    syncTabIndices(target);
    target.focus();
  }

  function handleKeydown(event: KeyboardEvent): void {
    const items = getItems();
    if (items.length === 0) return;

    const current = items.findIndex(
      (el) => el === document.activeElement || el.contains(document.activeElement),
    );
    const activeIndex = current >= 0 ? current : 0;

    const allowVertical = options.orientation === 'vertical' || options.orientation === 'both';
    const allowHorizontal = options.orientation === 'horizontal' || options.orientation === 'both';

    let nextIndex: number | null = null;

    if ((allowVertical && event.key === 'ArrowDown') || (allowHorizontal && event.key === 'ArrowRight')) {
      nextIndex = activeIndex + 1;
      if (nextIndex >= items.length) {
        nextIndex = options.loop ? 0 : items.length - 1;
      }
    } else if ((allowVertical && event.key === 'ArrowUp') || (allowHorizontal && event.key === 'ArrowLeft')) {
      nextIndex = activeIndex - 1;
      if (nextIndex < 0) {
        nextIndex = options.loop ? items.length - 1 : 0;
      }
    } else if (event.key === 'Home') {
      nextIndex = 0;
    } else if (event.key === 'End') {
      nextIndex = items.length - 1;
    }

    if (nextIndex !== null) {
      event.preventDefault();
      moveFocus(nextIndex, items);
    }
  }

  function handleFocusIn(event: FocusEvent): void {
    const target = event.target;
    if (!(target instanceof HTMLElement)) return;
    const items = getItems();
    const matched = items.find((el) => el === target || el.contains(target));
    if (matched) syncTabIndices(matched);
  }

  syncTabIndices();
  node.addEventListener('keydown', handleKeydown);
  node.addEventListener('focusin', handleFocusIn);

  return {
    update(nextOptions) {
      options = {
        selector: nextOptions?.selector ?? DEFAULT_SELECTOR,
        orientation: nextOptions?.orientation ?? 'vertical',
        loop: nextOptions?.loop ?? true,
      };
      syncTabIndices();
    },
    destroy() {
      node.removeEventListener('keydown', handleKeydown);
      node.removeEventListener('focusin', handleFocusIn);
    },
  };
};
