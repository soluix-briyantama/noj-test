# Clean Architecture

> **Status:** Proposed 2026-12-15. Crate names are placeholders until OP-1 (product name) resolves. Port signatures and the enforcement tooling are fixed by the owning epic's design (D11).
> Companion to [tech stack](tech-stack.md) and [domain model](domain-model.md). Requirement tokens (R11.4, D7) are defined in [requirements](../product/requirements.md); API module tokens (`AR*`, `AD*`, `ANFR-*`) are defined in [requirements-api](../product/requirements-api.md) and [ADR-0018](adr/0018-api-module-and-modular-installer.md); `CA-§n` refers to a section of this document.

One engine, two front doors, two selectable modules (Web and API; [ADR-0018](adr/0018-api-module-and-modular-installer.md)). Business rules sit in the middle and know nothing about Chrome, raw HTTP sockets, SQLite, the OS credential store, or Tauri. Everything that touches the outside world is behind a port, and only two composition roots decide which adapter fills each port (D2, D7).

---

## CA-§1. Layers

Dependencies point inward. A crate never imports a crate in a layer outside it.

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
  driver["noj-driver (port + CDP + WebDriver adapters)"] --> core
  http["noj-http (port + raw HTTP/1.1, h2, TLS/mTLS, proxy, WS/SSE/gRPC, mock)"] --> core
  store["noj-store (YAML tests + collections + catalog, SQLite, keyring, spool)"] --> core
  core["noj-core (pure Web + API domain, lossless JSON CST, signatures, edit cmds, ports)"]
