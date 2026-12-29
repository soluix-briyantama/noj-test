import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const rootDir = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const enPath = resolve(rootDir, 'ui/src/lib/i18n/locales/en.json');
const idPath = resolve(rootDir, 'ui/src/lib/i18n/locales/id.json');

function flatten(obj, prefix = '', out = new Map()) {
  if (typeof obj !== 'object' || obj === null || Array.isArray(obj)) {
    throw new Error(`Expected object at "${prefix || '<root>'}"`);
  }
  for (const [key, value] of Object.entries(obj)) {
    const fullKey = prefix ? `${prefix}.${key}` : key;
    if (typeof value === 'string') {
      out.set(fullKey, value);
    } else if (typeof value === 'object' && value !== null && !Array.isArray(value)) {
      flatten(value, fullKey, out);
    } else {
      throw new Error(`Invalid value type at "${fullKey}": expected string or object`);
    }
  }
  return out;
}

function extractPlaceholders(str) {
  const names = new Set();
  for (const match of str.matchAll(/\{([a-zA-Z0-9_]+)\}/g)) {
    names.add(match[1]);
  }
  return Array.from(names).sort();
}

const enMap = flatten(JSON.parse(readFileSync(enPath, 'utf8')));
const idMap = flatten(JSON.parse(readFileSync(idPath, 'utf8')));

const errors = [];

for (const key of enMap.keys()) {
  if (!idMap.has(key)) {
    errors.push(`Missing in id.json: ${key}`);
  }
}

for (const key of idMap.keys()) {
  if (!enMap.has(key)) {
    errors.push(`Extra in id.json (missing in en.json): ${key}`);
  }
}

for (const [key, enVal] of enMap.entries()) {
  if (enVal.trim().length === 0) {
    errors.push(`Empty value in en.json: ${key}`);
  }
  const idVal = idMap.get(key);
  if (idVal === undefined) continue;
  if (idVal.trim().length === 0) {
    errors.push(`Empty value in id.json: ${key}`);
  }
  const enPh = extractPlaceholders(enVal);
  const idPh = extractPlaceholders(idVal);
  if (enPh.join(',') !== idPh.join(',')) {
    errors.push(
      `Placeholder mismatch for "${key}": en=[${enPh.join(', ')}] vs id=[${idPh.join(', ')}]`,
    );
  }
}

if (errors.length > 0) {
  console.error(`i18n parity check failed (${errors.length} issue(s)):`);
  for (const err of errors) {
    console.error(`  - ${err}`);
  }
  process.exit(1);
}

console.log(`i18n parity OK: ${enMap.size} keys verified across en.json and id.json.`);
