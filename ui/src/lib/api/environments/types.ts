export type VariableScope = 'Local' | 'Env' | 'Folder' | 'Collection' | 'Global';

export interface ApiEnvironmentVariable {
  id: string;
  key: string;
  initialValue: string;
  currentValue: string;
  secret: boolean;
  enabled: boolean;
}

export interface ApiEnvironment {
  id: string;
  name: string;
  protected: boolean;
  variables: ApiEnvironmentVariable[];
}

export interface ResolvedVariable {
  key: string;
  value: string;
  scope: VariableScope;
  secret: boolean;
}

export type ExtractionSource = 'JSONPath' | 'Header' | 'Regex';

export interface ExtractionRule {
  id: string;
  name: string;
  source: ExtractionSource;
  expression: string;
  targetScope: VariableScope;
  targetVariable: string;
  enabled: boolean;
}

const MUTATING_METHODS: Record<string, true> = {
  POST: true,
  PUT: true,
  PATCH: true,
  DELETE: true,
};

export const SECRET_MASK = '••••••••';

export function isMutatingMethod(method: string): boolean {
  return Boolean(MUTATING_METHODS[method.trim().toUpperCase()]);
}