```

| Layer | Crate | Owns | Must not contain | Epics |
|---|---|---|---|---|
| Domain | `noj-core` | Entities and invariants of the [domain model](domain-model.md), Web step/locator types, API request/collection/catalog models, lossless JSON CST (`AR10`), signature canonicalizers (`AR11`), variable resolution (R7.2, `AR5`), validation (R2.5, R2.7), healing heuristics (R16), edit commands ([ADR-0012](adr/0012-edit-commands-in-core.md)), port traits except `BrowserDriver` and `HttpEngine` | IO, async, tokio, HTTP/TLS crates, serde-format crates for files, any clock or random read | E02, E06, E08; API: E18–E41 |
| Application | `noj-engine` | Web run loop, auto-wait (D10, R5.2), assertions (R8), retries, suites/workers (R10), API request & collection runner (`AR15`), Web-API step integration, QuickJS sandbox (`noj.*` + `pm.*`, `AR14`), signature generation/verification (`AR11`, `AR12`), catalog auto-test (`AR19`), secret masking filter (R7.5, R9.6, `AR8`), widget adapters (R18.3-R18.5), run events | Concrete driver, HTTP transport, store, keyring, or Tauri types; `std::fs`, `std::time::SystemTime`, `rusqlite` | E03, E09, E12, E13, E16; API: E19, E22, E25, E26, E29–E33, E36, E38, E40 |
| Adapter, outbound | `noj-driver` | `BrowserDriver` port, CDP adapter (D2), WebDriver adapter behind a Cargo feature (R6.5), browser detection and launch (R6.1, R6.2, R6.4) | Step semantics, auto-wait, retries, HTTP/TLS crates, anything that decides pass or fail | E04, E05 (injection transport) |
| Adapter, outbound | `noj-http` | `HttpEngine` port (`noj-http::port`), raw socket HTTP/1.1 (`tokio` + `rustls`) and `h2` transports with byte-exact wire capture (`AD2`, `AD2a`), TLS/mTLS, cookies/proxy/certs (`AR21`), GraphQL/WS/SSE/gRPC (`AR23`), Local Mock Server (`AR24`) | Variable resolution, signature/assertion logic, collection orchestration, storage, `BrowserDriver`, or Tauri knowledge | E18, E19, E21, E26, E38, E40, E41 |
| Adapter, outbound | `noj-store` | YAML workspace files (`tests/`, `collections/`, `catalog/`), atomic write, file watching (R1.3, R1.5), SQLite history (Web + API FTS5), cookies, response spool metadata, migrations (R9), `SecretStore` and `FileSystem` implementations | Run decisions, locator ranking, HTTP/TLS crates, any UI or driver knowledge | E01, E07; API: E21–E25, E32, E34–E36, E38, E41 |
| Delivery | `noj-cli` | `clap` arguments (Web + `noj-cli api`, `AR16`), `modules.json` config with flag override, exit codes (R11.3), progress printing, env-var secrets (R11.5), catalog sync skill CLI (`AR20`) | `tauri`, any WebView crate, UI types, business rules | E10; API: E18, E33, E37 |
| Delivery | `src-tauri` | Window, menu, dialogs, IPC commands, capability files, event forwarding (TS-§2), `$INSTDIR/modules.json` & Settings module activation, NSIS modular installer (`src-tauri/windows/`, [ADR-0018](adr/0018-api-module-and-modular-installer.md)), opt-in updater (`update.rs`) | Business rules, step/request semantics, SQL, CDP or raw HTTP transport calls | E00, E14; API: E18, E20, E21, E23, E24, E26–E30, E32, E34–E36, E39–E41 |
| Presentation | `ui` | Shared shell (Web / API mode switcher when both modules active), `web/` and `api/` workbench views (Request Builder, Response Viewer, Vertical Field Editor, Catalog, Mock), view state, undo stack over core edit commands (TS-§3) | Test/collection files, run state, validation, direct network requests (Rust owns them) | E02, E05, E07; API: E18, E20–E22, E24, E26–E32, E34–E36, E38–E41 |

Where each recorder piece lives: injected script and CDP binding transport in `noj-driver`, step synthesis and locator ranking in `noj-core`, draft persistence (R3.7) behind `Store` in `noj-store`, live step list in `ui`.

---

## CA-§2. Allowed Imports

Row imports column. `yes` is allowed, `-` is forbidden, `port` means the named port module only.

| Importer | `noj-core` | `noj-engine` | `noj-driver` | `noj-http` | `noj-store` | `tauri` | `ui` |
|---|---|---|---|---|---|---|---|
| `noj-core` | self | - | - | - | - | - | - |
| `noj-engine` | yes | self | port (`noj_driver::port`) | port (`noj_http::port`) | - | - | - |
| `noj-driver` | yes | - | self | - | - | - | - |
| `noj-http` | yes | - | - | self | - | - | - |
| `noj-store` | yes | - | - | - | self | - | - |
| `noj-cli` | yes | yes | yes | yes | yes | **never** | - |
| `src-tauri` | yes | yes | yes | yes | yes | yes | - |
| `ui` | - | - | - | - | - | JS API `@tauri-apps/api` for IPC only | self |

Rules behind the table:

1. **Core imports nothing of ours.** `noj-core` depends on `serde` derives, `thiserror`, and small pure crates. No `tokio`, no `std::fs`, no `rusqlite`, no `keyring`, and no HTTP/TLS crates (TS-§4).
2. **Engine sees ports, never adapters.** `noj-engine` depends on `noj-driver` for `noj_driver::port` only and on `noj-http` for `noj_http::port` only; concrete adapter modules (`noj_driver::{cdp,webdriver}` and `noj_http` transport modules) are off limits to it. Enforced by `clippy.toml` `disallowed-types` and `disallowed-methods` entries naming the adapter paths, and by unit-test fakes (`FakeDriver`, `FakeHttpEngine`) that compile without them.
3. **Adapters never import each other.** `noj-driver`, `noj-http`, and `noj-store` know nothing of one another. Data crosses only as `noj-core` types.
4. **Adapters never import the engine.** An adapter that needs engine behavior is wrongly cut (for example, auto-wait belongs to `noj-engine`, not `noj-driver`; variable resolution, signatures, and collection retries belong to `noj-engine`/`noj-core`, not `noj-http`).
5. **Delivery crates import everything inward and nothing sideways.** `noj-cli` and `src-tauri` never import each other. Shared startup code that both need goes into an inner crate, never into one root that the other links.
6. **The UI reaches Rust only through IPC commands.** It never reads workspace files, SQLite, or the OS credential store directly (TS-§3 rule 1; capability files expose no filesystem or shell plugin, TS-§2).
7. **No cycles.** The Cargo graph is checked in CI (CA-§8).

---

## CA-§3. Ports

Ports are traits named for what the engine needs, not for the library behind them. A port is owned by the crate that consumes the abstraction's vocabulary: five ports live in `noj-core` (sync, no IO in the definition), while `BrowserDriver` (`noj-driver::port`) and `HttpEngine` (`noj-http::port`) live in their adapter crates because they are async and tokio-bound (R5.7, TS-§4, [ADR-0018](adr/0018-api-module-and-modular-installer.md)).

| Port | Defined in | Adapters | Used by | Fake for tests | Req |
|---|---|---|---|---|---|
| `BrowserDriver` | `noj-driver::port` | `CdpDriver` (Chrome, Edge; Fase 1A), `WebDriverDriver` (Firefox, Safari if OP-4; Fase 3) | `noj-engine`, recorder | `FakeDriver` scripted DOM and event timeline | D2, R5, R6, R3 |
| `HttpEngine` | `noj-http::port` | Raw socket HTTP/1.1 (`tokio` + `rustls`), `h2` (HTTP/2), later WS/SSE/gRPC and Local Mock Server | `noj-engine` (API runner, collection runner, auto-test, Web-API step) | `FakeHttpEngine` scripted responses, wire captures, and error sub-causes | AD2, AD2a, AR2, AR4, AR21, AR23, AR24 |
| `Clock` | `noj-core::ports` | `SystemClock` | `noj-engine`, `noj-store` timestamps | `ManualClock` | R5.2, R9.1, R7.6 |
| `SecretStore` | `noj-core::ports` | `KeyringSecretStore`, `EnvSecretStore`, `ChainSecretStore` (all in `noj-store`) | `noj-engine` (Web + API resolution, masking) | `MemorySecretStore` | R1.6, R7.5, R11.5, AR8 |
| `FileSystem` | `noj-core::ports` | `StdFileSystem` (in `noj-store`) | `noj-store` (atomic write, response spool), `noj-engine` (upload source, download assertions, per-run temp folder) | `MemoryFileSystem` | R1.3, R18.6, R18.7, AR4 |
| `Store` | `noj-core::ports` | `FsWorkspaceStore`, `SqliteHistoryStore` (in `noj-store`) | `noj-engine`, `src-tauri` commands, `noj-cli` | `MemoryStore` | D3, R1, R9, R3.7, AR6, AR7 |

### CA-§3.1 `BrowserDriver`

One session-scoped capability set, expressed in `noj-core` vocabulary. Every method takes a `CallCtx { deadline, cancel }` except the two sync ones. Exact methods (`noj-driver::port`):

| Family | Methods |
|---|---|
| Capabilities and diagnostics | `capabilities`, `diagnostics_mark` (sync), `diagnostics_since(mark)` |
| Navigation | `navigate`, `current_url`, `title`, `switch_frame(FrameTarget)`, `switch_tab(TabTarget)`, `arm_dialog(accept, prompt_text)`, `wait_network_idle(quiet)` |
| Resolution | `query(locator) -> Match { count, element }`, `wait_actionable(el, Actionability)`, `describe(el)`, `attribute(el, name)` |
| Input | `click(el, ClickKind)`, `hover`, `type_text`, `clear`, `press_key(KeyPress)`, `select_option`, `set_checked`, `upload`, `scroll_into_view` |
| Evidence | `screenshot_png_base64`, `dom_snippet(el)`, `diagnostics_since` |
| Session | `close` (a launched driver kills its whole browser tree, R6.4; attach mode closes only its own tabs and never the browser) |

Launch and profile directories are adapter concerns outside this port (`noj-driver::launch`). A launched `CdpDriver` owns its browser process: `close()` kills the whole tree (R6.4).

Contract rules, binding for every adapter (Liskov):

1. Every call takes a cancellation token and returns at its timeout; a hung call is the adapter's failure to report, never the engine's to wait on (R5.7).
2. Errors are typed in `noj-core` terms (`Timeout`, `NotFound`, `Detached`, `Unsupported`, `BrowserGone`); no CDP or WebDriver error text decides control flow in the engine.
3. The port performs one action, never a wait loop. Polling and stability checks are engine logic (D10), so both adapters wait identically (D7).
4. The port is dyn-compatible: the adapter is chosen per profile at run time, so the engine holds an `Arc<dyn BrowserDriver>` fixed at the composition root (`#[async_trait]`).

