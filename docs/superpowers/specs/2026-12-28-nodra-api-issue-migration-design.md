# Design: Migrating Nodra API Backlog, Modular Installer & Unified Roadmap for `noj-test`

**Date:** 2026-12-28  
**Status:** Approved (2026-12-28)  
**Target repo:** `soluix-briyantama/noj-test` (local `C:/Users/solui/nodra-webtest`, v0.1.5)  
**Source repo (read-only):** `soluixdeveloper/Nodra` (`C:/Users/solui/nodra-workspace/nodra` and `C:/Users/solui/nodra-workspace/nodra-planning/backlog/E00..E25.json`)

---

## 1. Intent & Why

The owner wants to add full Nodra-grade API testing capabilities directly into **Nodra - NOJ Test (`noj-test`)** rather than maintaining a separate Electron/Bruno fork (`Nodra`). `noj-test` already ships a fast, compact (~3.3 MB NSIS installer), offline-first Rust + Tauri 2 + Svelte 5 desktop app and headless CLI (`noj-cli`) with Web UI testing completed through Fase 0–4 (`E00`–`E16`) and six open enhancement/mobile issues (`#457`–`#462`).

Two additional product requirements shape this migration:
1. **Modular installation (Option A):** At installation time, users must be able to choose **NOJ Web Test**, **NOJ API Test**, or **both**, inside one unified application.
2. **Unified release roadmap:** The migrated Nodra API epics (`E18`–`E41`) and the currently open `noj-test` issues (`#457`–`#462`: Mobile `E17`, Two-way Katalon/Selenium migration, Optional/conditional steps, Excel `.xlsx` data-driven runs) must live together in one coherent, sequential milestone roadmap (`Fase 5A` through `Fase 9`, continuing after completed Web `Fase 0`–`4`).

No product runtime code (Rust/Svelte/NSIS implementation of `E18`–`E41` or `#457`–`#462`) is built in this migration task—the deliverable is the complete, verified documentation set, adapted 3-level backlog JSONs, validation/publishing tooling, published GitHub issues (`E18`–`E41`), and milestone/label assignment on existing open issues (`#457`–`#462`).

---

## 2. Goals, Non-Goals & Anti-Goals

### Goals
1. **Modular unified desktop product (Option A):** Define the architecture and `E18` backlog for a single `Nodra - NOJ Test` desktop binary and `noj-cli` where the NSIS installer lets the user choose **NOJ Web Test**, **NOJ API Test**, or **both**, writing module activation config (`modules.json`) and sharing workspace, environments, secrets, SQLite history, QuickJS sandbox, and auto-updater.
2. **Full Nodra API capability parity on `noj-test`'s stack:** Preserve every business capability from Nodra (byte-exact HTTP/1.1 + HTTP/2 engine, Request Builder + lossless JSON CST, Response Viewer with streaming/spool/charset, Collections & History, Vertical Field Editor, Signature Generation, Signature Verification & Diff, Authentication, QuickJS Scripting & `pm.*` subset, Collection Runner, `noj-cli api`, Import/Export & cURL, API Catalog & Handoff Package, Auto-Test & Catalog Report, Catalog Sync Skill, Cookies/Proxy/Certificates, Code Snippet Generator, GraphQL/WebSocket/SSE/gRPC, Local Mock Server), re-targeted to `noj-test`'s Rust + Tauri 2 + Svelte 5 clean architecture.
3. **Full 3-level GitHub tracker (`Epic → Story → Task`):** Publish adapted issues to `soluix-briyantama/noj-test` as `E18`–`E41` (`[E##]`, `[E##-S##]`, `[E##-S##-T##]`), with native GitHub sub-issues, blocked-by dependency links, module/priority labels, and unified milestones.
4. **Unified roadmap integrating existing open issues (`#457`–`#462`):** Assign milestones and module labels (`module:web`, `module:shared`, `module:mobile`) to `#457`–`#462` without rewriting their issue bodies or creating duplicates, and include them in `docs/planning/implementation-roadmap.md` and `docs/planning/epic-breakdown.md`.
5. **Zero ambiguity at every phase gate:** Record all owner-approved Open Questions (`OQ-00` through `OQ-5-1`) and carry forward only the genuinely open `decision` and `spike` tasks inside the phases they gate.

### Non-Goals
- Implementing Rust/Svelte/NSIS runtime code for `E18`–`E41` or `#457`–`#462`.
- Modifying, closing, or tagging issues in `soluixdeveloper/Nodra` or `soluix-briyantama/nodra` (strictly read-only source).
- Rewriting or replacing existing open issues `#457`–`#462` (only add milestone + module label metadata; keep their existing numbers, titles, and bodies intact).
- Bringing back Electron, Bruno fork code, Node.js runtime (`node:vm` Developer mode), or Fastify web-mode local agent.
- Supporting HTTP/3 (QUIC) (explicitly out of scope per `OQ-3-1`).

