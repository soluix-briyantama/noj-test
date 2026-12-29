export const DEFAULT_VFE_DEPTH_LIMIT = 100;
export const MAX_NESTING_DEPTH = 256;

export interface Span {
  start: number;
  end: number;
}

export interface LineCol {
  line: number;
  column: number;
}

export interface JsonCstError {
  message: string;
  offset: number;
  line: number;
  column: number;
}

export type CstPathSegment =
  | { kind: 'objectEntry'; index: number; key: string }
  | { kind: 'arrayIndex'; index: number };

export type CstPath = CstPathSegment[];

export interface SpannedObjectEntry {
  entrySpan: Span;
  keySpan: Span;
  rawKey: string;
  decodedKey: string;
  value: SpannedNode;
}

export type SpannedKind =
  | { type: 'null' }
  | { type: 'boolean'; value: boolean }
  | { type: 'number'; raw: string }
  | { type: 'string'; raw: string; decoded: string }
  | { type: 'placeholder'; raw: string; name: string }
  | { type: 'rawFallback'; raw: string; depth: number }
  | { type: 'array'; items: SpannedNode[] }
  | { type: 'object'; entries: SpannedObjectEntry[] };

export interface SpannedNode {
  span: Span;
  kind: SpannedKind;
}

export interface JsonCstSpanned {
  root: SpannedNode;
  duplicatePaths: CstPath[];
}

export type ParseResult =
  | { ok: true; doc: JsonCstSpanned }
  | { ok: false; error: JsonCstError };

export type CstFieldType =
  | 'string'
  | 'number'
  | 'boolean'
  | 'null'
  | 'object'
  | 'array'
  | 'placeholder';

export type CstValueInput =
  | { type: 'null' }
  | { type: 'boolean'; value: boolean }
  | { type: 'number'; raw: string }
  | { type: 'string'; decoded: string }
  | { type: 'placeholder'; raw: string }
  | { type: 'emptyObject' }
  | { type: 'emptyArray' }
  | { type: 'rawJson'; raw: string };

export type CstPatchOp =
  | { op: 'setValue'; path: CstPath; value: CstValueInput }
  | { op: 'renameKey'; path: CstPath; newKey: string }
  | { op: 'insertObjectEntry'; parent: CstPath; index: number; key: string; value: CstValueInput }
  | { op: 'insertArrayItem'; parent: CstPath; index: number; value: CstValueInput }
  | { op: 'deleteEntry'; path: CstPath }
  | { op: 'moveEntry'; parent: CstPath; fromIndex: number; toIndex: number }
  | { op: 'changeType'; path: CstPath; targetType: CstFieldType; confirmedLossy: boolean };

export type TypeChangeCheck =
  | { kind: 'safe'; preview: CstValueInput }
  | { kind: 'lossy'; reason: string; fallback: CstValueInput };

export type CstPatchResult =
  | { ok: true; source: string; duplicatePaths: CstPath[] }
  | {
      ok: false;
      code:
        | 'lossy_type_change'
        | 'invalid_path'
        | 'invalid_number'
        | 'invalid_placeholder'
        | 'index_out_of_bounds'
        | 'syntax_error';
      error: string;
    };

export interface LenientJsonResult {
  normalized: string;
  strippedComments: number;
  strippedTrailingCommas: number;
}

export type LenientNormalizeResult =
  | { ok: true; result: LenientJsonResult }
  | { ok: false; error: JsonCstError };

const JSON_NUMBER_RE = /^-?(?:0|[1-9]\d*)(?:\.\d+)?(?:[eE][+-]?\d+)?$/;
const PLACEHOLDER_TOKEN_RE = /^\{\{\s*(\$?[A-Za-z0-9_.-]+)\s*\}\}$/;
const PLACEHOLDER_NAME_RE = /^\$?[A-Za-z0-9_.-]+$/;

export function offsetToLineCol(input: string, offset: number): LineCol {
  const clamped = Math.max(0, Math.min(offset, input.length));
  let line = 1;
  let column = 1;
  for (let i = 0; i < clamped; i += 1) {
    if (input.charCodeAt(i) === 10) {
      line += 1;
      column = 1;
    } else {
      column += 1;
    }
  }
  return { line, column };
}

export function pathToId(path: CstPath): string {
  if (path.length === 0) return 'root';
  return path
    .map((seg) => (seg.kind === 'objectEntry' ? `o:${seg.index}` : `a:${seg.index}`))
    .join('/');
}

export function isValidJsonNumber(raw: string): boolean {
  return JSON_NUMBER_RE.test(raw);
}

export function parsePlaceholderToken(raw: string): string | null {
  const match = PLACEHOLDER_TOKEN_RE.exec(raw);
  return match?.[1] ?? null;
}

function makeError(input: string, offset: number, message: string): JsonCstError {
  const lc = offsetToLineCol(input, offset);
  return { message, offset, line: lc.line, column: lc.column };
}

class Parser {
  private pos = 0;
  private readonly len: number;

  constructor(
    private readonly src: string,
    private readonly depthLimit: number,
  ) {
    this.len = src.length;
  }

