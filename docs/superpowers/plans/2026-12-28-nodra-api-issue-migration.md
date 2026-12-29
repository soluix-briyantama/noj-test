# Nodra API Backlog, Modular Installer & Unified Roadmap Migration Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Migrate Nodra's 26-epic API testing backlog into `soluix-briyantama/noj-test` as 24 Rust/Tauri/Svelte-adapted 3-level epics (`E18`–`E41`), add the Option A modular NSIS installer & `noj-http` architecture specs, integrate existing open issues (`#457`–`#462`) into unified `Fase 5A`–`Fase 9` milestones and GitHub Project #3 (`PVT_kwHODcSRws4Bv-F5`), and verify 100% live tracker integrity.

**Architecture:** Establish `noj-test` docs first (`ADR-0018`, `clean-architecture.md`, `requirements-api.md`, `github-workflow.md`, `epic-breakdown.md`, `implementation-roadmap.md`), build tested Node 24 ESM migration/validation/publishing tooling in `C:/Users/solui/noj-test-planning/scripts/`, transform all 26 Nodra JSON backlogs into 24 validated `noj-test` JSON backlogs (`E18.json`–`E41.json`) via parallel workers, then run idempotent GraphQL/REST publishing and live verification against `soluix-briyantama/noj-test`.

**Tech Stack:** Markdown (ADR/specs/roadmaps), Node.js 24 ESM (zero npm deps, `node:test`), `gh` CLI (GitHub GraphQL + REST APIs).

**Spec:** `docs/superpowers/specs/2026-12-28-nodra-api-issue-migration-design.md`

## Global Constraints

- Target repository: `soluix-briyantama/noj-test` (GraphQL repo ID `R_kgDOWUwGHw`, local `C:/Users/solui/nodra-webtest`, v0.1.5).
- Active GitHub Project #3: `nodra-webtest` (`PVT_kwHODcSRws4Bv-F5`, `Status` + `Fase` fields; extend `Fase` with `5A`, `5B`, `6A`, `6B`, `7`, `8`, `9`).
- Source repository `soluixdeveloper/Nodra` and `C:/Users/solui/nodra-workspace/` are strictly read-only.
- Existing open issues `#457`–`#462`: update labels, milestones, and Project #3 fields only; never alter titles or bodies.
- Product name remains `Nodra - NOJ Test`; crate layer rules (`CA-§2`) keep `noj-core` pure (no `tokio`/`rusqlite`/`keyring`/`std::fs`), `noj-http` parallel to `noj-driver`, `noj-cli` free of `tauri`, and UI capabilities/CSP zero-network.
- Installer size budget `R12.1 <= 30 MB`; no Node.js runtime or browser bundled; QuickJS-only scripting (`node:vm` dropped); web mode dropped; HTTP/3 out of scope.
- Zero legacy leakage: no Electron, Bruno fork, `ipcRenderer`, `better-sqlite3`, `host-electron`, `host-agent`, `fastify`, `packages/core`, `packages/app-ui`, `node:net`, `node:tls`, `node:http2`, `node:vm`, `dependency-cruiser`, or `apitester` in migrated issues (except `.bru` / Bruno import-export in `E34` and provenance line).
- All docs, ADRs, and GitHub issues are written in English.
- Migration JSONs, scripts, `state.json`, and publish logs live outside the app repo in `C:/Users/solui/noj-test-planning/`.

## Review Focus

1. **GitHub Project #3 option creation + batching timeouts:** Adding `5A`..`9` to Project #3's `Fase` single-select field must preserve existing options (`0`, `1A`, `1B`, `2`, `3`, `4`) intact without wiping existing 448 items' values; field updates batch `<= 5` items per mutation.
2. **Milestone + Project #3 + `fase:*` label drift on existing open issues `#457`–`#462`:** Existing `#457`–`#459` already live in Project #3 while `#460`–`#462` do not; publisher must adopt existing items, add missing ones, and verify all 6 have matching milestone, `fase:*`, `module:*`, and Project #3 `Fase`.
3. **Phase monotonicity across multi-phase Nodra epics (`14` epics + `E18`):** Every `dependsOn` edge must satisfy `faseIdx(dep.fase) <= faseIdx(item.fase)` after remapping `1A→5A`, `1B→5B`, `2→6A/6B`, `3→7`, `4→8`, `5→9` (verified by `validate.mjs` unit test + full run).
4. **Legacy leakage false negatives and false positives:** Validator must catch `node:net`/`packages/core`/`host-electron`/`vitest` in Rust tasks while explicitly allowing `.bru` / "Bruno collection format" in `E34` and `Migrated from Nodra` provenance.
5. **Resumable idempotency under GitHub secondary rate limits (~700 issues):** `publish.mjs` must space mutations `>= 1000 ms`, persist `state.json` atomically after every created issue/batch, adopt already-created issues by `[E##...]` title on restart, and never create duplicates.

