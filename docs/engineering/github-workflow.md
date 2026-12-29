# GitHub Workflow

GitHub Issues, Milestones, and **GitHub Project #3** (`nodra-webtest`, ID `PVT_kwHODcSRws4Bv-F5`) in `soluix-briyantama/noj-test` are the work tracker. Planning docs define hierarchy, ownership, and phase gates; they never carry live issue status. See [epic-breakdown.md](../planning/epic-breakdown.md) for the epic map and requirement ownership, and [implementation-roadmap.md](../planning/implementation-roadmap.md) for release phases.

## 1. Hierarchy and IDs

```mermaid
flowchart TD
  E["Epic  E18"] --> S["Story  E18-S01"] --> T["Task  E18-S01-T01"]
```

| Level | ID | Meaning | Size |
| --- | --- | --- | --- |
| Epic | `E##` (`E00`–`E41`) | Major capability or architectural area | 2–10 stories |
| Story | `E##-S##` | Coherent group of ~3–8 requirement criteria; never mixes Fase | 2–5 tasks |
| Task | `E##-S##-T##` | One PR-sized unit, ≤ 3 dev-days, names its target crate or `ui/` path | one PR |

- Two-digit, sequential from `01`; the prefix matches the parent. IDs are never reused or renumbered.
- Stories are native GitHub sub-issues of their epic; tasks are sub-issues of their story.
- Dependencies use GitHub `blocked by` links (echoed under `## Dependencies` in the issue body). Cross-epic dependencies sit at epic level; story/task dependencies may cross epics where a story needs a specific deliverable, preserving `dependency.fase <= dependent.fase`.

## 2. Titles

`[ID] Title`, e.g. `[E19-S01-T02] Implement raw HTTP/1.1 wire capture in crates/noj-http`.

- Title text has no duplicate ID prefix, is ≤ 80 characters after `[ID] `, and is unique (case-insensitive).
- Tasks are verb-first and name the target crate or directory (`crates/noj-core`, `crates/noj-http`, `crates/noj-engine`, `crates/noj-store`, `crates/noj-driver`, `crates/noj-cli`, `src-tauri/`, `ui/`, `skills/noj-test`, `scripts/`, `docs/`).

## 3. Issue types, labels, and milestones

Repository GraphQL issue types available on `soluix-briyantama/noj-test`: `Feature`, `Task`, `Bug`.

| Level | Issue type | Required labels |
| --- | --- | --- |
| Epic | `Feature` (fallback for Epic) | `epic`, `fase:*`, `module:*`, `priority:P*` |
| Story | `Feature` (fallback for Story) | `story`, `fase:*`, `module:*`, `priority:P*` |
| Task | `Task` | `task`, `fase:*`, `module:*`, `priority:P*`, optional `spike` / `decision` |

Bugs found after work is merged use issue type `Bug`, label `bug`, the relevant `module:*` label, and a link to the affected story.