  parseDocument(): ParseResult {
    this.skipWs();
    if (this.pos >= this.len) {
      return { ok: false, error: makeError(this.src, this.pos, 'unexpected end of input') };
    }
    const rootRes = this.parseValue(0);
    if (!rootRes.ok) return rootRes;
    this.skipWs();
    if (this.pos < this.len) {
      return {
        ok: false,
        error: makeError(this.src, this.pos, `unexpected trailing character '${this.src[this.pos]}'`),
      };
    }
    const duplicatePaths: CstPath[] = [];
    collectDuplicatePaths(rootRes.node, [], duplicatePaths);
    return {
      ok: true,
      doc: {
        root: rootRes.node,
        duplicatePaths,
      },
    };
  }

  private skipWs(): void {
    while (this.pos < this.len) {
      const ch = this.src.charCodeAt(this.pos);
      if (ch === 32 || ch === 9 || ch === 10 || ch === 13) {
        this.pos += 1;
      } else {
        break;
      }
    }
  }

  private parseValue(
    depth: number,
  ): { ok: true; node: SpannedNode } | { ok: false; error: JsonCstError } {
    this.skipWs();
    if (this.pos >= this.len) {
      return { ok: false, error: makeError(this.src, this.pos, 'expected JSON value') };
    }

    const ch = this.src.charCodeAt(this.pos);
    // Check unquoted placeholder `{{...}}`
    if (ch === 123 && this.pos + 1 < this.len && this.src.charCodeAt(this.pos + 1) === 123) {
      return this.parsePlaceholder();
    }

    if (ch === 123) {
      if (depth >= MAX_NESTING_DEPTH) {
        return { ok: false, error: makeError(this.src, this.pos, 'maximum nesting depth exceeded') };
      }
      if (depth >= this.depthLimit) {
        return this.parseRawFallback(depth);
      }
      return this.parseObject(depth + 1);
    }

    if (ch === 91) {
      if (depth >= MAX_NESTING_DEPTH) {
        return { ok: false, error: makeError(this.src, this.pos, 'maximum nesting depth exceeded') };
      }
      if (depth >= this.depthLimit) {
        return this.parseRawFallback(depth);
      }
      return this.parseArray(depth + 1);
    }

    if (ch === 34) {
      return this.parseStringNode();
    }

    if (ch === 45 || (ch >= 48 && ch <= 57)) {
      return this.parseNumber();
    }

    if (this.src.startsWith('true', this.pos)) {
      const start = this.pos;
      this.pos += 4;
      return { ok: true, node: { span: { start, end: this.pos }, kind: { type: 'boolean', value: true } } };
    }

    if (this.src.startsWith('false', this.pos)) {
      const start = this.pos;
      this.pos += 5;
      return { ok: true, node: { span: { start, end: this.pos }, kind: { type: 'boolean', value: false } } };
    }

    if (this.src.startsWith('null', this.pos)) {
      const start = this.pos;
      this.pos += 4;
      return { ok: true, node: { span: { start, end: this.pos }, kind: { type: 'null' } } };
    }

    return {
      ok: false,
      error: makeError(this.src, this.pos, `unexpected token '${this.src[this.pos]}'`),
    };
  }

  private parsePlaceholder(): { ok: true; node: SpannedNode } | { ok: false; error: JsonCstError } {
    const start = this.pos;
    const closeIdx = this.src.indexOf('}}', start + 2);
    if (closeIdx === -1) {
      return { ok: false, error: makeError(this.src, start, 'unterminated placeholder token') };
    }
    const end = closeIdx + 2;
    const raw = this.src.slice(start, end);
    const name = parsePlaceholderToken(raw);
    if (!name) {
      return { ok: false, error: makeError(this.src, start, `invalid placeholder token '${raw}'`) };
    }
    this.pos = end;
    return {
      ok: true,
      node: {
        span: { start, end },
        kind: { type: 'placeholder', raw, name },
      },
    };
  }

  private parseRawFallback(
    baseDepth: number,
  ): { ok: true; node: SpannedNode } | { ok: false; error: JsonCstError } {
    const start = this.pos;
    const stack: number[] = [];
    while (this.pos < this.len) {
      const ch = this.src.charCodeAt(this.pos);
      if (ch === 34) {
        const strRes = this.scanString();
        if (!strRes.ok) return strRes;
        continue;
      }
      if (ch === 123 || ch === 91) {
        if (baseDepth + stack.length >= MAX_NESTING_DEPTH) {
          return {
            ok: false,
            error: makeError(this.src, this.pos, 'maximum nesting depth exceeded'),
          };
        }
        stack.push(ch === 123 ? 125 : 93);
        this.pos += 1;
        continue;
      }
      if (ch === 125 || ch === 93) {
        const expected = stack.pop();
        if (expected !== ch) {
          return {
            ok: false,
            error: makeError(this.src, this.pos, `mismatched closing '${this.src[this.pos]}'`),
          };
        }
        this.pos += 1;
        if (stack.length === 0) {
          const end = this.pos;
          return {
            ok: true,
            node: {
              span: { start, end },
              kind: { type: 'rawFallback', raw: this.src.slice(start, end), depth: baseDepth },
            },
          };
        }
        continue;
      }
      this.pos += 1;
    }
    return { ok: false, error: makeError(this.src, start, 'unterminated nested JSON container') };
  }