### CA-§3.2 `Clock`

`now()` returns a UTC instant with millisecond precision, `monotonic()` returns an elapsed-time source for durations. Sleeping and timeouts use `tokio::time` so tests pause virtual time; the port exists so timestamps stored in SQLite, `{{$timestamp}}` values (R7.6), and rate-limit windows (R18.8) are deterministic under test.

### CA-§3.3 `SecretStore`

`get(workspace_id, environment, name)` and `set`, `delete` for the GUI binding flow (R3.6). Values return as a `Secret` wrapper whose `Debug` and `Display` print a mask. The engine registers every resolved secret with its masking filter before use (TS-§9). The CLI chain tries the OS store first, then `NOJ_TEST_SECRET_<NAME>` variables (R11.5); the GUI uses the OS store only and shows a clear error when it is unavailable.

### CA-§3.4 `FileSystem`

Read, write atomically (temp file in the same folder, flush, rename; R1.3), list, stat, hash, create a per-run temp folder, remove. The file watcher (`notify`, R1.5) is a `noj-store` concern and is not part of this port. The engine reaches the disk only through this port, so upload and download steps (R18.6) and saved login state (R18.7) are testable without a real disk.

### CA-§3.5 `Store`

Two traits, one per half of D3, so a consumer depends only on what it uses (ISP):

