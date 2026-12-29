<script lang="ts">
  import { PRODUCT_NAME } from '../product';
  import Banner from '../components/Banner.svelte';
  import BrandMark from '../components/BrandMark.svelte';
  import ConfirmDialog from '../components/ConfirmDialog.svelte';
  import ProfileEditor from '../components/ProfileEditor.svelte';
  import ElementRepository from '../components/ElementRepository.svelte';
  import RecorderPanel from '../components/RecorderPanel.svelte';
  import EnvironmentManager from '../components/EnvironmentManager.svelte';
  import SecretManager from '../components/SecretManager.svelte';
  import ImportDialog from '../components/ImportDialog.svelte';
  import SuiteManager from '../components/SuiteManager.svelte';
  import ApiWorkbench from '../api/ApiWorkbench.svelte';
  import { environments } from '../state/environments.svelte';
  import { modules } from '../state/modules.svelte';
  import { describeError } from '../ipc/errors';
  import TestEditor from './TestEditor.svelte';
  import TestList from '../components/TestList.svelte';
  import TestSettings from '../components/TestSettings.svelte';
  import HistoryList from '../components/HistoryList.svelte';
  import RunView from '../components/RunView.svelte';
  import { tests } from '../state/tests.svelte';
  import * as ipc from '../ipc';
  import { history } from '../state/history.svelte';
  import { view } from '../state/view.svelte';
  import { MANIFEST, workspace } from '../state/workspace.svelte';
  import { theme } from '../theme.svelte';
  import { onDestroy, onMount, untrack } from 'svelte';
  import { run } from '../state/run.svelte';

  function enterHistory() {
    history.stale = true;
    history.error = null;
    view.showHistory();
  }
  function navClick(e: MouseEvent) {
    const b = (e.target as Element).closest<HTMLButtonElement>('.test-list button');
    if (b && !b.disabled) view.showEditor();
  }
  /** What to close once the user accepts losing unsaved edits. */
  let closing = $state<'workspace' | 'window' | null>(null);
  // `busy`: an edit still in flight (blur on the way to the button) has not marked its doc dirty yet.
  const unsafe = () => {
    // Settings fields commit on blur, which a window close never fires; the commit sets `tests.busy` synchronously.
    const el = document.activeElement;
    if (el instanceof HTMLInputElement || el instanceof HTMLTextAreaElement) el.blur();
    return tests.busy || tests.unsaved.length > 0 || document.querySelector('[data-draft]') !== null;
  };

  function closeWorkspace() {
    if (unsafe()) closing = 'workspace';
    else void workspace.close();
  }
  function confirmClose() {
    const target = closing;
    closing = null;
    if (target === 'window') void ipc.destroyWindow().catch((e: unknown) => workspace.fail(e, 'Close window'));
    else void workspace.close();
  }

  onMount(() => {
    void environments.refresh();
    const unlisten = ipc
      .onWindowCloseRequested(() => {
        if (!unsafe()) return false;
        closing = 'window';
        return true;
      })
      .catch((e: unknown) => {
        workspace.fail(e, 'Watch window close');
        return () => {};
      });
    return () => void unlisten.then((f) => f());
  });
  onDestroy(() => {
    environments.reset();
    view.showEditor();
  });
  let confirming = $state(false);
  let editingProfiles = $state(false);
  let editingEnvironments = $state(false);
  let editingSecrets = $state(false);
  let recording = $state(false);
  let importing = $state(false);
  let sidebarTab = $state<'tests' | 'elements' | 'suites'>('tests');
  const change = $derived(workspace.externalChanges[MANIFEST]);
  const info = $derived(workspace.info);
  const bothModules = $derived(modules.effective.web && modules.effective.api);
  const inApiMode = $derived(modules.effective.api && (!modules.effective.web || modules.activeMode === 'api'));

  // Scripts can appear or change while open: watcher and save reassign `tests.list`; a run start changes `run.phase`.
  $effect(() => {
    void tests.list;
    void run.phase;
    untrack(() => void workspace.refreshTrust());
  });

  function reload() {
    if (change?.conflict) confirming = true;
    else void workspace.reload(false);
  }
  async function discard() {
    await workspace.reload(true);
    confirming = false;
  }
</script>