  private parseObject(
    depth: number,
  ): { ok: true; node: SpannedNode } | { ok: false; error: JsonCstError } {
    const start = this.pos;
    this.pos += 1; // '{'
    this.skipWs();

    const entries: SpannedObjectEntry[] = [];
    if (this.pos < this.len && this.src.charCodeAt(this.pos) === 125) {
      this.pos += 1;
      return {
        ok: true,
        node: { span: { start, end: this.pos }, kind: { type: 'object', entries } },
      };
    }

    while (true) {
      this.skipWs();
      if (this.pos >= this.len || this.src.charCodeAt(this.pos) !== 34) {
        return {
          ok: false,
          error: makeError(this.src, this.pos, 'expected string key in object'),
        };
      }
      const keyRes = this.scanString();
      if (!keyRes.ok) return keyRes;

      this.skipWs();
      if (this.pos >= this.len || this.src.charCodeAt(this.pos) !== 58) {
        return {
          ok: false,
          error: makeError(this.src, this.pos, "expected ':' after object key"),
        };
      }
      this.pos += 1;

      const valRes = this.parseValue(depth);
      if (!valRes.ok) return valRes;

      entries.push({
        entrySpan: { start: keyRes.span.start, end: valRes.node.span.end },
        keySpan: keyRes.span,
        rawKey: keyRes.raw,
        decodedKey: keyRes.decoded,
        value: valRes.node,
      });

      this.skipWs();
      if (this.pos >= this.len) {
        return { ok: false, error: makeError(this.src, this.pos, "unterminated object (expected '}')") };
      }
      const sep = this.src.charCodeAt(this.pos);
      if (sep === 44) {
        this.pos += 1;
        continue;
      }
      if (sep === 125) {
        this.pos += 1;
        return {
          ok: true,
          node: { span: { start, end: this.pos }, kind: { type: 'object', entries } },
        };
      }
      return {
        ok: false,
        error: makeError(this.src, this.pos, `expected ',' or '}' in object, found '${this.src[this.pos]}'`),
      };
    }
  }

  private parseArray(
    depth: number,
  ): { ok: true; node: SpannedNode } | { ok: false; error: JsonCstError } {
    const start = this.pos;
    this.pos += 1; // '['
    this.skipWs();

    const items: SpannedNode[] = [];
    if (this.pos < this.len && this.src.charCodeAt(this.pos) === 93) {
      this.pos += 1;
      return {
        ok: true,
        node: { span: { start, end: this.pos }, kind: { type: 'array', items } },
      };
    }

    while (true) {
      const valRes = this.parseValue(depth);
      if (!valRes.ok) return valRes;
      items.push(valRes.node);

      this.skipWs();
      if (this.pos >= this.len) {
        return { ok: false, error: makeError(this.src, this.pos, "unterminated array (expected ']')") };
      }
      const sep = this.src.charCodeAt(this.pos);
      if (sep === 44) {
        this.pos += 1;
        continue;
      }
      if (sep === 93) {
        this.pos += 1;
        return {
          ok: true,
          node: { span: { start, end: this.pos }, kind: { type: 'array', items } },
        };
      }
      return {
        ok: false,
        error: makeError(this.src, this.pos, `expected ',' or ']' in array, found '${this.src[this.pos]}'`),
      };
    }
  }

  private parseStringNode(): { ok: true; node: SpannedNode } | { ok: false; error: JsonCstError } {
    const res = this.scanString();
    if (!res.ok) return res;
    return {
      ok: true,
      node: {
        span: res.span,
        kind: { type: 'string', raw: res.raw, decoded: res.decoded },
      },
    };
  }

  private scanString():
    | { ok: true; span: Span; raw: string; decoded: string }
    | { ok: false; error: JsonCstError } {
    const start = this.pos;
    this.pos += 1; // opening '"'
    let decoded = '';
    let chunkStart = this.pos;

    while (this.pos < this.len) {
      const ch = this.src.charCodeAt(this.pos);
      if (ch === 34) {
        decoded += this.src.slice(chunkStart, this.pos);
        this.pos += 1;
        const end = this.pos;
        return {
          ok: true,
          span: { start, end },
          raw: this.src.slice(start, end),
          decoded,
        };
      }
      if (ch < 0x20) {
        return {
          ok: false,
          error: makeError(this.src, this.pos, 'unescaped control character in string'),
        };
      }
      if (ch === 92) {
        decoded += this.src.slice(chunkStart, this.pos);
        this.pos += 1;
        if (this.pos >= this.len) {
          return { ok: false, error: makeError(this.src, start, 'unterminated string escape') };
        }
        const esc = this.src[this.pos];
        switch (esc) {
          case '"':
            decoded += '"';
            this.pos += 1;
            break;
          case '\\':
            decoded += '\\';
            this.pos += 1;
            break;
          case '/':
            decoded += '/';
            this.pos += 1;
            break;
          case 'b':
            decoded += '\b';
            this.pos += 1;
            break;
          case 'f':
            decoded += '\f';
            this.pos += 1;
            break;
          case 'n':
            decoded += '\n';
            this.pos += 1;
            break;
          case 'r':
            decoded += '\r';
            this.pos += 1;
            break;
          case 't':
            decoded += '\t';
            this.pos += 1;
            break;
          case 'u': {
            const hex = this.src.slice(this.pos + 1, this.pos + 5);
            if (!/^[0-9a-fA-F]{4}$/.test(hex)) {
              return {
                ok: false,
                error: makeError(this.src, this.pos, 'invalid \\uXXXX escape sequence'),
              };
            }
            decoded += String.fromCharCode(parseInt(hex, 16));
            this.pos += 5;
            break;
          }
          default:
            return {
              ok: false,
              error: makeError(this.src, this.pos, `invalid escape sequence '\\${esc}'`),
            };
        }
        chunkStart = this.pos;
        continue;
      }
      this.pos += 1;
    }

    return { ok: false, error: makeError(this.src, start, 'unterminated string literal') };
  }

