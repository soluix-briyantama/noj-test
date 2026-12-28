# Epic Breakdown

This file defines the hierarchy and the epic map. It carries no status and no dates. Web requirement text lives in [requirements](../product/requirements.md) (`R1`–`R18`, `D1`–`D12`); API requirement text lives in [requirements-api](../product/requirements-api.md) (`AR1`–`AR29`, `AD1`–`AD15`, `ANFR-1`–`ANFR-12`); the per-requirement Web summary is in [requirements analysis](../product/requirements-analysis.md); issue workflow and DoD live in [GitHub workflow](../engineering/github-workflow.md); order and gates are in the [roadmap](implementation-roadmap.md).

## Hierarchy and ID conventions

```mermaid
flowchart TD
  E["Epic E## (capability area)"] --> S["Story E##-S## (coherent group of ~3-8 criteria)"]
  S --> T["Task E##-S##-T## (one PR, <= 3 dev-days)"]
```

| Level | ID | Size rule | Notes |
|---|---|---|---|
| Epic | `E00`-`E41` | 2-10 stories | Fixed IDs, listed below (`E00`–`E16` Web, `E17` Mobile, `E18`–`E41` API). `Fase` = earliest story Fase. |
| Story | `E03-S01` | 2-5 tasks | Never mixes Fase. Lists covered criteria individually (`R5.2` / `AR5.1`, no ranges). |
| Task | `E03-S01-T01` | <= 3 dev-days, names the target crate or `ui/` path | Tests are part of its Definition of Done. Labels: `spike`, `decision`. |

- IDs are two-digit, sequential from 01; the prefix equals the parent ID.
- Other ID families: `ADR-NNNN` architecture decisions, `RSK-nn` risks, `Q-nn` open analysis questions, `OP-n` / `OQ-*` open points, `D1`-`D12` / `AD1`-`AD15` (with `AD2a`) binding decisions, `R<n>.<k>` / `AR<n>.<k>` criteria, `NFR-n` / `ANFR-n`.
- `Fase` is the product release phase (`0`, `1A`, `1B`, `2`, `3`, `4`, `5A`, `5B`, `6A`, `6B`, `7`, `8`, `9`) in which the item ships; see the [roadmap](implementation-roadmap.md).
- Epic-to-epic order is in the roadmap's critical path. Story and task dependencies are recorded as GitHub `blocked by` links between items.
- Every criterion, decision (`D1`-`D12` and `AD1`-`AD15`), NFR, and open point maps to at least one story.
- Criterion `Rn.k` / `ARn.k` belongs to the epic owning `Rn` / `ARn`, unless listed as an exception in "Owns".
- Crates: `noj-core`, `noj-engine`, `noj-driver`, `noj-http`, `noj-store`, `noj-cli`, `src-tauri`; UI in `ui/`; agent skills in `skills/noj-test`.

## Epic map

