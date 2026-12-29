# Implementation Roadmap

Milestones follow the "Release Phases" of the [Web requirements](../product/requirements.md) (Fase `0`–`4`, completed) and the unified API + Mobile + Web enhancement track defined in [API requirements](../product/requirements-api.md) and [ADR-0018](../architecture/adr/0018-api-module-and-modular-installer.md) (Fase `5A`–`9`). Phase boundaries carry no dates. Epic details: [epic breakdown](epic-breakdown.md). Issue tracker conventions: [GitHub workflow](../engineering/github-workflow.md). Risks: [risk register](risk-register.md).

```mermaid
flowchart LR
  M0["0 Prototype sign-off"] --> M1A["1A Foundation"] --> M1B["1B Record, locate, secrets, widgets"] --> M2["2 Automation"] --> M3["3 Resilience and reach"] --> M4["4 Scripting"] --> M5A["5A API Core & Modular Installer"] --> M5B["5B Vertical Editor, Signatures & Web Migration"] --> M6A["6A API Automation, CLI & Import/Export"] --> M6B["6B API Catalog, Auto-Test & Sync Skill"] --> M7["7 Network Resilience, Auth & Mobile Web"] --> M8["8 Snippets, Git, Enterprise & Mobile Native"] --> M9["9 Additional Protocols & Local Mock"]
```

Each phase from 1A on is usable standalone. A story never ships across phases; a criterion that spans phases is split (see the story Fase table in the epic breakdown). All numeric exit targets are the *(proposal)* numbers of requirements.md until Fase 0 validates them (D11).

## Milestones

### 0 - Prototype sign-off
- **Theme:** throwaway prototype on the reference machine (4 cores, 8 GB RAM, SSD, Windows 11); nothing from it ships.
- **Epics:** E00.
- **Entry:** requirements Draft v1 reviewed; stack locked (Tauri 2, Svelte 5, Rust, rusqlite).
- **Exit:**
  - R12.8 numbers recorded on the reference machine: installer <= 30 MB (R12.1), cold start < 2 s (R12.2), idle memory <= 150 MB with a 500-test workspace open (R12.3), engine overhead <= 20 ms p95 per step (R12.4), workspace open < 1 s and keystroke p95 < 100 ms with 1,000 steps (R12.5). A missed number is recorded with the decision taken (accept, re-scope, or re-open the stack through an ADR).
  - CDP launch, injection, and a click performed on Chrome and on Edge (R12.8, R5.1 spike).
  - Injected recorder (R3.1 spike) captures one click on an Angular page, with the event returned over the CDP binding and no extension installed (D6).
  - Sign-off recorded; design freeze follows it.
  - Recorded 2026-12-16: [sign-off and design freeze](e00-signoff.md), [budget results](e00-budget-results.md), [CDP spike](e00-cdp-spike.md), [injection spike](e00-injection-spike.md). R12.3 missed on the tree metric and redefined to the host process by [ADR-0009](../architecture/adr/0009-webview-idle-memory-budget.md).

### 1A - Foundation
- **Theme:** write a test by hand, run it, see why it failed.
- **Epics (order):** E01 and E04 and E02 (parallel) -> E03 and E07 (1A stories) -> E14 (parallel after E01).
- **Entry:** Fase 0 exit; OP-2 settled.
- **Exit:**
  - Workspace create, open, save works with atomic writes, `schemaVersion`, read-only on newer schema, and external-change detection (R1.1-R1.5).
  - A test of every action in R2.2 can be edited in the step table and run; undo and redo work; every drag has a move up or down command (R2.3, R2.4).
  - Auto-wait and assertions pass the engine test suite; stop ends the browser session within 2 s; a hung call is cancelled at its timeout and the run is marked errored (R5.4, R5.7).
  - No orphan browser process after end, cancel, or app exit, verified on Windows (R6.4).
  - Run view shows timeline, status, duration, and failure screenshot (R9.1-R9.3).
  - Budgets of R12.1-R12.5 hold on the reference machine in the release build.
  - Per-user installer and portable build are produced, signed, with an SBOM (R17.1, R17.2); the network audit shows no request other than test traffic (R17.4).
  - Open points OP-1 and OP-3 resolved or recorded as accepted for release (R17.5).
  - **Completed** on `main` (see [implementation-plan](implementation-plan.md) §4).