### Anti-Goals (Failure even if issues exist)
- **Electron/Node leakage:** Any migrated issue still referencing `packages/core/*`, `packages/app-ui`, `host-electron`, `host-agent`, `bruno-*`, `ipcRenderer`, `better-sqlite3`, `node:net`, `node:vm`, or `vitest` for Rust domain code.
- **Duplicate foundation work:** Re-filing issues for capabilities `noj-test` already built (YAML atomic workspace, OS keyring store, QuickJS base sandbox, updater, base CLI binary) instead of scoping them as deltas.
- **Layer violations:** Tasks directing code to crates that violate `docs/architecture/clean-architecture.md` `CA-§2` (e.g., putting `tokio`/IO in `noj-core`, or letting `noj-cli` depend on `tauri`).
- **Orphaned/broken tracker state:** Duplicate GitHub issues, broken `dependsOn` IDs, dependency cycles, missing parent sub-issue / blocked-by links, or open issues left unassigned to any unified milestone.

---

## 3. Constraints

All migrated specs and tasks must obey existing `noj-test` engineering constraints:
- **Stack:** Rust 1.100.1 workspace, Tauri 2.13.1, Svelte 5.61.1 (runes) + TypeScript + Vite, SQLite (`rusqlite`, WAL, `PRAGMA user_version`), YAML via `serde-saphyr` preserving unknown keys (`ADR-0010`), IPC DTOs generated with `ts-rs` (`ADR-0011`), edit commands in `noj-core` (`ADR-0012`).
- **Clean architecture (`CA-§1`, `CA-§2`, `scripts/check-crate-graph.mjs`):**
  - `noj-core` is pure: zero `tokio`, `std::fs`, `rusqlite`, `keyring`, or network IO.
  - `noj-engine` sees outbound adapters through their `port` modules only.
  - Outbound adapters never import each other or `noj-engine`.
  - `noj-cli` never depends on `tauri` or any WebView crate.
  - `ui/` reaches Rust only through typed Tauri IPC commands (`src-tauri/capabilities/default.json` exposes no `fs`, `shell`, `http`, `websocket`, `dialog`, or `updater` plugin permissions).
- **Network surface audit (`scripts/check-network-surface.mjs`):** Today `check-network-surface.mjs` bans `reqwest`, `hyper`, `ureq`, `rustls`, `native-tls`, and `tauri-plugin-updater` from `noj-core`, `noj-store`, `noj-engine`, `noj-driver`, and `noj-cli`, restricts `tauri-plugin-updater` to `src-tauri/src/{update,main}.rs`, and bans `connect-src`/`http:`/`https:`/`ws:`/`unsafe-eval` in `tauri.conf.json` CSP. Adding `noj-http` requires updating this audit in `E18` so that:
  - UI capabilities & CSP remain strictly zero-network.
  - `noj-core`, `noj-store`, and `noj-driver` stay strictly free of HTTP/TLS/updater crates.
  - Only `noj-http` (user-triggered API traffic) and `src-tauri/src/update.rs` (opt-in updater) carry TLS/HTTP transport crates; `tauri-plugin-updater` stays confined to `update.rs`/`main.rs`.
  - `ADR-0018` keeps `noj-engine` free of direct TLS/HTTP adapter coupling (via `noj-http::port` isolation + `clippy.toml` `disallowed-types` matching `noj-driver::port`, and `check-network-surface.mjs` explicitly scoping the transport-crate allowlist to `noj-http`).
- **Lints & safety:** `unsafe_code = "forbid"`, Clippy denies `unwrap_used`, `expect_used`, `dbg_macro`, `todo`, `unimplemented`, `print_stdout`, `print_stderr`, `await_holding_lock`, `await_holding_refcell_ref`.
- **Installer size budget (`R12.1`):** NSIS installer and portable ZIP each `<= 30 MB` (`scripts/check-bundle-size.mjs`). No bundled browser, no bundled Node.js runtime.
- **Product naming (`ui/src/lib/product.ts`, `ui/index.html`, `tauri.conf.json`, `ui/src/lib/product.test.ts`):** Canonical product name remains `Nodra - NOJ Test`.
- **GitHub repo & Project #3 limits (`soluix-briyantama/noj-test`):**
  - Repository GraphQL ID: `R_kgDOWUwGHw`.
  - Active GitHub Project #3 (`nodra-webtest`, ID `PVT_kwHODcSRws4Bv-F5`, currently 448 items covering `E00`–`E16` and `#457`–`#459`) with `Status` (`Todo`, `In Progress`, `Done`) and `Fase` (`0`, `1A`, `1B`, `2`, `3`, `4`) single-select fields, plus `Parent issue`, `Sub-issues progress`, and `Milestone`.
  - Available GitHub Issue Types: `Feature`, `Task`, `Bug` (Epics and Stories use `Feature` + labels `epic`/`story`; Tasks use `Task` + label `task`).
  - Existing labels: `epic`, `story`, `task`, `decision`, `spike`, `fase:0`..`fase:4`, `enhancement`, `bug`, etc.
  - Rate-limit safety: ~600–750 issue creations + sub-issue + blocked-by + milestone + Project #3 item/field mutations (batched `<= 5` items per GraphQL call) require backoff and resumable checkpointing (`state.json`).
- **Documentation language:** English for all docs, ADRs, and GitHub issues (preserving existing Indonesian `docs/engineering/testing-guide.md` and `docs/planning/implementation-plan.md`).

---

## 4. Approaches Considered

