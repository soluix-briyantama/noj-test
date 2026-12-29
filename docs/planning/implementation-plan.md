# Rencana Implementasi

> **Status:** Diusulkan 2026-12-16. Rencana operasional yang diturunkan dari [peta jalan](implementation-roadmap.md) (gerbang) dan [rincian epik](epic-breakdown.md) (hierarki). Dokumen ini menambahkan urutan kerja dan daftar periksa per fase; dokumen ini tidak mengulang kriteria keluar maupun teks persyaratan. Tidak ada tanggal, karena dokumen sumber tidak menetapkannya.

## 1. Pendekatan

1. Fase 0 adalah prototipe sekali pakai; tidak ada yang dikirim dari sana (D11).
2. Bangun dari dalam ke luar: `noj-core` dan port, lalu `noj-store` dan `noj-driver`, lalu `noj-engine`, lalu dua root (`src-tauri`, `noj-cli`), lalu `ui/` ([arsitektur bersih](../architecture/clean-architecture.md)).
3. Setiap fase mulai dari 1A dapat digunakan secara mandiri; sebuah story tidak boleh melintasi fase.
4. Pengujian adalah bagian dari Definition of Done setiap tugas ([panduan pengujian](../engineering/testing-guide.md)).
5. Aturan urutan: driver port dan engine sebelum recorder; locator sebelum recorder dan healing; secrets sebelum merekam form login.

## 2. Jalur kritis

E00 → E01 → E02 → E03 (membutuhkan E04) → E08 secrets → E06 → E05 (bersama E16) → E15 (1B) → sisa E08 → E09 → E10 → E15 (pass rate). E07 (story 1A) dan E14 berjalan berdampingan dengan E03; E12 mengikuti E06 di Fase 3.

## 3. Rincian pekerjaan per fase

| Fase | Epik berurutan | Crate / path utama | Selesai saat (lihat peta jalan untuk exit lengkap) |
|---|---|---|---|
| 0 | E00 S01-S05 | Cargo workspace, shell `src-tauri`, harness prototipe | Angka R12.1-R12.5 tercatat; launch + klik CDP pada Chrome dan Edge; spike recorder menangkap satu klik; sign-off |
| 1A | E01, E04, E02 paralel → E03, E07 (S01-S03) → E14 | `noj-core`, `noj-store`, `noj-driver`, `noj-engine`, `ui/` | Test tulisan tangan berjalan dengan auto-wait; screenshot kegagalan; budget terpenuhi; installer dibangun |
| 1B | E08 S01 → E06 → E05, E16 → E15 S01-S02 | aset agent `noj-driver`, `noj-engine::widgets`, view recorder `ui/` | Login BCAF + grid direkam dan diputar ulang (R18.1) |
| 2 | E08 S02-S06, E07 S04-S06, E09, E10, E15 S03-S04, S06 | scheduler `noj-engine`, `noj-cli`, penulis laporan | GUI = hasil CLI; laporan dapat diekspor; pass rate >= 95% / 20 run |
| 3 | E12, E11, E04 S06, E03 S06, E15 S05 | `noj-core::heal`, `noj-core::import`, `noj-driver::webdriver` | Healing membutuhkan persetujuan pengguna; Firefox via WebDriver; impor `.side` |
| 4 | E13 | `noj-engine` + `rquickjs` di balik feature | Batas sandbox script diterapkan |
| 5A | E18–E27, #461, #462 | `noj-core::api`, `noj-http`, `noj-store`, `noj-engine`, `noj-cli`, `src-tauri`, `ui/src/lib/api/` | API Core (Request Builder, Response Viewer, Variables, Collections YAML, History, Secrets/Vault, Auth, Workbench UX), installer modular & mode switcher, langkah `optional`/`when` (#461), data Excel `.xlsx` (#462) |
| 5B | E28, E29 (S01–S07), E30 (S01–S08), #460 | `noj-core::api::{json_cst,signing,verification}`, `noj-core::import`, `noj-store`, `noj-engine`, `src-tauri`, `ui/src/lib/api/{vfe,signature,history}/` | Lossless JSON CST & Vertical Field Editor (E28), Signature Generation & preset BI SNAP v1.0/v1.1 (E29), Signature Verification/Diff/Probing 1.152 varian, kolom verifikasi riwayat SQLite v10 & canary/offline E2E (E30), migrasi Web dua arah 4 langkah Katalon & Selenium (#460) |

## 4. Daftar periksa per fase

### Fase 0
- [x] Scaffold Cargo workspace, shell Tauri, CI (job `fast`) (E00-S01)
- [x] Prototipe budget pada mesin referensi; catat angka dan keputusan terima / ruang lingkup ulang apa pun (E00-S02)
- [x] Launch CDP, inject, klik pada Chrome dan Edge (E00-S03)
- [x] Spike recorder yang di-inject pada halaman Angular, tanpa ekstensi (E00-S04)
- [x] Catatan sign-off, lalu design freeze (E00-S05)

