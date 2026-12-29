# API Workbench & Vertical Field Editor (VFE) Accessibility Checklist (OP-22)

**Standard:** WCAG 2.2 Level AA  
**Scope:** Vertical Field Editor (`E28`), Signature Workbench (`E29`), Signature Verification & History (`E30`).

## 1. Automated CI Gate (Vitest)

Executed on every PR via `npm --prefix ui run test -- vfe-a11y`:

1. **Virtualized ARIA Tree Integrity (10,000-node payload):**
   - Container exposes `role="tree"` with an accessible `aria-label`.
   - Every mounted `role="treeitem"` exposes data-driven `aria-level`, `aria-setsize`, `aria-posinset`, and (for containers) `aria-expanded`.
   - Windowing keeps mounted `role="treeitem"` count `< 60` at any scroll offset while preserving accurate `aria-posinset` / `aria-setsize` across scroll jumps.
   - Exactly one visible row holds `tabindex="0"` (roving tabindex); all others hold `tabindex="-1"`.
2. **Accessible Control Names:**
   - Every interactive control (`button`, `input`, `select`, `textarea`, `[role="tab"]`, `[role="switch"]`) has a non-empty accessible name (`aria-label`, `<label>`, or visible text).
3. **Keyboard-Only 6-Flow Coverage:**
   - Flow 1: Switch `Raw JSON` ↔ `Fields` via tablist keyboard navigation; invalid JSON triggers `role="alert"` naming `Line X, Column Y`.
   - Flow 2: Edit string, raw big-integer / decimal (`9007199254740993`, `1.00`), and `{{placeholder}}` fields via `Enter` / `Escape`.
   - Flow 3: Add sibling/child key, add array item, rename key inline, and delete row via keyboard controls.
   - Flow 4: Reorder rows with `Alt+ArrowUp` / `Alt+ArrowDown` and explicit Move Up / Move Down buttons (WCAG 2.2 SC 2.5.7 — Dragging Movements).
   - Flow 5: Trigger lossy type change (e.g. non-empty Object → String); verify modal dialog traps `Tab`/`Shift+Tab`, closes on `Escape`, and restores focus to the triggering control.
   - Flow 6: Traverse 10,000-node virtualized tree using `ArrowDown`, `ArrowUp`, `ArrowRight`, `ArrowLeft`, `Home`, and `End` with focus restored by `data-tree-id`.

## 2. Manual Screen-Reader Sign-Off (NVDA + Windows Narrator)

Run before release candidates on Windows 11 with NVDA (latest) and Windows Narrator:

| # | Flow | Expected Announcement / Behavior |
|---|------|----------------------------------|
| 1 | Switch `Raw JSON` → `Fields` on invalid JSON | Alert announced immediately with exact `Line X, Column Y`; focus stays usable and `Normalize lenient JSON...` action is reachable by `Tab`. |
| 2 | Navigate nested VFE tree | Reader announces `<key>, <type>, <value>, level N, X of Y, collapsed/expanded`. |
| 3 | Edit raw numeric / placeholder value | Field announces its key label and value type; editing does not jump focus or announce spurious re-renders. |
| 4 | Reorder field with `Alt+ArrowUp` / `Alt+ArrowDown` | Row moves without pointer dragging; focus remains on the moved item with updated `aria-posinset`. |
| 5 | Lossy type change confirmation dialog | Dialog role and warning message announced; `Tab` stays inside dialog; `Escape` cancels and returns focus to the type selector. |
| 6 | Duplicate key warning & depth > 100 fallback | Duplicate-key warning badge is announced without blocking edits; depth > 100 `RawFallback` textarea announces its label and depth notice. |