### Approach 1 — Full Architecture-Grounded Transformation + Publish All Epics *(Chosen)*
1. Establish target architecture and unified roadmap in `noj-test` docs first (`ADR-0018`, `clean-architecture.md`, `requirements-api.md`, `epic-breakdown.md`, `implementation-roadmap.md`, `github-workflow.md`).
2. Transform all 26 Nodra backlog JSONs into 24 `noj-test` API epics (`E18`–`E41`, 3-level `Epic → Story → Task`): author `E18` (API Foundation & Modular Installer) fresh, drop Electron/Bruno-only items, trim overlapping epics (Variables, Workspace, Secrets, UX, Scripting, CLI) to deltas, rewrite every task's scope/target crate/acceptance criteria/tests to Rust/Tauri/Svelte, and remap all `dependsOn` links cleanly.
3. Run automated structural + leak validation (`validate.mjs`) and dry-run review, then publish all `E18`–`E41` issues to `soluix-briyantama/noj-test` via an idempotent, resumable publisher (`publish.mjs`), assign unified milestones & module labels to existing open issues `#457`–`#462`, and verify the live tracker (`verify.mjs`).

- **Trade-offs:** Highest upfront transformation effort across 24 JSON files, but guarantees zero Electron/Node leakage, 100% alignment with `CA-§2`, and complete backlog availability on GitHub immediately.

### Approach 2 — Full Transformation, Staged GitHub Publish (Fase 5A + 5B First)
- Same architecture and 24-epic JSON transformation as Approach 1, but publish only Fase 5A + 5B (~13 epics) now and hold Fase 6A–9 in validated JSON until Fase 5B finishes.
- **Trade-offs:** Keeps GitHub Issues quieter early on and makes late-phase edits cheaper; rejected because the owner wants the full Nodra backlog migrated into `noj-test` GitHub Issues now.

### Approach 3 — Mechanical Rule-Based Conversion + Manual E18 Only
- Hand-write only `E18`; run regex path/keyword replacements across Nodra's remaining JSONs and publish immediately.
- **Trade-offs:** Fastest, but high risk of leaking Node/Electron assumptions, duplicating existing `noj-test` features (QuickJS, OS keyring, SQLite, updater), and violating `CA-§2` crate boundaries. Rejected.

**Why Approach 1 was chosen:** The owner explicitly selected Approach 1 so all Nodra capabilities are faithfully, cleanly, and completely represented in `noj-test`'s GitHub tracker without carrying forward Electron/Node tech debt.

---

## 5. Decided Architecture & Product Behavior

### 5.1 Modular Unified App & NSIS Installer (Option A — Owner Decided)
- **Single binary & updater:** One `noj-test.exe` (Tauri GUI) and one `noj-cli.exe` (headless CLI), one release pipeline, one `latest.json` updater feed.
- **NSIS component selector (`src-tauri/windows/`):** Custom NSIS components page during interactive install offering two checkboxes (at least one required, both checked by default):
  - `[x] NOJ Web Test` (browser UI recording, step editor, CDP/WebDriver execution)
  - `[x] NOJ API Test` (HTTP/API workbench, collections, signatures, catalog, mock)
- **Activation config (`modules.json`):** Written by the installer into `$INSTDIR/modules.json` (e.g. `{"web": true, "api": true}`), with optional user override stored in `app-settings.json` under `app_data_dir`:
  - **Portable ZIP** ships with no restriction (default both `web: true, api: true`).
  - **Re-enabling / changing modules post-install** works either by re-running the installer or toggling installed modules in Settings (owner-approved `OQ-1A-1`).
  - **UI behavior:** Only Web enabled → existing Web UI with zero API clutter; only API enabled → API workbench directly with zero Web clutter; both enabled → top-level Web / API mode switcher in one window sharing workspace, environments, secrets, and history.
  - **FFmpeg prompt in `hooks.nsh`:** Only prompted when **NOJ Web Test** is selected (API-only installs do not need FFmpeg).
  - **`noj-cli` behavior:** Reads active module config by default and supports explicit invocation/override flags so CI pipelines using standalone `noj-cli.exe` work without GUI installer state.

### 5.2 Target Rust Workspace & Crate Layering (`CA-§1` / `CA-§2` Extension)
Add **one** new outbound adapter crate, **`noj-http`**, symmetric with `noj-driver`, keeping `scripts/check-crate-graph.mjs` strictly acyclic and layered:

```mermaid
flowchart TB
  ui["ui (Svelte 5, TS: shared shell + web/ + api/)"] -- "Tauri IPC (ts-rs)" --> tauri["src-tauri (GUI host + modules.json)"]
  tauri --> engine
  tauri --> store
  tauri --> driver
  tauri --> http
  cli["noj-cli (web + api subcommands)"] --> engine
  cli --> store
  cli --> driver
  cli --> http
  engine["noj-engine (Web run loop + API runner, QuickJS, signatures, auto-test)"] --> core
  engine -- "BrowserDriver port only" --> driver
  engine -- "HttpEngine port only" --> http
  driver["noj-driver (CDP + WebDriver)"] --> core
  http["noj-http (port + raw HTTP/1.1, h2, TLS/mTLS, proxy, WS/SSE/gRPC, mock)"] --> core
  store["noj-store (YAML tests + collections + catalog, SQLite, keyring, spool)"] --> core
  core["noj-core (pure Web + API domain, lossless JSON CST, signatures, edit cmds, ports)"]
```