  private parseNumber(): { ok: true; node: SpannedNode } | { ok: false; error: JsonCstError } {
    const start = this.pos;
    if (this.src.charCodeAt(this.pos) === 45) this.pos += 1;
    if (this.pos >= this.len) {
      return { ok: false, error: makeError(this.src, start, 'invalid number literal') };
    }
    const first = this.src.charCodeAt(this.pos);
    if (first === 48) {
      this.pos += 1;
    } else if (first >= 49 && first <= 57) {
      while (this.pos < this.len) {
        const d = this.src.charCodeAt(this.pos);
        if (d >= 48 && d <= 57) this.pos += 1;
        else break;
      }
    } else {
      return { ok: false, error: makeError(this.src, start, 'invalid number literal') };
    }

    if (this.pos < this.len && this.src.charCodeAt(this.pos) === 46) {
      this.pos += 1;
      const fracStart = this.pos;
      while (this.pos < this.len) {
        const d = this.src.charCodeAt(this.pos);
        if (d >= 48 && d <= 57) this.pos += 1;
        else break;
      }
      if (this.pos === fracStart) {
        return { ok: false, error: makeError(this.src, this.pos, 'expected digit after decimal point') };
      }
    }

    if (
      this.pos < this.len &&
      (this.src.charCodeAt(this.pos) === 101 || this.src.charCodeAt(this.pos) === 69)
    ) {
      this.pos += 1;
      if (
        this.pos < this.len &&
        (this.src.charCodeAt(this.pos) === 43 || this.src.charCodeAt(this.pos) === 45)
      ) {
        this.pos += 1;
      }
      const expStart = this.pos;
      while (this.pos < this.len) {
        const d = this.src.charCodeAt(this.pos);
        if (d >= 48 && d <= 57) this.pos += 1;
        else break;
      }
      if (this.pos === expStart) {
        return { ok: false, error: makeError(this.src, this.pos, 'expected digit in exponent') };
      }
    }

    const raw = this.src.slice(start, this.pos);
    return {
      ok: true,
      node: {
        span: { start, end: this.pos },
        kind: { type: 'number', raw },
      },
    };
  }
}

function collectDuplicatePaths(node: SpannedNode, path: CstPath, out: CstPath[]): void {
  if (node.kind.type === 'object') {
    const counts = new Map<string, number>();
    for (const entry of node.kind.entries) {
      counts.set(entry.decodedKey, (counts.get(entry.decodedKey) ?? 0) + 1);
    }
    for (let i = 0; i < node.kind.entries.length; i += 1) {
      const entry = node.kind.entries[i];
      if (!entry) continue;
      path.push({ kind: 'objectEntry', index: i, key: entry.decodedKey });
      if ((counts.get(entry.decodedKey) ?? 0) > 1) {
        out.push([...path]);
      }
      collectDuplicatePaths(entry.value, path, out);
      path.pop();
    }
  } else if (node.kind.type === 'array') {
    for (let i = 0; i < node.kind.items.length; i += 1) {
      const item = node.kind.items[i];
      if (!item) continue;
      path.push({ kind: 'arrayIndex', index: i });
      collectDuplicatePaths(item, path, out);
      path.pop();
    }
  }
}

export function parseJsonCstSpanned(
  input: string,
  depthLimit = DEFAULT_VFE_DEPTH_LIMIT,
): ParseResult {
  return new Parser(input, depthLimit).parseDocument();
}

export function getFieldType(kind: SpannedKind): CstFieldType | null {
  switch (kind.type) {
    case 'null':
      return 'null';
    case 'boolean':
      return 'boolean';
    case 'number':
      return 'number';
    case 'string':
      return 'string';
    case 'placeholder':
      return 'placeholder';
    case 'array':
      return 'array';
    case 'object':
      return 'object';
    case 'rawFallback':
      return null;
  }
}

function defaultValueForType(target: CstFieldType): CstValueInput {
  switch (target) {
    case 'null':
      return { type: 'null' };
    case 'boolean':
      return { type: 'boolean', value: false };
    case 'number':
      return { type: 'number', raw: '0' };
    case 'string':
      return { type: 'string', decoded: '' };
    case 'placeholder':
      return { type: 'placeholder', raw: '{{var}}' };
    case 'object':
      return { type: 'emptyObject' };
    case 'array':
      return { type: 'emptyArray' };
  }
}