### 1B - Record, locate, secrets, widgets
- **Theme:** record the reference apps without hand-written code.
- **Epics (order):** E08 (S01 secrets) -> E06 -> E05 and E16 -> E15 (S01-S02).
- **Entry:** 1A exit; OP-7 and OP-9 decided.
- **Exit:**
  - BCAF login and one grid navigation are recorded and replayed on both BCAF apps without hand-written code (R18.1).
  - Elements without `data-testid` get a usable primary locator with a match count (R18.2).
  - ag-grid steps (wait for rows, find row by cell text, read and click a cell, scroll a virtualized grid) work and are recorded as grid-aware steps (R18.3).
  - Angular Material, PrimeNG, and React multi-date pickers, plus select dropdowns and dialogs in overlay portals, work and record "set date" as a value step (R18.4, R18.5).
  - Password fields are never recorded; secrets are stored in the OS credential store, masked, and absent from workspace files (R3.6, R7.5, R1.6).
  - Pausing on failure, fixing a locator, and resuming from that step works (R15.5).
  - **Completed** on `main` (OP-7 & OP-9 decided; see [implementation-plan](implementation-plan.md) §4–§5).

### 2 - Automation
- **Epics:** E08 (S02-S06), E07 (S04-S06), E09, E10, E15 (S03, S04, S06).
- **Entry:** 1B exit; OP-5 decided (video or no video).
- **Exit:**
  - Same test produces the same step results from GUI and CLI (R11.2); exit codes 0, 1, 2, 3 verified (R11.3); the CLI binary does not link the Tauri runtime (R11.4).
  - Data-driven runs report one result per row (R7.4); precedence order verified by test (R7.2).
  - Parallel workers never exceed the memory-based cap and the UI states a lowered count (R10.3, R12.6).
  - HTML (opens offline), JUnit XML, and JSON reports export with secrets masked (R9.5, R9.6).
  - Upload, download assertion, login-once, rate-limit warning, and UAT CSV rows work on the reference apps (R18.6-R18.9).
  - Reference suites reach >= 95 percent pass rate over 20 consecutive runs on the reference machine within R12 budgets (R18.12) and contain no credentials (R18.13).
  - **Completed** on `main` (`f57efe2`; OP-5 decided as Opsi B1).

### 3 - Resilience and reach
- **Epics:** E12, E11, E04 (S06), E03 (S06), E15 (S05).
- **Entry:** 2 exit; OP-4, OP-6, and OP-8 decided.
- **Exit:**
  - Healed steps are marked, listed after the run, and a file changes only on user acceptance; no candidate is auto-applied (R16.1-R16.3).
  - Firefox runs through the WebDriver adapter with a clear message when the driver is missing; Safari per OP-4 (R6.5).
  - `.side` import reports every unmapped command; Katalon import is documented with a supported-command table (R13.1, R13.2).
  - Screenshot comparison assertion works against a stored baseline (R8.6).
  - CRM Portal captcha routes work without bypassing the captcha: saved login state, test-key environment, or manual step (R18.10); softphone prompts dismissed through the profile (R18.11).
  - **Completed** on `main` (`5af61bd`, `5b600a5`, `58de0d2`, `5eac09e`, `e8f4054`; OP-4, OP-6, OP-8 decided).

### 4 - Scripting
- **Epics:** E13.
- **Entry:** 3 exit.
- **Exit:**
  - Script step runs in the QuickJS sandbox with no filesystem or network access; time and memory limits fail the step with a clear error (R14.1-R14.3).
  - A workspace with scripts opens in restricted mode until trusted; scripts are visible in editor and report (R14.4, R14.5).
  - **Completed** on `main` (`61d6d44`; Q-02, SEC-57, and restricted-mode banner defaults recorded).