Allowed import rules added to `CA-§2` and `scripts/check-crate-graph.mjs`:
- `noj-http` → `["noj-core"]` (never `noj-store`, `noj-driver`, `noj-engine`, or `tauri`).
- `noj-engine` → `["noj-core", "noj-driver", "noj-http"]` (`noj-http::port` only, enforced via `clippy.toml` `disallowed-types`/`disallowed-methods`, matching `noj-driver::port`).
- `noj-cli` and `noj-test` (`src-tauri`) → add `noj-http` as an allowed inward dependency.
- `noj-core` remains strictly pure (no `tokio`, `rusqlite`, `keyring`, `std::fs`, or network crates).

### 5.3 Workspace & Storage Integration (Owner-Approved)
- **Single workspace manifest (`noj-test.workspace.yml`):** Extended cleanly (backward-compatible optional sections/dirs) with `collections/` and `catalog/` alongside existing `tests/`, `elements/`, `suites/`, `environments/`, `data/`.
- **Deterministic YAML (`serde-saphyr`):** API collections, folders, requests, and catalog overlays use deterministic YAML preserving unknown keys (`OQ-1A-2`), matching `ADR-0010`. `.bru`, Postman, Insomnia, OpenAPI, HAR, and cURL are supported via Import/Export (`E34`).
- **SQLite (`.noj-test/noj-test.db`):** Extended via sequential `PRAGMA user_version` migrations in `noj-store` for API request history (with FTS5), cookie persistence, response spool metadata, and catalog auto-test run results.
- **Cross-module sharing (`OQ-1A-3`):** Fase 5A shares Environments, OS-keyring Secrets, and SQLite History between Web and API; calling an API request as a step inside a Web Test lands in Fase 6A (`E32`).

### 5.4 Resolved Open Questions & Retained Phase-Gate Decisions
All Open Questions (`OQ-00` through `OQ-5-1`) were explicitly approved by the owner:

| ID | Decision (Owner Approved) | Remaining `decision`/`spike` Task (if any) |
|---|---|---|
| OQ-00 | Approach 1: full transformation of all 24 API epics (`E18`–`E41`), publish all to GitHub | None |
| OQ-01 | IDs `E18`–`E41`, labels `epic`/`story`/`task` + `module:api\|web\|mobile\|shared` + `priority:P0..P3`, unified Milestones `Fase 5A`..`Fase 9`; `soluixdeveloper/Nodra` untouched | None |
| OQ-1A-1 | `modules.json` written by NSIS; changeable via re-run or Settings; portable zip defaults both on; `noj-cli` honors config with flag override | None |
| OQ-1A-2 | Native API collection format = deterministic YAML (`serde-saphyr`) in `collections/` inside `noj-test.workspace.yml`; `.bru` via Import/Export (closes Nodra OP-20) | None |
| OQ-1A-3 | Fase 5A shares Env/Secrets/History; API-request step inside Web Test ships in Fase 6A (`E32`) | None |
| OQ-1A-4 | Drop Nodra web mode / Fastify local agent (`ADR-0004`); keep Desktop Tauri + `noj-cli` only | None |
| OQ-1A-5 | `noj-http` uses raw socket HTTP/1.1 (`tokio` + `rustls`) + `h2` for HTTP/2 to satisfy D2/D2a byte-exact "Raw request as sent" | Spike in `E19` validating HTTP/1.1 byte-exact fidelity + proxy + TLS error sub-causes |
| OQ-1B-1 | Include both BI SNAP presets (asymmetric RSA-SHA256 token + symmetric HMAC-SHA512 transactional) | `decision` task in `E29` verifying exact SNAP spec strings before shipping preset |
| OQ-1B-2 | Keep screen-reader a11y spike for 10k-node virtual tree (Nodra OP-22); drop "is Vertical Field Editor wanted?" user study (OP-9) | `spike` + `decision` task in `E28` for virtual tree a11y testing method |
| OQ-2-1 | Drop Node `node:vm` Developer mode; all API scripts run in existing QuickJS sandbox (`noj.*` + `pm.*` compatibility subset) | `decision` task in `E31` fixing supported `pm.*` subset from real team Postman scripts |
| OQ-2-2 | Catalog Sync Skill tested against `Claude Code`, `Codex`, `Cursor`, `OMP`, `OpenCode` (matching `skills/noj-test`) | `decision` tasks in `E35` (`catalog.v1.json` freeze), `E36` (non-destructive injection-like string list), `E37` (JSON Schema breaking-change subset) |
| OQ-2-3 | Split automation + catalog phases into **`Fase 6A`** (Scripting, Runner, CLI, Import/Export) and **`Fase 6B`** (API Catalog, Auto-Test & Report, Catalog Sync Skill) | None |
| OQ-3-1 | HTTP/3 (QUIC) out of scope; PAC evaluated in QuickJS with explicit warning on `dnsResolve`/`myIpAddress`; Windows NTLM via native SSPI (`windows-rs`); destructive cleanup via per-endpoint hook | `spike` + `decision` in `E38` (PAC sandbox limits) and `spike` in `E26`/Fase 7 (Windows SSPI NTLM) |
| OQ-4-1 | Git integration via local `git` CLI; field-level merge driver adapted for deterministic YAML collection files | None |
| OQ-5-1 | GraphQL/WS/SSE/gRPC (`tonic`, `tokio-tungstenite`) + Local Mock Server (`hyper`) built-in, gated by `scripts/check-bundle-size.mjs` (`<= 30 MB`) | Size gate check in `E40`/`E41` |