export function checkTypeChangeLoss(node: SpannedNode, targetType: CstFieldType): TypeChangeCheck {
  const kind = node.kind;
  if (kind.type === 'rawFallback') {
    return {
      kind: 'lossy',
      reason: 'Converting deeply nested raw JSON discards its contents.',
      fallback: defaultValueForType(targetType),
    };
  }

  const current = getFieldType(kind);
  if (current === targetType) {
    switch (kind.type) {
      case 'null':
        return { kind: 'safe', preview: { type: 'null' } };
      case 'boolean':
        return { kind: 'safe', preview: { type: 'boolean', value: kind.value } };
      case 'number':
        return { kind: 'safe', preview: { type: 'number', raw: kind.raw } };
      case 'string':
        return { kind: 'safe', preview: { type: 'string', decoded: kind.decoded } };
      case 'placeholder':
        return { kind: 'safe', preview: { type: 'placeholder', raw: kind.raw } };
      case 'object':
        return { kind: 'safe', preview: { type: 'emptyObject' } };
      case 'array':
        return { kind: 'safe', preview: { type: 'emptyArray' } };
    }
  }

  if (kind.type === 'null') {
    return { kind: 'safe', preview: defaultValueForType(targetType) };
  }

  if (kind.type === 'number' && targetType === 'string') {
    return { kind: 'safe', preview: { type: 'string', decoded: kind.raw } };
  }

  if (kind.type === 'boolean' && targetType === 'string') {
    return { kind: 'safe', preview: { type: 'string', decoded: kind.value ? 'true' : 'false' } };
  }

  if (kind.type === 'placeholder' && targetType === 'string') {
    return { kind: 'safe', preview: { type: 'string', decoded: kind.raw } };
  }

  if (kind.type === 'string') {
    const trimmed = kind.decoded.trim();
    if (targetType === 'number') {
      if (isValidJsonNumber(trimmed)) {
        return { kind: 'safe', preview: { type: 'number', raw: trimmed } };
      }
      return {
        kind: 'lossy',
        reason: `String "${kind.decoded}" is not a valid JSON number.`,
        fallback: { type: 'number', raw: '0' },
      };
    }
    if (targetType === 'boolean') {
      if (trimmed === 'true') return { kind: 'safe', preview: { type: 'boolean', value: true } };
      if (trimmed === 'false') return { kind: 'safe', preview: { type: 'boolean', value: false } };
      return {
        kind: 'lossy',
        reason: `String "${kind.decoded}" is not a boolean literal.`,
        fallback: { type: 'boolean', value: false },
      };
    }
    if (targetType === 'placeholder') {
      if (parsePlaceholderToken(trimmed)) {
        return { kind: 'safe', preview: { type: 'placeholder', raw: trimmed } };
      }
      if (PLACEHOLDER_NAME_RE.test(trimmed)) {
        return { kind: 'safe', preview: { type: 'placeholder', raw: `{{${trimmed}}}` } };
      }
      return {
        kind: 'lossy',
        reason: `String "${kind.decoded}" is not a valid placeholder token.`,
        fallback: { type: 'placeholder', raw: '{{var}}' },
      };
    }
    if (kind.decoded.length === 0) {
      return { kind: 'safe', preview: defaultValueForType(targetType) };
    }
    return {
      kind: 'lossy',
      reason: `Converting non-empty string to ${targetType} discards its value.`,
      fallback: defaultValueForType(targetType),
    };
  }

  if (kind.type === 'object' || kind.type === 'array') {
    const hasChildren = kind.type === 'object' ? kind.entries.length > 0 : kind.items.length > 0;
    if (!hasChildren) {
      return { kind: 'safe', preview: defaultValueForType(targetType) };
    }
    return {
      kind: 'lossy',
      reason: `Converting non-empty ${kind.type} to ${targetType} discards its children.`,
      fallback: defaultValueForType(targetType),
    };
  }

  return {
    kind: 'lossy',
    reason: `Converting ${kind.type} to ${targetType} discards its value.`,
    fallback: defaultValueForType(targetType),
  };
}

function resolveNode(
  root: SpannedNode,
  path: CstPath,
): { ok: true; node: SpannedNode } | { ok: false; code: 'invalid_path' | 'index_out_of_bounds'; error: string } {
  let current = root;
  for (const seg of path) {
    if (seg.kind === 'objectEntry' && current.kind.type === 'object') {
      const entry = current.kind.entries[seg.index];
      if (!entry) {
        return {
          ok: false,
          code: 'index_out_of_bounds',
          error: `object entry index ${seg.index} out of bounds`,
        };
      }
      if (entry.decodedKey !== seg.key) {
        return {
          ok: false,
          code: 'invalid_path',
          error: `expected key "${seg.key}" at index ${seg.index}, found "${entry.decodedKey}"`,
        };
      }
      current = entry.value;
    } else if (seg.kind === 'arrayIndex' && current.kind.type === 'array') {
      const item = current.kind.items[seg.index];
      if (!item) {
        return {
          ok: false,
          code: 'index_out_of_bounds',
          error: `array index ${seg.index} out of bounds`,
        };
      }
      current = item;
    } else {
      return {
        ok: false,
        code: 'invalid_path',
        error: `path segment does not match node kind '${current.kind.type}'`,
      };
    }
  }
  return { ok: true, node: current };
}