### 5A - API Core, Modular Installer & Shared Runner Prep
- **Theme:** everyday offline HTTP/API client inside unified `Nodra - NOJ Test` with Option A modular installer, shared workspace/secrets/history, and shared runner prerequisites.
- **API Epics (`module:api`):** `E18` (API Foundation & Modular Installer), `E19` (HTTP Engine core), `E20` (Request Builder), `E21` (Response Viewer & Spool/Charset), `E22` (API Variables), `E23` (API Workspace YAML core), `E24` (Collections & History), `E25` (API Secrets & Masking), `E26` (Authentication core), `E27` (API Workbench UX & Tabs).
- **Existing Open `noj-test` Issues:** `#461` Optional & conditional steps (`module:web`); `#462` Excel `.xlsx` data-driven runs (`module:shared`, reused by `E32` Collection Runner).
- **Entry / Gate Decisions:**
  - `ADR-0018` accepted; resolved `OQ-1A-1` through `OQ-1A-5` recorded.
  - `E19` `spike`: validate raw HTTP/1.1 byte-exact wire capture (`AD2`/`AD2a`), proxy routing, and TLS error sub-causes on `tokio` + `rustls` + `h2`.
  - `#461`: finalize `when` condition kinds/default timeout, failed `optional` step status, skipped step status, and snippet-export mapping before coding.
  - `#462`: weigh Rust `.xlsx` parser crate (`calamine` or equivalent) against the `<= 30 MB` installer size budget.
- **Exit:**
  - NSIS installer lets the user choose **NOJ Web Test**, **NOJ API Test**, or both, writing `$INSTDIR/modules.json` (changeable via re-run or Settings; portable ZIP defaults both on; FFmpeg prompted only when Web is selected).
  - `scripts/check-crate-graph.mjs` and `scripts/check-network-surface.mjs` enforce `noj-http` isolation (`noj-core`, `noj-store`, `noj-driver`, and UI capabilities/CSP remain zero-network).
  - Everyday HTTP/1.1 + HTTP/2 send/cancel, raw-wire inspection (`AD2`/`AD2a`), response streaming/spooling (`AR12.1`), deterministic YAML collections (`collections/` inside `noj-test.workspace.yml`), shared environments/OS-keyring secrets/SQLite history, core auth (Basic, Bearer, API Key), and multi-tab workbench work end to end.
  - Optional/conditional Web steps (`#461`) and `.xlsx` data-driven runs (`#462`) pass within the `<= 30 MB` bundle budget (`R12.1`).

### 5B - Vertical Field Editor, Signatures & Web Migration
- **Theme:** signature-matching differentiators, lossless JSON Vertical Field Editor, and two-way Katalon/Selenium Web migration.
- **API Epics (`module:api`):** `E28` (Vertical Field Editor — lossless JSON CST), `E29` (Signature Generation core + BI SNAP presets), `E30` (Signature Verification & Diff core).
- **Existing Open `noj-test` Issues:** `#460` Two-way migration with Katalon & Selenium (`module:web`, builds on `#461` & `#462`).
- **Entry / Gate Decisions:**
  - Fase 5A exit; resolved `OQ-1B-1` (both BI SNAP asymmetric RSA-SHA256 & symmetric HMAC-SHA512 presets) and `OQ-1B-2` recorded.
  - `E28` `spike` + `decision`: screen-reader accessibility testing method for a 10k-node virtual tree (Nodra OP-22).
  - `E29` `decision`: verify exact BI SNAP canonical string templates before shipping presets (Nodra OP-7).
  - `#460`: confirm whether Selenium users primarily need `.side` export only or Python/Java WebDriver import before building step 4.
- **Exit:**
  - Vertical Field Editor edits JSON via lossless CST token patches preserving unedited bytes, number literals, and duplicate keys (`AD1`), meeting the 1,000-field render budget (`AR12.6`).
  - Signature Generation supports HMAC, RSA, transformation pipelines, custom builders, and verified BI SNAP presets (`AD6`); Signature Verification & Diff compares expected vs actual per component/character and probes variants without exposing secrets (`AD7`).
  - Two-way Katalon/Selenium migration (`#460`) completes with documented mapping coverage.

