# Requirements: Nodra - NOJ Test — API Testing Module

> Version 1.0 (2026-12-28). Adapted from Nodra's API testing requirements into **Nodra - NOJ Test (`noj-test`)** on the Rust + Tauri 2 + Svelte 5 + SQLite + YAML stack. Web UI testing requirements live in [`requirements.md`](requirements.md) (`R1`–`R18`, `D1`–`D12`, `NFR-1`–`NFR-10`). All API-module tokens use `AR*`, `AD*`, and `ANFR-*` to avoid collision and preserve 1-to-1 traceability with Nodra (`AR1`–`AR29` mirror Nodra `R1`–`R29`; `AR30` adds Option A modular installation and mode switching). Architecture decisions live in [`ADR-0018`](../architecture/adr/0018-api-module-and-modular-installer.md) and [`clean-architecture.md`](../architecture/clean-architecture.md).

## Introduction

The API testing module inside **Nodra - NOJ Test (`noj-test`)** lets QA engineers and developers compose, send, inspect, sign, automate, and mock HTTP/API calls through the same compact, offline-first Rust + Tauri desktop application and `noj-cli` headless binary that run Web UI tests. Users can install **NOJ Web Test**, **NOJ API Test**, or **both** in one unified application (`AR30`).

Three core differentiators sit alongside full everyday API-client capabilities:

1. **Vertical Field Editor (`AR3`)** — JSON request payloads are displayed as labeled forms stacked vertically with a full recursive tree view for nested objects and arrays. Raw JSON text remains the source of truth via a lossless CST so unedited payloads are sent byte-for-byte identical (`AD1`).
2. **Signature Matching & Variant Probing (`AR6`, `AR7`)** — Generates request signatures (HMAC, RSA, JWT, OAuth 1.0a, AWS SigV4, ECDSA, RSA-PSS, Ed25519, Hawk, custom) and compares expected vs. actual signatures for requests and responses in a per-component diff view. When only the expected signature is known, bounded variant probing identifies the mismatch cause without revealing secrets (`AD7`).
3. **Developer API Catalog, Auto-Test & Sync Skill (`AR27`, `AR28`, `AR29`)** — Developers hand over endpoints, schemas, examples, and auth recipes in a plain-text, secret-free package; QA runs deterministic happy and negative cases immediately with offline reports. When APIs change, running the Sync Skill updates the read-only developer catalog layer while preserving per-user and shared QA overlays (`AD13`–`AD15`).

Everything runs offline. All data is stored locally in deterministic YAML workspace files and SQLite (`.noj-test/noj-test.db`). Outbound network traffic occurs only for user-triggered API calls and explicitly user-triggered actions (`AR11.1`); update checks are opt-in and off by default.

## Release Phases

Web UI testing (`E00`–`E16`) completed **Fase 0–4**. API capabilities (`E18`–`E41`) continue sequentially across unified milestones **Fase 5A–9**:

