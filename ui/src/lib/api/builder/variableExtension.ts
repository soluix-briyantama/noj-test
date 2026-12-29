import type { VariableSuggestion } from './types';

const PLACEHOLDER_RE = /\{\{\s*(\$?[A-Za-z0-9_.-]+)\s*\}\}/g;

export interface AutocompleteContext {
  query: string;
  start: number;
  end: number;
}

export interface VariablePreview {
  name: string;
  displayValue: string;
  origin: string;
  isSecret: boolean;
}

export function extractPlaceholders(text: string): string[] {
  const seen = new Set<string>();
  const result: string[] = [];
  for (const match of text.matchAll(PLACEHOLDER_RE)) {
    const name = match[1];
    if (name && !seen.has(name)) {
      seen.add(name);
      result.push(name);
    }
  }
  return result;
}

export function findUnresolvedPlaceholders(
  text: string,
  variables: readonly VariableSuggestion[],
): string[] {
  const known = new Set(variables.map((v) => v.name));
  return extractPlaceholders(text).filter((name) => !known.has(name));
}

export function getAutocompleteContext(text: string, cursorPos: number): AutocompleteContext | null {
  const safeCursor = Math.max(0, Math.min(cursorPos, text.length));
  const before = text.slice(0, safeCursor);
  const openIdx = before.lastIndexOf('{{');
  if (openIdx === -1) return null;
  const afterOpen = before.slice(openIdx + 2);
  if (afterOpen.includes('}}') || afterOpen.includes('{') || /\s/.test(afterOpen)) {
    return null;
  }
  return {
    query: afterOpen,
    start: openIdx,
    end: safeCursor,
  };
}

export function filterVariables(
  variables: readonly VariableSuggestion[],
  query: string,
): VariableSuggestion[] {
  const q = query.trim().toLowerCase();
  if (!q) return [...variables];

  const prefix: VariableSuggestion[] = [];
  const substring: VariableSuggestion[] = [];
  for (const variable of variables) {
    const lower = variable.name.toLowerCase();
    if (lower.startsWith(q)) {
      prefix.push(variable);
    } else if (lower.includes(q)) {
      substring.push(variable);
    }
  }
  return [...prefix, ...substring];
}

export function lookupVariablePreview(
  name: string,
  variables: readonly VariableSuggestion[],
): VariablePreview | null {
  const found = variables.find((v) => v.name === name);
  if (!found) return null;
  return {
    name: found.name,
    displayValue: found.isSecret ? '••••' : found.value,
    origin: found.origin,
    isSecret: found.isSecret,
  };
}

export function insertVariableCompletion(
  text: string,
  ctx: AutocompleteContext,
  variableName: string,
): { value: string; nextCursor: number } {
  const tail = text.slice(ctx.end);
  const closingAlreadyPresent = tail.startsWith('}}');
  const insertion = closingAlreadyPresent ? `{{${variableName}` : `{{${variableName}}}`;
  const value = `${text.slice(0, ctx.start)}${insertion}${tail}`;
  const nextCursor = ctx.start + `{{${variableName}}}`.length;
  return { value, nextCursor };
}

/**
 * Extracts unique `:param` path parameter names from a URL path.
 * Ignores scheme (`https://`), host:port (`:8080`), query string, and fragment.
 */
export function extractPathParamNames(url: string): string[] {
  const trimmed = url.trim();
  if (!trimmed) return [];

  const noHash = trimmed.split('#', 1)[0] ?? '';
  const noQuery = noHash.split('?', 1)[0] ?? '';

  let pathPart = noQuery;
  const schemeIdx = noQuery.indexOf('://');
  if (schemeIdx !== -1) {
    const firstSlash = noQuery.indexOf('/', schemeIdx + 3);
    pathPart = firstSlash === -1 ? '' : noQuery.slice(firstSlash);
  } else if (noQuery.startsWith('{{')) {
    const firstSlash = noQuery.indexOf('/');
    pathPart = firstSlash === -1 ? '' : noQuery.slice(firstSlash);
  }

  const seen = new Set<string>();
  const names: string[] = [];
  for (const segment of pathPart.split('/')) {
    const match = /^:([A-Za-z_][A-Za-z0-9_]*)$/.exec(segment);
    if (match && match[1] && !seen.has(match[1])) {
      seen.add(match[1]);
      names.push(match[1]);
    }
  }
  return names;
}

export function buildPathPreviewUrl(url: string, params: Readonly<Record<string, string>>): string {
  return url.replace(/\/:([A-Za-z_][A-Za-z0-9_]*)(?=\/|\?|#|$)/g, (full, name: string) => {
    const raw = params[name];
    if (raw === undefined || raw === '') return full;
    return `/${encodeURIComponent(raw)}`;
  });
}