| ID | Epic | Goal | Requirements | Fase | Stories |
|---|---|---|---|---|---|
| E00 | Prototype and sign-off | Prove the budgets and the CDP and injection path on the reference machine before design freeze (D11); scaffold workspace and CI | R12.8, R3.1 (spike), R5.1 (spike), D11 | 0 | S01 Cargo workspace, Tauri shell, and CI scaffold; S02 Budget prototype for R12.1-R12.5 with recorded numbers; S03 CDP launch and click spike on Chrome and Edge; S04 Injected recorder spike capturing one click on an Angular page; S05 Sign-off record and design freeze |
| E01 | Workspace and storage | Open, create, and save a workspace as diff-friendly text files; SQLite beside it | R1, D3 | 1A | S01 Workspace layout and `noj-test.workspace.yml`; S02 Atomic writes, stable key order, `schemaVersion`; S03 Newer-schema read-only mode; S04 External change detection and reload; S05 Recent workspaces; S06 SQLite bootstrap and migrations |
| E02 | Step model and editor | Domain model of tests and steps, and the inline step table | R2, D4 | 1A | S01 Step and test model in `noj-core`; S02 Step table with inline editing; S03 Add, duplicate, reorder, disable, delete with undo and redo; S04 Move up and down commands (non-drag alternative); S05 Live step validation; S06 Test settings and call-test with cycle rejection |
| E03 | Execution engine and auto-wait | Deterministic run loop with auto-wait, assertions, failure evidence, run controls | R5, R8, D7, D10 | 1A | S01 Run loop and per-step result; S02 Auto-wait (attached, visible, enabled, stable); S03 Element and page assertions with retry, explicit waits, soft assertions; S04 Run controls and hung-call cancellation; S05 Failure evidence capture; S06 Screenshot comparison assertion |
| E04 | Browser management | Find installed browsers, launch with isolated profiles, never leak processes | R6, D1, D2 | 1A | S01 Chrome and Edge detection; S02 Temporary and persistent user data directories; S03 Profile settings (viewport, emulation, permissions, proxy, flags); S04 Process lifecycle and orphan prevention; S05 No-browser-found first-screen message; S06 WebDriver adapter for Firefox and Safari |
| E05 | Recorder | Record a flow in the user's browser by injection and turn it into steps | R3, D6 | 1B | S01 Injection and CDP binding transport; S02 Event capture and coalescing; S03 Frames, shadow roots, and new tabs; S04 Live step list, pause, resume, undo, assertion menu; S05 Password and secret placeholder handling; S06 Draft in SQLite and confirm-to-save |
| E06 | Element repository and locators | Named elements with ranked locators, picker, and debugging aids | R4, R15, D5 | 1B | S01 Locator kinds and ranking; S02 Element repository files and references; S03 Element picker with match counts; S04 Usage tracking and fragile-locator flags; S05 Locator tester and highlight; S06 Try-step, side panel, and fix-and-resume |
| E07 | Results, reports, history | Persist runs and show, filter, export, and retain them | R9 | 1A | S01 Run, step, and artifact tables in SQLite; S02 Run view with timeline; S03 History list with filters; S04 Artifact store and retention; S05 HTML, JUnit, and JSON export with masking; S06 Flaky marking and screenshot settings |
| E08 | Variables, environments, data | Placeholders, environments, data-driven runs, and secrets | R7, D4 | 1B | S01 OS credential store secrets with masking; S02 Placeholder resolution and precedence; S03 Environments and toolbar selector; S04 CSV and JSON data-driven runs; S05 Dynamic variables and seeded mode; S06 Unresolved-variable failure |
| E09 | Suites and parallel | Group tests, run them in parallel without overloading the laptop | R10, R12.6 | 2 | S01 Suite file model and tag expressions; S02 Setup and teardown; S03 Parallel workers with memory-aware cap; S04 Fail-fast and run-all; S05 Re-run failed tests |
| E10 | CLI | Headless binary with the same engine as the GUI | R11, D7 | 2 | S01 `noj-cli` argument model and `run` command; S02 Exit codes and progress output; S03 Report flags; S04 Secret fallback from environment variables; S05 GUI and CLI parity test |
| E11 | Import and export | Bring existing tests in, send runnable snippets out | R13 | 3 | S01 Selenium IDE `.side` import with report; S02 Katalon best-effort import; S03 Playwright and Selenium snippet export; S04 Workspace zip import and export; S05 No-overwrite confirmation |
| E12 | Locator healing | Fallback logging, confirmed repairs, and similarity candidates | R16, D5 | 3 | S01 Fallback run and healed status; S02 Post-run promotion list; S03 Similarity candidates with confidence; S04 Locator health tracking; S05 Local and deterministic guard |
| E13 | Scripting | Sandboxed JavaScript step as an escape hatch | R14 | 4 | S01 QuickJS sandbox and script step; S02 Script API; S03 Time and memory limits; S04 Restricted mode for untrusted workspaces; S05 Editor and report visibility |
| E14 | Distribution and updates | Per-user installer, portable build, signing, SBOM, opt-in updates, platform support | R17, R12.1, R12.7, D8, D9 | 1A | S01 Per-user installer and portable build; S02 Signing and SBOM; S03 Opt-in update check; S04 No-telemetry network audit; S05 Windows scaling and macOS and Linux builds |
| E15 | Reference app acceptance | Prove the product on the CRM Portal and BCAF apps | R18 (excl. R18.3-R18.5), D12 | 1B | S01 BCAF login and grid navigation record and replay (R18.1); S02 Locators without `data-testid` (R18.2); S03 Upload, download, and login-once (R18.6, R18.7); S04 Login rate limit and UAT CSV data (R18.8, R18.9); S05 CRM Portal captcha routes and softphone (R18.10, R18.11); S06 Reference suite pass rate and credential-free files (R18.12, R18.13) |
| E16 | Widget adapters | ag-grid, date pickers, and overlay widgets in engine and recorder | R18.3, R18.4, R18.5 | 1B | S01 Widget adapter interface in `noj-engine`; S02 ag-grid steps (rows, cells, virtual scroll); S03 Date picker adapters and set-date recording; S04 Overlay portals for selects, dialogs, menus, snackbars; S05 Animation settling before action |
| E17 | Mobile testing ([#457](https://github.com/soluix-briyantama/noj-test/issues/457)) | Two-tier Android mobile web (ADB-forwarded CDP) and native/hybrid mobile testing (loopback Appium WebDriver) | [ADR-0017](../architecture/adr/0017-mobile-testing-adb-cdp-and-appium-webdriver.md) | 7 | S01 Android Mobile Web via ADB-forwarded CDP ([#458](https://github.com/soluix-briyantama/noj-test/issues/458), Fase 7); S02 Native & hybrid mobile testing via loopback Appium WebDriver & inspector recorder ([#459](https://github.com/soluix-briyantama/noj-test/issues/459), Fase 8) |

Standalone open enhancement issues on the unified roadmap (kept at their original issue numbers):
- [#461](https://github.com/soluix-briyantama/noj-test/issues/461) — Optional & conditional steps (`module:web`, Fase 5A)
- [#462](https://github.com/soluix-briyantama/noj-test/issues/462) — Excel `.xlsx` data-driven runs (`module:shared`, Fase 5A; reused by `E32` Collection Runner)
- [#460](https://github.com/soluix-briyantama/noj-test/issues/460) — Two-way migration with Katalon & Selenium (`module:web`, Fase 5B; see [import-export-migration](import-export-migration.md))

Story Fase in epics that span phases (stories never mix Fase):

| Epic | Fase by story |
|---|---|
| E00 | All stories Fase 0 |
| E03 | S01-S05 in 1A; S06 in 3 (R8.6) |
| E04 | S01-S05 in 1A; S06 in 3 (R6.5) |
| E07 | S01-S03 in 1A (R9.1-R9.3); S04-S06 in 2 (R9.4-R9.8) |
| E08 | S01 in 1B (R7.5); S02-S06 in 2 |
| E15 | S01-S02 in 1B; S03-S04 in 2; S05 in 3; S06 from 2 (R18.12, R18.13) |
| E16 | All stories Fase 1B |
| E17 | S01 in 7 ([#458](https://github.com/soluix-briyantama/noj-test/issues/458)); S02 in 8 ([#459](https://github.com/soluix-briyantama/noj-test/issues/459)) |

## Ownership (requirement tokens per epic)

| Epic | Owns |
|---|---|
| E00 | R12.8, R3.1 (spike), R5.1 (spike), D11 |
| E01 | R1, D3 |
| E02 | R2, D4 |
| E03 | R5 (excl. R5.1 spike), R8, D7, D10 |
| E04 | R6, D1, D2 |
| E05 | R3 (excl. R3.1 spike), D6 |
| E06 | R4, R15, D5 |
| E07 | R9 |
| E08 | R7 |
| E09 | R10, R12.6 |
| E10 | R11 |
| E11 | R13 |
| E12 | R16 |
| E13 | R14 |
| E14 | R17, R12.1, R12.7, D8, D9 |
| E15 | R18 (excl. R18.3-R18.5), D12 |
| E16 | R18.3, R18.4, R18.5 |

R12.2-R12.5 are budgets measured in E00 and enforced as gates in E01, E02, and E03; they have no separate story owner. R12.8 sign-off closes in E00.

## Mandatory E00 stories (no requirement section)

1. Cargo workspace with the crates `noj-core`, `noj-engine`, `noj-driver`, `noj-store`, `noj-cli`, `src-tauri`, and `ui/` (Svelte 5, TypeScript), with layer rules enforced in CI.
2. CI for Windows (lint, type check, unit tests, build, SBOM) with Linux added before Fase 2.
3. Throwaway prototype and design sign-off on the reference machine (R12.8, D11): the recorded numbers decide whether the locked stack stands or is re-opened through an ADR.
4. Sign-off record stored with the prototype results; design freeze happens only after it.

## API Testing Track (`E18`–`E41`)

Migrated from Nodra (`E00`–`E25`) onto `noj-test`'s Rust + Tauri 2 + Svelte 5 clean architecture per [ADR-0018](../architecture/adr/0018-api-module-and-modular-installer.md) and [API requirements](../product/requirements-api.md). Every dependency points strictly to a lower epic ID (guaranteed DAG).

<!-- generated:api-epics:start -->
| ID | Old Nodra ID(s) | Epic Title | Mode | Earliest Fase | Priority | Target Crates / Paths | Depends On | Issue |
|---|---|---|---|---|---|---|---|---|
| `E18` | *New* (replaces E00, parts of E01 & E25) | API Foundation, Modular Installer & Mode Switcher | New | `5A` | P0 | `noj-core`, `noj-http`, `src-tauri`, `src-tauri/windows`, `ui`, `noj-cli`, `scripts/` | — | [#463](https://github.com/soluix-briyantama/noj-test/issues/463) |
| `E19` | E02 (+ E01 cancel/stream budgets) | Native HTTP Engine & Request Settings | Port | `5A` | P0 | `noj-core`, `noj-http`, `noj-engine` | E18 | [#484](https://github.com/soluix-briyantama/noj-test/issues/484) |
| `E20` | E03 | Request Builder & Body Formats | Port | `5A` | P0 | `noj-core`, `src-tauri`, `ui` | E18, E19 | [#515](https://github.com/soluix-briyantama/noj-test/issues/515) |
| `E21` | E04 (+ E01 spool/charset/large viewer) | Response Viewer & Large Response Handling | Port | `5A` | P0 | `noj-core`, `noj-http`, `noj-store`, `src-tauri`, `ui` | E19 | [#531](https://github.com/soluix-briyantama/noj-test/issues/531) |
| `E22` | E05 | API Variables & Scope Extensions | Delta on E08 | `5A` | P0 | `noj-core`, `noj-store`, `noj-engine`, `ui` | E18 | [#550](https://github.com/soluix-briyantama/noj-test/issues/550) |
| `E23` | E07 | API Workspace Collections & Git Merge Support | Delta on E01 | `5A` | P0 | `noj-core`, `noj-store`, `src-tauri` | E18 | [#557](https://github.com/soluix-briyantama/noj-test/issues/557) |
| `E24` | E06 | Collections & Request History | Port | `5A` | P0 | `noj-core`, `noj-store`, `src-tauri`, `ui` | E23 | [#592](https://github.com/soluix-briyantama/noj-test/issues/592) |
| `E25` | E08 | API Secrets, Masking & Offline Security | Delta on E08/E14 | `5A` | P0 | `noj-core`, `noj-store`, `noj-engine`, `scripts/` | E18 | [#618](https://github.com/soluix-briyantama/noj-test/issues/618) |
| `E26` | E13 | Authentication | Port | `5A` | P0 | `noj-core`, `noj-http`, `noj-engine`, `src-tauri`, `ui` | E22, E25 | [#702](https://github.com/soluix-briyantama/noj-test/issues/702) |
| `E27` | E09 | API Workbench UX, Tabs & Accessibility | Delta + Port | `5A` | P1 | `ui`, `src-tauri` | E18 | [#738](https://github.com/soluix-briyantama/noj-test/issues/738) |
| `E28` | E10 | Vertical Field Editor | Port | `5B` | P0 | `noj-core`, `src-tauri`, `ui` | E20 | [#784](https://github.com/soluix-briyantama/noj-test/issues/784) |
| `E29` | E11 | Signature Generation | Port | `5B` | P0 | `noj-core`, `noj-engine`, `src-tauri`, `ui` | E22, E26, E28 | [#826](https://github.com/soluix-briyantama/noj-test/issues/826) |
| `E30` | E12 | Signature Verification & Diff | Port | `5B` | P0 | `noj-core`, `noj-engine`, `src-tauri`, `ui` | E29, E24 | [#885](https://github.com/soluix-briyantama/noj-test/issues/885) |
| `E31` | E14 | API Scripting & Assertions (QuickJS) | Delta on E13 | `6A` | P1 | `noj-core`, `noj-engine`, `ui` | E22, E25, E19 | [#923](https://github.com/soluix-briyantama/noj-test/issues/923) |
| `E32` | E15 | Collection Runner & Web-API Step Integration | Port + Extend | `6A` | P1 | `noj-core`, `noj-engine`, `noj-store`, `src-tauri`, `ui` | E31, E24 | [#971](https://github.com/soluix-briyantama/noj-test/issues/971) |
| `E33` | E16 | Headless CLI (`noj-cli api`) | Delta on E10 | `6A` | P1 | `noj-cli`, `noj-engine` | E32, E18 | [#1002](https://github.com/soluix-briyantama/noj-test/issues/1002) |
| `E34` | E17 | Import, Export & cURL | Port | `6A` | P1 | `noj-core`, `noj-store`, `src-tauri`, `ui` | E23, E20 | [#1024](https://github.com/soluix-briyantama/noj-test/issues/1024) |
| `E35` | E18 | API Catalog & Handoff Package | Port | `6B` | P1 | `noj-core`, `noj-store`, `src-tauri`, `ui` | E23, E34 | [#1064](https://github.com/soluix-briyantama/noj-test/issues/1064) |
| `E36` | E19 | Auto-Test & Catalog Report | Port | `6B` | P1 | `noj-core`, `noj-engine`, `noj-store`, `src-tauri`, `ui` | E32, E35 | [#1116](https://github.com/soluix-briyantama/noj-test/issues/1116) |
| `E37` | E20 | Catalog Sync Skill | Port | `6B` | P1 | `noj-cli`, `noj-core`, `skills/noj-test` | E33, E35 | [#1176](https://github.com/soluix-briyantama/noj-test/issues/1176) |
| `E38` | E21 | Cookies, Proxy & Certificates | Port | `7` | P2 | `noj-core`, `noj-http`, `noj-store`, `noj-engine`, `ui` | E19 | [#1210](https://github.com/soluix-briyantama/noj-test/issues/1210) |
| `E39` | E22 | Code Snippet Generator | Port | `8` | P2 | `noj-core`, `src-tauri`, `ui` | E34 | [#1270](https://github.com/soluix-briyantama/noj-test/issues/1270) |
| `E40` | E23 | Additional Protocols (GraphQL, WebSocket, SSE, gRPC) | Port | `9` | P2 | `noj-core`, `noj-http`, `noj-engine`, `src-tauri`, `ui` | E19, E26 | [#1317](https://github.com/soluix-briyantama/noj-test/issues/1317) |
| `E41` | E24 | Local Mock Server | Port | `9` | P2 | `noj-core`, `noj-http`, `noj-store`, `src-tauri`, `ui` | E18, E24 | [#1361](https://github.com/soluix-briyantama/noj-test/issues/1361) |
<!-- generated:api-epics:end -->

### Multi-phase per-story preservation rule

Every surviving story from Nodra keeps its mapped release phase (`1A→5A`, `1B→5B`, `2→6A` for `E31`–`E34` + `E29` JWT / `2→6B` for `E35`–`E37`, `3→7`, `4→8`, `5→9`) so `dependency.fase <= dependent.fase` holds across all 24 epics without pulling forward later-phase stories:

- All 14 multi-phase Nodra epics retain their per-story phase splits: `E19`, `E22`, `E23`, `E24`, `E25`, `E26`, `E27`, `E29`, `E30`, `E31`, `E32`, `E34`, `E35`, `E36`, and `E37`.
- `E18` spans Fase `5A` (API foundation, `noj-http` port, modular NSIS installer, mode switcher) and Fase `8` (offline signed local-file update `AR26.6`, in-app release notes `AR26.7`, enterprise silent install and admin policy `AR26.11`).
- JWT HS/RS signing and the no-code JWT form (migrated from Nodra `E11-S08`, covering `AR6.17`/`AR14.13`) remain owned by `E29` as a Fase `6A` story.

### Disposition of retired Nodra `E01` (`R12`) and `E25` (`R26`)

- **Kept & assigned in [requirements-api.md](../product/requirements-api.md):**
  - Platform budgets & responsiveness (`AR12.1` <= 30 MB / < 2 s cold start, `AR12.2` < 100 ms UI non-blocking, `AR12.10` <= 10% memory growth, `AR12.12` Windows 10/11 high-DPI) → owned by `E18`.
  - Transport cancel & fidelity (`AR12.9` < 1 s cancel, `AR12.16` `noj-http` fidelity spike) → owned by `E19`.
  - Large response viewer & charset (`AR12.3` 5 MB JSON render, `AR12.4` > 5 MB disk spool, `AR12.5` 100 MB save-to-file, `AR12.14` UTF-8/UTF-16/Latin-1/RTL) → owned by `E21`.
  - Lazy workspace load (`AR12.6` 500/2,000-request collection open) → owned by `E24`.
  - API core flow WCAG 2.2 AA audit (`AR12.11`) → owned by `E27`; 1,000-field VFE latency lives in `AR3.13` (`E28`).
  - OS proxy detection (`AR12.13`) → owned by `E38` (Fase `7`).
  - `skill install` CLI command (`AR26.12`) → owned by `E37` (Fase `6B`).
  - Offline signed local-file update (`AR26.6`), in-app release notes (`AR26.7`), and enterprise silent install + admin policy (`AR26.11`) → owned by `E18` (Fase `8`).
- **Dropped / superseded (excluded from `requirements-api.md`):**
  - Electron/V8 memory floor (`R12.7`, superseded by Web `R12.3` / `ADR-0009`), stack-selection prototype (`R12.15`), Fastify web-mode local agent, Node SEA CLI packaging, and Bruno hard-fork rebrand/licensing cleanup (base packaging, signing, SBOM, and opt-in updates already shipped in `noj-test` `E14`).

### API requirement ownership (`AR*` / `AD*` tokens per epic)

| Epic | Owns |
|---|---|
| `E18` | `AR30`, `ADR-0018`, `AD9`, `AD11`, `AD12`, `AR12.1`, `AR12.2`, `AR12.10`, `AR12.12`, `AR26.6`, `AR26.7`, `AR26.11` |
| `E19` | `AR5`, `AR1.15`, `AR1.16`, `AR4.7`, `AR4.10`, `AR4.11`, `AR4.16`, `AR4.17`, `AR4.18`, `AR12.9`, `AR12.16`, `AD2`, `AD2a` |
| `E20` | `AR1` (excl. `AR1.14`–`AR1.16`), `AR2` |
| `E21` | `AR4` (excl. `AR4.7`, `AR4.10`, `AR4.11`, `AR4.13`–`AR4.18`), `AR12.3`, `AR12.4`, `AR12.5`, `AR12.14` |
| `E22` | `AR9`, `AD5` |
| `E23` | `AR19` (excl. `AR19.19`), `AD3` |
| `E24` | `AR8`, `AR10`, `AR12.6` |
| `E25` | `AR11`, `AD4`, `AD10` |
| `E26` | `AR14` (excl. `AR14.13`) |
| `E27` | `AR25`, `AR12.11` |
| `E28` | `AR3`, `AD1` |
| `E29` | `AR6`, `AR14.13`, `AD6` |
| `E30` | `AR7`, `AD7` |
| `E31` | `AR15`, `AR16`, `AD8` |
| `E32` | `AR17` |
| `E33` | `AR18` |
| `E34` | `AR13`, `AR1.14`, `AR4.13` |
| `E35` | `AR27`, `AR19.19`, `AD13`, `AD15` |
| `E36` | `AR28`, `AD14` |
| `E37` | `AR29`, `AR26.12` |
| `E38` | `AR23`, `AR4.14`, `AR12.13` |
| `E39` | `AR20` |
| `E40` | `AR21` |
| `E41` | `AR22` |

`AR4.15` and `AR12.8` were "moved" cross-references in Nodra and are not separately assigned. Criteria in Fase `5A` that refer to `AR3`, `AR6`, or `AR7` (`AR1.6`, `AR2.4`–`AR2.5`, `AR8.4`, `AR9.5`, `AR10.1`, `AR14.5`) activate in Fase `5B` as separate stories or tasks in their owning epics.