### Fase 1A
- [x] Workspace create/open/save, atomic write, `schemaVersion`, read-only pada skema yang lebih baru, reload saat ada perubahan eksternal (E01)
- [x] Model step di `noj-core`, tabel step dengan undo/redo dan pindah naik/turun (E02)
- [x] Port `BrowserDriver` + `CdpDriver`; deteksi browser, launch, kill tree, tanpa orphan (E04)
- [x] Run loop, auto-wait, assertion, cancel, bukti kegagalan (E03)
- [x] View run, riwayat, artifact store (E07 S01-S03)
- [x] Installer + build portable, signing, SBOM, audit jaringan; selesaikan OP-1, OP-3 (E14)

### Fase 1B
- [x] Secret store + masking (E08 S01)
- [x] Element repository, ranking locator, jumlah match, picker, locator tester (E06)
- [x] Recorder service + page agent, coalescing, penanda password (E05)
- [x] Adapter widget: ag-grid, date picker, overlay (E16)
- [x] Suite referensi pada aplikasi referensi (E15 S01-S02); OP-7 & OP-9 diputuskan (lihat bagian 5)

### Fase 2
- [x] Environment, run berbasis data, precedence variabel (E08)
- [x] Laporan HTML / JUnit / JSON, retensi (E07 S04-S06); OP-5 diputuskan (Opsi B1)
- [x] Suite, scheduler, batas worker `ResourceProbe` (E09)
- [x] `noj-cli` dengan exit code dan tanpa link ke Tauri (E10)
- [x] Upload, download, login-once, peringatan rate-limit (E15)

### Fase 3 / 4
- [x] Healing, adapter WebDriver (Firefox & Safari), impor `.side` dan Katalon (best-effort; OP-6 ditunda), perbandingan screenshot, `captcha-gate` (OP-4, OP-6, OP-8 diputuskan; lihat bagian 5)
- [x] Sandbox script (`rquickjs` di balik feature `scripting`), mode terbatas & trust fingerprint, `--allow-scripts` CLI, visibilitas editor & laporan (E13; Q-02, SEC-57, banner copy diputuskan)