*Retained design questions from existing open `noj-test` issues (tracked directly on those issues):*
- `#461` (`Fase 5A`): finalize `when` condition kinds/default timeout, failed `optional` step status, skipped step status, and snippet-export mapping before coding.
- `#462` (`Fase 5A`): weigh Rust `.xlsx` parser crate (`calamine` or equivalent) against the `<= 30 MB` installer size budget.
- `#460` (`Fase 5B`): confirm whether Selenium users primarily need `.side` export only or Python/Java WebDriver import before building step 4.

---

## 6. Unified Release Phases (Integrating Open `noj-test` Issues + Migrated API Epics)

Web UI testing (`E00`–`E16`) completed **Fase 0, 1A, 1B, 2, 3, 4** (shipped in `v0.1.5`). All upcoming work—migrated Nodra API epics (`E18`–`E41`) plus currently open `noj-test` issues (`#457`–`#462`)—continues sequentially from **Fase 5A through Fase 9**:

| Milestone | Theme | API Epics (`module:api`) | Existing Open `noj-test` Issues | Entry / Gate Decisions |
|---|---|---|---|---|
| **Fase 5A** | API Core, Modular Installer & Shared Runner Prep | `E18` API Foundation & Modular Installer, `E19` HTTP Engine (core), `E20` Request Builder, `E21` Response Viewer & Spool/Charset, `E22` API Variables, `E23` API Workspace YAML (core), `E24` Collections & History, `E25` API Secrets & Masking, `E26` Authentication (core), `E27` API Workbench UX & Tabs | **`#461`** Optional & conditional steps (`module:web`); **`#462`** Excel `.xlsx` data-driven runs (`module:shared` — reused by `E32` Collection Runner) | `ADR-0018` accepted; `E19` byte-exact HTTP/1.1 spike; `#461` step-flag semantics & `#462` `.xlsx` crate size check |
| **Fase 5B** | Vertical Field Editor, Signatures & Web Migration | `E28` Vertical Field Editor (JSON CST), `E29` Signature Generation (core + BI SNAP), `E30` Signature Verification & Diff (core) | **`#460`** Two-way migration with Katalon & Selenium (`module:web`, builds on `#461` & `#462`) | `E28` virtual-tree a11y spike/decision (OP-22); `E29` BI SNAP template verification (OP-7); `#460` Selenium `.side` vs code scope |
| **Fase 6A** | API Automation, CLI & Import/Export | `E31` API Scripting & Assertions (QuickJS + `pm.*`), `E32` Collection Runner & Web-API Step Integration, `E33` Headless CLI (`noj-cli api`), `E34` Import, Export & cURL (core), `E29` (JWT HS/RS signing & form story, migrated from Nodra `E11-S08`), plus Fase `6A` cross-cutting stories in `E24`/`E27` (script inheritance, drag-to-import) | — *(reuses `#462` `.xlsx` data engine in `E32`)* | `E31` `pm.*` supported subset decision (OP-5) |
| **Fase 6B** | API Catalog, Auto-Test & Sync Skill | `E35` API Catalog & Handoff Package, `E36` Auto-Test & Catalog Report, `E37` Catalog Sync Skill (`skills/noj-test`) | — | `E35` `catalog.v1.json` freeze (OP-18); `E36` injection-like string policy (OP-15); `E37` JSON Schema breaking-change subset (OP-21) |
| **Fase 7** | Network Resilience, Auth Extensions & Mobile Web | `E38` Cookies, Proxy (QuickJS PAC + OS proxy detection `AR12.13`) & Certificates, `E19` (min-TLS & pinning), `E26` (Windows SSPI NTLM), `E29`/`E30` (ASAP/EdgeGrid & response verification), `E31`/`E32` (cookie jar & proxy runner hooks), `E35`–`E37` (stateful ordering & AI inference review flow) | **`#457`** `E17` Mobile testing epic (`module:mobile`), **`#458`** `E17-S01` Android Mobile Web via ADB-forwarded CDP (`module:mobile`) | `E38` PAC sandbox limits spike/decision (OP-6); `E26` SSPI NTLM spike; `ADR-0017` Tier 1 |
| **Fase 8** | Code Snippets, Git Workflows, Enterprise Packaging & Mobile Native | `E39` Code Snippet Generator, `E23` (Git CLI UI & YAML field-level merge driver), `E34` (Insomnia/Bruno `.bru`/HAR import-export), `E18` (offline signed local-file update `AR26.6`, in-app release notes `AR26.7`, enterprise silent install & admin policy `AR26.11`) | **`#459`** `E17-S02` Native & hybrid mobile testing via loopback Appium WebDriver & inspector recorder (`module:mobile`) | `ADR-0017` Tier 2 (`MobileDriver` port & `scrcpy`/MJPEG preview) |
| **Fase 9** | Additional Protocols & Local Mock Server | `E40` Additional Protocols (GraphQL, WebSocket, SSE, gRPC), `E41` Local Mock Server | — | `R12.1` `<= 30 MB` bundle size gate (`scripts/check-bundle-size.mjs`) |