### 6A - API Automation, CLI & Import/Export
- **Theme:** automated collection execution, QuickJS API scripting, `noj-cli api`, Web-API step integration, and Postman/OpenAPI/cURL migration.
- **API Epics (`module:api`):** `E31` (API Scripting & Assertions in QuickJS + `pm.*` subset), `E32` (Collection Runner & Web-API Step Integration), `E33` (Headless CLI `noj-cli api`), `E34` (Import, Export & cURL core), `E29` (Fase `6A` JWT HS/RS signing & no-code form story, `AR6.17`/`AR14.13`), plus Fase `6A` cross-cutting stories in `E24`/`E27` (script inheritance, drag-to-import).
- **Existing Open `noj-test` Issues:** none (reuses `#462` `.xlsx` data engine in `E32`).
- **Entry / Gate Decisions:**
  - Fase 5B exit; resolved `OQ-2-1` (QuickJS only; no Node `node:vm` Developer mode) and `OQ-2-3` (6A/6B split) recorded.
  - `E31` `decision`: freeze supported `pm.*` compatibility subset from real team Postman scripts (Nodra OP-5).
- **Exit:**
  - Pre-request/post-response scripts and assertions run in the QuickJS sandbox with explicit import warnings for unsupported `pm.*` calls (`AD8`).
  - Collection Runner executes data-driven (CSV/JSON/Excel `#462`) runs with identical results in GUI and `noj-cli api` (`AD9`), and Web tests can invoke saved API requests as steps (`OQ-1A-3`).
  - Postman, OpenAPI/Swagger, and cURL import/export work with secret scanning before export (`AD4`).

### 6B - API Catalog, Auto-Test & Sync Skill
- **Theme:** developer-to-QA handoff package, schema-driven Auto-Test & reports, and AI agent Catalog Sync Skill.
- **API Epics (`module:api`):** `E35` (API Catalog & Handoff Package), `E36` (Auto-Test & Catalog Report), `E37` (Catalog Sync Skill in `skills/noj-test` + `skill install` `AR26.12`).
- **Existing Open `noj-test` Issues:** none.
- **Entry / Gate Decisions:**
  - Fase 6A exit; resolved `OQ-2-2` (Sync Skill tested on `Claude Code`, `Codex`, `Cursor`, `OMP`, `OpenCode`) recorded.
  - `E35` `decision`: freeze `catalog.v1.json` open JSON Schema (`AD15`, Nodra OP-18).
  - `E36` `decision`: approve non-destructive injection-like negative test string list (Nodra OP-15).
  - `E37` `decision`: freeze JSON Schema breaking-change detection subset (Nodra OP-21).
- **Exit:**
  - Read-only developer `catalog/` layer and surviving QA overlay round-trip without secrets (`AD13`, `AD15`).
  - Auto-Test runs happy and schema-generated negative cases following the `AD14` oracle precedence and records expectation provenance per case.
  - `api-catalog-sync` skill installs via `noj-cli` (`AR26.12`) and updates catalogs without clobbering QA overlays across target agent harnesses.

### 7 - Network Resilience, Auth Extensions & Mobile Web
- **Theme:** corporate networking (cookies, proxy/PAC, client certificates, NTLM), advanced signature/auth schemes, stateful catalog runs, and Tier 1 Android Mobile Web testing.
- **API Epics (`module:api`):** `E38` (Cookies, Proxy with QuickJS PAC + OS proxy detection `AR12.13`, & Certificates), `E19` (min-TLS & certificate pinning), `E26` (OAuth 2.0 extensions, Digest, Windows SSPI NTLM), `E29`/`E30` (JWT ES, OAuth 1.0a, AWS SigV4, Hawk, ECDSA/RSA-PSS/Ed25519, ASAP/EdgeGrid, response verification), `E31`/`E32` (cookie jar & proxy runner hooks), `E35`–`E37` (stateful ordering & AI code-inference review flow).
- **Existing Open `noj-test` Issues:** `#457` `E17` Mobile testing epic (`module:mobile`); `#458` `E17-S01` Android Mobile Web via ADB-forwarded CDP (`module:mobile`).
- **Entry / Gate Decisions:**
  - Fase 6B exit; resolved `OQ-3-1` (HTTP/3 out of scope; PAC in QuickJS; Windows NTLM via `windows-rs` SSPI; per-endpoint cleanup hook) and `ADR-0017` Tier 1 recorded.
  - `E38` `spike` + `decision`: QuickJS PAC evaluation limits and explicit warning for `dnsResolve`/`myIpAddress` (Nodra OP-6).
  - `E26` `spike`: Windows SSPI NTLM handshake verification via `windows-rs`.