### Fase 5A
- [x] Fondasi API, installer modular, mode switcher, dan flag CLI `--allow-all-modules` / `--module <web|api>` (E18)
- [x] Engine HTTP native (`noj-http`), pengaturan request, header implisit, dan pembatalan/stream budget (E19)
- [x] Request Builder & format body (`MethodSelect`, `UrlInput`, `BodyPanel`, `AuthTab`, `SendControls`, `DocsTab`) (E20, E26)
- [x] Response Viewer (JSON/Tree/Raw/HTML sandboxed/Media/Timeline), spooling & charset respons besar, serta `RawRequestPanel` dengan masking & banner AD2a (E21)
- [x] Variabel API, resolusi cakupan AD5, lingkungan terproteksi (`ProtectedConfirmDialog`), dan ekstraksi respons (E22)
- [x] Koleksi workspace YAML deterministik (`collections/`, `catalog/`), riwayat permintaan SQLite, dialog konflik eksternal (`ExternalConflictDialog`), serta vault rahasia & siklus hidup data (E23, E24, E25)
- [x] UX Workbench (`TabBar`, `CommandPalette`, `ShortcutsSettings`, `ErrorPresenter`) serta audit WCAG 2.2 AA & alur offline inti (E27)
- [x] Langkah `optional: true` dan kondisional `when` (`visible` / `exists` / `variable`) (#461), serta run berbasis data Excel `.xlsx#SheetName` (#462)

### Fase 5B
- [x] Lossless JSON CST (`ByteSpan`, `Placeholder`, `RawFallback` >100 level, patch engine, undo stack 100 langkah, pencarian, normalisasi lenient) & Vertical Field Editor tervirtualisasi dengan bukti performa (edit 1.000 field <100 ms, scroll 10.000 node <=33,3 ms) serta aksesibilitas WCAG 2.2 AA / OP-22 (E28)
- [x] Signature Generation (`HMAC`, `RSA-PKCS1-v1_5`, `Custom`), pipeline komponen & transform, penempatan header/query/body JSON CST (AR6.18), penyimpanan profil YAML `collections/_signatures/*.sig.yml` + vault kunci PEM terenkripsi, Stage 2.5 pipeline, preset Bank Indonesia SNAP v1.0/v1.1 (OP-7), UI Signature Workbench & self-test vektor RFC (E29)
- [x] Signature Verification (signature-only, signing string, per-komponen), diff karakter & whitespace terlihat, probing 1.152 varian 7 dimensi berurutan Hamming distance dengan batas konfigurabel & pembatalan, diagnostik clock-skew & checklist berbasis bukti, migrasi SQLite v10 kolom `verification_json` di riwayat, serta sign-off canary secret leak & offline E2E (E30)
- [x] Migrasi Web dua arah 4 langkah: impor folder proyek Katalon (`.rs`/`.glbl`/`.tc`/`.groovy`/`.ts`/data), ekspor folder Katalon, ekspor Selenium IDE `.side` v2.0, dan impor best-effort kode Selenium WebDriver Python/Java (#460)

## 5. Dependensi dan blocker

| Item | Memblokir | Keputusan pemilik |
|---|---|---|
| OP-1, OP-3 | Rilis Fase 1A | Product owner |
| OP-7, OP-9 | Awal Fase 1B | Diputuskan: target live `https://tujupan.vercel.app/` (`/menu`, `/admin/login` `admin@tujupan.com`, `/cashier/login` `kasir@tujupan.com`, password hanya di runtime via Secrets UI / `NOJ_TEST_SECRET_*`); `fixtures/site/` sebagai stand-in `ag-grid` & widget hingga UAT BCAF terjangkau; aplikasi referensi tidak memiliki `data-testid` (ranking mengandalkan `role`+`name`, `label`, `text`, `placeholder`, `css`, `xpath` + jumlah match) |
| OP-5 | Awal Fase 2 | Diputuskan (Opsi B1): perekaman video opsional on-failure menggunakan ffmpeg lokal di PATH (default off; tanpa bundle encoder di installer; fallback mulus ke screenshot + DOM + console + network jika ffmpeg tidak terpasang; peringatan UI bahwa piksel video tidak dapat di-masking otomatis) |
| OP-4 | Awal Fase 3 | Diputuskan: Chrome & Edge (CDP) serta Firefox (`geckodriver`) dan Safari (`safaridriver`, macOS) via W3C WebDriver masuk lingkup; capability matrix eksplisit dan pesan jelas jika driver belum terpasang/aktif (tanpa auto-download) |
| OP-6 | Awal Fase 3 | Ditunda (nanti saja): impor `.side` dibangun penuh; impor Katalon menggunakan best-effort dengan daftar command yang tidak terpetakan, fidelitas penuh menyusul setelah sampel export tersedia |
| OP-8 | Awal Fase 3 | Diputuskan: target live `https://tujupan.vercel.app/` untuk uji `storageState` (login-once) & manual-step pause; `fixtures/site/captcha.html` sebagai stand-in deterministik `captcha-gate` di CI (tanpa bypass/evasion captcha sesuai R18.10 / SEC-82) |
| Q-01..Q-03 (usulan batas fase) | Pemotongan story di 1A | Diselesaikan pada exit Fase 0 (OP-2) |
| Q-02, SEC-57, Banner copy | Fase 4 (E13) | Diputuskan (default): restricted mode fokus ke `script` step (R14.4) dengan trust berbasis fingerprint per workspace di app data dir (reset saat script berubah); CLI opt-in flag `--allow-scripts` (exit code 2 bila ditolak); banner UI menampilkan daftar lokasi script + tombol `Trust workspace` |
| OP-7 (BI SNAP) | Fase 5B (E29) | Diputuskan: dua preset BI SNAP v1.0/v1.1 terverifikasi — `bi-snap-asymmetric-token` (`RSA-PKCS1-v1_5-SHA256`, `CLIENT_ID\|X-TIMESTAMP`, Base64 di `X-SIGNATURE`) dan `bi-snap-symmetric-transactional` (`HMAC-SHA512`, `HTTPMethod:RelativeUrl:AccessToken:Lowercase(Hex(SHA-256(JsonMinify(Body)))):X-TIMESTAMP`, Base64 di `X-SIGNATURE`) |
| OP-22 (Aksesibilitas VFE) | Fase 5B (E28) | Diputuskan: uji otomatis CI Vitest pada tree VFE 10.000 node (`aria-level`, `aria-setsize`, `aria-posinset`, `aria-expanded`, roving `tabindex`, dan 6 alur keyboard-only) ditambah daftar periksa manual 6 alur NVDA + Windows Narrator (`docs/engineering/accessibility-api-checklist.md`) |
| #460 (Migrasi Web dua arah) | Fase 5B | Diputuskan (seluruh 4 langkah dikirim): impor folder proyek Katalon, ekspor folder Katalon, ekspor Selenium IDE `.side` v2.0, dan impor best-effort kode Selenium WebDriver Python/Java |

## 6. Pekerjaan awal berbasis risiko

Mulai dari ini terlebih dahulu karena dapat membatalkan rencana: drift CDP (RSK-01) melalui suite konformansi di E04; budget (RSK-09) melalui Fase 0; virtualisasi ag-grid (RSK-07) melalui situs fixture sebelum E16; kebocoran secret (RSK-14) melalui test masking sebelum E05. Daftar lengkap: [register risiko](risk-register.md).

## 7. Definition of Done (tugas)

PR yang di-merge <= 3 hari-dev; test pada layer terendah yang dapat gagal; `cargo fmt`, `clippy`, `cargo deny` bersih; tidak ada edge crate baru tanpa memperbarui allow list di [arsitektur bersih](../architecture/clean-architecture.md) CA-§8; perubahan UI mengikuti [panduan UI](../design/ui-guidelines.md).
