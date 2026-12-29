import { flushSync, mount, unmount } from 'svelte';
import { afterEach, describe, expect, test, vi } from 'vitest';

const appModulesGet = vi.fn();
const appModulesSet = vi.fn();

vi.mock('../ipc', () => ({
  normalize: (e: unknown) =>
    typeof e === 'object' && e !== null && 'code' in e ? e : { code: 'INTERNAL', message: String(e), details: null },
  appModulesGet: (...args: unknown[]) => appModulesGet(...args),
  appModulesSet: (...args: unknown[]) => appModulesSet(...args),
  reloadFile: vi.fn().mockResolvedValue(null),
  closeWorkspace: vi.fn(),
  onWindowCloseRequested: vi.fn().mockResolvedValue(() => {}),
  destroyWindow: vi.fn().mockResolvedValue(undefined),
  listRecent: vi.fn().mockResolvedValue([]),
  detectBrowsers: vi.fn().mockResolvedValue({ browsers: [], noneFound: true }),
  listProfiles: vi.fn().mockResolvedValue({ profiles: [], defaultProfile: null, readOnly: false }),
  saveProfile: vi.fn(),
  pickFolder: vi.fn(),
  listHistory: vi.fn(),
  getRun: vi.fn(),
  deleteRun: vi.fn(),
  listEnvironments: vi.fn().mockResolvedValue([{ name: 'staging', variables: {} }]),
  saveEnvironment: vi.fn(),
  deleteEnvironment: vi.fn(),
  detectFfmpeg: vi.fn().mockResolvedValue({ available: false, path: null, version: null }),
  listSuites: vi.fn().mockResolvedValue([]),
  pruneRetention: vi.fn().mockResolvedValue({ runsDeleted: 0, filesDeleted: 0 }),
  exportReport: vi.fn().mockResolvedValue('report.html'),
  workspaceTrustStatus: vi.fn().mockResolvedValue({ restricted: false, scripts: [] }),
  applyEdit: vi.fn(),
  validateTest: vi.fn().mockResolvedValue([]),
}));

import SettingsModal from '../components/SettingsModal.svelte';
import Workspace from '../views/Workspace.svelte';
import { environments } from './environments.svelte';
import { modules } from './modules.svelte';
import { workspace } from './workspace.svelte';
import type { WorkspaceInfoDto } from '../ipc';

const baseWorkspace: WorkspaceInfoDto = {
  root: 'C:\\ws',
  name: 'Demo',
  id: null,
  readOnly: null,
  history: { kind: 'ready' },
  restricted: false,
  scriptLocations: [],
};

let mounted: Record<string, unknown> | null = null;

afterEach(() => {
  if (mounted) {
    void unmount(mounted);
    mounted = null;
  }
  modules.reset();
  workspace.info = null;
  environments.reset();
  vi.clearAllMocks();
});

describe('ModulesState', () => {
  test('web-only combination locks activeMode to web', async () => {
    appModulesGet.mockResolvedValue({
      installed: { web: true, api: false },
      effective: { web: true, api: false },
      overrideModules: null,
    });
    await modules.init();
    expect(modules.effective).toEqual({ web: true, api: false });
    expect(modules.activeMode).toBe('web');
    modules.setMode('api');
    expect(modules.activeMode).toBe('web');
  });

  test('api-only combination switches activeMode to api', async () => {
    appModulesGet.mockResolvedValue({
      installed: { web: false, api: true },
      effective: { web: false, api: true },
      overrideModules: null,
    });
    await modules.init();
    expect(modules.effective).toEqual({ web: false, api: true });
    expect(modules.activeMode).toBe('api');
    modules.setMode('web');
    expect(modules.activeMode).toBe('api');
  });

  test('both modules enabled allows switching and preserves api across init', async () => {
    appModulesGet.mockResolvedValue({
      installed: { web: true, api: true },
      effective: { web: true, api: true },
      overrideModules: null,
    });
    await modules.init();
    expect(modules.activeMode).toBe('web');
    modules.setMode('api');
    expect(modules.activeMode).toBe('api');
    await modules.init();
    expect(modules.activeMode).toBe('api');
  });

  test('saveOverride rejects disabling both modules without calling IPC', async () => {
    const ok = await modules.saveOverride({ web: false, api: false });
    expect(ok).toBe(false);
    expect(appModulesSet).not.toHaveBeenCalled();
    expect(modules.error?.code).toBe('INVALID_ARGUMENT');
  });

  test('saveOverride switches activeMode automatically when active mode is disabled', async () => {
    modules.setMode('api');
    appModulesSet.mockResolvedValue({
      installed: { web: true, api: true },
      effective: { web: true, api: false },
      overrideModules: { web: true, api: false },
    });
    const ok = await modules.saveOverride({ web: true, api: false });
    expect(ok).toBe(true);
    expect(appModulesSet).toHaveBeenCalledWith({ web: true, api: false });
    expect(modules.activeMode).toBe('web');
  });

  test('init falls back to both enabled when IPC rejects', async () => {
    appModulesGet.mockRejectedValue(new Error('not wired'));
    await modules.init();
    expect(modules.effective).toEqual({ web: true, api: true });
    expect(modules.activeMode).toBe('web');
  });
});