| Phase | Theme | API Requirements |
|---|---|---|
| **Fase 5A** | API Core, Modular Installer & Shared Runner Prep | `AR30`, `AR1` (except `AR1.14`), `AR2` (except `AR2.4`–`AR2.5`, `AR2.12b`), `AR4` (except `AR4.13`–`AR4.14`), `AR5` (`AR5.1`–`AR5.5`), `AR8` (except `AR8.7` scripts, `AR8.16`), `AR9` (except `AR9.11` XPath, `AR9.18`, `AR9.19`), `AR10` (except `AR10.11`, `AR10.13`), `AR11` (except `AR11.13`, `AR11.15`–`AR11.16`), `AR12` (except `AR12.13` OS proxy detection), `AR14` (`AR14.1`–`AR14.5`, `AR14.13` Basic/Bearer prefix), `AR19` (`AR19.1`–`AR19.13`, `AR19.18`, `AR19.20`), `AR25` (`AR25.1`–`AR25.10`, `AR25.18`–`AR25.19`) |
| **Fase 5B** | Vertical Field Editor & Signature Matching | `AR2.4`–`AR2.5`, `AR3`, `AR6` (HMAC, RSA PKCS#1 v1.5, custom builder, BI SNAP presets, except `AR6.17` & Fase 7 schemes), `AR7` (request side, variant probing, history column `AR7.6` / `AR10.1`) |
| **Fase 6A** | API Automation, CLI & Import/Export | `AR1.14`, `AR4.13`, `AR6` (JWT HS/RS, `AR6.17`), `AR8.7` (script inheritance), `AR9.11` (XPath), `AR9.19`, `AR11.10` (export scan), `AR11.13`, `AR11.15`–`AR11.16`, `AR13` (`AR13.1`–`AR13.18`, `AR13.22`), `AR14.13` (JWT Bearer HS/RS), `AR15` (except `AR15.5i`, `AR15.6` proxy/mTLS, `AR15.18` ES), `AR16` (except `AR16.11`), `AR17` (except `AR17.12`, `AR17.15`; includes `AR17.17` Web-API step), `AR18` (`AR18.1`–`AR18.14`, `AR18.18`), `AR25.11` |
| **Fase 6B** | API Catalog, Auto-Test & Sync Skill | `AR16.11`, `AR17.15`, `AR18.15`–`AR18.17`, `AR19.19`, `AR26.12`, `AR27`, `AR28` (core), `AR29` (except `AR29.2` code inference) |
| **Fase 7** | Network Resilience, Auth Extensions & Advanced Auto-Test | `AR4.14`, `AR5.6`–`AR5.9`, `AR6` (JWT ES, OAuth 1.0a, AWS SigV4, ECDSA, RSA-PSS, Ed25519, Hawk, ASAP/EdgeGrid templates), `AR7.2` (response verification), `AR12.13` (OS proxy detection), `AR14.6`–`AR14.12`, `AR14.13` (JWT ES), `AR14.14`, `AR15.5i`, `AR15.6` (proxy/mTLS), `AR15.18` (JWT ES), `AR17.12`, `AR23`, `AR28` (advanced: `AR28.7`, `AR28.16`, multipart in `AR28.21`, Deprecation/Sunset in `AR28.22`, cross-run flaky in `AR28.25`, run resume in `AR28.27`, full data-reset hook in `AR28.29`), `AR29.2` (inference from code) |
| **Fase 8** | Code Snippets, Git Workflows & Enterprise Packaging | `AR8.16`, `AR9.18`, `AR10.11`, `AR10.13`, `AR11.10` (Git commit scan), `AR13.19`–`AR13.21`, `AR19.14`–`AR19.17`, `AR20`, `AR25.12`–`AR25.17`, `AR26.6`, `AR26.7`, `AR26.11` |
| **Fase 9** | Additional Protocols & Local Mock Server | `AR2.12b`, `AR21`, `AR22` |

> Criteria in Fase 5A that reference `AR3`, `AR6`, or `AR7` (`AR1.6`, `AR8.4`, `AR9.5`, `AR10.1`, `AR14.5`) become fully active in Fase 5B; in Fase 5A those UI controls are hidden or inactive.

## Cross-Requirement Design Decisions

These decisions bind every API requirement and SHALL NOT be violated by design or implementation.

- **AD1 — Body integrity.** For JSON bodies, raw text is the source of truth. Edits in the Vertical Field Editor are applied as lossless token-level patches via a JSON CST in `noj-core`. Numbers are preserved verbatim (`1.0`, `1e2`, 64-bit integers above 2^53). Duplicate keys are allowed with a warning because duplicate keys are a valid negative test. An unedited body is sent byte-for-byte. Every drag-and-drop interaction has a non-drag alternative (WCAG 2.2 SC 2.5.7).
- **AD2 — Native Rust HTTP engine.** Requests are sent by `noj-http` (raw `tokio` + `rustls` HTTP/1.1 transport and `h2` HTTP/2 transport), never by WebView `fetch`. `noj-http` supports custom methods, CONNECT/TRACE, per-request disabled TLS verification, configured header order and casing, sending URLs verbatim when auto-encode is disabled (`AR1.16`), and capturing exact wire bytes actually sent (`AR4.11`).
- **AD2a — Byte-exact limits on HTTP/2.** Wire guarantees on header order, header name casing, and "Raw request as sent" (`AR1.15`, `AR4.11`) apply fully to HTTP/1.1. On HTTP/2 (binary frames, HPACK, lowercase header names), the panel displays the sent headers and body representation labeled `"HTTP/2: casing and frame order cannot be preserved"`; users can force HTTP/1.1 per request (`AR5.5`) when exact wire bytes are required.
- **AD3 — Deterministic YAML workspace + SQLite.** A workspace is a folder anchored by `noj-test.workspace.yml`; API collections (`collections/`), folders, requests, environments (`environments/`), and catalog files (`catalog/`) are deterministic, human-readable YAML files serialized via `serde-saphyr` preserving unknown keys (`ADR-0010`) with stable ordering that diffs cleanly in Git (`AR19`). Local SQLite (`.noj-test/noj-test.db`, WAL mode, `PRAGMA user_version`) holds API history, current variable values, drafts, cookies, response spool metadata, and cache; losing `.noj-test/noj-test.db` only loses local runtime state (only the cache is rebuildable), never collections, environments, or catalogs. Secrets never enter workspace files.
- **AD4 — Secrets.** Stored in the OS credential store via `noj-store`. Values larger than 2,560 bytes use envelope encryption (Windows Credential Manager blob limit). Moving secrets between machines uses a passphrase-encrypted backup with a memory-hard KDF. A secret scanner flags secret-like values in non-secret fields, history, exports, and Git commits (`AR11`).
- **AD5 — Variable precedence.** Highest to lowest: runtime variables (extraction or script results) > runner data-file row > active environment > folder variables (nearest folder wins) > collection variables > global variables. Dynamic variables (`{{$guid}}`, `{{$timestamp}}`, etc.) and response extraction are available from Fase 5A so the token-then-sign flow works before scripting lands.
- **AD6 — Signature model.** A signing string is an ordered list of components. Each component has a source and an ordered list of transforms (trim, uppercase/lowercase, JSON-minify, hash, encode/decode, URL-encode, sort, timestamp formatting with time zone offset, join). Signatures are computed over the final resolved request.
- **AD7 — Expected vs. actual signature diff.** Users can provide (a) only the expected signature, (b) the expected signing string, or (c) expected component values, and inspect a per-component and per-character diff. When only the expected signature is provided and does not match, bounded variant probing tests a documented matrix of variations and reports matching variants without exposing secrets.
- **AD8 — Scripting (QuickJS sandbox only).** All API scripts run in `noj-engine`'s embedded QuickJS sandbox in Safe mode only (no direct filesystem, process, or raw network access outside `sendRequest`). Unrestricted host-runtime Developer mode is permanently retired (`OQ-2-1`). Provides `noj.*` plus a documented Postman-compatible `pm.*` subset; unsupported members are flagged statically at import and edit time, never silently dropped or left to fail only at runtime (`AR15`).
- **AD9 — One Rust engine.** The Tauri desktop GUI (`src-tauri`) and headless CLI (`noj-cli`) share the same `noj-engine`, `noj-http`, `noj-store`, and `noj-core` crates so variable, signature, script, assertion, runner, and auto-test results are identical (`AR18`).
- **AD10 — No accounts and no telemetry, ever.** Outbound network traffic occurs only for API calls and explicitly user-triggered actions (`AR11.1`). UI WebView capabilities and CSP remain strictly zero-network; update checks are opt-in and off by default (`requirements.md` R17, `AR26`).
- **AD11 — Measured performance targets.** All performance and size targets (`AR12`, `requirements.md` R12, including `<= 30 MB` NSIS installer and portable ZIP) are measured on reference machine A or B and verified by automated checks or recorded spikes before gate sign-off.
- **AD12 — Permanently out of scope.** Cloud sync, accounts, real-time collaboration, cloud-scheduled monitors, hosted public documentation, API marketplace, OpenAPI design editor, plugin marketplace, HTTP/3 (QUIC) (`OQ-3-1`), web-mode local HTTP agent (`OQ-1A-4`), and unrestricted host-runtime script mode (`OQ-2-1`). Extension occurs only through QuickJS scripts (`AR15`) and `noj-core` signature/body-format traits.
- **AD13 — Handoff Package.** The developer catalog layer (`catalog/`) is read-only for QA (QA cannot edit it directly and may only copy endpoints to their own overlay or collection); QA additions (cases, assertions, notes, expected overrides) live in separate per-user (`catalog/overlay/<user-id>/`) and team (`catalog/overlay/shared/`) overlays that survive catalog updates. Package files are plain text and never contain secrets (`AR27`, `AR19.19`).
- **AD14 — Auto-test oracle.** Expected outcomes for automatic cases follow one precedence order: QA per-case override > QA per-category override > developer negative case (`AR27.4`) > developer-declared error response > per-category default (`AR28.18`). Reports record the expectation source per case. Auto-test is a contract and resilience test, not a security scanner or penetration test (`AR28.3`).
- **AD15 — Open catalog format.** The catalog file format is an open, versioned schema (`catalogFormat`) documented with a published JSON Schema (`schemas/catalog.v1.json`) shared by the GUI, `noj-cli` (`AR18.16`), and the sync skill (`AR29`). Version 1 is frozen before Fase 6B release; incompatible changes bump the major `catalogFormat` version independently of workspace `schemaVersion` (`AR27.16`).

## Glossary

| Term | Meaning |
|---|---|
| Workspace | Shared `noj-test` folder anchored by `noj-test.workspace.yml` containing Web (`tests/`, `elements/`, `suites/`) and API (`collections/`, `catalog/`) assets plus shared `environments/` and `data/` (`AR19`). |
| Request | Saved API call definition: method, URL, parameters, headers, body, auth, signature profile, scripts, assertions, and settings. |
| Collection | Named, saved set of API requests organized in nested folders under `collections/`. |
| Environment | Named variable set (`environments/*.yml`, e.g. dev, staging, prod) shared across Web and API modules. |
| Variable | `{{name}}` placeholder resolved at send time using `AD5` precedence. |
| Runtime variable | Ephemeral variable produced by extraction or a script; highest precedence. |
| Initial / current value | Initial values live in workspace YAML files; current values live locally in `.noj-test/noj-test.db` and never enter workspace files. |
| Dynamic variable | `$`-prefixed variable (e.g. `{{$guid}}`, `{{$timestamp}}`) generated per send. |
| Extraction | Script-free rule capturing a response value (JSONPath, XPath, header, cookie, regex, status) into a variable (`AR9.11`). |
| Signature Profile | Reusable configuration defining signature algorithm, key reference, components, transforms, and placement (`AR6`). |
| Variant probing | Bounded search over documented signing variations to explain a signature-only mismatch without exposing secrets (`AR7`, `AD7`). |
| Vertical Field Editor (VFE) | Form/tree editor over JSON request bodies backed by a lossless CST (`AR3`, `AD1`). |
| Reference machine | Either **A** (Windows 11, 4 logical cores, 8 GB RAM ±1 GB, SSD) or **B** (Windows 11, Intel i7-13620H class, 16 logical cores, 16 GB RAM, NVMe SSD); measurements on either are valid (`AR12.1`). |
| API Catalog | Developer-authored endpoint list (method, path, schemas, examples, expected responses, auth recipes, prerequisites) in `catalog/` (`AR27`). |
| Handoff Package | Secret-free folder or ZIP containing the catalog, environment template, auth recipes, fixtures, README, and `CHANGELOG.md` (`AR27.6`). |
| QA Overlay | Per-user or shared QA additions (extra cases, assertions, notes, expected overrides) that survive catalog updates (`AR27.8`, `AD13`). |
| Auto-Test | Schema-driven runner executing happy and negative cases across a catalog and generating offline reports (`AR28`). |
| Sync Skill | `api-catalog-sync` agent skill under `skills/noj-test` invoking `noj-cli api catalog` commands (`AR29`). |
| Module activation config | `$INSTDIR/modules.json` (plus optional user override in `app-settings.json`) controlling whether **NOJ Web Test** and/or **NOJ API Test** are active (`AR30`). |

---

## Requirements

### AR1. Request Builder

**Phase:** Fase 5A (except where marked)
**User story:** As a QA engineer, I want to compose HTTP requests through form controls, so that I do not have to write raw requests manually.

1. The system SHALL support the methods GET, POST, PUT, PATCH, DELETE, HEAD, OPTIONS, CONNECT, and TRACE.
2. The system SHALL allow the user to enter a custom HTTP method name (uppercase token per RFC 9110 token rules).
3. The system SHALL provide a URL input that accepts `{{variable}}` placeholders.
4. The system SHALL provide a key/value editor for query parameters that is synchronized two-way with the query string in the URL.
5. The system SHALL provide a key/value editor for headers, where each row can be enabled or disabled without being deleted.
6. WHEN the user sends a request THEN the system SHALL fill in all variables according to the precedence order in `AR9`, apply authentication (`AR14`) and, if configured, the signature (`AR6`; active from Fase 5B), and then send the request.
7. WHILE a request is in progress THEN the system SHALL display a loading status and allow the user to cancel it.
8. IF the URL is empty or invalid THEN the system SHALL prevent sending and display a validation message near the input.
9. WHEN the user types `{{` in the URL, query parameters, headers, or body THEN the system SHALL display a variable autocomplete list (including dynamic variables `{{$...}}`) with the current value and source scope (secret values masked per `AR9.13`); unresolved variables SHALL be visually marked.
10. The system SHALL support path variables in the format `:name` in the URL (e.g. `/users/:id`), display them as separate key/value rows, and substitute their values (URL-encoded) when sending.
11. The system SHALL allow the same header name to appear on more than one row and send all of them in row order; the system SHALL NOT silently merge or remove duplicates.
12. The header editor SHALL suggest (autocomplete) from a built-in list of at least 40 standard IANA header names as well as values for `Content-Type`, `Accept`, `Accept-Encoding`, and `Authorization` (Basic/Bearer schemes); suggestions SHALL appear within 100 ms after the first keystroke and SHALL NOT restrict free input.
13. IF at send time there are still unresolved `{{variable}}` placeholders THEN the system SHALL block sending and display the list of those variables, and SHALL send only if the user explicitly confirms (see `AR9.10`).
14. WHEN the user pastes a cURL command into the URL input THEN the system SHALL populate the request's method, URL, headers, and body from that command, and display an undo option. *(Fase 6A, see `AR13`)*
15. The system SHALL display engine-generated headers (`Host`, `User-Agent`, `Accept`, `Accept-Encoding`, `Connection`, `Content-Length`) as implicit rows that can be viewed, overridden, or suppressed per request; overridden or suppressed headers SHALL appear as-is in "Raw request as sent" (`AR4.11`).
16. WHEN the "Auto-encode URL" setting is off THEN the system SHALL send the path and query verbatim as written (without re-encoding, dot-segment normalization, removal of an empty `?`, or parameter sorting); WHEN it is on THEN only invalid characters SHALL be encoded, and existing `%XX` sequences SHALL NOT be double-encoded.
17. Every request SHALL have a Markdown-formatted description/documentation field stored in the request file (`AR19`) and rendered in the Docs tab; parameter and header key/value rows SHALL support an optional description column.

### AR2. Request Body Formats

**Phase:** Fase 5A (except where marked)
**User story:** As a QA engineer, I want to send various body formats (JSON, form, XML, file), so that I can test almost any type of API.

1. The system SHALL support the body types: none, JSON, `multipart/form-data`, `application/x-www-form-urlencoded`, raw (text, XML, HTML, JavaScript), and binary (file).
2. WHEN the body type is JSON THEN the system SHALL set `Content-Type: application/json` unless the user has changed it manually.
3. WHEN the body type is form-data THEN the system SHALL support both text fields and file fields.
4. The system SHALL allow the user to switch between the Vertical Field Editor (`AR3`) and the raw JSON editor for JSON bodies. *(Fase 5B, together with `AR3`)*
5. IF the raw JSON is invalid THEN the system SHALL mark the error location (line and column) and prevent switching to the Vertical Field Editor until the error is fixed. *(Fase 5B, together with `AR3`)*
6. The architecture SHALL allow additional body formats to be registered through a single `noj-core` trait providing byte serialization and automatic `Content-Type` determination without reworking existing formats.
7. Automatic `Content-Type` rules SHALL be:
   - (a) form-data: `multipart/form-data` with a system-generated boundary;
   - (b) urlencoded: `application/x-www-form-urlencoded`;
   - (c) JSON: `application/json`;
   - (d) raw XML: `application/xml`; raw HTML: `text/html`; raw JavaScript: `text/javascript`; raw text: `text/plain`;
   - (e) binary: `application/octet-stream`;
   - (f) the system SHALL NOT override a `Content-Type` header written manually by the user.
8. For file fields and binary bodies, the system SHALL store the path relative to the workspace folder (`AR19`) with `/` separators if inside the workspace, and an absolute path if outside (marked "not portable" in the UI and reported by `validate`, see `AR19.12` and `AR18.12`); the file is read at send time, not copied into the request file.
9. IF the referenced file is not found or cannot be read at send time THEN the system SHALL cancel sending and display an error naming the field and file path.
10. In form-data, each field SHALL support its own `Content-Type` and enable/disable toggle without deletion; in urlencoded, keys and values SHALL be encoded per `application/x-www-form-urlencoded` rules.
11. WHEN the user switches body type THEN the system SHALL NOT silently discard content of the previous type: it SHALL retain content per type while the request is open, warn if content cannot be converted, and provide undo.
12. Sending unedited bodies and the GraphQL body type:
   - (a) a JSON body not edited by the user SHALL be sent byte-for-byte identical to the stored text (`AR3.8`); in Fase 5A this applies to the raw JSON editor, and from Fase 5B also after edits in the Vertical Field Editor;
   - (b) the GraphQL body type is defined in `AR21` *(Fase 9)* and SHALL NOT be offered before Fase 9.

### AR3. Vertical Field Editor

**Phase:** Fase 5B
**User story:** As a QA engineer, I want the JSON body displayed as labeled fields stacked vertically with a full tree for nested data, so that editing payloads is easier and less error-prone.

1. The system SHALL display every top-level JSON key as a labeled field stacked vertically.
2. The system SHALL display nested objects and arrays as expandable/collapsible tree nodes recursively to a depth of at least 100 levels; IF depth exceeds the internal limit THEN the system SHALL display remaining nodes as raw JSON text with a notice without crashing.
3. The system SHALL allow the user to set the type of each field: string, number, boolean, null, object, array.
4. The system SHALL display an input control appropriate to each field's type (text input, number input, toggle, etc.).
5. The system SHALL allow adding, deleting, and renaming keys at all levels.
6. The system SHALL allow adding and deleting array items.
7. The system SHALL allow reordering keys and array items via drag-and-drop and SHALL provide a non-drag alternative (move up/down buttons and keyboard shortcuts) with the same result (WCAG 2.2 SC 2.5.7).
8. Raw JSON text SHALL be the source of truth. WHEN the user edits in the Vertical Field Editor THEN the system SHALL apply the edit as a token-level CST patch; key order, whitespace, and unedited portions SHALL remain identical, and an unedited body SHALL be sent byte-for-byte identical to the stored text (`AD1`).
9. The system SHALL support `{{variable}}` placeholders inside field values as well as key names.
10. Number tokens SHALL be preserved verbatim as written (e.g. `1.0`, `1e2`, `-0`); 64-bit integers above 2^53 (e.g. `9007199254740993`) SHALL NOT be rounded or converted to another notation when displayed, when another field is edited, or when sent.
11. IF duplicate keys appear in the same object THEN the system SHALL flag them as a warning (not an error), keep all duplicates in their original order, and allow sending because duplicate keys are a valid negative test.
12. Field type changes SHALL be explicit: the string `"123"` and number `123` SHALL be displayed distinctly, the system SHALL NOT coerce between string and number on value edit, and type changes that may lose data SHALL require confirmation.
13. The editor SHALL use tree virtualization and meet these targets on the `AR12` reference machine:
   - (a) for a 1,000-field payload, keystroke latency p95 SHALL be < 100 ms;
   - (b) for a 10,000-node tree, scrolling SHALL be >= 30 frames/second (5th percentile).
14. The system SHALL provide search/filter within the tree (by key and value) plus expand-all and collapse-all actions.
15. The system SHALL support full keyboard navigation (arrows to move/expand/collapse nodes, Enter to edit, Delete to remove, shortcut to add a field) and undo/redo for every edit in the Vertical Field Editor while the request is open, with a depth of at least 100 steps; undo history SHALL be discarded when the request closes.
16. WHEN the user imports JSON containing comments or trailing commas THEN the system SHALL offer it only as an explicit "lenient" import with a visible notice that the body sent has been normalized; without confirmation it SHALL be treated as invalid JSON (`AR2.5`).
17. Unquoted `{{variable}}` placeholders in value position (e.g. `"amount": {{amount}}`, `"active": {{flag}}`) SHALL be recognized by the CST parser as valid placeholder tokens, displayed with type `"placeholder"` (distinct from string/number/boolean), SHALL NOT block switching to the Vertical Field Editor (`AR2.5`), and SHALL be sent as-is after substitution; JSON that remains invalid after placeholders are accounted for falls under `AR2.5`.

### AR4. Response Viewer

**Phase:** Fase 5A (except where marked)
**User story:** As a QA engineer, I want to see a clear, formatted response along with proof of exactly what was sent, so that I can quickly judge whether the API behaves correctly.

1. The system SHALL display the status code, status text, response time, and response size.
2. The system SHALL visually distinguish status classes (2xx, 3xx, 4xx, 5xx) using color plus text/icon indicators (`AR25.18`).
3. The system SHALL display response headers as a table.
4. WHEN the response is JSON THEN the system SHALL display it in a pretty-printed format with syntax highlighting and provide a read-only vertical field/tree view.
5. The system SHALL provide a raw view for all response types.
6. The system SHALL allow copying the response body and saving it to a file.
7. IF a request fails at the network level (DNS, timeout, TLS, connection refused) THEN the error message SHALL include the failure category (`DNS`, `timeout`, `TLS`, or `connection refused`), target host and port, and a one-sentence cause; for TLS the cause SHALL be one of `{expired certificate, hostname mismatch, untrusted CA, version/cipher mismatch}`.
8. The system SHALL provide text search on the response body (with highlighting and next/previous navigation) plus JSONPath filtering for JSON responses and XPath filtering for XML/HTML responses.
9. The system SHALL provide previews for HTML (sandboxed, script execution disabled by default), images, and PDF; pretty-print for XML and YAML; and a download button for binary responses that cannot be displayed.
10. The system SHALL provide a per-request timeline panel showing DNS, connect, TLS handshake, TTFB, and download durations; the redirect chain (URL, status, duration per hop); HTTP version; and TLS version, cipher suite, and certificate summary (subject, issuer, validity period).
11. The system SHALL provide a "Raw request as sent" panel showing the bytes and headers actually sent after variables, authentication, and signature are applied, including header order and casing (`AR6`, `AR7`); secret values SHALL be masked by default with an explicit "show" action (`AR11.11`).
12. WHEN the response size exceeds 5 MB THEN the system SHALL stream the body to a temporary spool file on disk and display a paginated raw view without loading the full body into UI memory (`AR12`).
13. The system SHALL provide a "Copy as cURL" action for the request actually sent (not just the definition), using the shared cURL builder (`AR13.8`); secrets SHALL be masked by default and copied in full only via an explicit action (`AR11.11`). *(Fase 6A)*
14. The system SHALL display a Cookies tab showing cookies from response `Set-Cookie` headers (name, value, domain, path, expiry, Secure/HttpOnly/SameSite flags). *(Fase 7, see `AR23`)*

*(AR4.15 retired — saved response examples are owned by `AR8.16`.)*

16. The system SHALL automatically decode `Content-Encoding` gzip, deflate, br, and zstd, display wire (compressed) and decoded sizes, display header size separately from body size, and provide a per-request option to disable automatic decompression to inspect raw bytes.
17. WHEN a `text/event-stream` or chunked response is received THEN the system SHALL display the body incrementally as chunks arrive without waiting for response completion.
18. WHEN HTTP/2 is used THEN the "Raw request as sent" panel SHALL display the limitation label per `AD2a` and MUST NOT claim header order or casing as wire bytes.

### AR5. Request Settings

**Phase:** Fase 5A (except where marked)
**User story:** As a QA engineer, I want to configure transport settings per request, so that I can test APIs under various network conditions.

1. The system SHALL allow setting connect timeout and read timeout separately per request (in milliseconds; 0 means no limit).
2. The system SHALL allow enabling/disabling automatic redirect following with a configurable maximum redirect count (default 10).
3. The system SHALL allow disabling TLS certificate verification per request, with a clearly visible warning when disabled.
4. WHEN a redirect is followed THEN the system SHALL apply configurable rules: preserve or switch method to GET by status (`301`/`302`/`303` vs. `307`/`308`), and SHALL NOT forward `Authorization` to a different host unless explicitly enabled.
5. The system SHALL allow choosing HTTP version preference per request: HTTP/1.1 or HTTP/2 (ALPN negotiation); IF unset THEN the global default applies (`AR23.17`; before Fase 7: HTTP/2 via ALPN); the negotiated version SHALL appear in the timeline (`AR4.10`).
6. The system SHALL allow a proxy override per request or disabling the proxy for that request (global configuration in `AR23`). *(Fase 7)*
7. The system SHALL allow setting the minimum TLS version per request. *(Fase 7)*
8. The system SHALL allow selecting a client certificate per request from those configured in `AR23`. *(Fase 7)*
9. The system SHALL provide a "send without cookies" option per request that neither sends nor stores cookies from the cookie jar. *(Fase 7)*

### AR6. Signature Generation

**Phase:** Fase 5B (except where marked)
**User story:** As a QA engineer, I want the application to compute request signatures automatically and let me compose custom signing pipelines, so that I can test signed APIs without manual computation or scripting.

1. The system SHALL support the following signature types:
   - HMAC (SHA-1, SHA-256, SHA-384, SHA-512, MD5) — *(Fase 5B)*
   - RSA PKCS#1 v1.5 (SHA-256, SHA-384, SHA-512) with PEM or PKCS#8 private key — *(Fase 5B)*
   - Custom signature builder (criteria 3–5) — *(Fase 5B)*
   - JWT (HS256/384/512, RS256/384/512) with header and claims editors and verification — *(Fase 6A)*
   - JWT ES256/384/512 — *(Fase 7)*
   - OAuth 1.0a (HMAC-SHA1, RSA-SHA1, PLAINTEXT) — *(Fase 7)*
   - AWS Signature Version 4 — *(Fase 7)*
   - ECDSA (P-256/P-384/P-521), RSA-PSS (SHA-256/384/512), Ed25519 — *(Fase 7)*
   - Hawk (HMAC-SHA256, payload hash and ext options) — *(Fase 7)*
2. The system SHALL allow saving a signature configuration as a reusable Signature Profile and attaching it to a request, folder, or collection.
3. For HMAC, RSA, and custom signatures, the signing string SHALL be an ordered list of components. Each component SHALL have a source: method, path, query, specific header, body (raw or JSON-minified), timestamp, nonce, literal text, variable (`AR9`), or extracted field from a previous response (`AR9`). Component order and join separator SHALL be user-selectable. JWT, OAuth 1.0a, and AWS SigV4 follow their standard canonicalizations.
4. Each component SHALL support a user-configurable ordered list of transforms, at minimum: trim, lowercase, uppercase, JSON-minify, hash (SHA-1/256/384/512, MD5), hex encode/decode, Base64, Base64URL, URL-encode, sort lines/params, timestamp formatting with time zone offset (e.g. `+07:00`), and join with separator.
5. Body minification SHALL be available as a hash input (raw or JSON-minified), and the body actually SENT SHALL NOT be altered by this option (`AR2`, `AD1`).
6. Output encoding SHALL be selectable: lowercase hex, uppercase hex, Base64, or Base64URL.
7. Signature placement SHALL be selectable as header, query parameter, or body field, with multiple placements supported for a single signature.
8. Timestamps and nonces SHALL be generated automatically when configured: timestamp in Unix seconds, Unix milliseconds, or ISO 8601 with selected time zone offset (e.g. `+07:00`); nonce as UUID or random string of configurable length. Within a single send, generated timestamp and nonce values SHALL be identical across the signing string, every placement, and `{{$timestamp}}` (`AR9.9`).
9. WHEN a request is sent THEN the system SHALL compute the signature over the final request in order: variable resolution → `AR14` authentication → Signature Profile, so auth headers can serve as signing string components.
10. The system SHALL display a live preview of the signing string (per component) and computed signature before sending, updated as config or variables change, without exposing secret or private keys.
11. Secret keys and private keys SHALL be masked by default in the UI and SHALL NOT be written to history, workspace files (`AR19`), or exports in plain text.
12. Users SHALL be able to import a private key from a PEM file or by pasting, including passphrase-protected PEM, stored per `AR11` (OS credential store / envelope encryption > 2,560 bytes).
13. A Signature Profile SHALL be inheritable from collection to folder to request, with override or disable at any level and the active source visible in the request UI (`AR8`).
14. The system SHALL provide editable profile preset templates (not hard-coded logic), at minimum:
   - "BI SNAP Asymmetric Token (RSA-SHA256)": RSA PKCS#1 v1.5 with SHA-256 over `CLIENT_ID|TIMESTAMP`, Base64 output in header (`OQ-1B-1`, `OP-7`)
   - "BI SNAP Symmetric Transactional (HMAC-SHA512)": `METHOD:PATH:TOKEN:lowercase(hex(SHA256(minify(body)))):timestamp`, signed with HMAC-SHA512, Base64 output in `X-SIGNATURE` (`OQ-1B-1`, `OP-7`)
   - "Simple HMAC Header": HMAC-SHA256 over `METHOD\nPATH\nTIMESTAMP`, lowercase hex in `X-Signature`
   - ASAP and Akamai EdgeGrid editable templates *(Fase 7)*
15. A signature SHALL be able to reference fields extracted from a previous response (e.g. access token) via `AR9` variables so the token → sign flow works without scripting.
16. The system SHALL provide built-in RFC self-test vectors for every implemented algorithm (e.g. RFC 4231 for HMAC-SHA), runnable from Settings with pass/fail display per vector.
17. The system SHALL provide a no-code "JWT" Signature Profile form with claims editor, header, algorithm, key variable name, and TTL that generates tokens automatically for header or query placement (`AR14.13`). *(Fase 6A)*
18. WHEN a signature is placed as a body field (`AR6.7`) THEN the body hash SHALL be computed over the body with that signature field omitted (not emptied), the signature SHALL be inserted afterward via a token patch (`AR3.8`), and the preview (`AR6.10`) SHALL show the hashed body and final sent body separately; bodies without body-field placement remain unchanged (`AD1`).

### AR7. Signature Verification & Diff View

**Phase:** Fase 5B (except where marked)
**User story:** As a QA engineer, I want to compare an expected signature with the computed one and diagnose mismatches, so that I can quickly pinpoint client/server discrepancies.

1. The user SHALL be able to enter (a) expected signature only, (b) expected signing string, or (c) expected component values (e.g. an AWS canonical request from a server error) and compare with the computed result.
2. The system SHALL verify response signatures (header or body field) using the configured Signature Profile. *(Fase 7)*
3. The system SHALL display a clear match/mismatch indicator for each verification.
4. WHEN signatures do not match THEN the system SHALL display a side-by-side diff of the signing string and signature highlighting differing characters.
5. The diff view SHALL display each signing string component separately with per-component and per-character highlighting.
6. Verification results SHALL be stored with the request in SQLite history (`AR10`) without secret values (populated from Fase 5B; empty in Fase 5A).
7. WHEN only the expected signature is provided and does not match THEN the system SHALL run variant probing over the full documented matrix:
   - timestamp: `{Unix seconds, Unix milliseconds, ISO 8601 UTC, ISO 8601 +07:00}`;
   - body: `{raw, JSON-minified}`;
   - output encoding: `{lowercase hex, uppercase hex, Base64, Base64URL}`;
   - trailing newline: `{none, \n, \r\n}`;
   - header name casing: `{as-is, lowercase}`;
   - URL-encoding: `{as-is, RFC 3986, form with +}`;
   - HMAC key encoding: `{plain text as-is, Base64-decoded}`.
8. Variant probing SHALL report matching variations, enforce a configurable attempt limit (default 1,200 covering all 1,152 combinations), report if the limit is reached without a match, order attempts by fewest differing dimensions first when lowered, and never display secret values.
9. The probed variation matrix SHALL be documented inside the application and viewable by the user.
10. WHEN timestamp components differ THEN the system SHALL display a clock-skew hint showing the difference in seconds.
11. The system SHALL display a "Mismatch checklist" of hints derived strictly from the diff and probing results (e.g. "body whitespace differs", "timestamp time zone differs"); hints without evidence SHALL NOT be shown.
12. The system SHALL provide a "Copy diff as text" action copying the per-component diff as plain text for bug reports with secrets omitted.

### AR8. Collections

**Phase:** Fase 5A (except where marked)
**User story:** As a QA engineer, I want to save requests into collections with folders, so that I can reuse and organize my test cases.

1. The system SHALL allow creating, renaming, duplicating, and deleting collections.
2. The system SHALL support nested folders within a collection.
3. The system SHALL allow saving, renaming, duplicating, moving (drag-and-drop), and deleting requests.
4. Collections and folders SHALL define shared headers and a shared Signature Profile inherited by descendant requests, with request-level override (`AR6` active from Fase 5B).
5. WHEN deleting a collection or folder THEN the system SHALL confirm with the count of requests and sub-folders to be deleted.
6. The system SHALL mark unsaved changes on open requests and warn before closing.
7. Collections and folders SHALL also define inheritable authentication (`AR14`), variables (`AR9.14`), and pre-request/post-response scripts *(Fase 6A, `AR15`)*; nearest folder wins over parent folder and collection.
8. Every inherited value on a request SHALL display an `"inherited from <collection/folder name>"` indicator without opening a menu, with request-level override and one-action revert to inherited.
9. Moving a request or folder SHALL have a non-drag alternative via a `"Move to..."` action (context menu and keyboard).
10. The system SHALL support multiple collections open simultaneously within one workspace (`AR19`) with no artificial limit below 50 collections.
11. The sidebar SHALL filter/search by request name, folder, method, and URL and return results in < 200 ms for a 2,000-request workspace.
12. Request and folder ordering SHALL be explicit, reorderable via drag-and-drop and Move Up/Down (menu and keyboard), persisted in YAML (`AR19`), and used as default Collection Runner order (`AR17`), with a one-time sort by name or method.
13. The system SHALL allow cloning a request or folder to another collection as an independent copy.
14. Collections and folders SHALL have a Markdown description/documentation field stored in metadata (`AR19`) and rendered in the collection panel.
15. The system SHALL auto-save unsaved request drafts to SQLite every 5 seconds after the last change and offer draft recovery on restart after an abnormal shutdown.
16. The user SHALL be able to save a response as a named "example" on a request (status, headers, body), view it, and compare it with the latest response (`AR25.12`). *(Fase 8)*
17. Collection file storage format follows `AR19`.

### AR9. Environments & Variables

**Phase:** Fase 5A (except where marked)
**User story:** As a QA engineer, I want to switch between dev, staging, and production settings, so that I can run the same request against different servers.

1. The system SHALL allow creating, editing, duplicating, and deleting environments (shared with the Web module via `environments/*.yml`).
2. Each environment SHALL store key/value variables, each optionally marked `"secret"` for masking and credential-store storage.
3. The system SHALL support global variables available in all environments, with environment variables taking higher precedence.
4. Users SHALL be able to switch the active environment from the main window in a single action.
5. Variables SHALL be usable in URL, parameters, headers, body, and Signature Profile fields using `{{name}}` syntax (`AR6` active from Fase 5B).
6. Unresolved variables SHALL be highlighted before sending; hover and autocomplete follow `AR9.13` including secret masking.
7. WHEN the active environment name matches a configurable `"protected"` pattern (e.g. `prod`) THEN the system SHALL display a clearly visible indicator in the main window.
8. Variable resolution SHALL follow `AD5` precedence (highest to lowest): (1) runtime variable (`AR9.11` extraction or `AR15` script); (2) Runner data-file row (`AR17`); (3) active environment; (4) folder variable (nearest folder wins); (5) collection variable; (6) global variable.
9. Dynamic variables available from Fase 5A: `{{$guid}}` and `{{$randomUUID}}` (lowercase UUID v4), `{{$timestamp}}` (Unix seconds), `{{$isoTimestamp}}` (ISO 8601 UTC), `{{$randomInt}}` (0–1000) and `{{$randomInt(min,max)}}`, `{{$randomString(n)}}` (n alphanumeric chars, 1–1024), `{{$randomEmail}}` (`<string>@example.test`). Generated per send and identical across duplicate tokens within one send.
10. IF a variable cannot be resolved at any level THEN the system SHALL highlight it, block sending, and display a confirmation dialog listing unresolved names with `"Send anyway"` (literal token) or `"Cancel"`.
11. The system SHALL provide script-free response-to-variable extraction: JSONPath on JSON body, XPath on XML body *(Fase 6A)*, header, cookie, regex (first capture group) on body/header, or status code, stored into runtime variables or active environment current values; failed extraction SHALL mark the rule failed without overwriting previous values. JSONPath numbers SHALL preserve original token text without rounding (`AD1`, `AR3.10`); environment writes target local SQLite current values only (`AR9.12`).
12. Variables SHALL have type `default` or `secret`, separating `"initial"` value (YAML workspace file) from `"current"` value (local SQLite only, never written to workspace files or exported unless explicitly requested). Secret variables SHALL NOT store initial values in workspace files (`AR11`).
13. Typing `{{` SHALL show autocomplete across all scopes and dynamic variables; hover SHALL show resolved value and source scope. Secret values SHALL display masked (`••••`) with an explicit per-variable `"show"` action.
14. Collections and folders SHALL define their own variables (`AR8.7`), edited from their respective panels.
15. IF the active environment is protected (`AR9.7`) THEN the system SHALL confirm before sending methods other than GET, HEAD, and OPTIONS, naming method, URL, and environment; confirmation may be disabled per workspace.
16. An environment quick-look panel SHALL show all effective variables after `AR9.8` precedence with source scope and masked secret indicators without leaving the workbench.
17. Environment import/export follows `AR13`; YAML storage follows `AR19`.
18. Users SHALL be able to duplicate an environment and compare two environments side by side (added, removed, differing values) with secrets masked. *(Fase 8)*
19. Requests and folders SHALL support an optional `"prerequisite request"`: WHEN a referenced extracted variable is empty or older than its configured TTL (seconds) THEN the prerequisite runs first; chain depth is capped at 5 and cycles SHALL be rejected naming the chain. *(Fase 6A)*

### AR10. Request History

**Phase:** Fase 5A (except where marked)
**User story:** As a QA engineer, I want every request and response saved automatically, so that I can find and repeat previous tests.

1. The system SHALL record every sent API request along with response, timestamp, environment, duration, and signature verification result (`AR7.6`; populated from Fase 5B, empty in Fase 5A).
2. History SHALL be searchable by URL, method, status code, date range, and environment.
3. Users SHALL be able to reopen a history entry as a new editable request or save it into a collection.
4. Users SHALL be able to delete individual entries or clear all history; `"delete entire history"` SHALL ask whether to include pinned entries (default: no).
5. Configurable retention limit SHALL be enforced (default: 1,000 entries or 30 days, whichever is reached first).
6. Secret values SHALL be masked in stored history.
7. History SHALL live in local SQLite (`.noj-test/noj-test.db`, separate from workspace YAML files); losing `.noj-test/noj-test.db` only loses history, current values, drafts, cookies, and cache, never collections or environments (`AD3`).
8. The secret scanner (`AR11`) and masking SHALL run BEFORE writing history to SQLite; tokens, signatures, and secret variable values SHALL NOT be stored raw, and the `Authorization` header value SHALL always be masked with no raw-storage option.
9. Each history entry SHALL display the raw request as sent (`AR4.11`) with `AR10.8` masking applied.
10. Users SHALL be able to pin/star entries; pinned entries SHALL NOT be pruned by `AR10.5` or `AR10.12`.
11. Users SHALL be able to compare responses of two history entries side by side (status, headers, body diff). *(Fase 8)*
12. A configurable total history size limit in MB (default 500 MB) SHALL evict oldest unpinned entries first with a visible notification stating the deleted count; IF only pinned entries remain over budget THEN a warning is shown without deleting pinned entries.
13. History search SHALL also match text in response bodies (SQLite FTS5). *(Fase 8)*
14. A per-workspace option `"do not store response bodies in history"` (default: store) SHALL be provided, the secret scanner (`AR10.8`) SHALL mask findings in stored response bodies, and docs SHALL note that `.noj-test/noj-test.db` relies on OS disk encryption for at-rest encryption.

### AR11. Offline, Local Storage & Secret Security

**Phase:** Fase 5A (except where marked)
**User story:** As a user, I want the application to work without internet and keep my secrets safe, so that I can use it anywhere and my data stays on my computer.

1. All features SHALL work offline. Outbound network traffic SHALL occur ONLY via `noj-http` for user-triggered API calls and explicitly user-triggered actions to user-chosen destinations: OAuth to authorization server (`AR14`), connection tests and PAC URL loading (`AR23`), GraphQL introspection / gRPC reflection (`AR21`), Git pull/push (`AR19`), and opt-in update checks in `src-tauri/src/update.rs` (`requirements.md` R17, `AR26`). UI capabilities and CSP remain strictly zero-network (`scripts/check-network-surface.mjs`).
2. All workspace data SHALL reside locally in deterministic YAML (`AR19`), while history, current values, drafts, cookies, and cache reside in `.noj-test/noj-test.db` (`AD3`).
3. The application SHALL NOT require an account or login.
4. Secrets (signature keys, secret variables) SHALL be stored in the OS credential store via `noj-store` and SHALL NEVER enter workspace YAML files (`AR19`).
5. The application SHALL NOT send telemetry, usage data, or crash reports externally; crash logs remain local and manageable from Settings.
6. Offline verification: with all network adapters disabled, opening workspaces, editing, signing, scripting, running against local targets, history, and import/export SHALL succeed with zero unexpected outbound traffic.
7. WHEN a secret exceeds 2,560 bytes (e.g. RSA-4096 PEM, certificate chain, PFX) THEN `noj-store` SHALL use envelope encryption (wrapping key in OS credential store, ciphertext in local app data).
8. IF the OS credential store is unavailable THEN the system SHALL prompt for a passphrase for an encrypted local vault and SHALL NOT silently fall back to plaintext.
9. Passphrase-protected encrypted secret backup and restore using a memory-hard KDF SHALL be provided for moving secrets between machines; backup files SHALL contain no plaintext secrets.
10. A secret scanner SHALL flag secret-like values (JWT, Bearer header, AWS access key, PEM private key, Basic credentials) in non-secret fields and history *(Fase 5A)*, before export *(Fase 6A, `AR13.17`)*, and before Git commit *(Fase 8, `AR19.17`)*, offering one-click `"Mark as secret"`.
11. Secret value handling SHALL satisfy:
   - (a) secret values SHALL be masked in UI, logs, history, and exports;
   - (b) copying a real secret to the clipboard SHALL require an explicit per-value action and auto-clear after a configurable delay (default 30 seconds).
12. Automated CI tests SHALL inject canary secrets into every secret type across send, sign, import, and export flows at the lowest log level and assert zero canary leakage in log output.
13. From Fase 6A, scripts run in QuickJS Safe mode only (`AR15`, `AD8`), protected environments confirm before mutation (`AR9.15`), and disabled TLS verification shows a persistent warning (`AR5.3`).
14. Local data location SHALL be visible and configurable in Settings, with a confirmed `"Delete all local data"` action removing cache, history, settings, secrets, and logs.
15. WHEN a workspace containing scripts is opened for the first time (e.g. downloaded or cloned) THEN it SHALL open in restricted mode with ALL QuickJS scripts disabled until the user approves `"Trust this workspace?"`. Trust decisions are stored locally per workspace outside workspace YAML files. *(Fase 6A)*
16. The trust decision (`AR11.15`) SHALL be bound to a cryptographic hash of all workspace script files and script configuration; IF that hash changes externally (e.g. after `git pull`) THEN the workspace SHALL revert to restricted mode and request re-approval listing the changed files. *(Fase 6A)*

### AR12. Performance & Platform (API Budgets & Deltas)

**Phase:** Fase 5A (`AR12.13` OS proxy detection in Fase 7)
**User story:** As a user, I want the API module to stay compact, fast, and responsive on an ordinary laptop.

*(Rust host idle memory `<= 150 MB` is governed by [`requirements.md`](requirements.md) R12.3 / ADR-0009; `R12.7` idle memory floor, `R12.8` moved-stub, and `R12.15` stack-selection prototype are retired.)*

1. Reference machines for API targets are **A** (Windows 11, 4 logical cores, 8 GB RAM ±1 GB, SSD) and **B** (Windows 11, Intel i7-13620H class, 16 logical cores, 16 GB RAM, NVMe SSD); measurements on either are valid. With the API module enabled, NSIS installer and portable ZIP SHALL each remain `<= 30 MB` (no bundled Node.js or browser; `scripts/check-bundle-size.mjs`) and cold start to an interactive window SHALL be `< 2 s` (`requirements.md` R12.1–R12.2).
2. UI interactions (typing, tab switching, tree expansion) SHALL NOT be blocked for `> 100 ms` by network or disk operations.
3. Within `< 1 s` of the last byte of a 5 MB JSON response, the viewer SHALL display the first lines of the virtualized pretty view and handle scrolling, searching, and folding at `< 100 ms` interaction latency.
4. WHEN a response exceeds 5 MB THEN the system SHALL stream it to a disk spool and show a raw/truncated preview with a truncation notice.
5. The system SHALL download responses up to 100 MB to disk without UI freezing.
6. Opening an API workspace with 500 requests SHALL take `< 1 s` (`requirements.md` R12.5), scaling to 2,000 requests in `< 3 s` via lazy loading of request bodies/details.

*(AR12.7–AR12.8 retired: Rust host idle budget `<= 150 MB` lives in `requirements.md` R12.3; 1,000-field VFE latency `< 100 ms` lives in `AR3.13`.)*

9. Request cancellation SHALL close the connection and return the UI to ready state in `< 1 s`.
10. After 100 consecutive request sends, Rust host process memory growth SHALL NOT exceed 10% compared to before the first send.
11. Core API flows (compose request, send, inspect response, edit body in Vertical Field Editor, manage environments, save to collection) SHALL meet WCAG 2.2 Level AA (automated and manual audit before release).
12. The API module SHALL run on Windows 10 22H2+ and Windows 11 and render cleanly at 100%–200% high-DPI scaling.
13. Platform-specific API integrations (credential store, file watching, OS proxy detection in Fase 7, protocol handler) SHALL be isolated behind Rust port traits so macOS and Linux remain buildable from the same codebase.
14. Responses SHALL decode UTF-8, UTF-16, and Latin-1 accurately with charset auto-detection (`Content-Type`, BOM, heuristics) and per-response manual override; non-Latin and RTL text SHALL render cleanly.

*(AR12.15 retired — Rust + Tauri 2 + Svelte 5 stack is already validated.)*

16. A `noj-http` fidelity spike in `E19` SHALL validate `AD2`/`AD2a` on the reference machine before implementation freeze: custom methods, CONNECT/TRACE, verbatim URLs without normalization, HTTP/1.1 header order and casing, exact wire-byte capture, proxy tunneling, and TLS error sub-causes (`OQ-1A-5`).

### AR13. Import & Export

**Phase:** Fase 6A (except where marked)
**User story:** As a user switching from Postman, Insomnia, or `.bru` collections, I want to import existing collections and export them back, so that migrating between tools is lossless and reversible.

1. The system SHALL import Postman Collection v2.0 and v2.1 JSON files, including nested folders, requests, headers, parameters, all `AR2` body types, auth, collection/folder variables, disabled flags, descriptions, and pre-request/test scripts.
2. The system SHALL import Postman environment and globals files: `"current value"` imports to local SQLite only (`AR19`), `"initial value"` enters workspace YAML, and secret-scanner matches (`AR11`) are flagged and moved to secret storage.
3. WHEN an imported item uses an unsupported feature THEN importable parts SHALL be imported with a summary of skipped items.
4. The system SHALL export collections and environments in `noj-test`'s YAML workspace format (`AR19`) as a folder, single ZIP, or single JSON file.
5. Exports SHALL exclude secret values by default; including secrets SHALL require an explicit option producing a passphrase-encrypted archive (`AR11`), never unencrypted secrets.
6. Sharing SHALL occur offline via workspace folders (Git-friendly) or export ZIPs; no online share links or cloud sync SHALL exist (`AD12`).
7. The system SHALL import cURL (pasted text or file) covering `-H`, `-d`, `--data-raw`, `--data-binary`, `-F`, `-u`, `-X`, `-k`, `--compressed`, plus bash (`\`, single quotes), Windows cmd (`^`, double quotes), and PowerShell (`` ` ``) line continuations and quoting.
8. The system SHALL export requests as cURL reproducing method, URL, headers, and body; this builder is the sole owner of cURL generation and is reused by `"Copy as cURL"` (`AR4.13`).
9. Imported Postman scripts SHALL convert to `AR15`/`AR16` using the documented `pm.*` subset; unsupported calls SHALL be listed with line numbers in the import report and kept as inactive comments without silent deletion or execution.
10. No script SHALL execute during import.
11. Import SHALL show a preview tree before writing anything so users can selectively include/exclude items.
12. Name conflicts SHALL follow the user's chosen policy: skip, rename (sequential numeric suffix), or overwrite.
13. Import SHALL produce an exportable text report listing counts and details of imported, converted, skipped, and failed items with reasons.
14. Invalid imported variable characters (outside letters, digits, `_`, `-`, `.`) SHALL be replaced with `_` and all `{{...}}` references rewritten consistently with zero dangling references, recorded in the report.
15. File fields in imported form-data SHALL be marked `"reattach file"` because foreign file paths cannot be trusted.
16. Importing 10,000 requests SHALL keep UI interaction `< 100 ms` with progress and cancel controls; cancellation SHALL leave no half-written items.
17. The secret scanner (`AR11`) SHALL run before every export and present findings before writing any file.
18. The system SHALL import OpenAPI 3.x and Swagger 2.0 (folders per tag, body examples, `servers` as environment variables, security schemes mapped to available `AR14` types per `AR27.15`). *(Fase 6A, required by `AR27`)*
19. The system SHALL import Insomnia v4/v5 exports, Bruno `.bru` collections, and HAR files. *(Fase 8)*
20. The system SHALL export collections to Postman Collection v2.1 JSON re-importable without losing method, URL, headers, body, and auth. *(Fase 8)*
21. The system SHALL export collections to Bruno `.bru` collections and Insomnia exports, and saved responses (`AR8.16`) to HAR, with a conversion report and secret handling per `AR13.5`. *(Fase 8)*
22. OpenAPI import (`AR13.18`) SHALL also populate catalog fields (`AR27.3`) preserving JSON Schema constraints (type, required, enum, min/max, length, pattern, format, nullable) without loss. *(Fase 6A/6B)*

### AR14. Authentication

**Phase:** Fase 5A (except where marked)
**User story:** As a QA engineer, I want to configure authentication once on a collection or folder and inherit it into requests, so that I do not repeat credentials.

1. The system SHALL support No auth, Basic, Bearer, and API Key (header, query parameter, or cookie). *(Fase 5A)*
2. Authentication SHALL inherit from collection to folder to request, with override or No auth and visible inheritance source in the UI.
3. All authentication values SHALL support `{{variable}}` (`AR9`).
4. Secret fields (password, token, API key) SHALL be masked by default and stored per `AR11`, never in workspace YAML (`AR19`).
5. Application order SHALL be: variable resolution → authentication → Signature Profile (`AR6.9`; active from Fase 5B) → send.
6. The system SHALL support OAuth 2.0 grants, each independently testable *(Fase 7)*:
   - (a) authorization code + PKCE with loopback redirect to localhost;
   - (b) client credentials;
   - (c) password;
   - (d) device code;
   - (e) implicit grant SHALL NOT be offered.
7. `"Get new token"` SHALL communicate directly with the authorization server with no intermediary service. *(Fase 7)*
8. Tokens SHALL auto-refresh before or upon expiry when a refresh token exists, displaying expiry time. *(Fase 7)*
9. OAuth tokens SHALL be stored per `AR11`, allowing multiple named tokens per environment. *(Fase 7)*
10. The system SHALL support Digest authentication. *(Fase 7)*
11. The system SHALL support NTLM/Negotiate (Windows integrated authentication via native Windows SSPI / `windows-rs`; `OQ-3-1`). *(Fase 7)*
12. Hawk and AWS Signature V4 live in `AR6.1`; ASAP and Akamai EdgeGrid live as editable Signature Profile templates (`AR6.14`), not built-in `AR14` types. *(Fase 7)*
13. Bearer auth SHALL allow a custom prefix (default `Bearer`) and Basic SHALL allow UTF-8 or Latin-1 encoding *(Fase 5A)*; `"JWT Bearer"` SHALL use the JWT Signature Profile (`AR6.1`) with HS256/384/512 and RS256/384/512 in *(Fase 6A)* and ES256/384/512 in *(Fase 7)*.
14. OAuth 2.0 client authentication SHALL support client secret (Basic or body), signed JWT client assertion (`private_key_jwt` via `AR6`), and mTLS (`AR23.12`), plus custom parameters on token/authorization requests (audience, resource, scope, extra headers). *(Fase 7)*

### AR15. Scripting (QuickJS Sandbox)

**Phase:** Fase 6A (except where marked)
**User story:** As a QA engineer, I want to run JavaScript scripts before sending requests and after receiving responses, so that I can automate token flows, dynamic values, and custom signing inside the application.

1. The system SHALL support pre-request and post-response scripts at request, folder, and collection levels.
2. Pre-request scripts SHALL run collection → folder (outermost to innermost) → request; post-response scripts SHALL run request → folder (innermost to outermost) → collection, configurable per collection and persisted in YAML (`AR19`).
3. All API scripts SHALL execute in `noj-engine`'s QuickJS sandbox in Safe mode: zero direct filesystem, process, or raw network access except through `sendRequest` (`AD8`).
4. Unrestricted host-runtime scripting ("Developer mode") SHALL NOT be provided (`AD8`, `OQ-2-1`). WHEN a workspace is opened from a new or untrusted source (e.g. a Git clone) THEN it SHALL open in restricted mode per `AR11.15` (all scripts disabled) until the user approves the workspace trust prompt.
5. The script API (`noj.*` and `pm.*`) SHALL expose the following independently testable groups:
   - (a) read/modify request (URL, headers, parameters, body);
   - (b) read response (status, headers, body as text/JSON, timing);
   - (c) get/set variables at every `AD5` scope (runtime, environment, folder, collection, global, including secrets);
   - (d) `sendRequest` for auxiliary HTTP requests;
   - (e) flow control (`setNextRequest`, skip request, stop run);
   - (f) crypto helpers;
   - (g) date/time helpers;
   - (h) `console`;
   - (i) cookie jar access: read, set, delete cookies per `AR23` (equivalent to `pm.cookies`; active from Fase 7);
   - (j) timers and delays: `sleep(ms)` and `setTimeout` bounded by the script timeout (`AR15.12`).
6. `sendRequest` SHALL honor request TLS and redirect settings (`AR5`), plus proxy and client certificates once `AR23` ships *(Fase 7)*.
7. Crypto helpers (SHA-1/256/384/512/MD5, HMAC, RSA sign/verify, Base64/Hex, random bytes, UUID) SHALL call the same `noj-core` implementation as `AR6` for identical outputs.
8. A documented Postman-compatible `pm.*` subset (supported/unsupported member table, `OP-5`) SHALL cover at minimum `pm.environment`, `pm.globals`, `pm.variables`, `pm.collectionVariables` (`get`/`set`/`unset`), `pm.request`, `pm.response` (`code`, `headers`, `json()`, `text()`, `responseTime`), `pm.test`, `pm.expect`, and `pm.sendRequest`.
9. Unsupported script members SHALL be flagged statically at import and edit time with line numbers and SHALL NOT be silently dropped or left to fail only at runtime.
10. The script editor SHALL provide syntax highlighting and API autocomplete; thrown errors SHALL display message, line/column, and stack in the Console.
11. `console` calls (`log`, `info`, `warn`, `error`) SHALL appear in the Console panel with level, timestamp, and originating request link, and in the request timeline (`AR4`).
12. Each script execution SHALL enforce a configurable hard timeout (default 30 s) and QuickJS memory limit (default 256 MB); exceeding either terminates the script, logs the error, and keeps the UI responsive.
13. Scripts SHALL NOT read secrets belonging to other workspaces.
14. Scripts SHALL be able to set custom signature input values consumed by `AR6` components.
15. The system SHALL provide `"Run script only"` (dry-run) with sample request/response and zero network traffic, plus deterministic mode (fixed PRNG seed and fixed clock).
16. A trivial script (single statement, no I/O) SHALL add `< 50 ms` overhead per request.
17. Built-in offline script libraries bundled inside QuickJS SHALL include at minimum chai-style assertions, lodash-compatible utilities, XML-to-object conversion, JSON Schema validator, date utilities, and crypto-js (`pm.*` compatibility); importing/requiring any module outside this documented allowlist SHALL fail with an error naming the module.
18. Scripts SHALL provide `jwt.sign(claims, {alg, key/secretVar, header, expiresIn})`, `jwt.decode`, and `jwt.verify` sharing `AR6`'s Rust implementation (HS256/384/512 and RS256/384/512 in Fase 6A; ES256/384/512 in Fase 7).
19. An `"Insert snippet"` menu SHALL offer parameterized snippets (create JWT, login-and-store-token, timestamp, nonce, HMAC header, body hash, Base64, random data, set header) generating editable scripts, plus developer-provided custom snippets in handoff packages (`AR27.5`).
20. WHEN a script or Signature Profile produces a token with an `exp` claim or configured TTL THEN the system SHALL store it in a runtime variable and regenerate it automatically upon expiry or 30 seconds before expiry (configurable; related to `AR9.19`).

### AR16. Assertions & Test Results

**Phase:** Fase 6A (`AR16.11` in Fase 6B)
**User story:** As a QA engineer, I want to verify responses automatically with no-code assertions or scripts, so that pass/fail results appear immediately.

1. Every request SHALL have a Tests tab with a no-code assertion builder.
2. The builder SHALL support independently testable assertion types:
   - (a) status code;
   - (b) status class (2xx/3xx/4xx/5xx);
   - (c) header exists/equals/matches regex;
   - (d) body JSONPath equals/contains/has type/exists/length;
   - (e) body XPath (XML) equals/contains/exists/node count;
   - (f) body contains text or matches regex;
   - (g) response time `< N ms`;
   - (h) response size `< N bytes`;
   - (i) JSON Schema validity;
   - (j) signature verification result (`AR7`).
3. The system SHALL support script-based tests `test(name, fn)` with `expect`-style assertions (`AR15`).
4. The results panel SHALL show pass/fail/skip counts, message per assertion, expected vs. actual values, and duration.
5. Assertions SHALL persist in request YAML (`AR19`) and inherit from collections/folders with deeper-level overrides.
6. Failed assertions SHALL NOT hide or prevent displaying the response.
7. Assertions referencing secret values SHALL display masked values (`AR11`).
8. Test results SHALL be recorded in SQLite history (`AR10`).
9. Right-clicking a JSON field in the response viewer SHALL offer `"Add assertion"` creating a pre-populated JSONPath assertion.
10. Test results SHALL export as JUnit XML and JSON using the same schema as `noj-cli` (`AR18`).
11. The system SHALL provide a catalog response-schema assertion (`AR27.3c`) using the same JSON Schema validator as `AR16.2(i)` reporting every violating field path, reused by Auto-Test (`AR28.4`). *(Fase 6B)*

### AR17. Collection Runner & Web-API Step Integration

**Phase:** Fase 6A (except where marked)
**User story:** As a QA engineer, I want to run collections with data files and invoke saved API calls from Web tests, so that I can automate regression and end-to-end flows.

1. The runner SHALL execute a selected collection, folder, or request in persisted order (`AR8.12`).
2. The runner SHALL support iteration counts and environment selection, confirming before starting when the environment is protected (`AR9.7`, `AR9.15`).
3. The runner SHALL support CSV, JSON, and Excel `.xlsx` data files (reusing `noj-test`'s shared data engine from `#462`), previewing first rows and column mapping and handling UTF-8 BOM.
4. The runner SHALL support inter-request delay (ms), stop-on-first-failure, and N retries with delay on failure.
5. The runner SHALL support per-iteration environments and skipping/disabling individual requests in a run.
6. The runner SHALL honor `setNextRequest` from scripts (`AR15`).
7. Execution SHALL be sequential by default; optional parallel iterations SHALL cap at 10 concurrent iterations.
8. Live progress plus pause, resume, and cancel (`< 1 s` cancellation) SHALL be shown during a run.
9. Per-request reports SHALL display status, assertions (`AR16`), timing, and signature verification (`AR7`) with a failures-only filter.
10. Run reports SHALL save as JSON and single-file offline HTML and be reopenable in the app.
11. A 1,000-request run SHALL keep UI interaction `< 100 ms` and Rust host memory `<= 500 MB` on the reference machine (`AR12`).
12. The runner SHALL honor cookies and proxy settings (`AR23`). *(Fase 7)*
13. The runner SHALL provide script-free execution conditions per request/folder (e.g. `{{status}} == "ok"`) and repeat-until-condition-met with attempt limit and delay (ms), failing the request if attempts exhaust.
14. `"Save variable changes to environment current values"` (`AR9.12`) SHALL default OFF for Runner and CLI and ON only for manual GUI sends; run reports SHALL summarize changed variables (secrets masked).
15. The runner SHALL serve as the execution engine for Auto-Test (`AR28`) so delays, `< 1 s` cancel, variable persistence (`AR17.14`), cookies/proxy (`AR17.12`), and reporting (`AR17.10`) behave identically. *(Fase 6B)*
16. Parallel iterations (`AR17.7`) SHALL isolate runtime variables per iteration; runtime variables live for one run (or manual send) and are discarded unless persisted per `AR17.14`.
17. A Web Test (`requirements.md` R2) SHALL be able to invoke a saved API request as a test step, passing active environment/runtime variables and storing extracted response values for subsequent Web steps (`OQ-1A-3`). *(Fase 6A)*

### AR18. Headless CLI (`noj-cli api`)

**Phase:** Fase 6A (`AR18.15`–`AR18.17` in Fase 6B)
**User story:** As a QA/DevOps engineer, I want to run API collections, auto-tests, and catalog syncs from `noj-cli` in CI, so that automation runs headless with identical engine results.

1. `noj-cli` SHALL run headless without a GUI, display, or Tauri runtime (Windows Server, Linux, macOS CI agents) using the exact same Rust engine crates as the GUI (`AD9`).
2. `noj-cli api run` SHALL execute a workspace, collection, folder, or request by path or name with `--workspace`.
3. `noj-cli api run` SHALL support environment, iteration, and data-file options (`AR17`).
4. Variable overrides SHALL be supported via CLI flags and OS environment variables.
5. Secrets SHALL be supplied via environment variables or encrypted secret files (never required as plaintext CLI flags) and SHALL be masked in all CLI output.
6. For CI environments without an OS credential store, the CLI SHALL accept an encrypted secret file decrypted with a passphrase from an environment variable (`AR11`); this file SHALL live outside the workspace and never enter workspace YAML (`AR19.3`).
7. Exit codes SHALL be: `0` success, `1` test failure or `validate` findings, `2` usage/configuration/schema error, `3` runtime/network error; when both test failures and runtime errors occur, exit code SHALL be `3`.
8. Reporters SHALL include console, JSON, JUnit XML, and HTML with deterministic ordering for clean diffs.
9. `noj-cli api run` SHALL support `--bail`, `--timeout`, and `--insecure` (printing a warning).
10. Golden-workspace parity tests SHALL prove identical JSON output between GUI and `noj-cli` except timing fields (`AD9`).
11. `noj-cli` SHALL verify workspace `schemaVersion` (`AR19`) and exit with code `2` on a newer unsupported schema (GUI opens read-only per `AR19.5`).
12. `noj-cli api validate` (and documented `--help`) SHALL check unresolved variables, missing files, invalid signature profiles, secret-scanner findings (`AR11`), and non-portable paths outside the workspace (`AR2.8`, `AR19.12`), exiting with code `1` on findings and `2` on usage/config errors.
13. `noj-cli` SHALL make zero network calls other than executed requests and explicitly requested user actions (OAuth, connectivity tests); zero update checks and zero telemetry (`AD10`).
14. Documentation SHALL provide runnable CI snippets for GitHub Actions, GitLab CI, and Azure Pipelines.
15. `noj-cli api autotest <catalog>` SHALL run Auto-Test (`AR28`) supporting environment, `--tag`, `--endpoint`, `--category`, `--max-cases`, `--seed`, `--dry-run`, `--destructive`, `--allow-protected`, and `--changed` (`AR28.17`), with `AR18.7`/`AR18.8`/`AR28.6` reporters and GUI parity (`AD9`). *(Fase 6B)*
16. `noj-cli api catalog` SHALL provide `init`, `validate`, `diff`, `sync --from <file>` (`--dry-run`, `--yes`, `--prune` per `AR27.18`), and `apply --from <file.json>` (applying `AD15` endpoint lists with `AR29.9` merge rules), sharing one Rust validation/format implementation with the GUI (`AD9`, `AD15`) and never touching QA overlays or writing secrets. *(Fase 6B; inference source in Fase 7)*
17. `noj-cli api catalog` commands SHALL accept `--workspace <path>`, otherwise search upward for `noj-test.workspace.yml` (exiting code `2` with a hint to `catalog init` if not found); write commands (`init`, `sync`, `apply`) SHALL write atomically (`AR19.6`) under `catalog/.lock` (exit code `2` naming lock holder if busy). `noj-cli --version --json` SHALL report app version, CLI version, active modules, and supported `catalogFormat` (`AR29.15`). `catalog apply` from inference SHALL refuse non-interactive execution without review (`AR29.2`). *(Fase 6B)*
18. WHEN `noj-cli` runs a workspace containing scripts THEN scripts SHALL be disabled by default (`AR11.15` restricted mode) and enabled only via explicit `--trust-scripts` (QuickJS Safe mode only; no host-runtime escape per `AD8`). IF scripts are disabled and required THEN `noj-cli` SHALL exit with code `2` naming the script file.

### AR19. File-Based Storage Format & Git

**Phase:** Fase 5A (except where marked)
**User story:** As a QA engineer, I want API collections, environments, and catalogs stored as deterministic YAML files in the workspace folder, so that I can diff and share them in Git without an account or cloud.

1. A workspace is a folder anchored by `noj-test.workspace.yml`; each API request is one YAML file under `collections/`, each folder has one `_folder.yml` metadata file, and each environment is a separate file under `environments/`.
2. All workspace YAML files SHALL be deterministic human-readable text (`serde-saphyr`, stable key/item ordering, no volatile timestamps) so re-saving without edits yields byte-for-byte identical output and clean Git diffs (`AD3`).
3. Secrets SHALL NEVER be written to workspace files; files reference secrets by variable name only (`AR9.12`, `AR11`).
4. Each file SHALL include a `schemaVersion` field; opening an older schema SHALL automatically back up the workspace before migrating forward.
5. IF a workspace has a newer `schemaVersion` than supported THEN the GUI SHALL open it read-only naming the version and forbid all writes (CLI exits code `2` per `AR18.11`).
6. File writes SHALL be atomic (temp file in same folder, then rename) so forced shutdowns never truncate files.
7. External file changes SHALL be detected within `<= 2 s` and reloaded; IF an open item has unsaved edits THEN a conflict prompt (`keep mine` / `take from disk` / `compare`) SHALL protect unsaved edits.
8. File names derived from request/folder names SHALL be sanitized: replacing Windows-forbidden characters (`<>:"/\|?*`), rejecting reserved names (`CON`, `PRN`, `AUX`, `NUL`, `COM1`–`COM9`, `LPT1`–`LPT9`), stripping trailing dots/spaces, and keeping full paths `<= 260` characters while preserving display names inside YAML.
9. Case-insensitive name collisions (e.g. `Login` vs. `login`) SHALL receive a deterministic unique suffix without overwriting existing files.
10. Unknown YAML fields (from newer versions or external tools) SHALL be preserved losslessly on load and save (`ADR-0010`).
11. A `"Reveal in folder"` action SHALL be available for collections, folders, requests, and environments.
12. Workspaces SHALL be portable: referenced files inside the workspace (body file, non-secret client cert, runner data file, schema) SHALL be stored as relative `/`-separated paths; files outside the workspace (`AR2.8`) store absolute paths marked `"not portable"` and reported by `validate` (`AR18.12`).
13. Opening a 2,000-request workspace SHALL take `< 3 s` on the `AR12` reference machine via lazy loading of request contents (`AR12.6`).
14. The UI SHALL integrate with local `git` CLI (`OQ-4-1`): per-request status (modified/added/deleted/conflict), diff against `HEAD`, stage/commit, branch switching, and pull/push using the user's existing Git credentials. *(Fase 8)*
15. The system SHALL NEVER perform automatic commit, push, or pull; every Git action SHALL be explicitly user-triggered. *(Fase 8)*
16. Merge conflicts SHALL display at request/field granularity (`ours` / `theirs` / `result`) with a YAML field-level merge driver (`OQ-4-1`), not raw conflict text only. *(Fase 8)*
17. Staging or committing SHALL run the secret scanner (`AR11`) on staged files and block if secret-like values are found, listing files and lines. *(Fase 8)*
18. The application SHALL provide a recent workspaces list (`>= 10` entries), Open/Close workspace actions, and multi-window support for opening multiple workspaces simultaneously with independent state, tabs, and active environment. *(Fase 5A)*
19. The API catalog (`AR27`) SHALL reside in `catalog/` as plain-text files in the open `AD15` format complying with `AR19.1`–`AR19.3`, separating the developer layer from QA overlays (`catalog/overlay/<user-id>/` per user derived from Git author email at workspace join, and `catalog/overlay/shared/` modified only via explicit promote), with overlay item IDs prefixed by `<user-id>` to avoid merge conflicts between QA engineers. *(Fase 6B)*
20. Concurrent writes to the same workspace or `.noj-test/noj-test.db` by two processes (GUI + CLI or two windows) SHALL be prevented via a per-workspace lock; a second process without the lock SHALL open read-only naming the lock holder. *(Fase 5A)*

### AR20. Code Snippet Generator

**Phase:** Fase 8
**User story:** As a QA engineer, I want to generate client code from a resolved request, so that developers can reproduce tests in their own language.

1. Snippets SHALL be generated from the final resolved request (variables substituted, auth and `AR6` signature applied).
2. Supported targets SHALL be exactly: cURL (`bash`, `PowerShell`, `cmd`); JavaScript (`fetch`, `axios`); Python (`requests`, `httpx`); Go (`net/http`); Java (`HttpClient`, `OkHttp`); C# (`HttpClient`); PHP (`cURL`, `Guzzle`).
3. Users SHALL be able to toggle between resolved variable values and preserved `{{var}}` placeholders.
4. Users SHALL be able to include or exclude signature computation code for HMAC and RSA according to the target support matrix (with an explicit limitation comment where unsupported):
   - cURL bash: HMAC yes, RSA yes (`openssl`)
   - cURL PowerShell: HMAC yes, RSA yes (`System.Security.Cryptography`)
   - cURL cmd: HMAC no, RSA no
   - JavaScript fetch & axios: HMAC yes, RSA yes (`crypto`/Web Crypto)
   - Python requests & httpx: HMAC yes (`hmac`), RSA no
   - Go `net/http`: HMAC yes, RSA yes (`crypto/hmac`, `crypto/rsa`)
   - Java `HttpClient` & `OkHttp`: HMAC yes, RSA yes (`javax.crypto.Mac`, `java.security.Signature`)
   - C# `HttpClient`: HMAC yes, RSA yes (`System.Security.Cryptography`)
   - PHP cURL & Guzzle: HMAC yes (`hash_hmac`), RSA yes (`openssl_sign`)
5. Secrets in snippets SHALL be masked by default; revealing them SHALL require an explicit per-snippet opt-in.
6. Snippets SHALL offer copy-to-clipboard and save-to-file actions.
7. Binary bodies and unedited JSON SHALL be emitted byte-for-byte identical (`AD1`).
8. Golden-file tests for every target SHALL execute generated snippets against a local echo server and verify identical method, path, headers, and body bytes.

### AR21. Additional Protocols (GraphQL, WebSocket, SSE, gRPC)

**Phase:** Fase 9 *(built-in via `tonic` and `tokio-tungstenite`, gated by the `<= 30 MB` bundle size budget per `OQ-5-1`)*
**User story:** As a QA engineer, I want to test GraphQL, WebSocket, Server-Sent Events, and gRPC APIs in the same application as plain HTTP, so that I do not need to switch tools.

*General (all protocols)*

1. Each protocol SHALL be savable in collections (`AR8`), support `{{variable}}` and dynamic variables (`AD5`, `AR9`) in URL, headers, metadata, and message bodies, and record protocol type, start time, duration, and message count in history (`AR10`).
2. Stream messages stored in history and timelines SHALL apply `AR11` secret masking and never store secrets in plain text.
3. Stream message lists (WebSocket, SSE, gRPC) SHALL be virtualized and stay responsive at 10,000 messages; exceeding a configurable cap (default 10,000 messages or 50 MB per session) SHALL drop oldest rows, display an `"N messages truncated"` notice, and offer session export before truncation.
4. Scripting (`AR15`), assertions (`AR16`), and Collection Runner (`AR17`) SHALL support GraphQL and gRPC unary; WebSocket, SSE, and gRPC streaming SHALL be skipped by the runner with `"not supported by runner"` (neither passed nor failed).
5. Signatures (`AR6`) and authentication (`AR14`) SHALL apply to GraphQL (body), WebSocket (handshake), SSE (initial request), and gRPC (metadata, plus serialized unary message body).

*GraphQL*

6. The system SHALL provide a GraphQL query editor with syntax highlighting, JSON variables panel, and operation name selector populated from the query document.
7. Queries, mutations, and subscriptions SHALL execute over HTTP (`POST` `application/json` with `query`, `variables`, `operationName`; subscriptions over SSE or WebSocket by user choice).
8. GraphQL JSON variables SHALL obey `AD1` (lossless raw text, unrounded 64-bit integers, unedited bodies sent byte-for-byte).
9. Schema loading SHALL support introspection queries cached locally per endpoint and local `.graphql`/SDL or `.json` files, continuing to work offline from cache without error.
10. A schema documentation/explorer panel and autocomplete for fields, arguments, and types SHALL respond within 200 ms on the `AR12` reference machine.
11. GraphQL responses containing an `errors` array SHALL display `errors` (including `path` and `locations`) separately from `data` even on HTTP 200.

*WebSocket*

12. WebSocket requests SHALL support connect/disconnect, custom handshake headers, and subprotocols (`Sec-WebSocket-Protocol`).
13. Users SHALL be able to send text, binary (file or hex), and JSON messages, and save named message templates on the request.
14. The message timeline SHALL show direction (sent/received), millisecond timestamp, frame type (`text`/`binary`/`ping`/`pong`/`close`), and byte size, including ping/pong frames.
15. On disconnect, close code and reason SHALL be displayed; auto-reconnect SHALL default to DISABLED with configurable delay and max attempts.

*Server-Sent Events (SSE)*

16. SSE streams SHALL display live-growing events with `event`, `id`, `data`, and `retry` fields plus a Stop button; SSE requests SHALL support any HTTP method, headers, and body (`AR2`), and `text/event-stream` responses on plain HTTP requests SHALL offer the live event view (`AR4.17`).
17. On reconnect after drop, the client SHALL send `Last-Event-ID` from the last received event and honor server `retry` hints.

*gRPC*

18. gRPC SHALL load service definitions from `.proto` files (with include paths) or server reflection, remaining usable offline with local `.proto` files.
19. gRPC SHALL support unary, server streaming, client streaming, and bidirectional streaming calls, including sending subsequent messages, half-close, and cancellation.
20. Protobuf messages SHALL be editable as JSON in the Vertical Field Editor (`AR3`) guided by the message schema (types, enums, repeated, map, oneof).
21. gRPC SHALL support custom metadata, per-call deadline (ms), TLS, and mTLS using `AR23` client certificates.
22. Responses SHALL display gRPC status code (name and number), status message, response headers, and trailers; expired deadlines SHALL display `DEADLINE_EXCEEDED`.

### AR22. Local Mock Server

**Phase:** Fase 9 *(built-in via `hyper`, gated by the `<= 30 MB` bundle size budget per `OQ-5-1`)*
**User story:** As a QA engineer, I want to run a local mock server from saved examples and OpenAPI specs, so that I can test clients and failure scenarios without the real backend.

1. Start/stop controls SHALL run a mock server on a configurable loopback port (default auto-selected from 49152–65535) displaying status and base URL.
2. Default bind address SHALL be `127.0.0.1` only; binding to a LAN interface SHALL require explicit opt-in with a network-exposure warning.
3. Routes SHALL be creatable from saved collection response examples (`AR8.16`) and imported OpenAPI specs (`AR13`), generating schema examples when none exist.
4. Routes SHALL match by method and path (with path params such as `/users/{id}`) plus optional query, header, and body (JSONPath or regex) matchers.
5. Multiple matching routes SHALL resolve by specificity: (1) literal path segments over path params, (2) more additional matchers, (3) earliest route order; unmatched requests SHALL return `404` naming the three closest routes by path edit distance sorted ascending.
6. Each route SHALL specify status code, headers, and body; non-templated bodies SHALL be sent byte-for-byte.
7. Each route SHALL support fixed latency (ms) or random range (`min`–`max` ms).
8. Each route SHALL simulate failures: error percentage (`0`–`100%`) with custom error response, connection reset, and timeout.
9. Response bodies and headers SHALL support templating with `AD5` variables, dynamic variables (`{{$guid}}`, `{{$timestamp}}`, etc.), and incoming request properties (method, path, path params, query, headers, JSONPath body).
10. A searchable, clearable request log (capped at default 1,000 entries) SHALL record time, method, path, matched route or `"no match"`, status sent, and latency.
11. Route, example, or config edits while running SHALL hot-reload without restart within 1 second.
12. `noj-cli api serve` SHALL run the mock server headlessly (collection or OpenAPI input, port, bind options), exiting with code `3` if the port is unavailable and code `2` on invalid config (`AR18.7`).
13. The mock server SHALL send zero data off-machine and make zero outbound connections (no proxy-through).
14. Local TLS SHALL be supported via an app-generated self-signed certificate or user-supplied cert/key, with trust instructions.
15. The mock server SHALL serve `>= 100 req/s` on the `AR12` reference machine without artificial latency while adding `<= 50 MB` idle memory above baseline.

### AR23. Cookies, Proxy & Certificates

**Phase:** Fase 7
**User story:** As a QA engineer, I want centralized management of cookies, proxies, certificates, and DNS overrides, so that I can test APIs behind corporate networks and mTLS.

*Cookies*

1. Each workspace SHALL have a cookie jar honoring RFC 6265 (`domain`, `path`, `expiry`, `Secure`, `HttpOnly`, `SameSite`) for `Set-Cookie` ingestion and outbound requests.
2. Cookies SHALL be viewable per domain with search, add, edit, delete, visible flags (`httpOnly`, `secure`, `sameSite`, `expiry`), and confirmed `"delete all"`.
3. Optional per-environment cookie jar isolation (default disabled) SHALL prevent cross-environment cookie leakage.
4. Sent cookies SHALL appear in `"Raw request as sent"` (`AR4.11`); per-request bypass is controlled by `AR5.9`.
5. Cookie jar JSON import/export SHALL run the `AR11` secret scanner before export and exclude secret-like values by default.

*Proxy*

6. The system SHALL auto-detect the OS system proxy by default (`AR12.13`) and support manual HTTP, HTTPS, and SOCKS5 proxies with optional authentication.
7. Proxy credentials SHALL be stored as secrets per `AD4` and never written to workspace YAML (`AR19`), history, or exports.
8. A `no-proxy` bypass list SHALL support wildcards and CIDRs (e.g. `*.internal.example`, `10.0.0.0/8`).
9. Per-workspace proxy settings SHALL override global proxy settings.
10. PAC files (URL or local file) SHALL evaluate inside QuickJS without network access beyond loading the file; IF `dnsResolve`/`myIpAddress` cannot run safely in the sandbox THEN the system SHALL display a warning and treat it as `"unknown"` rather than failing silently, with sandbox limits documented before Fase 7 release (`OQ-3-1`, `OP-6`).
11. Proxy `"Test connection"` SHALL distinguish authentication required (HTTP 407), proxy unreachable, and TLS certificate replaced by an intercepting proxy.

*Certificates & TLS*

12. Client certificates (mTLS) SHALL be configurable per host pattern (`api.example.com`, `*.example.com:8443`) in PEM (cert + key) and PKCS#12/PFX with passphrase, with keys/passphrases stored per `AD4` (envelope encryption > 2,560 bytes).
13. Custom CA bundles (PEM) SHALL be trustable alongside the OS trust store, plus a `"trust custom CAs only"` option.
14. The request timeline (`AR4.10`) SHALL include a certificate detail viewer displaying the full server certificate chain (subject, issuer, validity, SHA-256 fingerprint, SAN).
15. A warning SHALL be shown WHEN a server certificate or configured client certificate expires in 30 days or less.
16. Globally disabling TLS verification SHALL require per-session confirmation and show a permanent banner while active (per-request override follows `AR5.3`).
17. Global HTTP version default SHALL support HTTP/2 (ALPN negotiation) or HTTP/1.1-only with per-request override (`AR5.5`), displaying the negotiated version in the timeline (`AR4.10`). **HTTP/3 (QUIC) is explicitly out of scope (`AD12`, `OQ-3-1`).**

*Diagnostics & DNS*

18. A `"Test connectivity"` panel SHALL accept a URL and report DNS resolution (IPs), TCP connect, and TLS handshake (version, cipher, verification) with per-step durations and failure categorization.
19. Per-workspace hosts-style DNS overrides (`host -> IP`) SHALL connect to the override IP while preserving original SNI and `Host` header, indicating `override` vs. `DNS` in the timeline (`AR4.10`).
20. Non-secret network config (no-proxy list, cert host patterns, DNS overrides) SHALL persist in workspace YAML (`AR19`), while secrets (proxy credentials, keys, passphrases) follow `AR11`/`AD4`.

*(AR24 is intentionally reserved so AR25–AR29 remain aligned 1-to-1 with Nodra R25–R29.)*

### AR25. Productivity & UX (API Workbench)

**Phase:** Fase 5A (except where marked)
**User story:** As a QA engineer working with dozens of API requests daily, I want a fast, recoverable, accessible workbench, so that I lose neither work nor time.

1. Multiple request tabs SHALL support open, close, reorder, pin, italic preview tab, middle-click close, and reopen closed tab (`Ctrl+Shift+T`).
2. Tab state (unsaved content, scroll position, active tab) SHALL persist across restarts.
3. Abnormal shutdowns SHALL restore session state and unsaved drafts on next launch (`AR8.15`).
4. A global command palette (`Ctrl+K`) SHALL search across requests, collections, environments, variable names, and history.
5. Configurable keyboard shortcuts SHALL ship with defaults (`Ctrl+Enter` send, `Ctrl+S` save, `Ctrl+T` new tab, `Ctrl+W` close tab, `Ctrl+E` switch environment, `Ctrl+L` focus URL, `Ctrl+K` command palette) and reject conflicting assignments.
6. Light, dark, and follow-system themes plus UI zoom (50%–200%) SHALL be supported.
7. Every error message SHALL include an error code (`E-<module>-<nnn>`), cause, at least one remediation step, and `"copy details"` (code, app version, zero secrets).
8. Indonesian and English UI localizations SHALL be provided via externalized language files so additional locales need no code changes.
9. Vertical and horizontal request/response split layouts SHALL be toggleable with remembered splitter sizes.
10. Empty views (no workspace, collection, or history) SHALL display clear next-step guidance.
11. Dragging a supported file into the window SHALL open the `AR13` import flow. *(Fase 6A)*
12. Users SHALL be able to diff any two responses line-by-line (`AR10.11`) and save responses as request examples (`AR8.16`). *(Fase 8)*
13. Headers and query parameters SHALL support bulk `key: value` text editing round-tripping to table view without losing disabled flags. *(Fase 8)*
14. Collection-wide find-and-replace SHALL preview match counts and locations before applying. *(Fase 8)*
15. Users SHALL be able to duplicate a request or collection to another workspace and access favorites/pinned items and a 20-item recent list. *(Fase 8)*
16. A variable usage finder (`"where is {{token}} used"`) SHALL list every request, folder, and script referencing that variable. *(Fase 8)*
17. Structural actions (delete, move, rename) SHALL support undo/redo (`Ctrl+Z`/`Ctrl+Y`) with an Undo history list restoring deleted items to their original positions. *(Fase 8)*
18. Accessibility: all interactive controls SHALL be keyboard-reachable with visible focus; trees SHALL expose `tree`/`treeitem` ARIA roles and expanded/collapsed states; minimum contrast SHALL be 4.5:1; color SHALL never be the sole information channel.
19. Every drag-and-drop action (`AR3`, `AR8`) SHALL have a non-drag alternative (move up/down, keyboard).

### AR26. Distribution, Updates & Enterprise Packaging (API Deltas)

**Phase:** Fase 6B (`AR26.12`), Fase 8 (`AR26.6`, `AR26.7`, `AR26.11`)
**User story:** As a user or IT administrator in a locked-down environment, I want offline signed updates, offline release notes, enterprise deployment policies, and CLI skill installation.

*(Base per-user Windows NSIS installer, portable ZIP, code signing, SBOM, opt-in updater, crash-safe migrations, and downgrade protection are inherited from [`requirements.md`](requirements.md) R17 / `E14`. Modular Web/API installation is specified in `AR30`.)*

6. The system SHALL support installing updates from a local file (offline update) and SHALL verify the file's cryptographic signature before installing; invalid signatures SHALL be rejected with an error message. *(Fase 8)*
7. Release notes SHALL be readable inside the application without an internet connection. *(Fase 8)*

*(AR26.8–AR26.10 inherited/retired — see `requirements.md` R17 and `AR19.5`.)*

11. For enterprise environments, the NSIS installer SHALL support silent install flags (including module selection flags) and an admin policy file that can disable update checking, lock the no-telemetry guarantee, set a default proxy, and optionally lock enabled modules. *(Fase 8)*
12. The installer and portable package SHALL bundle the `api-catalog-sync` skill under `skills/noj-test` (`AR29`) and provide `noj-cli skill install <path>`, copying the skill into `<path>` and writing `.noj-test/skill.json` with relative workspace/catalog paths and skill version (invoking `catalog init` per `AR18.16` if no workspace exists). Existing skills SHALL be overwritten only when the bundled version is newer, reporting old and new versions; invalid or unwritable `<path>` SHALL exit with code `2` (`AR18.7`) without partial writes. *(Fase 6B)*

### AR27. API Catalog & Developer Handoff Package

**Phase:** Fase 6B
**User story:** As a developer, I want to hand off my APIs with schemas, examples, and auth recipes in one secret-free package, so that QA can run happy and negative tests immediately.

1. The catalog SHALL store endpoints with method, path, name, description, tag/module, status (`stable`, `draft`, or `deprecated`), and version.
2. Catalog creation SHALL support three paths: (a) OpenAPI 3.x / Swagger 2.0 import (`AR13.18`, `AR13.22`); (b) `"Publish as catalog"` from an existing collection or folder; (c) manual catalog editor (edits catalog metadata only, not an OpenAPI design tool; obeys `AR27.8`).
3. Each endpoint SHALL support:
   - (a) request schema: path/query/header parameters and JSON Schema body (`type`, `required`, `enum`, `min`/`max`, `length`, `pattern`, `format`, `nullable`);
   - (b) at least one named valid request example (happy case);
   - (c) expected response: status, body schema, and required headers;
   - (d) free-text business rules;
   - (e) required auth (`AR14` or Signature Profile `AR6`);
   - (f) prerequisites (`AR9.19`) and optional cleanup step (`AR28.29`);
   - (g) test data/fixtures as variables;
   - (h) side-effect marker: `read-only`, `idempotent`, or `destructive`;
   - (i) rate-limit hint (requests per second or minute).
4. Developers SHALL be able to define named negative cases per endpoint as mutations of the valid example with expected status, error code, or message alongside automatic cases (`AR28.2`).
5. Handoff packages SHALL support auth/token recipes: Signature Profiles (`AR6`), pre-request script templates and custom snippets (`AR15`), and JWT/token definitions (algorithm, claims, TTL, key variable name) with secrets replaced by `{{var}}` placeholders filled in by QA.
6. A handoff package SHALL be a single folder or ZIP containing the catalog, secret-free environment template, auth recipes, fixtures, Markdown README, and `CHANGELOG.md` with semantic version and checksum; export SHALL run the secret scanner (`AR11`) and forbid embedded secrets.
7. Opening a package SHALL validate catalog schema, unresolved variables, and missing files, display per-endpoint readiness (`"Ready to test"` or `"Needs input: <variable>"`), and provide a one-click action to generate a send-ready collection.
8. Updating a catalog to a new version SHALL diff versions (added, removed, changed, breaking changes flagged) without losing QA additions stored in separate per-user (`catalog/overlay/<user-id>/`) and shared (`catalog/overlay/shared/`) overlays (`AR19.19`). The UI SHALL present a merged view displaying item ownership, allow running (not editing) other users' items, offer `"Duplicate to my overlay"` and `"Promote to shared"`, and let Auto-Test (`AR28`) filter overlay scope (`all`, `shared + own` default, or `own only`). The developer layer SHALL be read-only for QA (`AD13`); the manual editor (`AR27.2c`) writes to the developer layer (`source: manual`) only in developer mode and to the user's own overlay in QA mode.
9. The catalog SHALL display per-endpoint test status: `not tested`, `passed`, `failed`, or `skipped`.
10. Package creation SHALL warn if a valid example violates its own endpoint schema, naming endpoint, example, and violating field.
11. The catalog SHALL support search and filtering by tag, status, method, auth, and test status.
12. Catalog sharing SHALL require no server or account (folder, Git, or ZIP; plain-text files per `AR19.19`).
13. Status transitions (e.g. `deprecated`) and removed endpoints between catalog versions SHALL appear in the Auto-Test report (`AR28.6`).
14. Scripts inside an imported package SHALL NOT execute until the user approves the workspace trust prompt (`AR11.15`); until approved the package is read-only data.
15. Endpoints requiring an auth or Signature Profile type not yet available in the current phase (e.g. OAuth 2.0, Digest, NTLM, JWT ES, AWS SigV4, OAuth 1.0a, mTLS before Fase 7) SHALL still import, display `"auth not supported"` in readiness (`AR27.7`), and be marked `"skipped: auth not supported"` in `AR28` rather than failed.
16. The catalog JSON Schema SHALL be frozen as version 1 (`schemas/catalog.v1.json`) in the installation folder before Fase 6B release (`OP-18`); every catalog file SHALL record `catalogFormat`, incompatible changes SHALL bump major `catalogFormat`, and the app SHALL refuse writing formats newer than supported (`AR19.5`, `AD15`).
17. Every endpoint SHALL have a stable `id`: `operationId` if present, otherwise `METHOD normalized(path)` with path param names normalized to `{}`. `catalog diff` and overlays SHALL reference `id`; changing `operationId` with unchanged `method+path` (or vice versa) SHALL report `"moved/renamed"` rather than remove+add.
18. Removing an endpoint between versions SHALL cause `catalog sync` to mark it `deprecated` on first sync and delete it only with `--prune` (`AR18.16`); overlay items referencing vanished endpoints SHALL stay preserved as `"orphaned"` in `"Needs review"`, excluded from Auto-Test, and never auto-deleted.

### AR28. Auto-Test & Catalog Report

**Phase:** Fase 6B (except where marked)
**User story:** As a QA engineer, I want every catalog endpoint tested automatically across happy and negative cases with an immediate offline report, so that I see API contract health without writing manual tests.

1. Selecting `"Test all"` on a catalog, folder, tag, or endpoint SHALL execute endpoints sequentially using the selected environment and prerequisites (`AR9.19`, `AR28.30`). Protected environments SHALL confirm first (`AR9.15`, `AR17.2`); destructive endpoints SHALL be skipped by default without explicit opt-in; `draft` endpoints and `review: pending` items (`AR29.10`) SHALL be skipped and reported as `"draft"`.
2. Automatic cases generated from endpoint schemas SHALL include a happy case (developer example or schema-synthesized) plus named negative-case categories:
   - (a) each required field omitted one at a time;
   - (b) wrong data type;
   - (c) `null` on a non-nullable field;
   - (d) empty string and whitespace-only string;
   - (e) boundaries: `min-1`, `max+1`, exact `min`/`max` (positive), length `min-1` and `max+1`;
   - (f) invalid enum value;
   - (g) invalid format (email, date, uuid, uri) and pattern violations;
   - (h) unknown extra field;
   - (i) empty body, malformed JSON, and wrong `Content-Type`;
   - (j) empty array and oversized array;
   - (k) extreme numbers: `> 2^53`, negative, zero, decimal for integer;
   - (l) special characters, Unicode, and a documented, limited list of non-destructive injection-like strings sent purely as data (`OP-15`);
   - (m) auth/signature: missing/corrupted/expired token, wrong role claim, missing/wrong/expired-timestamp signature (`AR6`);
   - (n) disallowed method, nonexistent path parameter, invalid query parameter;
   - (o) duplicate submission for endpoints marked idempotent or unique.
3. Expected outcomes SHALL follow `AD14` precedence: per-case QA override > per-category QA override > developer negative case (`AR27.4`) > developer-declared error response > per-category default (`AR28.18`), recording expectation source in reports. Within QA override levels, the running user's own overlay wins over shared overlay; other users' overlays are informational unless adopted. Contract deviations follow `AR28.19`.
4. Per-case assertions SHALL verify expected status, declared response schema (`AR16.11`), required headers, `Content-Type`, and response time threshold (default 2,000 ms). Unexpected `5xx` SHALL always FAIL. Internal-leak patterns (stack traces, SQL errors, file paths) SHALL emit a warning (not failure).
5. Case results SHALL be `passed`, `failed`, `warning`, `skipped` (with reason), `draft`, `not applicable` (`AR28.20`), `flaky` (`AR28.25`), or `network error`, recording reason, expected vs. actual, masked raw request (`AR4.11`), response summary, and duration, with re-run single/failed and copy-as-cURL (`AR13.8`) actions.
6. Upon completion, an immediate report SHALL show totals, breakdowns (endpoint, tag, category), top failures, endpoint × category matrix, and coverage metrics, exportable as offline single-file HTML, JSON, JUnit XML, Markdown summary, and failures CSV, with catalog version, environment, app version, timestamp, and masked secrets.
7. Run-over-run comparison SHALL highlight new failures, newly fixed cases, and persistent failures. *(Fase 7)*
8. Controls SHALL include endpoint/tag/category filters, max cases per endpoint (default 30), request delay, stop-on-first-failure, deterministic seed, and `< 1 s` cancel; execution is sequential by default.
9. Dry-run mode SHALL list cases without sending, skip destructive endpoints (`AR28.1`), honor HTTP 429 `Retry-After` backoff, and obey catalog rate-limit hints (`AR27.3i`).
10. `noj-cli api autotest` (`AR18.15`) SHALL run the same Rust engine with identical GUI parity (`AD9`).
11. Auto-test results SHALL persist in SQLite history (`AR10`) and be reopenable.
12. Any automatic case SHALL be promotable to a saved request with assertions (`AR8`, `AR16`) via `"Save as request"`, writing QA additions into the overlay (`AR27.8`).
13. Endpoints lacking a schema SHALL run only happy + auth + method cases and report `"limited coverage: schema not available"`.
14. Failed prerequisites SHALL mark dependent cases `"skipped: prerequisite failed"`, not API failures.
15. Every auto-test request SHALL apply its Signature Profile (`AR6`) unless deliberately testing broken signatures, recording verification results (`AR7`).
16. Opt-in advanced modes SHALL support stateful sequences (`create -> fetch -> delete -> fetch 404`), seeded limited fuzzing, large body limits, light rate-limit probing, and concurrent duplicate submission (default 5 parallel). *(Fase 7)*
17. `"Test only changed endpoints"` (after catalog update, `AR27.8`, `AR29.11`) SHALL run only added/changed endpoints plus prerequisites, matching `noj-cli api autotest --changed` (`AR18.15`).
18. Documented fixed default oracle table (`AR28.3`): `(m)` missing/corrupted/expired token or bad signature → `401`; wrong role claim → `403` (`401`/`403` accepted, warning on `401`); `(a)`–`(h)`, `(j)`, `(k)`, `(l)` → `{400, 422}`; `(i)` malformed JSON → `400`, wrong `Content-Type` → `415` (`400`/`415` accepted); `(n)` disallowed method → `405` (`405`/`501` accepted), nonexistent/malformed path param → `404` (`400` on schema type/format violation); `(e)` exact min/max positives → `2xx`; `(o)` unique duplicate → `409` or `4xx`. Negative cases FAIL on `2xx` and `5xx` unless overridden.
19. IF actual status differs from the declared error response while inside the category default set (`AR28.18`) THEN status SHALL be `"warning: deviates from contract"`; IF the error body fails the declared error schema THEN status SHALL be `"failed"`.
20. Each negative case `(a)`–`(l)` SHALL mutate exactly one field or rule using a documented, versioned fixed mutation table recorded in reports; nested mutations SHALL include the JSON pointer path in case names; ungenerable cases SHALL record `"not applicable"`, never omitted.
21. Schema handling SHALL merge `allOf`, emit one happy case per `oneOf`/`anyOf` branch (default max 5) plus `"matches no branch"`, honor `discriminator`, truncate cyclic `$ref` at depth 3 with warning, omit `readOnly` in requests and skip `writeOnly` in responses, unify `nullable` and `["string","null"]`, emit `(h)` only for `additionalProperties: false`, and mutate first + Nth items of object arrays. Multipart/urlencoded mutations apply per part *(Fase 6B urlencoded; Fase 7 multipart)*.
22. Paginated list endpoints (`page`/`limit`/`cursor`) SHALL generate `limit=0`, negative `limit`, `limit > max`, out-of-range `page`, and corrupted `cursor` cases expecting `4xx` or `200` empty array. Deprecated endpoints SHALL remain tested with `Deprecation`/`Sunset` header checks *(Fase 7)*; each run targets one catalog version and one base URL recorded in the report header.
23. `"Nonexistent"` path param cases SHALL use seeded non-existent IDs expecting `404`; `"wrong format"` path params SHALL expect `400` or `404` per `AR28.18`.
24. Non-JSON responses SHALL skip schema validation with `"non-JSON body: only status, headers, Content-Type, and size checked"`; `204`/`304`/HEAD pass without body; report-embedded bodies truncate at default 8 KB (marked).
25. Configurable automatic retry of failed cases (default `0`, options `1`–`3`) SHALL classify retry passes as `"flaky"` (separate count; JUnit passed with `flaky=true`); network errors/timeouts retry once by default. *(Fase 6B; cross-run flaky detection in Fase 7 with `AR28.7`)*
26. Every failed/warning entry in HTML, Markdown, and JSON reports SHALL include a masked reproduction cURL, expected vs. actual, case ID, seed, catalog version, timestamp, and `"copy as ticket text"`.
27. Pre-run estimates (from dry-run `AR28.9`) SHALL confirm when `> 2,000` requests; per-case results stream to SQLite (`AR10`) keeping memory `<= 500 MB` for 30,000 cases; HTML reports cap detailed failures at 500 cases and `<= 20 MB` with paginated/collapsed tables. *(Fase 6B; crash/cancel run resume in Fase 7)*
28. HTTP 429 backoff without `Retry-After` SHALL be exponential (1 s start, 60 s max, 3 attempts), marking exhausted cases `"skipped: rate-limited"` and halting an endpoint after `>= 5` consecutive 429s (excluding deliberate `AR28.16` rate-limit probes).
29. Positive (2xx) cases on non-read-only endpoints SHALL be labeled `"writes data"` in dry-run; per-endpoint cleanup hooks (`AR27.3f`, `OQ-3-1`) SHALL run even on failure or cancel, recording uncleaned IDs under `"leftover test data"`, with seeded random fixture values preventing collisions. *(Fase 6B cleanup + leftover list; Fase 7 full data-reset hook, `OP-14`)*
30. Prerequisites SHALL execute once per run with cached outputs; cyclic prerequisites SHALL fail package validation (`AR27.7`) naming the cycle (`AR9.19`); endpoint execution order SHALL be deterministic topological order.
31. Tokens SHALL auto-refresh before TTL expiry (default 30 s margin, `AR15.20`) or once on unexpected 401; mid-run expiry failures SHALL mark `"token expired mid-run"`, not API failures.
32. Broken-auth cases SHALL use isolated per-case credential copies without mutating shared token/prerequisite caches; expired-token cases SHALL mint tokens with past `exp` rather than sleeping.
33. Endpoints without a side-effect marker (`AR27.3h`) whose method is not GET, HEAD, or OPTIONS SHALL default to `destructive` (`AR28.1`); protected environments (`AR9.7`) SHALL require explicit per-run opt-in naming the environment (CLI: `--allow-protected`), and dry-run SHALL count `"writes data"` cases.

### AR29. API Catalog Sync Skill

**Phase:** Fase 6B (`AR29.2` code inference in Fase 7)
**User story:** As a developer, I want to run one agent skill after changing an API, so that the workspace catalog updates deterministically without hand-editing catalog files.

1. The product SHALL ship `api-catalog-sync` under `skills/noj-test` in `SKILL.md` format (`name` and `description` frontmatter, helper scripts, examples) delegating all authoritative logic to `noj-cli`, tested against `Claude Code`, `Codex`, `Cursor`, `OMP`, and `OpenCode` (`OQ-2-2`, `OP-19`; other agents best effort).
2. Supported sources SHALL be: (a) OpenAPI 3.x / Swagger 2.0 files in the repo *(Fase 6B)*; (b) source-code inference (controllers, routes, annotations) by an agent *(Fase 7)*, always tagged `generated` + `review: pending`, requiring developer review and rejecting non-interactive `catalog apply`.
3. The skill MAY write ONLY to the developer layer in `catalog/` (`AR19.19`) in `AD15` format exclusively via `noj-cli api catalog` (`AR18.16`), locating workspaces via `--workspace` or `.noj-test/skill.json` (`AR26.12`, `AR18.17`), never touching QA overlays (`AR27.8`) or writing secrets.
4. Authoritative steps (`catalog validate`, `catalog diff`, `catalog sync`, `catalog apply`) SHALL run through `noj-cli` (`AR18.16`) so the skill never reimplements catalog schema or validation (`AD9`).
5. Before writing, schema validation, example-vs-schema checks (`AR27.10`), and secret scanning (`AR11`) SHALL block writes on errors with per-file/per-field explanations.
6. The skill SHALL generate deterministic changelogs and bump catalog semver from the diff: major on breaking change (removed endpoint/field, new required field, narrowed type/enum per `OP-21`, removed status code, added auth), minor on added endpoints, patch otherwise, unchanged on zero diff; `CHANGELOG.md` appends only on version bump with no volatile timestamps (`AR19.2`).
7. OpenAPI sync SHALL be idempotent and deterministic (zero file changes on re-run without source edits, `AR19.2`); code inference SHALL modify only endpoints whose source changed.
8. Dry-run mode SHALL preview proposed diffs without writing; interactive mode SHALL ask confirmation; non-interactive writes SHALL require `--yes`.
9. Merge rules: `source: manual` (and unmarked) fields SHALL NOT be overwritten; `source: generated` fields SHALL refresh; removed endpoints follow `AR27.18`; conflicts between `manual` and differing `generated` sources SHALL report per file/field, exit code `1` (`AR18.7`), and write nothing (atomic, `AR18.17`).
10. Newly discovered endpoints SHALL receive a drafted happy example (and optional negative cases) tagged `review: pending` (distinct from endpoint `status: draft`, `AR27.1`) and skipped by Auto-Test (`AR28.1`) until reviewed.
11. Disk updates to `catalog/` SHALL be detected within `<= 2 s` (`AR19.7`), showing `"Catalog updated to vX: n added, n changed, n removed"`, diff review (`AR27.8`), and `"Test only changed endpoints"` (`AR28.17`).
12. The skill SHALL execute fully offline with zero external vendor traffic (`AD10`).
13. Byte-for-byte golden tests on Windows and Linux CI SHALL cover initial sync, no-op re-sync, add/change/remove/rename, merge conflicts, and parity between `noj-cli api catalog sync --from` and the skill path, emitting LF UTF-8 without BOM on all OSes.
14. OpenAPI sync SHALL run headlessly in CI without an AI agent via `noj-cli api catalog sync --from <file>` (`AR18.16`) producing output identical to the skill path.
15. Before running, the skill SHALL check `noj-cli --version --json` (`AR18.17`) and stop without writing if CLI major version or `catalogFormat` is incompatible, or exit code `2` with install instructions if `noj-cli` is missing from `PATH`/`--cli`.
16. The skill SHALL NEVER execute target project code (builds, servers, tests) or read `.env`/credential files; helper scripts SHALL be cross-platform (`/` paths in output, no bash dependency) and replace secret-pattern matches (`AR11`) in examples with `{{var}}`.
17. Catalog changes during an active Auto-Test run SHALL keep using the run's start snapshot (recorded in report), show a `"Catalog vX available"` banner without silent reload, and afterward recompute readiness (`AR27.7`) marking changed endpoints' old results `"stale"`; offline updates trigger `AR29.11` on next workspace open using local last-seen catalog state.

### AR30. Modular Installation & Mode Switching

**Phase:** Fase 5A *(owned by `E18`, Option A — `ADR-0018`, `OQ-1A-1`)*
**User story:** As a user installing Nodra - NOJ Test, I want to choose NOJ Web Test, NOJ API Test, or both in one compact installer and switch modules cleanly without clutter, so that I only see the testing modes I use.

1. The Windows NSIS installer (`src-tauri/windows/`) SHALL present a component selection page during interactive install offering two checkboxes — **NOJ Web Test** and **NOJ API Test** — both selected by default, and SHALL require at least one component to be checked before installation can proceed.
2. The installer SHALL write `$INSTDIR/modules.json` recording the chosen module flags (e.g. `{"web": true, "api": true}`), and the desktop host (`src-tauri`) SHALL resolve active modules at startup from `$INSTDIR/modules.json` overlaid with any user preference stored in `app-settings.json` under `app_data_dir`.
3. Users SHALL be able to enable or disable **NOJ Web Test** and **NOJ API Test** after installation either by re-running the NSIS installer or by toggling modules in Settings (enforcing at least one active module; `OQ-1A-1`).
4. The portable ZIP distribution SHALL impose no module restriction and SHALL default to both `web: true` and `api: true` when `modules.json` is absent.
5. The unified desktop UI (`Nodra - NOJ Test`) SHALL adapt to active modules:
   - Web-only (`web: true, api: false`) opens the existing Web UI with zero API navigation clutter;
   - API-only (`web: false, api: true`) opens the API workbench directly with zero Web navigation clutter;
   - Both (`web: true, api: true`) displays a top-level Web / API mode switcher in one window sharing workspace (`noj-test.workspace.yml`), environments, OS-keyring secrets, and SQLite history.
6. The NSIS installer hook (`hooks.nsh`) SHALL display the optional FFmpeg setup prompt ONLY when **NOJ Web Test** is selected; API-only installations SHALL skip the FFmpeg prompt.
7. `noj-cli` SHALL read active module configuration by default and reject invocations of a disabled module's subcommands with exit code `2` and a clear remediation hint, while supporting explicit CLI override flags (e.g. `--allow-all-modules` / `--module`) so standalone CI pipelines run cleanly without GUI installer state (`OQ-1A-1`).
8. Both modules SHALL ship inside one unified `noj-test` binary and one `noj-cli` binary sharing one release pipeline and one `latest.json` updater feed, remaining within the `<= 30 MB` NSIS installer and portable ZIP size gate (`requirements.md` R12.1, `scripts/check-bundle-size.mjs`).

---

## Non-Functional Summary

| ID | Area | Requirement |
|---|---|---|
| ANFR-1 | Users | QA engineers, developers, and internal teams; no account or login required |
| ANFR-2 | Availability | Fully offline; all data stored locally; outbound network traffic strictly user-triggered (`AR11`, `AD10`) |
| ANFR-3 | Performance | Measured on reference machine A or B: NSIS installer and portable ZIP `<= 30 MB` (no bundled Node.js or browser), cold start `< 2 s`, Rust host idle memory `<= 150 MB` (`requirements.md` R12.3), UI thread not blocked `> 100 ms`, 5 MB JSON usable `< 1 s` (`AR12`) |
| ANFR-4 | Security | Secrets in OS credential store or envelope encryption, secret scanner, QuickJS Safe-mode-only sandbox, hash-bound restricted mode for untrusted workspaces, zero UI network capabilities (`AR11`, `AR15`, `AD8`) |
| ANFR-5 | Data integrity | Request bodies sent byte-for-byte (`AD1`, `AD2`/`AD2a`); deterministic YAML workspace files written atomically with `schemaVersion` and backup migration; losing `.noj-test/noj-test.db` never loses collections, environments, or catalogs (`AR3`, `AR19`, `AD3`) |
| ANFR-6 | Extensibility | New body formats, signature types, transforms, and protocols register through `noj-core` / `noj-http` port traits without reworking existing implementations |
| ANFR-7 | Automation | One shared Rust engine (`noj-engine` + `noj-http`) for Tauri GUI and `noj-cli`; identical results across GUI and CLI (`AR18`, `AD9`) |
| ANFR-8 | Accessibility | WCAG 2.2 AA for core API flows (`AR12.11`, `AR25.18`) with non-drag alternatives for every drag action (`AD1`, `AR3.7`, `AR8.9`, `AR25.19`) |
| ANFR-9 | Platform | Windows 10 22H2+ and Windows 11 first (100%–200% scaling); macOS and Linux achievable from the same Rust/Tauri codebase via OS port isolation (`AR12.12`, `AR12.13`) |
| ANFR-10 | Distribution | Unified per-user NSIS installer with modular Web/API selection (`AR30`), portable ZIP `<= 30 MB`, signed binaries, SBOM, opt-in updates, offline signed updates, and enterprise policy support (`AR26`, `requirements.md` R17) |
| ANFR-11 | Developer-to-QA handoff | Secret-free plain-text YAML/JSON package, read-only developer layer and separate per-user/shared QA overlays, no server or account (`AR27`, `AD13`) |
| ANFR-12 | Auto-test | Deterministic schema-driven happy/negative cases, instant offline reports, identical GUI and `noj-cli api autotest` engine (`AR28`, `AR18.15`, `AD14`) |

## Out of Scope

Permanent (`AD12`):

- Cloud sync, user accounts, or real-time team collaboration
- Cloud-scheduled monitors, hosted public API documentation, API marketplace, or plugin marketplace
- OpenAPI design editor (OpenAPI import remains supported in `AR13`; the manual catalog editor `AR27.2(c)` edits catalog data only)
- Automated security scanner or penetration testing (`AR28` Auto-Test is a contract and resilience test, `AD14`)
- HTTP/3 (QUIC) transport (`AR23.17`, `OQ-3-1`)
- Web-mode local HTTP agent (`OQ-1A-4`) and unrestricted host-runtime script execution (`AD8`, `OQ-2-1`)

---

## Open Points & Resolved Decisions

### Owner-Resolved Open Questions (`OQ-00`–`OQ-5-1`)

| ID | Owner-Approved Decision | Phase-Gate Task (if any) |
|---|---|---|
| `OQ-00` | Full architecture-grounded transformation of all 24 API epics (`E18`–`E41`), published to `soluix-briyantama/noj-test` | None |
| `OQ-01` | Epic IDs `E18`–`E41`, labels `epic`/`story`/`task` + `module:api\|web\|mobile\|shared` + `priority:P0..P3`, unified Milestones `Fase 5A`–`Fase 9`; source repo untouched | None |
| `OQ-1A-1` | Option A modular installer: NSIS writes `$INSTDIR/modules.json`, changeable via installer re-run or Settings, portable ZIP defaults both on, `noj-cli` honors config with override flags (`AR30`) | None |
| `OQ-1A-2` | Native API collection format = deterministic YAML (`serde-saphyr`) in `collections/` inside `noj-test.workspace.yml`; `.bru` via Import/Export (`AR13`, closes Nodra `OP-20`) | None |
| `OQ-1A-3` | Fase 5A shares Environments, OS-keyring Secrets, and SQLite History across Web and API; invoking an API request as a Web Test step lands in Fase 6A (`AR17.17`, `E32`) | None |
| `OQ-1A-4` | Drop web-mode local HTTP agent; keep Desktop Tauri + `noj-cli` only (`AD12`) | None |
| `OQ-1A-5` | `noj-http` uses raw socket HTTP/1.1 (`tokio` + `rustls`) + `h2` HTTP/2 to satisfy `AD2`/`AD2a` byte-exact `"Raw request as sent"` | Fidelity spike in `E19` (`AR12.16`) |
| `OQ-1B-1` | Ship both BI SNAP presets: asymmetric RSA-SHA256 token and symmetric HMAC-SHA512 transactional (`AR6.14`) | `decision` task in `E29` (`OP-7`) |
| `OQ-1B-2` | Retain screen-reader a11y spike for 10k-node virtual tree (`OP-22`); drop VFE user-preference study (Nodra `OP-9`) | `spike` + `decision` task in `E28` (`OP-22`) |
| `OQ-2-1` | Retire unrestricted host-runtime Developer mode; all API scripts run in QuickJS Safe mode (`noj.*` + `pm.*` subset, `AD8`) | `decision` task in `E31` (`OP-5`) |
| `OQ-2-2` | Test `api-catalog-sync` skill against `Claude Code`, `Codex`, `Cursor`, `OMP`, and `OpenCode` matching `skills/noj-test` (`AR29.1`) | `decision` tasks in `E35` (`OP-18`), `E36` (`OP-15`), `E37` (`OP-21`) |
| `OQ-2-3` | Split Fase 6 into **`Fase 6A`** (Scripting, Runner, CLI, Import/Export) and **`Fase 6B`** (API Catalog, Auto-Test, Sync Skill) | None |
| `OQ-3-1` | HTTP/3 (QUIC) out of scope (`AR23.17`); PAC evaluated in QuickJS with explicit `dnsResolve`/`myIpAddress` warning (`AR23.10`); Windows NTLM via native SSPI (`windows-rs`, `AR14.11`); destructive cleanup via per-endpoint hooks (`AR28.29`) | `spike` + `decision` in `E38` (`OP-6`); SSPI NTLM spike in `E26` |
| `OQ-4-1` | Git integration via local `git` CLI; field-level merge driver adapted for deterministic YAML collection files (`AR19.14`–`AR19.16`) | None |
| `OQ-5-1` | GraphQL/WS/SSE/gRPC (`tonic`, `tokio-tungstenite`) and Local Mock Server (`hyper`) built-in, gated by `scripts/check-bundle-size.mjs` (`<= 30 MB`) | Size gate check in `E40`/`E41` |

## Open Points

- **OP-5** (`E31`, Fase 6A) — **`pm.*` compatibility subset (`AD8`, `AR15.8`):** finalize the exact supported `pm.*` member table after surveying real team Postman scripts before locking `E31` script conversion.
- **OP-6** (`E38`, Fase 7) — **PAC sandbox limits (`AR23.10`):** validate and document exact `dnsResolve`/`myIpAddress` evaluation limits inside QuickJS before Fase 7 release (HTTP/3 is already closed as out of scope per `OQ-3-1`).
- **OP-7** (`E29`, Fase 5B) — **BI SNAP signature templates (`AR6.14`):** verify exact canonical signing strings and header conventions for both asymmetric RSA-SHA256 token and symmetric HMAC-SHA512 transactional templates against the official BI SNAP specification before shipping presets.
- **OP-14** (`E36`, Fase 7) — **Full test-data reset mechanism (`AR28.1`, `AR28.16`, `AR28.29`):** per-endpoint cleanup hooks and `"leftover test data"` ship in Fase 6B (`OQ-3-1`), while a full workspace/database data-reset hook for Fase 7 remains to be finalized.
- **OP-15** (`E36`, Fase 6B) — **Injection-like string policy (`AR28.2(l)`):** define and document the exact non-destructive list of strings sent purely as data (kinds, count, source) and whether users may extend it; Auto-Test remains a contract test, not a security scanner (`AD14`).
- **OP-18** (`E35`, Fase 6B) — **Catalog JSON Schema freeze (`AD15`, `AR27.16`):** finalize and review `schemas/catalog.v1.json` with early-adopter developers before freezing `catalogFormat` v1 for Fase 6B.
- **OP-19** (`E37`, Fase 6B) — **Sync Skill agent adapters (`AR29.1`):** finalize per-agent invocation/adapter notes for the tested set (`Claude Code`, `Codex`, `Cursor`, `OMP`, `OpenCode` per `OQ-2-2`); other agents remain best effort.
- **OP-21** (`E37`, Fase 6B) — **JSON Schema breaking-change subset (`AR29.6`):** define the exact supported JSON Schema subset (`allOf`/`oneOf`/`$ref` narrowing rules) for deterministic automatic catalog version bumps.
- **OP-22** (`E28`, Fase 5B) — **Virtual tree screen-reader accessibility (`AR3.13`, `AR12.11`, `AR25.18`):** define and verify the automated + manual screen-reader test protocol (`aria-setsize`/`aria-posinset`) for a virtualized 10,000-node Vertical Field Editor tree (`OQ-1B-2`).