| Trait | Backs | Operations (families) |
|---|---|---|
| `WorkspaceStore` | YAML files | open and create workspace, list, load and save tests, elements, suites, environments, data files, detect external change, read-only on newer `schemaVersion` (R1.4) |
| `HistoryStore` | SQLite | start run, append run test and step results, attach artifact, finish run, mark stale `running` runs `errored` with reason `interrupted` at open (R5.7), query history (R9.3), save and load recorder drafts (R3.7), locator health (R16.4), retention sweep (R9.4) |

As built (E07): `RunObserver` (the event sink of a run) lives in `noj-core::ports`; the recorder (a `RunObserver` with its own thread over a cloned writer handle) and the history queries are concrete `noj-store` types, not behind a `HistoryStore` trait yet. The crate edges of CA-§8 do not change.

`HistoryStore` is append-only for results ([domain model](domain-model.md) invariants). Both traits are sync; async callers use `spawn_blocking` or the single writer thread (TS-§7). SQL stays inside `SqliteHistoryStore`; no SQL string crosses the port. For the API module, `WorkspaceStore` extends `noj-test.workspace.yml` with `collections/` and `catalog/` deterministic YAML files, and `HistoryStore` extends `.noj-test/noj-test.db` via sequential `PRAGMA user_version` migrations for API history (FTS5), cookies, response spool metadata, and catalog auto-test runs.

### CA-§3.6 `HttpEngine`

Async transport port defined in `noj-http::port` and held by `noj-engine` as `Arc<dyn HttpEngine>` (`#[async_trait]`). Every call takes `noj-core` request/transport descriptors and a `CallCtx { deadline, cancel }`.

Contract rules, binding for every adapter (Liskov):

1. **Byte-exact wire fidelity (`AD2`, `AD2a`):** HTTP/1.1 (`tokio` + `rustls`) and HTTP/2 (`h2`) adapters emit the exact wire bytes sent ("Raw request as sent") alongside timing breakdowns, TLS/certificate diagnostics, and streaming/spooled response bodies—never silently rewriting headers or payload bytes.
2. **Typed errors and strict cancellation:** Every call respects its cancellation token and timeout, returning `noj-core` typed error sub-causes (DNS, TCP connect, TLS handshake/cert, proxy `CONNECT`, timeout, canceled) so `noj-engine` never branches on library error strings.
3. **Transport only, never domain policy:** Variable substitution, signature computation, QuickJS scripting, retries, and pass/fail assertions live in `noj-core`/`noj-engine`; `noj-http` executes the prepared wire request (and later protocol sessions / local mock listeners) only on explicit user/engine invocation (`D8`/`AD8`, zero background traffic).