---

## 7. Complete Epic Mapping (`Nodra E00..E25` → `noj-test E18..E41`)

All 26 Nodra epics are accounted for across 24 `noj-test` epics (`E18`–`E41`). Every dependency points strictly to a lower epic ID (guaranteed DAG).

| New ID | Old Nodra ID(s) | Epic Title | Mode | Earliest Fase | Priority | Target Crates / Paths | Depends On |
|---|---|---|---|---|---|---|---|
| `E18` | *New* (replaces E00, parts of E01 & E25) | API Foundation, Modular Installer & Mode Switcher | New | `5A` | P0 | `noj-core`, `noj-http`, `src-tauri`, `src-tauri/windows`, `ui`, `noj-cli`, `scripts/` | — |
| `E19` | E02 (+ E01 cancel/stream budgets) | Native HTTP Engine & Request Settings | Port | `5A` | P0 | `noj-core`, `noj-http`, `noj-engine` | E18 |
| `E20` | E03 | Request Builder & Body Formats | Port | `5A` | P0 | `noj-core`, `src-tauri`, `ui` | E18, E19 |
| `E21` | E04 (+ E01 spool/charset/large viewer) | Response Viewer & Large Response Handling | Port | `5A` | P0 | `noj-core`, `noj-http`, `noj-store`, `src-tauri`, `ui` | E19 |
| `E22` | E05 | API Variables & Scope Extensions | Delta on E08 | `5A` | P0 | `noj-core`, `noj-store`, `noj-engine`, `ui` | E18 |
| `E23` | E07 | API Workspace Collections & Git Merge Support | Delta on E01 | `5A` | P0 | `noj-core`, `noj-store`, `src-tauri` | E18 |
| `E24` | E06 | Collections & Request History | Port | `5A` | P0 | `noj-core`, `noj-store`, `src-tauri`, `ui` | E23 |
| `E25` | E08 | API Secrets, Masking & Offline Security | Delta on E08/E14 | `5A` | P0 | `noj-core`, `noj-store`, `noj-engine`, `scripts/` | E18 |
| `E26` | E13 | Authentication | Port | `5A` | P0 | `noj-core`, `noj-http`, `noj-engine`, `src-tauri`, `ui` | E22, E25 |
| `E27` | E09 | API Workbench UX, Tabs & Accessibility | Delta + Port | `5A` | P1 | `ui`, `src-tauri` | E18 |
| `E28` | E10 | Vertical Field Editor | Port | `5B` | P0 | `noj-core`, `src-tauri`, `ui` | E20 |
| `E29` | E11 | Signature Generation | Port | `5B` | P0 | `noj-core`, `noj-engine`, `src-tauri`, `ui` | E22, E26, E28 |
| `E30` | E12 | Signature Verification & Diff | Port | `5B` | P0 | `noj-core`, `noj-engine`, `src-tauri`, `ui` | E29, E24 |
| `E31` | E14 | API Scripting & Assertions (QuickJS) | Delta on E13 | `6A` | P1 | `noj-core`, `noj-engine`, `ui` | E22, E25, E19 |
| `E32` | E15 | Collection Runner & Web-API Step Integration | Port + Extend | `6A` | P1 | `noj-core`, `noj-engine`, `noj-store`, `src-tauri`, `ui` | E31, E24 |
| `E33` | E16 | Headless CLI (`noj-cli api`) | Delta on E10 | `6A` | P1 | `noj-cli`, `noj-engine` | E32, E18 |
| `E34` | E17 | Import, Export & cURL | Port | `6A` | P1 | `noj-core`, `noj-store`, `src-tauri`, `ui` | E23, E20 |
| `E35` | E18 | API Catalog & Handoff Package | Port | `6B` | P1 | `noj-core`, `noj-store`, `src-tauri`, `ui` | E23, E34 |
| `E36` | E19 | Auto-Test & Catalog Report | Port | `6B` | P1 | `noj-core`, `noj-engine`, `noj-store`, `src-tauri`, `ui` | E32, E35 |
| `E37` | E20 | Catalog Sync Skill | Port | `6B` | P1 | `noj-cli`, `noj-core`, `skills/noj-test` | E33, E35 |
| `E38` | E21 | Cookies, Proxy & Certificates | Port | `7` | P2 | `noj-core`, `noj-http`, `noj-store`, `noj-engine`, `ui` | E19 |
| `E39` | E22 | Code Snippet Generator | Port | `8` | P2 | `noj-core`, `src-tauri`, `ui` | E34 |
| `E40` | E23 | Additional Protocols (GraphQL, WebSocket, SSE, gRPC) | Port | `9` | P2 | `noj-core`, `noj-http`, `noj-engine`, `src-tauri`, `ui` | E19, E26 |
| `E41` | E24 | Local Mock Server | Port | `9` | P2 | `noj-core`, `noj-http`, `noj-store`, `src-tauri`, `ui` | E18, E24 |