function formatValueInput(
  value: CstValueInput,
): { ok: true; text: string } | { ok: false; code: 'invalid_number' | 'invalid_placeholder' | 'syntax_error'; error: string } {
  switch (value.type) {
    case 'null':
      return { ok: true, text: 'null' };
    case 'boolean':
      return { ok: true, text: value.value ? 'true' : 'false' };
    case 'number':
      if (!isValidJsonNumber(value.raw)) {
        return { ok: false, code: 'invalid_number', error: `invalid JSON number: ${value.raw}` };
      }
      return { ok: true, text: value.raw };
    case 'string':
      return { ok: true, text: JSON.stringify(value.decoded) };
    case 'placeholder':
      if (!parsePlaceholderToken(value.raw)) {
        return {
          ok: false,
          code: 'invalid_placeholder',
          error: `invalid placeholder token: ${value.raw}`,
        };
      }
      return { ok: true, text: value.raw };
    case 'emptyObject':
      return { ok: true, text: '{}' };
    case 'emptyArray':
      return { ok: true, text: '[]' };
    case 'rawJson': {
      const check = parseJsonCstSpanned(value.raw);
      if (!check.ok) {
        return { ok: false, code: 'syntax_error', error: check.error.message };
      }
      return { ok: true, text: value.raw.trim() };
    }
  }
}

function spliceSpan(src: string, span: Span, replacement: string): string {
  return src.slice(0, span.start) + replacement + src.slice(span.end);
}

function inferColonSep(src: string, entries: SpannedObjectEntry[]): string {
  const first = entries[0];
  if (first) {
    const between = src.slice(first.keySpan.end, first.value.span.start);
    if (between.length > 0 && !between.includes('\n')) return between;
  }
  return src.includes(': ') ? ': ' : ':';
}

function inferCommaSep(src: string, spans: Span[]): string {
  if (spans.length >= 2 && spans[0] && spans[1]) {
    const between = src.slice(spans[0].end, spans[1].start);
    return between.includes(' ') ? ', ' : ',';
  }
  return src.includes(', ') || src.includes(': ') ? ', ' : ',';
}

function inferLineIndent(src: string, pos: number): string {
  const nlIdx = src.lastIndexOf('\n', pos - 1);
  const lineStart = nlIdx === -1 ? 0 : nlIdx + 1;
  const indent = src.slice(lineStart, pos);
  return /^[ \t]*$/.test(indent) ? indent : '';
}

function insertIntoContainer(
  src: string,
  containerSpan: Span,
  spans: Span[],
  index: number,
  newItem: string,
): string {
  if (spans.length === 0) {
    return spliceSpan(src, { start: containerSpan.start + 1, end: containerSpan.end - 1 }, newItem);
  }
  const containerText = src.slice(containerSpan.start, containerSpan.end);
  const multiline = containerText.includes('\n');
  if (multiline) {
    const nl = src.includes('\r\n') ? '\r\n' : '\n';
    const childIndent = inferLineIndent(src, spans[0]!.start);
    if (index === spans.length) {
      const pos = spans[spans.length - 1]!.end;
      return spliceSpan(src, { start: pos, end: pos }, `,${nl}${childIndent}${newItem}`);
    }
    const pos = spans[index]!.start;
    return spliceSpan(src, { start: pos, end: pos }, `${newItem},${nl}${childIndent}`);
  }
  const commaSep = inferCommaSep(src, spans);
  if (index === spans.length) {
    const pos = spans[spans.length - 1]!.end;
    return spliceSpan(src, { start: pos, end: pos }, `${commaSep}${newItem}`);
  }
  const pos = spans[index]!.start;
  return spliceSpan(src, { start: pos, end: pos }, `${newItem}${commaSep}`);
}

function deleteFromContainer(
  src: string,
  containerSpan: Span,
  spans: Span[],
  targetIndex: number,
): string {
  if (spans.length === 1) {
    return spliceSpan(src, { start: containerSpan.start + 1, end: containerSpan.end - 1 }, '');
  }
  if (targetIndex + 1 < spans.length) {
    return spliceSpan(
      src,
      { start: spans[targetIndex]!.start, end: spans[targetIndex + 1]!.start },
      '',
    );
  }
  return spliceSpan(
    src,
    { start: spans[targetIndex - 1]!.end, end: spans[targetIndex]!.end },
    '',
  );
}