---

## CA-§4. Composition Roots

Only `src-tauri` and `noj-cli` construct adapters and wire ports. Nothing else calls `new` on an adapter. Both roots build the same engine value from the same inputs, so GUI and CLI runs match (D7, R11.2, [ADR-0008](adr/0008-one-engine-gui-and-cli.md)).

| Step | `src-tauri` (GUI) | `noj-cli` (headless) |
|---|---|---|
| Runtime | Tauri's tokio runtime, handle passed to the engine | `#[tokio::main]`, handle passed to the engine |
| Arguments | Window and IPC commands | `clap` (R11.1) |
| `FileSystem` | `StdFileSystem` | `StdFileSystem` |
| `Clock` | `SystemClock` | `SystemClock` |
| `SecretStore` | `KeyringSecretStore` | `ChainSecretStore(Keyring, Env)` (R11.5) |
| Module config | Reads `$INSTDIR/modules.json` plus `app-settings.json` override (`web`/`api` flags; portable ZIP defaults both on) | Reads `modules.json` by default; explicit CLI flag overrides for standalone CI (`ADR-0018`) |
| `Store` | `FsWorkspaceStore` plus `SqliteHistoryStore` at `.noj-test/noj-test.db`; recent-workspaces file in app data (R1.2) | Same stores; no recent-workspaces file |
| `BrowserDriver` | Driver factory keyed by profile browser: `CdpDriver`, later `WebDriverDriver` | Same factory; headless profile default (R11.4) |
| `HttpEngine` | `noj-http` transport client (raw HTTP/1.1 + `h2`, later WS/SSE/gRPC and mock listeners) | Same `noj-http` client wired for `noj-cli api` and Web-API steps |
| Run events | Engine event channel forwarded to the WebView as Tauri events | Engine event channel rendered as progress lines and the final summary (R11.6) |
| Failure mapping | Errors shown in the UI | Exit codes 0 pass, 1 test/assertion failures, 2 usage or workspace, 3 browser/network/infrastructure (R11.3, `AR16`) |
| Lifetime | Engine in Tauri managed state; browsers and mock servers closed on app exit (R6.4) | Engine per invocation; browsers and HTTP sockets closed on exit and on signal (R6.4) |

```text
fn main() {                              // either root, shape only
    let fs      = StdFileSystem::new();
    let clock   = SystemClock;
    let secrets = <root-specific SecretStore>;
    let ws      = FsWorkspaceStore::new(&fs, &clock);
    let history = SqliteHistoryStore::open(&workspace_db_path, &clock)?;
    let drivers = DriverFactory::default();      // maps profile.browser to an adapter
    let http    = HttpTransport::new();          // concrete noj-http adapter behind HttpEngine
    let engine  = Engine::new(EnginePorts { fs, clock, secrets, ws, history, drivers, http });
    // GUI: load modules.json/app-settings.json, register IPC commands, forward events.
    // CLI: parse web/api args, call engine entry points, print events, map outcome to exit code.
}
```

Rules:

1. **The root contains wiring and mapping only.** No step semantics, no retries, no locator logic, no HTTP request/signature logic. A conditional on run content in a root is a layering bug.
2. **IPC commands are thin.** A command deserializes arguments, calls one engine or store method, serializes the result. A command longer than a few lines moves its logic into `noj-engine` or `noj-core`.
3. **Both roots call the same engine entry points** (`run_test`, `run_suite`, `try_step`, `run_request`, `run_collection`, `cancel`). A capability that exists only for the GUI (picker, try this step, pause on failure; R15) is an engine method the CLI simply does not call, never a GUI-side reimplementation.
4. **Test composition roots exist.** An integration test builds the engine from fakes (`FakeDriver`, `FakeHttpEngine`, `ManualClock`, `MemoryStore`, `MemoryFileSystem`, `MemorySecretStore`) with the same `EnginePorts` struct.