describe('Workspace module gating and SettingsModal', () => {
  test('web-only hides module switcher and ApiWorkbench', () => {
    modules.effective = { web: true, api: false };
    modules.activeMode = 'web';
    workspace.info = baseWorkspace;
    mounted = mount(Workspace, { target: document.body });
    flushSync();

    expect(document.querySelector('[role="tablist"][aria-label="Module mode"]')).toBeNull();
    expect(document.querySelector('section[aria-label="API Workbench"]')).toBeNull();
    expect(document.querySelector('nav[aria-label="Workspace navigation"]')).not.toBeNull();
  });

  test('api-only hides Web sidebar/Record and mounts ApiWorkbench directly', () => {
    modules.effective = { web: false, api: true };
    modules.activeMode = 'api';
    workspace.info = baseWorkspace;
    mounted = mount(Workspace, { target: document.body });
    flushSync();

    expect(document.querySelector('[role="tablist"][aria-label="Module mode"]')).toBeNull();
    expect(document.querySelector('nav[aria-label="Workspace navigation"]')).toBeNull();
    expect([...document.querySelectorAll('button')].some((b) => b.textContent === 'Record')).toBe(false);
    expect(document.querySelector('section[aria-label="API Workbench"]')).not.toBeNull();
  });

  test('both modules switches Web | API without reload and keeps shared environment state', () => {
    modules.effective = { web: true, api: true };
    modules.activeMode = 'web';
    workspace.info = baseWorkspace;
    environments.active = 'staging';
    mounted = mount(Workspace, { target: document.body });
    flushSync();

    const switcher = document.querySelector('[role="tablist"][aria-label="Module mode"]');
    expect(switcher).not.toBeNull();
    const apiTab = [...(switcher?.querySelectorAll<HTMLButtonElement>('[role="tab"]') ?? [])].find((b) => b.textContent === 'API');
    apiTab?.click();
    flushSync();

    expect(modules.activeMode).toBe('api');
    expect(document.querySelector('section[aria-label="API Workbench"]')?.textContent).toContain('staging');
  });

  test('SettingsModal prevents unchecking the last enabled module and closes on Escape', () => {
    modules.effective = { web: true, api: false };
    const onclose = vi.fn();
    mounted = mount(SettingsModal, { target: document.body, props: { onclose } });
    flushSync();

    const dlg = document.querySelector('[role="dialog"][aria-labelledby="settings-title"]');
    expect(dlg?.textContent).toContain('At least one module must stay enabled');
    const boxes = [...document.querySelectorAll<HTMLInputElement>('input[type="checkbox"]')];
    expect(boxes[0]?.checked).toBe(true);
    expect(boxes[0]?.disabled).toBe(true);
    expect(boxes[1]?.checked).toBe(false);
    expect(boxes[1]?.disabled).toBe(false);

    dlg?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
    expect(onclose).toHaveBeenCalledOnce();
  });
});