export function applyCstPatch(src: string, op: CstPatchOp): CstPatchResult {
  const parsed = parseJsonCstSpanned(src);
  if (!parsed.ok) {
    return { ok: false, code: 'syntax_error', error: parsed.error.message };
  }
  const doc = parsed.doc;
  let newSource: string;

  switch (op.op) {
    case 'setValue': {
      const targetRes = resolveNode(doc.root, op.path);
      if (!targetRes.ok) return targetRes;
      const fmt = formatValueInput(op.value);
      if (!fmt.ok) return fmt;
      newSource = spliceSpan(src, targetRes.node.span, fmt.text);
      break;
    }

    case 'renameKey': {
      const last = op.path.at(-1);
      if (!last || last.kind !== 'objectEntry') {
        return { ok: false, code: 'invalid_path', error: 'renameKey target must be an object entry' };
      }
      const parentRes = resolveNode(doc.root, op.path.slice(0, -1));
      if (!parentRes.ok) return parentRes;
      if (parentRes.node.kind.type !== 'object') {
        return { ok: false, code: 'invalid_path', error: 'renameKey parent must be an object' };
      }
      const entry = parentRes.node.kind.entries[last.index];
      if (!entry || entry.decodedKey !== last.key) {
        return { ok: false, code: 'invalid_path', error: 'renameKey entry mismatch' };
      }
      newSource = spliceSpan(src, entry.keySpan, JSON.stringify(op.newKey));
      break;
    }

    case 'insertObjectEntry': {
      const parentRes = resolveNode(doc.root, op.parent);
      if (!parentRes.ok) return parentRes;
      if (parentRes.node.kind.type !== 'object') {
        return { ok: false, code: 'invalid_path', error: 'insertObjectEntry parent must be an object' };
      }
      const entries = parentRes.node.kind.entries;
      if (op.index < 0 || op.index > entries.length) {
        return { ok: false, code: 'index_out_of_bounds', error: `index ${op.index} out of bounds` };
      }
      const fmt = formatValueInput(op.value);
      if (!fmt.ok) return fmt;
      const sep = inferColonSep(src, entries);
      const itemText = `${JSON.stringify(op.key)}${sep}${fmt.text}`;
      const spans = entries.map((e) => e.entrySpan);
      newSource = insertIntoContainer(src, parentRes.node.span, spans, op.index, itemText);
      break;
    }

    case 'insertArrayItem': {
      const parentRes = resolveNode(doc.root, op.parent);
      if (!parentRes.ok) return parentRes;
      if (parentRes.node.kind.type !== 'array') {
        return { ok: false, code: 'invalid_path', error: 'insertArrayItem parent must be an array' };
      }
      const items = parentRes.node.kind.items;
      if (op.index < 0 || op.index > items.length) {
        return { ok: false, code: 'index_out_of_bounds', error: `index ${op.index} out of bounds` };
      }
      const fmt = formatValueInput(op.value);
      if (!fmt.ok) return fmt;
      const spans = items.map((i) => i.span);
      newSource = insertIntoContainer(src, parentRes.node.span, spans, op.index, fmt.text);
      break;
    }

    case 'deleteEntry': {
      const last = op.path.at(-1);
      if (!last) {
        return { ok: false, code: 'invalid_path', error: 'cannot delete root node' };
      }
      const parentRes = resolveNode(doc.root, op.path.slice(0, -1));
      if (!parentRes.ok) return parentRes;
      if (last.kind === 'objectEntry' && parentRes.node.kind.type === 'object') {
        const entries = parentRes.node.kind.entries;
        const entry = entries[last.index];
        if (!entry || entry.decodedKey !== last.key) {
          return { ok: false, code: 'invalid_path', error: 'deleteEntry object key mismatch' };
        }
        newSource = deleteFromContainer(
          src,
          parentRes.node.span,
          entries.map((e) => e.entrySpan),
          last.index,
        );
      } else if (last.kind === 'arrayIndex' && parentRes.node.kind.type === 'array') {
        const items = parentRes.node.kind.items;
        if (last.index < 0 || last.index >= items.length) {
          return { ok: false, code: 'index_out_of_bounds', error: `index ${last.index} out of bounds` };
        }
        newSource = deleteFromContainer(
          src,
          parentRes.node.span,
          items.map((i) => i.span),
          last.index,
        );
      } else {
        return { ok: false, code: 'invalid_path', error: 'deleteEntry path does not match parent' };
      }
      break;
    }

    case 'moveEntry': {
      const parentRes = resolveNode(doc.root, op.parent);
      if (!parentRes.ok) return parentRes;
      let spans: Span[];
      if (parentRes.node.kind.type === 'object') {
        spans = parentRes.node.kind.entries.map((e) => e.entrySpan);
      } else if (parentRes.node.kind.type === 'array') {
        spans = parentRes.node.kind.items.map((i) => i.span);
      } else {
        return { ok: false, code: 'invalid_path', error: 'moveEntry parent must be an object or array' };
      }
      if (
        op.fromIndex < 0 ||
        op.fromIndex >= spans.length ||
        op.toIndex < 0 ||
        op.toIndex >= spans.length
      ) {
        return { ok: false, code: 'index_out_of_bounds', error: 'moveEntry index out of bounds' };
      }
      if (op.fromIndex === op.toIndex) {
        return { ok: true, source: src, duplicatePaths: doc.duplicatePaths };
      }
      const rawSlices = spans.map((s) => src.slice(s.start, s.end));
      const [moved] = rawSlices.splice(op.fromIndex, 1);
      rawSlices.splice(op.toIndex, 0, moved!);
      let out = '';
      let cursor = 0;
      for (let i = 0; i < spans.length; i += 1) {
        const slot = spans[i]!;
        out += src.slice(cursor, slot.start) + rawSlices[i]!;
        cursor = slot.end;
      }
      out += src.slice(cursor);
      newSource = out;
      break;
    }

    case 'changeType': {
      const targetRes = resolveNode(doc.root, op.path);
      if (!targetRes.ok) return targetRes;
      if (getFieldType(targetRes.node.kind) === op.targetType) {
        return { ok: true, source: src, duplicatePaths: doc.duplicatePaths };
      }
      const check = checkTypeChangeLoss(targetRes.node, op.targetType);
      let nextVal: CstValueInput;
      if (check.kind === 'safe') {
        nextVal = check.preview;
      } else if (op.confirmedLossy) {
        nextVal = check.fallback;
      } else {
        return { ok: false, code: 'lossy_type_change', error: check.reason };
      }
      const fmt = formatValueInput(nextVal);
      if (!fmt.ok) return fmt;
      newSource = spliceSpan(src, targetRes.node.span, fmt.text);
      break;
    }
  }

  const reparsed = parseJsonCstSpanned(newSource);
  if (!reparsed.ok) {
    return { ok: false, code: 'syntax_error', error: reparsed.error.message };
  }
  return {
    ok: true,
    source: newSource,
    duplicatePaths: reparsed.doc.duplicatePaths,
  };
}