---

## CA-§5. `noj-cli` Never Links Tauri

This is a hard rule derived from R11.4: the CLI runs without a display and without the Tauri runtime, and is a separate binary that does not link the UI.

| Rule | Meaning |
|---|---|
| No dependency | `tauri`, `tauri-build`, `tauri-plugin-*`, `wry`, `tao`, and WebView crates appear in no `[dependencies]`, `[build-dependencies]`, or feature of `noj-cli`, nor of any crate it depends on |
| Only `src-tauri` depends on Tauri | Library crates (`noj-core`, `noj-engine`, `noj-driver`, `noj-http`, `noj-store`) have no Tauri dependency, optional or not; a `tauri` Cargo feature in a library crate is forbidden |
| No Tauri types in the engine API | Engine methods take and return `noj-core` types and channels. `AppHandle`, `Window`, and `State` never appear below `src-tauri` |
| Separate artifact | `noj-cli` builds with `cargo build -p noj-cli --locked`, produces its own binary, and starts on a machine with no WebView2, WebKitGTK, or display (R11.4, NFR-3) |
| No shared root | The CLI does not import `src-tauri`, and `src-tauri` does not import `noj-cli`; shared wiring lives in inner crates only (CA-§2 rule 5) |

Enforcement (CI, each a one-line check):

1. `cargo tree -p noj-cli -e normal,build --prefix none` filtered for `tauri`, `wry`, `tao`, `webview2`, and `webkit2gtk` returns no lines.
2. The same check runs for `noj-core`, `noj-engine`, `noj-driver`, `noj-http`, and `noj-store`.
3. A smoke test starts the built `noj-cli` binary with `--help` in a container image without a display server or WebView libraries.
4. Binary size of `noj-cli` is recorded per release; a jump beyond the previous build by more than a defined threshold fails review (size budget R12.1 spirit).

---

## CA-§6. Data Crossing Boundaries

| Boundary | Carried as | Rule |
|---|---|---|
| ui to `src-tauri` | IPC command arguments and results, typed from Rust types (TS-§3) | Payloads are DTOs derived from `noj-core` types; no raw SQL rows, no file paths the UI composes itself |
| `src-tauri` to `ui` | Tauri events carrying run events | Events carry masked text only; the engine masks before emit (R7.5) |
| engine to driver | `noj-core` locators, step options, timeouts, cancellation token | No CDP method names, no WebDriver JSON |
| driver to engine | `noj-core` evidence and typed errors | Browser version string and capability set reported once per session (R9.6) |
| engine to store | `noj-core` run, step result, artifact records | Secrets already masked; the store never sees a raw secret (R1.6, R18.13) |
| store to engine | `noj-core` entities with their invariants checked on load | Newer `schemaVersion` surfaces as a read-only flag, not an exception |

Error types: library crates use `thiserror` enums; each layer maps the error of the layer below into its own variant, never leaking a foreign error type across a port. `anyhow` appears only in `noj-cli` and `src-tauri` mains (TS-§10).

---

## CA-§7. Testing per Layer

| Layer | Test kind | Collaborators |
|---|---|---|
| `noj-core` | Unit and property tests: variable precedence (R7.2), cycle rejection (R2.7), locator ranking (R4.4), deterministic serialization inputs | None |
| `noj-engine` | Behavior tests with fakes: auto-wait, retry, soft-fail, cancel within timeout, masking, event order | `FakeDriver`, `ManualClock`, in-memory ports; no network, no browser |
| `noj-driver` | Contract suite run against each adapter: the same cases for `CdpDriver` and `WebDriverDriver`, capability-gated | Installed Chrome or Edge (Firefox in Fase 3); local fixture pages |
| `noj-store` | Round-trip byte stability, atomic write under interruption, migration forward from each version | Temp folder, real SQLite |
| `noj-cli` | End-to-end on a fixture workspace: exit codes (R11.3), reports (R9.5) | Real adapters, headless browser |
| `src-tauri` and `ui` | Command-to-engine smoke tests; UI component tests; reference-app acceptance (E15, R18) | Fake engine for UI tests |