- **Exit:**
  - Corporate proxy (manual, OS-detected `AR12.13`, QuickJS PAC), mTLS client certs, certificate pinning, cookie jar, and Windows SSPI NTLM work in GUI, runner, and CLI.
  - Advanced signature schemes and response signature verification pass golden vectors.
  - Android Mobile Web tests run over ADB-forwarded CDP (`#458`, `ADR-0017` Tier 1).

### 8 - Code Snippets, Git Workflows, Enterprise Packaging & Mobile Native
- **Theme:** team portability (snippets, Git merge driver, Insomnia/Bruno `.bru`/HAR), enterprise distribution, and Tier 2 native/hybrid mobile testing.
- **API Epics (`module:api`):** `E39` (Code Snippet Generator), `E23` (Git CLI UI & deterministic YAML field-level merge driver), `E34` (Insomnia, Bruno `.bru`, HAR import/export), `E18` (offline signed local-file update `AR26.6`, in-app release notes `AR26.7`, enterprise silent install & admin policy `AR26.11`).
- **Existing Open `noj-test` Issues:** `#459` `E17-S02` Native & hybrid mobile testing via loopback Appium WebDriver & inspector recorder (`module:mobile`).
- **Entry / Gate Decisions:**
  - Fase 7 exit; resolved `OQ-4-1` (local `git` CLI + YAML field-level merge driver) and `ADR-0017` Tier 2 (`MobileDriver` port & `scrcpy`/MJPEG preview) recorded.
- **Exit:**
  - Code snippets generate deterministic runnable code with secrets masked (`AR20`).
  - Git UI and YAML field-level merge driver handle concurrent collection edits cleanly; Insomnia, `.bru`, and HAR round-trip without silent data loss.
  - Enterprise silent install, admin policy file, offline signed updates, and release notes are verified (`AR26.6`, `AR26.7`, `AR26.11`).
  - Native/hybrid mobile testing runs over loopback Appium WebDriver with inspector recording (`#459`, `ADR-0017` Tier 2).

### 9 - Additional Protocols & Local Mock Server
- **Theme:** protocols beyond plain HTTP and offline local mocking inside the same `<= 30 MB` binary budget.
- **API Epics (`module:api`):** `E40` (GraphQL, WebSocket, SSE, gRPC via `tonic` & `tokio-tungstenite`), `E41` (Local Mock Server via `hyper`).
- **Existing Open `noj-test` Issues:** none.
- **Entry / Gate Decisions:**
  - Fase 8 exit; resolved `OQ-5-1` (built-in protocols + mock server, gated by `scripts/check-bundle-size.mjs`) recorded.
  - Bundle-size gate check in `E40`/`E41` before adding protocol dependencies.
- **Exit:**
  - GraphQL, WebSocket, SSE, and gRPC requests execute through `noj-http` and share workspace variables, secrets, and history (`AR21`).
  - Local Mock Server serves deterministic responses from workspace/catalog fixtures on loopback only (`AR22`).
  - NSIS installer and portable ZIP remain `<= 30 MB` (`R12.1`, `scripts/check-bundle-size.mjs`) and `scripts/check-network-surface.mjs` passes.

## Resolved Open Questions (`OQ-00`–`OQ-5-1`)

Owner-approved decisions governing Fase `5A`–`9` (full architectural rationale in [ADR-0018](../architecture/adr/0018-api-module-and-modular-installer.md)):