{#if info}
  <div class="shell">
  <header class="topbar">
    <div class="brand-head">
      <BrandMark size={22} />
      <div class="topbar-title">
        <h1 tabindex="-1" data-focus-fallback>{info.name}</h1>
        <span class="meta topbar-path" title={info.root}>{info.root}</span>
      </div>
    </div>
    <div class="row-end">
      {#if bothModules}
        <div class="mode-switcher" role="tablist" aria-label="Module mode">
          <button
            type="button"
            class="btn sm"
            role="tab"
            aria-selected={!inApiMode}
            onclick={() => modules.setMode('web')}
          >Web</button>
          <button
            type="button"
            class="btn sm"
            role="tab"
            aria-selected={inApiMode}
            onclick={() => modules.setMode('api')}
          >API</button>
        </div>
      {/if}
      <label class="env-select">
        <span class="sr-only">Active environment</span>
        <select aria-label="Active environment" bind:value={environments.active} disabled={workspace.busy}>
          <option value="">Default env</option>
          {#each environments.items as env (env.name)}
            <option value={env.name}>{env.name}</option>
          {/each}
        </select>
      </label>
      {#if !inApiMode}
        <button type="button" class="btn pri" onclick={() => (recording = true)} disabled={workspace.busy}>Record</button>
      {/if}
      <div class="btn-group">
        {#if !inApiMode}
          <button type="button" class="btn" onclick={enterHistory} disabled={workspace.busy}>History</button>
        {/if}
        <button type="button" class="btn" onclick={() => (editingEnvironments = true)} disabled={workspace.busy}>Environments</button>
        <button type="button" class="btn" onclick={() => (editingSecrets = true)} disabled={workspace.busy}>Secrets</button>
        {#if !inApiMode}
          <button type="button" class="btn" onclick={() => (importing = true)} disabled={workspace.busy}>Import / Export</button>
          <button type="button" class="btn" onclick={() => (editingProfiles = true)} disabled={workspace.busy}>Browser profiles</button>
        {/if}
        <button type="button" class="btn" onclick={closeWorkspace} disabled={workspace.busy}>Close workspace</button>
      </div>
      <button
        type="button"
        class="btn icon"
        aria-label="Settings"
        title="Settings"
        onclick={() => (modules.settingsOpen = true)}
      ><i class="ic ic-gear" aria-hidden="true"></i></button>
      <button
        type="button"
        class="btn icon"
        aria-label={theme.current === 'dark' ? 'Switch to light theme' : 'Switch to dark theme'}
        title={theme.current === 'dark' ? 'Switch to light theme' : 'Switch to dark theme'}
        onclick={() => theme.toggle()}
      ><i class="ic {theme.current === 'dark' ? 'ic-sun' : 'ic-moon'}" aria-hidden="true"></i></button>
    </div>
  </header>

    {#if inApiMode}
      <main class="wide stack">
        {#if workspace.error}<p class="error" role="alert">{describeError(workspace.error, workspace.errorOp)}</p>{/if}
        <ApiWorkbench />
      </main>
    {:else}
      <div class="grid">
        <!-- svelte-ignore a11y_no_noninteractive_element_interactions, a11y_click_events_have_key_events -->
        <nav aria-label="Workspace navigation" onclick={navClick}>
          <div class="sidebar-tabs" role="tablist" aria-label="Sidebar view">
            <button type="button" role="tab" aria-selected={sidebarTab === 'tests'} onclick={() => (sidebarTab = 'tests')}>Tests</button>
            <button type="button" role="tab" aria-selected={sidebarTab === 'elements'} onclick={() => (sidebarTab = 'elements')}>Elements</button>
            <button type="button" role="tab" aria-selected={sidebarTab === 'suites'} onclick={() => (sidebarTab = 'suites')}>Suites</button>
          </div>
          {#if sidebarTab === 'tests'}
            <TestList />
          {:else if sidebarTab === 'elements'}
            <ElementRepository />
          {:else}
            <SuiteManager />
          {/if}
        </nav>
        <main class="wide stack">
          {#if info.history.kind === 'unavailable'}
            <Banner tone="warning" message={`History unavailable: ${info.history.message} (${info.history.code})`} />
          {/if}
          {#if info.readOnly}
            <Banner tone="warning" message={`Opened read-only: this file was saved by a newer ${PRODUCT_NAME} (schema ${info.readOnly.foundVersion})`} />
          {/if}
          {#if info.restricted}
            <Banner
              tone="warning"
              message={`This workspace contains ${info.scriptLocations.length} script step(s) (${info.scriptLocations.map((s) => `${s.testPath}#${s.stepId}`).join(', ')}) and is in restricted mode. Scripts are disabled until you trust it.`}
              disabled={workspace.busy}
              actions={[{ label: 'Trust workspace', onclick: () => void workspace.trustWorkspace() }]}
            />
          {/if}
          {#if change}
            <Banner
              tone="warning"
              message="File changed on disk. Reload or keep your edits"
              disabled={workspace.busy}
              actions={[
                { label: 'Reload', onclick: reload },
                { label: 'Keep my edits', onclick: () => void workspace.keepMine() },
              ]}
            />
          {/if}
          {#if workspace.error}<p class="error" role="alert">{describeError(workspace.error, workspace.errorOp)}</p>{/if}
          {#if view.current.kind === 'history'}
            <HistoryList />
          {:else if view.current.kind === 'run'}
            <RunView />
          {:else}
            <TestEditor />
          {/if}
        </main>
        <aside aria-label="Test settings"><TestSettings /></aside>
      </div>
    {/if}
  </div>
  {#if editingProfiles}<ProfileEditor oncancel={() => (editingProfiles = false)} />{/if}
  {#if editingEnvironments}<EnvironmentManager oncancel={() => (editingEnvironments = false)} />{/if}
  {#if editingSecrets}<SecretManager oncancel={() => (editingSecrets = false)} />{/if}
  {#if recording}<RecorderPanel oncancel={() => (recording = false)} />{/if}
  {#if importing}<ImportDialog onclose={() => (importing = false)} />{/if}
  {#if closing}
    <ConfirmDialog
      message={tests.unsaved.length ? `Discard your unsaved edits to ${tests.unsaved.join(', ')}?` : 'Discard the edit still in progress?'}
      confirmLabel="Discard and close"
      destructive
      onconfirm={confirmClose}
      oncancel={() => (closing = null)}
    />
  {/if}
  {#if confirming}
    <ConfirmDialog message={`Discard your unsaved edits to ${MANIFEST}?`} confirmLabel="Discard edits" onconfirm={discard} oncancel={() => (confirming = false)} />
  {/if}
{/if}

<style>
  .mode-switcher {
    display: inline-flex;
    align-items: center;
    padding: 2px;
    gap: 2px;
    border: 1px solid var(--border-control);
    border-radius: var(--radius-sm);
    background: var(--surface);
  }
  .mode-switcher [role='tab'] {
    border-color: transparent;
    background: transparent;
  }
  .mode-switcher [role='tab'][aria-selected='true'] {
    background: var(--btn-pri-bg);
    color: var(--btn-pri-fg);
  }
</style>