The driver contract suite is what makes the second adapter safe to add: a new adapter passes the shared cases or reports the missing capability.

---

## CA-§8. Enforcing the Rules

| Check | Tool | Fails when |
|---|---|---|
| Crate graph matches CA-§2 | `scripts/check-crate-graph.mjs` over `cargo metadata` comparing workspace edges to the `CA-§2` allowlist (`noj-http -> [noj-core]`, `noj-engine -> [noj-core, noj-driver, noj-http]`, roots include `noj-http`) | Any edge outside the table, unknown workspace member, or cycle |
| No Tauri below `src-tauri` | `scripts/check-crate-graph.mjs` (`cargo tree` filter, CA-§5) | `tauri`, `wry`, `tao`, `webview2-com`, or `webkit2gtk` in `noj-core`, `noj-engine`, `noj-driver`, `noj-http`, `noj-store`, or `noj-cli` |
| Engine never uses adapter modules | `clippy.toml` `disallowed-types` and `disallowed-methods` for `noj_driver::{cdp,webdriver}` and `noj_http` concrete transport modules in `noj-engine` | Import of an adapter path instead of `::port` |
| Network surface audit | `scripts/check-network-surface.mjs` ([ADR-0016](adr/0016-updater-from-rust-no-ui-network.md), [ADR-0018](adr/0018-api-module-and-modular-installer.md)) | Banned plugin permission in `src-tauri/capabilities/default.json`; `connect-src`/`http:`/`https:`/`ws:`/`unsafe-eval` in `tauri.conf.json` CSP; HTTP/TLS/updater crates in `noj-core`, `noj-store`, or `noj-driver`; transport crates outside `noj-http` (or opt-in updater outside `src-tauri/src/{update,main}.rs`) |
| Core stays pure | `scripts/check-crate-graph.mjs` + `#![forbid(unsafe_code)]`: `noj-core` has no `tokio`, `rusqlite`, `keyring`, HTTP/TLS, or file-IO crate in its tree | Any such dependency or use |
| No hidden globals | Review rule plus clippy: no `static` mutable state, no `Instant::now()` or `SystemTime::now()` outside `SystemClock` | A direct clock read in `noj-core`, `noj-engine`, `noj-store` |
| Dependency licenses and advisories | `cargo deny` (TS-§10) | New crate with disallowed license or advisory |

Adding a dependency edge or a new crate is a design change: it updates this document and the allow list in the same pull request.

---

## CA-§9. Extension Points

| Change | Where it lands | Touches |
|---|---|---|
| Firefox through WebDriver (R6.5) | New adapter in `noj-driver` behind its feature; factory entry in both roots | `noj-driver`, roots; engine and core unchanged |
| New widget library (R18.3-R18.5) | New widget adapter module in `noj-engine`, registered by id; recorder detection through the injected script | `noj-engine`, injected script |
| Script step (R14) | `rquickjs` behind a feature in `noj-engine`; `page.evaluate` goes through `BrowserDriver` (TS-§8) | `noj-engine` only |
| New report format (R9.5) | Report writer consuming `noj-core` run records | `noj-engine` or a reporting module; no store or driver change |
| Another front end | New delivery crate wiring the same `EnginePorts` | New root; inner crates unchanged |

A change that forces edits in more than the listed places signals a leaked boundary and goes back to design.

---

## CA-§10. Open Decisions

- Final home of `ChainSecretStore` and `KeyringSecretStore` if `keyring` pulls platform libraries the CLI should not require (TS-§9); fallback is a `noj-secrets` crate behind the same port.
- Decided: `BrowserDriver` is used as `Arc<dyn BrowserDriver>`, not a generic parameter on `Engine`. The installer-size effect is measured in E03 Wave G (R12.1); see [ADR-0013](adr/0013-engine-driver-dispatch-and-attach.md).
- IPC type generator (TS-§3), chosen in the prototype; it must read `noj-core` types without making `noj-core` depend on Tauri.
- Crate rename with the product name (OP-1).