*Per-story phase preservation rule (our call):*
Every surviving story from Nodra keeps its exact mapped phase (`1A→5A`, `1B→5B`, `2→6A` for `E31`–`E34` + `E29` JWT / `2→6B` for `E35`–`E37`, `3→7`, `4→8`, `5→9`) so `dependency.fase <= dependent.fase` holds across all 24 epics without pulling forward later-phase stories. In particular:
- All 14 multi-phase Nodra epics retain their per-story phase splits (`E19`, `E22`, `E23`, `E24`, `E25`, `E26`, `E27`, `E29`, `E30`, `E31`, `E32`, `E34`, `E35`, `E36`, `E37`), plus `E18` spans `5A` (core foundation & modular installer) and `8` (enterprise silent install, admin policy, offline signed update, in-app release notes).
- JWT HS/RS signing & no-code JWT form (Nodra `E11-S08`, `AR6.17`/`AR14.13`) stays owned by `E29` as a Fase `6A` story (matching Nodra ownership).

*Disposition of non-overlapping capabilities from retired Nodra `E01` (`R12`) and `E25` (`R26`) (our call):*
- **Kept & assigned in `requirements-api.md`:**
  - API scale/render budgets (`AR12.1`/`AR12.6`/`AR12.7`: 5 MB JSON render, 1,000-field Vertical Field Editor, 500-request lazy load) → owned by `E21`, `E28`, `E24` respectively (measured on Rust + Tauri host).
  - OS proxy detection (`AR12.13`) → owned by `E38` (Fase `7`).
  - `skill install` CLI command (`AR26.12`) → owned by `E37` (Fase `6B`).
  - Offline signed local-file update (`AR26.6`), in-app release notes (`AR26.7`), enterprise silent install + admin policy file (`AR26.11`) → owned by `E18` (Fase `8` story).
- **Dropped / superseded (excluded from `requirements-api.md`):** Electron/V8 memory floor, Fastify web-mode local agent, Node SEA CLI packaging, and Bruno rebrand/licensing cleanup (`E00`/`E25` base already shipped in `noj-test` `E14`).

---

## 8. GitHub Tracker Contract & Migration Tooling

### 8.1 Issue Format in `soluix-briyantama/noj-test`
- **Titles:** `[E##] Title`, `[E##-S##] Title`, `[E##-S##-T##] Title` (unique, ≤ 80 chars after prefix, tasks verb-first naming target crate or `ui/`).
- **Issue Types (GraphQL):** `Feature` for Epic & Story, `Task` for Task.
- **Labels:**
  - Reuse existing: `epic`, `story`, `task`, `decision`, `spike`.
  - Create if missing: `fase:5a`, `fase:5b`, `fase:6a`, `fase:6b`, `fase:7`, `fase:8`, `fase:9`, `module:api`, `module:web`, `module:mobile`, `module:shared`, `priority:P0`, `priority:P1`, `priority:P2`, `priority:P3`.
- **Milestones (create if missing):** `Fase 5A`, `Fase 5B`, `Fase 6A`, `Fase 6B`, `Fase 7`, `Fase 8`, `Fase 9`.
- **GitHub Project #3 (`nodra-webtest`, `PVT_kwHODcSRws4Bv-F5`) sync *(our call)*:** Keep the active board 100% consistent with `E00`–`E16`:
  - Extend Project #3's `Fase` single-select field options with `5A`, `5B`, `6A`, `6B`, `7`, `8`, `9`.
  - Enroll every migrated issue (`E18`–`E41`) and `#460`–`#462` into Project #3 (`Status = Todo`, `Fase = <fase>`), and set `Fase` on `#457` (`7`), `#458` (`7`), `#459` (`8`).
  - Batch Project V2 field updates `<= 5` items per GraphQL call and track them in `state.json`.