| ID | Owner Decision | Retained `decision`/`spike` Gate |
|---|---|---|
| `OQ-00` | Full transformation of all 24 API epics (`E18`–`E41`), published to GitHub | None |
| `OQ-01` | IDs `E18`–`E41`, labels `epic`/`story`/`task` + `module:*` + `priority:P*`, Milestones `Fase 5A`–`9`; Nodra source untouched | None |
| `OQ-1A-1` | NSIS writes `modules.json` (changeable via re-run or Settings); portable ZIP defaults both on; `noj-cli` honors config with override | None |
| `OQ-1A-2` | Native API format = deterministic YAML (`serde-saphyr`) in `collections/`; `.bru` via Import/Export | None |
| `OQ-1A-3` | Fase 5A shares Env/Secrets/History; Web-to-API step integration ships in Fase 6A (`E32`) | None |
| `OQ-1A-4` | Desktop Tauri + `noj-cli` only; no web mode / Fastify local agent | None |
| `OQ-1A-5` | `noj-http` uses raw socket HTTP/1.1 (`tokio` + `rustls`) + `h2` for `AD2`/`AD2a` byte-exact fidelity | `E19` HTTP/1.1 wire + TLS spike |
| `OQ-1B-1` | Include both BI SNAP presets (RSA-SHA256 token + HMAC-SHA512 transactional) | `E29` BI SNAP template verification |
| `OQ-1B-2` | Keep 10k-node virtual-tree screen-reader a11y spike (OP-22); drop user study (OP-9) | `E28` virtual-tree a11y spike/decision |
| `OQ-2-1` | QuickJS sandbox only (`noj.*` + `pm.*` subset); no Node `node:vm` Developer mode | `E31` `pm.*` subset decision |
| `OQ-2-2` | Sync Skill verified on `Claude Code`, `Codex`, `Cursor`, `OMP`, `OpenCode` | `E35` (`catalog.v1.json`), `E36` (strings), `E37` (breaking-change subset) |
| `OQ-2-3` | Split Fase 6 into `Fase 6A` (Automation/CLI/Import-Export) and `Fase 6B` (Catalog/Auto-Test/Sync Skill) | None |
| `OQ-3-1` | HTTP/3 out of scope; QuickJS PAC; Windows SSPI NTLM (`windows-rs`); per-endpoint cleanup hook | `E38` PAC spike/decision; `E26` SSPI NTLM spike |
| `OQ-4-1` | Local `git` CLI + deterministic YAML field-level merge driver | None |
| `OQ-5-1` | GraphQL/WS/SSE/gRPC + Local Mock built-in, gated by `<= 30 MB` bundle check | `E40`/`E41` bundle-size gate |

## Critical path

- **Completed Web track (`Fase 0`–`4`):** `E00` (sign-off) -> `E01` -> `E02` -> `E03` (needs `E04`) -> `E08` secrets -> `E06` -> `E05` (with `E16`) -> `E15` (1B) -> `E08` rest -> `E09` -> `E10` -> `E15` (reference suite pass rate). `E07` (1A stories) and `E14` ran beside `E03`; `E12` followed `E06` in Fase 3.
- **Unified API + Mobile + Web track (`Fase 5A`–`9`):** `E18` (modular installer + `noj-http` port) -> `E19` + `E22` + `E23` + `E25` (parallel) -> `E20` + `E21` + `E24` + `E26` + `E27` -> `E28` -> `E29` -> `E30` -> `E31` -> `E32` (reuses `#462`) -> `E33` + `E34` -> `E35` -> `E36` + `E37` -> `E38` + `E17` (`#457`/`#458`) -> `E39` + `E17-S02` (`#459`) -> `E40` + `E41`.

Cross-cutting order rules:
- Web: driver port and engine before recorder; locators before recorder and healing; secrets before recording of login forms; `#461` & `#462` before `#460`.
- API: `noj-http` port and modular shell (`E18`) before HTTP engine (`E19`) and storage deltas (`E22`/`E23`/`E25`); JSON CST (`E28`) and auth/variables (`E22`/`E26`) before signatures (`E29`/`E30`); QuickJS scripting (`E31`) before Collection Runner (`E32`) and CLI (`E33`); catalog (`E35`) before Auto-Test (`E36`) and Sync Skill (`E37`).

## Rules

- Decision and spike tasks (labels `decision`, `spike`) gate the stories that depend on them: OP-2 gated Fase 0; OP-7/OP-9 gated 1B; OP-5 gated Fase 2; OP-4/OP-6/OP-8 gated Fase 3; the retained Fase `5A`–`9` gates above block their respective phase stories until recorded.
- Fase 0 code is throwaway; production code started in E01 after the sign-off record existed.
- Every task obeys `dependency.fase <= dependent.fase` across milestones and Project #3.
- The roadmap changes only through the planning docs.