function leafMatches(kind: SpannedKind, needle: string): boolean {
  switch (kind.type) {
    case 'null':
      return 'null'.includes(needle);
    case 'boolean':
      return (kind.value ? 'true' : 'false').includes(needle);
    case 'number':
      return kind.raw.toLowerCase().includes(needle);
    case 'string':
      return (
        kind.decoded.toLowerCase().includes(needle) || kind.raw.toLowerCase().includes(needle)
      );
    case 'placeholder':
      return kind.name.toLowerCase().includes(needle) || kind.raw.toLowerCase().includes(needle);
    case 'rawFallback':
      return kind.raw.toLowerCase().includes(needle);
    case 'array':
    case 'object':
      return false;
  }
}

export function searchJsonCst(doc: JsonCstSpanned, query: string): CstPath[] {
  if (!query) return [];
  const needle = query.toLowerCase();
  const matches: CstPath[] = [];
  const path: CstPath = [];

  const visit = (node: SpannedNode, checkSelf: boolean): void => {
    if (node.kind.type === 'object') {
      for (let i = 0; i < node.kind.entries.length; i += 1) {
        const entry = node.kind.entries[i]!;
        path.push({ kind: 'objectEntry', index: i, key: entry.decodedKey });
        const keyHit = entry.decodedKey.toLowerCase().includes(needle);
        const valHit = leafMatches(entry.value.kind, needle);
        if (keyHit || valHit) matches.push([...path]);
        if (entry.value.kind.type === 'object' || entry.value.kind.type === 'array') {
          visit(entry.value, false);
        }
        path.pop();
      }
    } else if (node.kind.type === 'array') {
      for (let i = 0; i < node.kind.items.length; i += 1) {
        const item = node.kind.items[i]!;
        path.push({ kind: 'arrayIndex', index: i });
        if (leafMatches(item.kind, needle)) matches.push([...path]);
        if (item.kind.type === 'object' || item.kind.type === 'array') {
          visit(item, false);
        }
        path.pop();
      }
    } else if (checkSelf && leafMatches(node.kind, needle)) {
      matches.push([...path]);
    }
  };

  visit(doc.root, true);
  return matches;
}

export function normalizeLenientJson(input: string): LenientNormalizeResult {
  let noComments = '';
  let strippedComments = 0;
  let i = 0;

  while (i < input.length) {
    const ch = input[i];
    if (ch === '"') {
      const start = i;
      i += 1;
      while (i < input.length) {
        if (input[i] === '\\') {
          i = Math.min(i + 2, input.length);
        } else if (input[i] === '"') {
          i += 1;
          break;
        } else {
          i += 1;
        }
      }
      noComments += input.slice(start, i);
    } else if (ch === '/' && input[i + 1] === '/') {
      strippedComments += 1;
      i += 2;
      while (i < input.length && input[i] !== '\n' && input[i] !== '\r') {
        i += 1;
      }
    } else if (ch === '/' && input[i + 1] === '*') {
      const commentStart = i;
      strippedComments += 1;
      i += 2;
      let closed = false;
      while (i + 1 < input.length) {
        if (input[i] === '*' && input[i + 1] === '/') {
          i += 2;
          closed = true;
          break;
        }
        i += 1;
      }
      if (!closed) {
        return {
          ok: false,
          error: makeError(input, commentStart, 'unterminated block comment'),
        };
      }
    } else {
      noComments += ch;
      i += 1;
    }
  }

  let normalized = '';
  let strippedTrailingCommas = 0;
  let j = 0;

  while (j < noComments.length) {
    const ch = noComments[j];
    if (ch === '"') {
      const start = j;
      j += 1;
      while (j < noComments.length) {
        if (noComments[j] === '\\') {
          j = Math.min(j + 2, noComments.length);
        } else if (noComments[j] === '"') {
          j += 1;
          break;
        } else {
          j += 1;
        }
      }
      normalized += noComments.slice(start, j);
    } else if (ch === ',') {
      let look = j + 1;
      while (
        look < noComments.length &&
        (noComments[look] === ' ' ||
          noComments[look] === '\t' ||
          noComments[look] === '\r' ||
          noComments[look] === '\n')
      ) {
        look += 1;
      }
      if (look < noComments.length && (noComments[look] === '}' || noComments[look] === ']')) {
        strippedTrailingCommas += 1;
        j += 1;
      } else {
        normalized += ',';
        j += 1;
      }
    } else {
      normalized += ch;
      j += 1;
    }
  }

  const check = parseJsonCstSpanned(normalized);
  if (!check.ok) {
    return { ok: false, error: check.error };
  }
  return {
    ok: true,
    result: { normalized, strippedComments, strippedTrailingCommas },
  };
}