---

## File Structure

### Inside `C:/Users/solui/nodra-webtest` (`soluix-briyantama/noj-test`)
- `docs/architecture/adr/0018-api-module-and-modular-installer.md` — ADR for Option A modular NSIS installer, `modules.json`, `noj-http` crate, and `check-network-surface.mjs` boundary.
- `docs/architecture/adr/README.md` — Add ADR-0018 to index.
- `docs/architecture/clean-architecture.md` — Extend `CA-§1`..`CA-§4`, `CA-§8` with `noj-http` and API module responsibilities.
- `docs/product/requirements-api.md` — Adapted Nodra API requirements (`AR1`–`AR30`, `AD1`–`AD15`, `ANFR-1`–`ANFR-12`, resolved/retained Open Points).
- `docs/engineering/github-workflow.md` — Unified 3-level GitHub Issues, labels, Milestones `Fase 5A`–`9`, Project #3, and Definition of Done anchors.
- `docs/planning/epic-breakdown.md` — Add `E17` Mobile + API Track `E18`–`E41`, multi-phase story splits, `AR*`/`AD*` ownership, and live GitHub `#N` links.
- `docs/planning/implementation-roadmap.md` — Add unified `Fase 5A`–`Fase 9` milestones combining `E18`–`E41` and `#457`–`#462`.
- `docs/README.md` — Link new docs in index.

### Outside repo in `C:/Users/solui/noj-test-planning/`
- `scripts/lib.mjs` — Shared constants (`OWNER`, `REPO`, `PROJECT_ID`, `EPIC_MAP`, `FASES`, `EXISTING_OPEN_UPDATES`), backlog loader, `requirements-api.md` parser, GraphQL/REST `gh` wrapper with backoff.
- `scripts/validate.mjs` — Structural, schema, phase-monotonicity, cycle, legacy-leak, crate-target, and requirement-coverage validator.
- `scripts/publish.mjs` — Idempotent, resumable publisher (`--preflight-only`, `--dry-run`, live publish): Project #3 `Fase` option extension, labels, milestones, `E18`–`E41` issues + sub-issues + blocked-by + Project #3 sync, and `#457`–`#462` metadata updates.
- `scripts/verify.mjs` — Live GitHub + Project #3 verifier producing `logs/verify.json` (0 mismatches required).
- `scripts/scripts.test.mjs` — `node --test` suite covering all Review Focus cases.
- `backlog/E18.json`..`backlog/E41.json` — 24 transformed 3-level backlog files.

---

### Task 1: Architecture, Requirements & Unified Planning Docs (`noj-test/docs/`)

**Files:**
- Create: `docs/architecture/adr/0018-api-module-and-modular-installer.md`, `docs/product/requirements-api.md`, `docs/engineering/github-workflow.md`
- Modify: `docs/architecture/adr/README.md`, `docs/architecture/clean-architecture.md`, `docs/planning/epic-breakdown.md`, `docs/planning/implementation-roadmap.md`, `docs/README.md`

**Interfaces:**
- Produces: Canonical token IDs (`AR1`..`AR30`, `AD1`..`AD15`), ADR-0018 URL, `docs/engineering/github-workflow.md#definition-of-done` anchor, and `E18`–`E41` Epic Map matching `scripts/lib.mjs`.

- [ ] **Step 1:** Author `ADR-0018`, update `docs/architecture/adr/README.md`, and extend `docs/architecture/clean-architecture.md` (`noj-http`, `CA-§1`..`CA-§4`, `CA-§8`).
- [ ] **Step 2:** Author `docs/product/requirements-api.md` adapting `C:/Users/solui/nodra-workspace/nodra/docs/product/requirements.md` to `AR*`/`AD*` tokens (dropping Electron/Bruno/web-mode/Node-VM/Node-SEA, marking HTTP/3 out of scope, adding `AR30` modular installer criteria, preserving all API functional criteria & retained `AR12`/`AR26` budgets/features).
- [ ] **Step 3:** Author `docs/engineering/github-workflow.md` and update `docs/planning/epic-breakdown.md`, `docs/planning/implementation-roadmap.md`, and `docs/README.md` with unified `Fase 5A`–`Fase 9` + `#457`–`#462`.
- [ ] **Step 4:** Verify all doc links resolve cleanly and `requirements-api.md` parses all `AR*`/`AD*` tokens cleanly.

---

### Task 2: Migration, Validation, Publishing & Verification Tooling (`C:/Users/solui/noj-test-planning/scripts/`)

**Files:**
- Create: `C:/Users/solui/noj-test-planning/scripts/lib.mjs`
- Create: `C:/Users/solui/noj-test-planning/scripts/validate.mjs`
- Create: `C:/Users/solui/noj-test-planning/scripts/publish.mjs`
- Create: `C:/Users/solui/noj-test-planning/scripts/verify.mjs`
- Test: `C:/Users/solui/noj-test-planning/scripts/scripts.test.mjs`

