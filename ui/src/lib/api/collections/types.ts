export type HttpMethod = 'GET' | 'POST' | 'PUT' | 'PATCH' | 'DELETE' | 'HEAD' | 'OPTIONS';

export type CollectionNodeKind = 'collection' | 'folder' | 'request';

export interface CollectionNode {
  id: string;
  name: string;
  kind: CollectionNodeKind;
  method?: HttpMethod;
  children?: CollectionNode[];
}

export type SharedAuthMode = 'inherit' | 'none' | 'bearer' | 'basic' | 'api-key';

export interface SharedAuthConfig {
  mode: SharedAuthMode;
  token?: string;
  username?: string;
  password?: string;
  apiKeyHeader?: string;
  apiKeyValue?: string;
}

export interface SharedKeyValue {
  id: string;
  key: string;
  value: string;
  enabled: boolean;
  secret?: boolean;
}

export interface SharedSettings {
  headers: SharedKeyValue[];
  variables: SharedKeyValue[];
  auth: SharedAuthConfig;
  description: string;
}

export interface DraftEntry {
  requestId: string;
  requestName: string;
  savedAt: string;
}

export function collectDescendantIds(nodes: CollectionNode[], targetId: string): Set<string> {
  const result = new Set<string>();

  function gatherAll(node: CollectionNode) {
    result.add(node.id);
    if (node.children) {
      for (const child of node.children) gatherAll(child);
    }
  }

  function walk(list: CollectionNode[]): boolean {
    for (const node of list) {
      if (node.id === targetId) {
        gatherAll(node);
        return true;
      }
      if (node.children && walk(node.children)) return true;
    }
    return false;
  }

  walk(nodes);
  return result;
}

export function flattenContainers(
  nodes: CollectionNode[],
  depth = 0,
): Array<{ id: string; name: string; kind: 'collection' | 'folder'; depth: number }> {
  const out: Array<{ id: string; name: string; kind: 'collection' | 'folder'; depth: number }> = [];
  for (const node of nodes) {
    if (node.kind === 'collection' || node.kind === 'folder') {
      out.push({ id: node.id, name: node.name, kind: node.kind, depth });
      if (node.children) {
        out.push(...flattenContainers(node.children, depth + 1));
      }
    }
  }
  return out;
}
