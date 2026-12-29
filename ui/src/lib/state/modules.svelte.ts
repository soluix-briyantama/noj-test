import * as ipc from '../ipc';
import type { ActiveModules, IpcError, ModulesStateDto } from '../ipc';

const DEFAULT_MODULES: ActiveModules = { web: true, api: true };

export class ModulesState {
  installed = $state<ActiveModules>({ ...DEFAULT_MODULES });
  effective = $state<ActiveModules>({ ...DEFAULT_MODULES });
  overrideModules = $state<ActiveModules | null>(null);
  activeMode = $state<'web' | 'api'>('web');
  settingsOpen = $state(false);
  error = $state<IpcError | null>(null);

  #apply(dto: ModulesStateDto): void {
    this.installed = { ...dto.installed };
    this.effective = { ...dto.effective };
    this.overrideModules = dto.overrideModules ? { ...dto.overrideModules } : null;
    this.#syncActiveMode();
  }

  #syncActiveMode(): void {
    if (!this.effective.web && this.effective.api) {
      this.activeMode = 'api';
    } else if (this.effective.web && !this.effective.api) {
      this.activeMode = 'web';
    }
  }

  async init(): Promise<void> {
    this.error = null;
    try {
      if (typeof ipc.appModulesGet !== 'function') {
        this.#apply({ installed: DEFAULT_MODULES, effective: DEFAULT_MODULES, overrideModules: null });
        return;
      }
      const dto = await ipc.appModulesGet();
      if (dto && dto.effective) {
        this.#apply(dto);
      } else {
        this.#apply({ installed: DEFAULT_MODULES, effective: DEFAULT_MODULES, overrideModules: null });
      }
    } catch {
      this.#apply({ installed: DEFAULT_MODULES, effective: DEFAULT_MODULES, overrideModules: null });
    }
  }

  setMode(mode: 'web' | 'api'): void {
    if (this.effective[mode]) {
      this.activeMode = mode;
    }
  }

  async saveOverride(next: ActiveModules): Promise<boolean> {
    if (!next.web && !next.api) {
      this.error = { code: 'INVALID_ARGUMENT', message: 'At least one module must stay enabled.', details: null };
      return false;
    }
    this.error = null;
    try {
      const dto = await ipc.appModulesSet(next);
      this.#apply(dto);
      return true;
    } catch (e) {
      this.error = ipc.normalize(e);
      return false;
    }
  }

  reset(): void {
    this.installed = { ...DEFAULT_MODULES };
    this.effective = { ...DEFAULT_MODULES };
    this.overrideModules = null;
    this.activeMode = 'web';
    this.settingsOpen = false;
    this.error = null;
  }
}

export const modules = new ModulesState();