**Interfaces:**
- Consumes: `docs/product/requirements-api.md` (`AR*`/`AD*`), `C:/Users/solui/nodra-workspace/nodra-planning/scripts/{lib,validate,publish,verify}.mjs` patterns.
- Produces: CLI commands `node scripts/validate.mjs --final`, `node scripts/publish.mjs --preflight-only`, `node scripts/publish.mjs --dry-run`, `node scripts/publish.mjs`, `node scripts/verify.mjs`.

- [ ] **Step 1:** Write `scripts/scripts.test.mjs` covering `checkLegacyLeak`, `validateBacklogData` (phase monotonicity, cycles, crate target), `mergeProjectFaseOptions`, `EXISTING_OPEN_UPDATES`, and `labelsFor`.
- [ ] **Step 2:** Implement `lib.mjs`, `validate.mjs`, `publish.mjs`, and `verify.mjs` (Node 24 ESM, zero deps).
- [ ] **Step 3:** Run `node --test C:/Users/solui/noj-test-planning/scripts/scripts.test.mjs` and confirm PASS.

---

### Task 3: Transform All 24 Backlog JSONs (`E18.json`–`E41.json`) via Parallel Workpool

**Files:**
- Create: `C:/Users/solui/noj-test-planning/backlog/E18.json` .. `E41.json`

**Interfaces:**
- Consumes: `C:/Users/solui/nodra-workspace/nodra-planning/backlog/E00.json`..`E25.json`, `docs/product/requirements-api.md`, `C:/Users/solui/noj-test-planning/scripts/validate.mjs`.
- Produces: 24 validated JSON backlog files with 0 schema/cycle/phase/leak/coverage errors.

- [ ] **Step 1:** Author `E18.json` (API Foundation, Modular Installer & Mode Switcher + Fase 8 Enterprise Packaging) and transform Wave A (`E19`–`E27`) in parallel via `workpool`.
- [ ] **Step 2:** Transform Wave B (`E28`–`E34`) and Wave C (`E35`–`E41`) in parallel via `workpool`.
- [ ] **Step 3:** Run `node C:/Users/solui/noj-test-planning/scripts/validate.mjs --final` and fix any cross-epic dependency, phase monotonicity, legacy leak, or requirement coverage issues until exit code 0 (`0 errors`).

---

### Task 4: Preflight, Dry-Run & Live GitHub Publish (`soluix-briyantama/noj-test`)

**Files:**
- Generated: `C:/Users/solui/noj-test-planning/state.json`, `C:/Users/solui/noj-test-planning/logs/dry-run.md`, `C:/Users/solui/noj-test-planning/logs/publish.log`

**Interfaces:**
- Consumes: Validated `backlog/E18.json`..`E41.json` and `scripts/publish.mjs`.
- Produces: Live Milestones `Fase 5A`..`Fase 9`, labels, Project #3 `Fase` options `5A`..`9`, all `E18`–`E41` issues + sub-issues + blocked-by + Project #3 items, and metadata updates on `#457`–`#462`.

- [ ] **Step 1:** Run `node C:/Users/solui/noj-test-planning/scripts/publish.mjs --preflight-only` and confirm repo ID `R_kgDOWUwGHw`, Project #3 `PVT_kwHODcSRws4Bv-F5`, and issue types `Feature`/`Task`.
- [ ] **Step 2:** Run `node C:/Users/solui/noj-test-planning/scripts/publish.mjs --dry-run` and inspect counts, labels, milestones, and rendered sample bodies in `logs/dry-run.md`.
- [ ] **Step 3:** Run `node C:/Users/solui/noj-test-planning/scripts/publish.mjs` (resumable if rate-limited) until stdout prints `DONE`.

---

### Task 5: Live Tracker Verification & `epic-breakdown.md` Link Backfill

**Files:**
- Generated: `C:/Users/solui/noj-test-planning/logs/verify.json`
- Modify: `docs/planning/epic-breakdown.md` (backfill live `#N` GitHub issue URLs for `E18`–`E41`)

**Interfaces:**
- Consumes: `C:/Users/solui/noj-test-planning/state.json`, `scripts/verify.mjs`.
- Produces: Verified `verify: OK` report and updated `docs/planning/epic-breakdown.md`.

- [ ] **Step 1:** Run `node C:/Users/solui/noj-test-planning/scripts/verify.mjs` and confirm `verify: OK` (0 mismatches across all migrated issues, `#457`–`#462`, sub-issues, blocked-by links, milestones, labels, and Project #3).
- [ ] **Step 2:** Backfill real `#N` links for `E18`–`E41` into `docs/planning/epic-breakdown.md`.
- [ ] **Step 3:** Verify `docs/` links and confirm `git status` in `noj-test` is clean of scratch/temp artifacts.
