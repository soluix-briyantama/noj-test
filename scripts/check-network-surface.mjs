// SEC-23/SEC-89 audit: the update check is the only network path, and it lives in Rust.
// Fails on: broad plugin permissions in capabilities, a CSP that allows remote fetches,
// network crates in the inner (non-shell) crates, or updater calls outside update.rs/main.rs.
import { execFileSync } from 'node:child_process';
import { readFileSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';

const root = new URL('..', import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, '$1');
const read = (p) => readFileSync(join(root, p), 'utf8');
const errors = [];

// (a) capability permissions: no plugin-prefixed permissions except core:default.
const BANNED_PREFIXES = ['http', 'shell', 'fs', 'updater', 'process', 'opener', 'websocket', 'dialog', 'os'];
const caps = JSON.parse(read('src-tauri/capabilities/default.json'));
for (const perm of caps.permissions) {
  const prefix = perm.split(':')[0];
  if (BANNED_PREFIXES.includes(prefix)) {
    errors.push(`capabilities/default.json: banned permission '${perm}'`);
  }
}

// (b) CSP must not allow remote connections or eval.
const conf = JSON.parse(read('src-tauri/tauri.conf.json'));
const csp = conf.app?.security?.csp ?? '';
for (const bad of ['connect-src', 'http:', 'https:', 'ws:', 'unsafe-eval']) {
  if (csp.includes(bad)) {
    errors.push(`tauri.conf.json CSP contains '${bad}'`);
  }
}

// (c) non-HTTP inner crates must not depend on HTTP/TLS/updater crates.
const innerTree = execFileSync(
  'cargo',
  ['tree', '-e', 'normal', '-p', 'noj-core', '-p', 'noj-store', '-p', 'noj-driver', '--locked'],
  { encoding: 'utf8', maxBuffer: 1 << 26, cwd: root },
);
for (const bad of ['reqwest', 'hyper', 'ureq', 'rustls', 'tokio-rustls', 'h2', 'native-tls', 'tauri-plugin-updater']) {
  const re = new RegExp(`\\b${bad}\\b`);
  if (re.test(innerTree)) {
    errors.push(`inner-crate dependency graph contains '${bad}'`);
  }
}

// (c2) workspace-wide ban on reqwest, ureq, native-tls (pruning tauri-plugin-updater's internal reqwest).
const wsTree = execFileSync(
  'cargo',
  ['tree', '-e', 'normal', '--workspace', '--prune', 'tauri-plugin-updater', '--locked'],
  { encoding: 'utf8', maxBuffer: 1 << 26, cwd: root },
);
for (const bad of ['reqwest', 'ureq', 'native-tls']) {
  const re = new RegExp(`\\b${bad}\\b`);
  if (re.test(wsTree)) {
    errors.push(`workspace dependency graph contains '${bad}'`);
  }
}

// (d) updater usage confined to update.rs and main.rs.
const ALLOWED_RS = new Set(['update.rs', 'main.rs']);
const walk = (dir) => {
  for (const e of readdirSync(dir)) {
    const p = join(dir, e);
    if (statSync(p).isDirectory()) walk(p);
    else if (p.endsWith('.rs') && !ALLOWED_RS.has(e)) {
      const src = readFileSync(p, 'utf8');
      if (/\bupdater\b|download_and_install/.test(src)) {
        errors.push(`${p.replace(root + '/', '')} references the updater`);
      }
    }
  }
};
walk(join(root, 'crates'));
walk(join(root, 'src-tauri', 'src'));

// (e) telemetry/analytics/account SDK & endpoint guard (#693).
const BANNED_PACKAGES = [
  'sentry',
  '@sentry/',
  'posthog',
  'amplitude',
  'mixpanel',
  'analytics-node',
  'segment',
  'datadog',
  'firebase',
  'auth0',
  'clerk',
  'supabase',
  'telemetry-sdk',
];

const matchesBannedPackage = (pkgName) => {
  const lower = pkgName.toLowerCase();
  return BANNED_PACKAGES.some((banned) => {
    if (banned.endsWith('/')) return lower.startsWith(banned);
    return (
      lower === banned ||
      lower.startsWith(`${banned}-`) ||
      lower.startsWith(`${banned}_`) ||
      lower.startsWith(`@${banned}/`)
    );
  });
};

// Scan Cargo.lock package names.
const cargoLock = read('Cargo.lock');
for (const match of cargoLock.matchAll(/^name = "([^"]+)"$/gm)) {
  const pkg = match[1];
  if (matchesBannedPackage(pkg)) {
    errors.push(`Cargo.lock: banned telemetry/analytics/auth-SaaS crate '${pkg}'`);
  }
}

// Scan ui/package-lock.json package names.
const uiPkgLock = JSON.parse(read('ui/package-lock.json'));
for (const key of Object.keys(uiPkgLock.packages ?? {})) {
  if (!key) continue;
  const idx = key.lastIndexOf('node_modules/');
  const pkg = idx >= 0 ? key.slice(idx + 'node_modules/'.length) : key;
  if (matchesBannedPackage(pkg)) {
    errors.push(`ui/package-lock.json: banned telemetry/analytics/auth-SaaS package '${pkg}'`);
  }
}

// Scan crates/ & ui/src/ (excluding tests/ and *.test.ts) for banned telemetry endpoints.
const BANNED_ENDPOINTS = [
  'sentry.io',
  'posthog.com',
  'api.segment.io',
  'google-analytics.com',
  'mixpanel.com',
  'amplitude.com',
];

const walkEndpoints = (dir) => {
  for (const e of readdirSync(dir)) {
    const p = join(dir, e);
    if (statSync(p).isDirectory()) {
      if (e === 'tests') continue;
      walkEndpoints(p);
    } else if (!e.endsWith('.test.ts')) {
      const src = readFileSync(p, 'utf8');
      for (const endpoint of BANNED_ENDPOINTS) {
        if (src.includes(endpoint)) {
          errors.push(`${p.replace(root + '/', '')} references banned endpoint '${endpoint}'`);
        }
      }
    }
  }
};
walkEndpoints(join(root, 'crates'));
walkEndpoints(join(root, 'ui', 'src'));

if (errors.length) {
  for (const e of errors) console.error(e);
  process.exit(1);
}
console.log('network surface ok: only src-tauri/update.rs can reach the network');
