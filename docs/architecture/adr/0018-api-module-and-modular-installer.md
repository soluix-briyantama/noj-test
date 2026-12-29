# 0018. API testing module (`noj-http`), modular NSIS installer, and shared workspace

## Status

Accepted (2026-12-28). Extends [ADR-0005](0005-text-workspace-and-sqlite-split.md), [ADR-0008](0008-one-engine-gui-and-cli.md), [ADR-0010](0010-yaml-crate.md), and [ADR-0016](0016-updater-from-rust-no-ui-network.md).

## Context

Adding Nodra-grade API testing (`AR1`–`AR29`, `AD1`–`AD15` in [requirements-api](../../product/requirements-api.md)) into `Nodra - NOJ Test` avoids maintaining a separate Electron/Node.js desktop app while keeping the compact Rust + Tauri 2 + Svelte 5 footprint (`R12.1` `<= 30 MB`). Teams also need to install only **NOJ Web Test**, only **NOJ API Test**, or both without duplicating workspaces, secrets, or release feeds.

At the same time, [ADR-0016](0016-updater-from-rust-no-ui-network.md) and `scripts/check-network-surface.mjs` enforce a zero-network WebView and ban HTTP/TLS crates from inner Rust crates, while API testing requires byte-exact wire capture (`AD2`, `AD2a`: "Raw request as sent" for HMAC/RSA signature debugging) and later protocols (GraphQL, WebSocket, SSE, gRPC, Local Mock Server).

## Decision

1. **Option A — Unified binary with modular NSIS installer:**
   - Ship one `Nodra - NOJ Test` desktop binary (`src-tauri`), one headless `noj-cli`, and one release/updater pipeline (`latest.json`).
   - Add an NSIS components page (`src-tauri/windows/`) offering **NOJ Web Test** and **NOJ API Test** (both checked by default; at least one required). The installer writes `$INSTDIR/modules.json` (e.g. `{"web": true, "api": true}`).
   - Users can change active modules post-install by re-running the installer or toggling them in Settings (override persisted in `app-settings.json` under `app_data_dir`). Portable ZIP builds ship unrestricted (default both enabled).
   - The optional FFmpeg prompt in `hooks.nsh` runs only when **NOJ Web Test** is selected. `noj-cli` honors the active module config by default and supports explicit CLI flag overrides for standalone CI runs.
   - The UI renders only the active module (zero cross-module clutter) or a top-level Web / API mode switcher when both are enabled.

2. **New outbound adapter crate `noj-http` (symmetric with `noj-driver`):**
   - Add `crates/noj-http` owning the async `HttpEngine` port (`noj-http::port`) and concrete transports: raw socket HTTP/1.1 (`tokio` + `rustls`) and HTTP/2 (`h2`), guaranteeing byte-exact `AD2`/`AD2a` raw request capture and typed DNS/TCP/TLS/proxy error sub-causes. HTTP/3 (QUIC) is out of scope.
   - Later phases add cookies, proxy/mTLS, GraphQL, WebSocket (`tokio-tungstenite`), SSE, gRPC (`tonic`), and a Local Mock Server (`hyper`) inside `noj-http`, gated by `scripts/check-bundle-size.mjs` (`<= 30 MB`, `R12.1`).
   - `noj-engine` imports `noj-http::port` only (enforced via `clippy.toml` `disallowed-types`/`disallowed-methods`, matching `noj-driver::port`). Outbound adapters (`noj-driver`, `noj-http`, `noj-store`) never import each other or `noj-engine`.

3. **Network surface audit rule (`scripts/check-network-surface.mjs`):**
   - `src-tauri/capabilities/default.json` and `tauri.conf.json` CSP stay strictly zero-network (no `http`/`websocket`/`fs`/`shell`/`updater` permissions; no `connect-src`/`http:`/`https:`/`ws:`/`unsafe-eval`).
   - `noj-core`, `noj-store`, and `noj-driver` remain strictly free of HTTP, TLS, and updater crates.
   - `noj-http` is the sole audited crate allowed to carry user-triggered API transport/TLS crates (zero background network traffic, `D8`/`AD8`, `SEC-90`).
   - `tauri-plugin-updater` remains confined to `src-tauri/src/update.rs` and `src-tauri/src/main.rs`.

4. **Shared workspace, SQLite, OS keyring, and QuickJS-only scripting:**
   - Extend `noj-test.workspace.yml` backward-compatibly with `collections/` and `catalog/` stored as deterministic YAML via `serde-saphyr` preserving unknown keys ([ADR-0010](0010-yaml-crate.md)); `.bru`, Postman, Insomnia, OpenAPI, HAR, and cURL are handled via Import/Export.
   - Share `.noj-test/noj-test.db` ([ADR-0005](0005-text-workspace-and-sqlite-split.md)) via sequential `PRAGMA user_version` migrations for API history (FTS5), cookies, response spool metadata, and catalog auto-test runs.
   - Share Environments and OS keyring secrets (`SecretStore` + `NOJ_TEST_SECRET_<NAME>` CLI chain) across Web and API modules; Web tests can invoke API requests as steps through the same engine.
   - Run all API scripts (`noj.*` + curated `pm.*` compatibility subset) and PAC evaluation in the existing `rquickjs` QuickJS sandbox in `noj-engine`—no Node.js runtime, no `node:vm` Developer mode, and no Fastify web-mode local agent.

## Consequences

- **Positive:** Single installer (`<= 30 MB`), single updater, shared workspace/secrets/history, and a clean single-purpose UI when only Web or only API is installed.
- **Positive:** Raw HTTP/1.1 + `h2` in `noj-http` preserves `AD2`/`AD2a` byte-exact wire fidelity while keeping `noj-core`, `noj-store`, `noj-driver`, and the WebView strictly isolated from network crates.
- **Negative:** Raw HTTP/1.1 framing (`tokio` + `rustls`) requires explicit chunked transfer, compression, redirect, and proxy `CONNECT` handling compared to `reqwest`, mitigated by an early `E19` protocol spike.
- **Negative:** Dropping Node.js `node:vm` excludes Postman scripts that rely on Node built-ins (`fs`, `crypto`, `child_process`) outside the curated QuickJS `pm.*` subset.

## Alternatives considered

- **Separate desktop binaries/installers for Web and API:** duplicates Tauri shell, `noj-core`/`noj-store`, and release feeds, and breaks shared workspace and Web-API step integration; rejected in favor of Option A.
- **Use `reqwest` for API HTTP execution:** normalizes headers and hides exact wire bytes, breaking `AD2`/`AD2a` raw request fidelity for HMAC/BI SNAP signature debugging; rejected in favor of raw HTTP/1.1 + `h2`.
- **Maintain Electron/Bruno fork or bundle Node.js (`node:vm`) / Fastify local agent:** violates `R12.1` (`<= 30 MB`), `D1`, and [ADR-0002](0002-tauri-svelte-rust-stack.md) footprint targets; rejected.
- **Allow WebView `fetch` or add API transport into `noj-driver`:** violates [ADR-0016](0016-updater-from-rust-no-ui-network.md) (`SEC-23`) or couples browser automation (`CDP`/WebDriver) with general API transport (`CA-§2`); rejected.