| Label group | Values | Meaning |
| --- | --- | --- |
| Level | `epic`, `story`, `task` | Distinguishes Epic and Story when `Feature` is the fallback issue type |
| Phase | `fase:0`, `fase:1a`, `fase:1b`, `fase:2`, `fase:3`, `fase:4`, `fase:5a`, `fase:5b`, `fase:6a`, `fase:6b`, `fase:7`, `fase:8`, `fase:9` | Release phase in which the item ships (matches Milestone and Project #3 `Fase`) |
| Module | `module:api`, `module:web`, `module:mobile`, `module:shared` | Product module affected by the item (see [ADR-0018](../architecture/adr/0018-api-module-and-modular-installer.md)) |
| Priority | `priority:P0`, `priority:P1`, `priority:P2`, `priority:P3` | See §5 |
| Gate | `spike`, `decision` | `spike`: time-boxed investigation producing a recorded finding; `decision`: resolves an open question via an ADR or doc update |

**Milestones (active unified roadmap):** `Fase 5A`, `Fase 5B`, `Fase 6A`, `Fase 6B`, `Fase 7`, `Fase 8`, `Fase 9` (continuing completed Web `Fase 0`–`4`). Every open issue belongs to exactly one milestone matching its `fase:*` label.

## 4. GitHub Project #3 (`nodra-webtest`)

Board ID: `PVT_kwHODcSRws4Bv-F5`. Every epic, story, task, and standalone tracked enhancement (`#457`–`#462`) is enrolled in Project #3.

| Field | Values | Meaning |
| --- | --- | --- |
| `Status` | `Todo` → `In Progress` → `Done` | Current execution state |
| `Fase` | `0`, `1A`, `1B`, `2`, `3`, `4`, `5A`, `5B`, `6A`, `6B`, `7`, `8`, `9` | Product release phase in which the item **ships** (not a sprint or date). Task `Fase` equals its story's; an epic's `Fase` is its earliest story's |

**Status flow**

- `Todo`: not started (initial state for all new items).
- `In Progress`: actively being worked; the task has a branch or draft PR.
- `Done`: **only** when the Definition of Done below is met and the PR is merged. A story is Done when all its tasks are Done and its own DoD holds; an epic likewise.
- Closing a task happens through its PR (`Closes #N`); stories and epics close once all children are Done.

## 5. Priority

| Priority | Definition |
| --- | --- |
| `P0` | Critical path of its Fase: blocks other stories, phase-gate spikes/decisions, core send/run/save/variable/signature/installer flows |
| `P1` | Other SHALL criteria in its Fase (automation, CLI, catalog, auto-test, sync skill, UX parity) |
| `P2` | Resilience, portability, snippets, advanced protocols, mock server, and Fase 7–9 non-blocking items |
| `P3` | Experimental or MAY items |

## Definition of Done

Baseline checklists linked from every issue (`docs/engineering/github-workflow.md#definition-of-done`). Item-specific acceptance proof lives in the issue itself.

### Epic

- [ ] All child stories are Done and closed
- [ ] Every requirement token the epic owns in [epic-breakdown.md](../planning/epic-breakdown.md) (`R*`/`D*` or `AR*`/`AD*`) is covered by a merged story
- [ ] Epic acceptance criteria demonstrated on a build, with evidence linked in the epic issue
- [ ] Affected docs updated (architecture, ADR status, requirements, standards, user guides)
- [ ] No open `decision` or `spike` tasks left unresolved without a recorded outcome
- [ ] Owned performance, bundle-size (`<= 30 MB`), accessibility, and security targets measured and recorded

### Story

- [ ] All child tasks are Done and closed
- [ ] Story acceptance criteria verified, each with the proof it names (unit/integration test, golden file, benchmark, or recorded decision)
- [ ] Works end to end on Windows; macOS/Linux remain unaffected where code is cross-platform
- [ ] No new accessibility regressions in affected UI flows ([ui-guidelines.md](../design/ui-guidelines.md))
- [ ] User-visible behavior and changed IPC/file/CLI contracts are documented
- [ ] Follow-up work is filed as new issues, not left as `TODO`s in code

### Task

- [ ] Code merged to `main` via a reviewed PR referencing the issue (`Closes #N`)
- [ ] Rust gates pass: `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `cargo deny check`
- [ ] Architecture and security guard scripts pass: `node scripts/check-crate-graph.mjs`, `node scripts/check-ipc-manifest.mjs`, `node scripts/check-network-surface.mjs`, and `node scripts/check-bundle-size.mjs <file> <maxBytes>` (for release/packaging or dependency-adding tasks)
- [ ] Frontend gates pass when `ui/` is touched: `npm --prefix ui run lint`, `npm --prefix ui run check`, `npm --prefix ui run test`, `npm --prefix ui run build`
- [ ] Task acceptance criteria met with the named proof included ([testing-strategy.md](testing-strategy.md), [coding-standards.md](coding-standards.md))
- [ ] No secrets in code, logs, fixtures, or workspace files; any new dependency justified in the PR ([security-standards.md](security-standards.md))
- [ ] Deliberate simplifications with a known ceiling are marked with a `ponytail:` comment (and a follow-up issue if an upgrade path is needed)
- [ ] Docs/ADRs updated if behavior, IPC contract, or schema changed

## 7. Branches, commits, pull requests

- **Branch:** `<type>/<issue-number>-<slug>`, e.g. `feat/512-raw-http11-wire-capture`. Types: `feat`, `fix`, `docs`, `refactor`, `test`, `chore`, `perf`, `build`, `ci`.
- **Commits:** [Conventional Commits](https://www.conventionalcommits.org/): `feat(noj-http): capture byte-exact HTTP/1.1 request wire bytes`. Imperative, ≤ 72-char subject; body explains why. Breaking changes marked `!` and `BREAKING CHANGE:`.
- **PRs:** One task ≈ one PR; body includes `Closes #N`, summary of changes, verification output, and screenshots for UI changes. Squash-merge keeps `main` linear. Review against [coding-standards.md](coding-standards.md) and [clean-architecture.md](../architecture/clean-architecture.md).

## 8. Adding new work without duplicates

1. Search issues (all states) for the topic and epic prefix: `is:issue "[E19" in:title`.
2. Identify the owning epic in [epic-breakdown.md](../planning/epic-breakdown.md) by requirement token (`R*` for Web, `AR*` for API). If a story covers it, add a **task** there.
3. Take the **next free ID**: highest existing `E##-S##-T##` in that story + 1 (same for stories within an epic). Never reuse a closed ID.
4. Create the issue with title `[ID] Title`, issue type, labels (`epic`/`story`/`task`, `fase:*`, `module:*`, `priority:P*`), Milestone (`Fase *`), native parent sub-issue link, `blocked by` links, and Project #3 fields (`Status=Todo`, `Fase=<fase>`).
5. Issue body sections, in order: Metadata header (`ID / Level / Fase / Priority / Parent`), `## Summary`, `## Scope`, `## Expected outcome`, `## Requirements`, `## Acceptance criteria`, `## Definition of Done`, `## Dependencies`, and `## Children` (for Epics/Stories).
6. Requirement changes: update [requirements.md](../product/requirements.md) (Web) or [requirements-api.md](../product/requirements-api.md) (API) first, then add or amend stories; cite tokens in the issue rather than duplicating specification prose.