- **Metadata mapping:**
  - Every new API Epic/Story/Task (`E18`–`E41`) gets its Milestone (`Fase *`), label `fase:*`, label `module:api`, `priority:P*`, and Project #3 `Status=Todo` + `Fase`.
  - Existing open issues are updated (labels + milestone + Project #3 fields only, bodies untouched):
    - `#461` → `Fase 5A`, `fase:5a`, `module:web`, Project #3 `Fase=5A`
    - `#462` → `Fase 5A`, `fase:5a`, `module:shared`, Project #3 `Fase=5A`
    - `#460` → `Fase 5B`, `fase:5b`, `module:web`, Project #3 `Fase=5B`
    - `#457` (`E17`) → `Fase 7`, `fase:7`, `module:mobile`, Project #3 `Fase=7`
    - `#458` (`E17-S01`) → `Fase 7`, `fase:7`, `module:mobile`, Project #3 `Fase=7`
    - `#459` (`E17-S02`) → `Fase 8`, `fase:8`, `module:mobile`, Project #3 `Fase=8`
- **Relationships:**
  - Parent/child linked via GitHub GraphQL `addSubIssue`.
  - Dependencies linked via GitHub GraphQL `addBlockedBy` (and echoed in the issue body under `## Dependencies` with `#N` issue refs).
- **Body template:** `ID / Level / Fase / Priority / Parent / Provenance (Migrated from Nodra <old-id>)`, `## Summary`, `## Scope` (exact `crates/noj-*` / `src-tauri/` / `ui/` paths), `## Expected outcome`, `## Requirements` (links into `noj-test` `docs/product/requirements-api.md` / `docs/architecture/adr/0018-...`), `## Acceptance criteria` (checklist), `## Definition of Done` (level DoD + link to `docs/engineering/github-workflow.md#definition-of-done`), `## Dependencies`, `## Children` (for Epic/Story).

### 8.2 Deliverables & File Locations *(Our Call — Owner Can Override)*
1. **Committed inside `C:/Users/solui/nodra-webtest` (`soluix-briyantama/noj-test`):**
   - `docs/architecture/adr/0018-api-module-and-modular-installer.md` (and updated `docs/architecture/adr/README.md`).
   - Updated `docs/architecture/clean-architecture.md` (adding `noj-http` and API module placement across `noj-core`/`noj-engine`/`noj-store`/`noj-cli`/`src-tauri`/`ui`).
   - `docs/product/requirements-api.md` (API requirements tokens `AR1`..`AR29` & binding decisions `AD1`..`AD15` adapted from Nodra's `R*`/`D*`, avoiding collision with Web's existing `R1`..`R18` and `D1`..`D12`).
   - `docs/engineering/github-workflow.md` (3-level issue conventions, labels, unified milestones, DoD anchors for `noj-test`).
   - Updated `docs/planning/epic-breakdown.md` and `docs/planning/implementation-roadmap.md` (adding API Track `E18`–`E41`, integrating `#457`–`#462`, unified Fase 5A–9 gates, and Open Questions log).
   - Updated `docs/README.md` index.
2. **Migration tooling & backlog JSONs outside the app repo (`C:/Users/solui/noj-test-planning/`):**
   - Keeps ~700 KB of backlog JSON, `state.json`, and publish logs out of `noj-test`'s git history (mirroring how `nodra-planning/` stayed beside `nodra/`).
   - Contains `backlog/E18.json`..`E41.json`, `scripts/lib.mjs`, `scripts/validate.mjs`, `scripts/publish.mjs`, `scripts/verify.mjs`, `state.json`, and `logs/`.

### 8.3 Automated Pre-Publish & Post-Publish Gates
Before a single issue is created on GitHub, `validate.mjs` must exit 0 on:
1. Schema, ID format (`E18`..`E41`), unique titles, valid `fase` (`5A`, `5B`, `6A`, `6B`, `7`, `8`, `9`), valid `priority` (`P0`–`P3`).
2. Acyclic topological graph across all parent-child and `dependsOn` edges; zero unresolved IDs.
3. **Zero legacy leakage check:** Fail if any summary/scope/outcome/AC/DoD mentions forbidden Nodra/Electron/Node terms (`bruno`, `electron`, `ipcRenderer`, `better-sqlite3`, `host-electron`, `host-agent`, `fastify`, `packages/core`, `packages/app-ui`, `node:net`, `node:tls`, `node:http2`, `node:vm`, `vitest` for Rust crates, `dependency-cruiser`, `apitester`). *Allowlist:* explicit import/export references to `.bru` / "Bruno collection format" in `E34` and historical "Migrated from Nodra" provenance lines.
4. **Requirement coverage:** Every `AR*`/`AD*` token in `docs/product/requirements-api.md` is owned by an epic and referenced by at least one story.
5. **Crate boundary sanity:** Every task names a valid `noj-test` target (`crates/noj-core`, `crates/noj-http`, `crates/noj-engine`, `crates/noj-store`, `crates/noj-cli`, `src-tauri`, `ui`, `skills/noj-test`, `scripts/`, `docs/`).

After `publish.mjs` finishes (`DONE`), `verify.mjs` queries `soluix-briyantama/noj-test` and asserts:
- Exact issue count matches backlog total; zero duplicate `[E##...]` titles.
- Every migrated issue has expected issue type, labels (`epic`/`story`/`task`, `fase:*`, `module:api`, `priority:P*`), milestone (`Fase 5A`..`Fase 9`), and Project #3 enrollment (`Status=Todo`, `Fase=<fase>`).
- Existing open issues `#457`–`#462` have their unified milestones, `fase:*` + `module:*` labels, and Project #3 `Fase` field applied with bodies preserved.
- Every Story is attached as a sub-issue of its Epic; every Task is attached as a sub-issue of its Story; every `dependsOn` edge exists as a GitHub `blockedBy` link.
- `validate.mjs` also enforces `dependency.fase <= dependent.fase` across all parent-child and `dependsOn` edges.
- `docs/planning/epic-breakdown.md` links every `E18`–`E41` row to its real GitHub `#N` URL.

---

## 9. Left to the Builder

- Exact story and task decomposition inside `E18`–`E41` (preserving all functional acceptance criteria from Nodra's `E02`–`E24` while trimming duplicated foundation work and adapting every test/command to `cargo test`, `vitest`, `check-crate-graph.mjs`, `check-ipc-manifest.mjs`, `check-network-surface.mjs`, and `check-bundle-size.mjs`).
- Rate-limit pacing/backoff tuning in `publish.mjs` (and running `--preflight-only` and `--dry-run` before the real publish).
- Exact requirement token numbering inside `docs/product/requirements-api.md` (recommended `AR1`..`AR29` mirroring Nodra's `R1`..`R29` for 1-to-1 traceability, and `AD1`..`AD15` mirroring `D1`..`D15`).
- Exact file layout inside `C:/Users/solui/noj-test-planning/` and wave-based generation/review of the 24 JSON files.
