<script lang="ts">
  import { onMount } from 'svelte';
  import { openFocus, trapTab } from './dialog';
  import * as ipc from '../ipc';
  import type {
    ImportCommitSummaryDto,
    ImportPreviewDto,
    MigrationExportSummaryDto,
    SeleniumCodeLanguage,
    SideExportSummaryDto,
    SkippedStep,
    ZipExportSummaryDto,
    ZipImportSummaryDto,
    ZipPreviewDto,
  } from '../ipc';
  import { t } from '../i18n/i18n.svelte';
  import { tests } from '../state/tests.svelte';

  let { onclose }: { onclose: () => void } = $props();

  let root: HTMLDivElement;
  let tab = $state<'side' | 'katalon' | 'selenium-code' | 'zip'>('side');

  // .side state
  let sideFilePath = $state<string | null>(null);
  let sideExportSummary = $state<SideExportSummaryDto | null>(null);

  // Katalon state
  let katalonMode = $state<'folder' | 'script'>('folder');
  let katalonFolderPath = $state('');
  let katalonName = $state('Imported Katalon Test');
  let katalonExportSummary = $state<MigrationExportSummaryDto | null>(null);

  // Selenium Code state
  let seleniumLang = $state<SeleniumCodeLanguage>('python');
  let seleniumName = $state('Imported Selenium Test');
  let seleniumFilePath = $state<string | null>(null);

  // Shared paste / preview / commit state
  let payload = $state('');
  let preview = $state<ImportPreviewDto | null>(null);
  let overwrite = $state<Record<string, boolean>>({});
  let commitSummary = $state<ImportCommitSummaryDto | null>(null);

  // Zip state
  let exportZipPath = $state('');
  let exportSummary = $state<ZipExportSummaryDto | null>(null);
  let importZipPath = $state('');
  let zipPreview = $state<ZipPreviewDto | null>(null);
  let zipOverwrite = $state<Record<string, boolean>>({});
  let zipSummary = $state<ZipImportSummaryDto | null>(null);

  let error = $state<string | null>(null);
  let busy = $state(false);

  onMount(() => openFocus(root, '[role="tab"][aria-selected="true"]'));

  function onkeydown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.preventDefault();
      if (!busy) onclose();
    } else trapTab(root, e);
  }

  function resetPreview() {
    preview = null;
    commitSummary = null;
    error = null;
  }

  function switchTab(next: 'side' | 'katalon' | 'selenium-code' | 'zip') {
    tab = next;
    resetPreview();
  }

  const canPreview = $derived(
    tab === 'side'
      ? Boolean(sideFilePath || payload.trim())
      : tab === 'katalon'
        ? katalonMode === 'folder'
          ? Boolean(katalonFolderPath.trim())
          : Boolean(payload.trim())
        : tab === 'selenium-code'
          ? Boolean(seleniumFilePath || payload.trim())
          : false,
  );

  const canCommit = $derived(
    Boolean(
      preview &&
        (preview.tests.length > 0 ||
          preview.elementCount > 0 ||
          preview.suiteCount > 0 ||
          preview.environmentCount > 0 ||
          preview.dataFileCount > 0),
    ),
  );

  const activeExportSkipped: SkippedStep[] = $derived(
    tab === 'side'
      ? (sideExportSummary?.skippedSteps ?? [])
      : tab === 'katalon'
        ? (katalonExportSummary?.skippedSteps ?? [])
        : [],
  );

  const activeExportWarnings: string[] = $derived(
    tab === 'side'
      ? (sideExportSummary?.warnings ?? [])
      : tab === 'katalon'
        ? (katalonExportSummary?.warnings ?? [])
        : [],
  );

  async function pickSideFile() {
    error = null;
    try {
      const picked = await ipc.hostPickFile('Select Selenium IDE (.side) file', [
        { name: 'Selenium IDE', extensions: ['side', 'json'] },
      ]);
      if (picked) {
        sideFilePath = picked;
        resetPreview();
      }
    } catch (e) {
      error = ipc.normalize(e).message;
    }
  }

  async function pickKatalonFolder() {
    error = null;
    try {
      const picked = await ipc.pickFolder();
      if (picked) {
        katalonFolderPath = picked;
        resetPreview();
      }
    } catch (e) {
      error = ipc.normalize(e).message;
    }
  }

  async function pickSeleniumCodeFile() {
    error = null;
    try {
      const exts = seleniumLang === 'python' ? ['py'] : ['java'];
      const picked = await ipc.hostPickFile('Select Selenium WebDriver source file', [
        { name: seleniumLang === 'python' ? 'Python' : 'Java', extensions: exts },
      ]);
      if (picked) {
        seleniumFilePath = picked;
        const base = picked.split(/[/\\]/).pop()?.replace(/\.[^.]+$/, '');
        if (base) seleniumName = base;
        resetPreview();
      }
    } catch (e) {
      error = ipc.normalize(e).message;
    }
  }

  async function runPreview() {
    error = null;
    commitSummary = null;
    busy = true;
    try {
      let res: ImportPreviewDto;
      if (tab === 'side') {
        res = await ipc.importPreviewSide(payload, sideFilePath);
      } else if (tab === 'katalon') {
        res =
          katalonMode === 'folder'
            ? await ipc.importPreviewKatalonFolder(katalonFolderPath.trim())
            : await ipc.importPreviewKatalon(katalonName, payload);
      } else {
        res = await ipc.importPreviewSeleniumCode(
          seleniumLang,
          seleniumName,
          payload,
          seleniumFilePath,
        );
      }
      preview = res;
      overwrite = Object.fromEntries(res.conflicts.map((c) => [c, false]));
    } catch (e) {
      error = ipc.normalize(e).message;
    } finally {
      busy = false;
    }
  }

  async function runCommit() {
    if (!preview) return;
    error = null;
    busy = true;
    try {
      if (tab === 'katalon' && katalonMode === 'folder') {
        commitSummary = await ipc.importCommitKatalonFolder(
          katalonFolderPath.trim(),
          overwrite,
        );
      } else if (tab === 'side') {
        commitSummary = await ipc.importCommit('side', null, payload, overwrite, sideFilePath);
      } else if (tab === 'katalon') {
        commitSummary = await ipc.importCommit('katalon', katalonName, payload, overwrite);
      } else {
        const kind = seleniumLang === 'python' ? 'selenium-py' : 'selenium-java';
        commitSummary = await ipc.importCommit(
          kind,
          seleniumName,
          payload,
          overwrite,
          seleniumFilePath,
        );
      }
      await tests.refreshList();
    } catch (e) {
      error = ipc.normalize(e).message;
    } finally {
      busy = false;
    }
  }

  async function doExportSide() {
    error = null;
    sideExportSummary = null;
    busy = true;
    try {
      const dest = await ipc.hostSaveFile('workspace.side', [
        { name: 'Selenium IDE', extensions: ['side'] },
      ]);
      if (dest) {
        sideExportSummary = await ipc.exportSideFile(dest);
      }
    } catch (e) {
      error = ipc.normalize(e).message;
    } finally {
      busy = false;
    }
  }

  async function doExportKatalon() {
    error = null;
    katalonExportSummary = null;
    busy = true;
    try {
      const destDir = await ipc.pickFolder();
      if (destDir) {
        katalonExportSummary = await ipc.exportKatalonProject(destDir);
      }
    } catch (e) {
      error = ipc.normalize(e).message;
    } finally {
      busy = false;
    }
  }

  async function doExportZip() {
    error = null;
    exportSummary = null;
    busy = true;
    try {
      exportSummary = await ipc.workspaceExportZip(exportZipPath.trim());
    } catch (e) {
      error = ipc.normalize(e).message;
    } finally {
      busy = false;
    }
  }

  async function doPreviewZip() {
    error = null;
    zipSummary = null;
    busy = true;
    try {
      const res = await ipc.workspacePreviewZip(importZipPath.trim());
      zipPreview = res;
      zipOverwrite = Object.fromEntries(res.conflicts.map((c) => [c, false]));
    } catch (e) {
      error = ipc.normalize(e).message;
    } finally {
      busy = false;
    }
  }

  async function doImportZip() {
    error = null;
    busy = true;
    try {
      zipSummary = await ipc.workspaceImportZip(importZipPath.trim(), zipOverwrite);
      await tests.refreshList();
    } catch (e) {
      error = ipc.normalize(e).message;
    } finally {
      busy = false;
    }
  }
</script>

<div class="backdrop">
  <div
    class="dialog wide-dialog"
    role="dialog"
    aria-modal="true"
    aria-labelledby="import-dialog-title"
    tabindex="-1"
    bind:this={root}
    {onkeydown}
  >
    <div class="dialog-head">
      <h2 id="import-dialog-title">{t('migration.title')}</h2>
      <div role="tablist" aria-label="Import and export mode">
        <button
          type="button"
          role="tab"
          aria-selected={tab === 'side'}
          disabled={busy}
          onclick={() => switchTab('side')}
        >
          {t('migration.tabSide')}
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={tab === 'katalon'}
          disabled={busy}
          onclick={() => switchTab('katalon')}
        >
          {t('migration.tabKatalon')}
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={tab === 'selenium-code'}
          disabled={busy}
          onclick={() => switchTab('selenium-code')}
        >
          {t('migration.tabSeleniumCode')}
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={tab === 'zip'}
          disabled={busy}
          onclick={() => switchTab('zip')}
        >
          {t('migration.tabZip')}
        </button>
      </div>
    </div>

    <div class="dialog-body">
      {#if error}<p class="error" role="alert">{error}</p>{/if}

      {#if tab === 'side' || tab === 'katalon' || tab === 'selenium-code'}
        {#if tab === 'side'}
          <div class="row">
            <button type="button" class="btn" disabled={busy} onclick={pickSideFile}>
              {t('migration.chooseFile')}
            </button>
            {#if sideFilePath}
              <code>{sideFilePath}</code>
              <button
                type="button"
                class="btn"
                disabled={busy}
                onclick={() => { sideFilePath = null; resetPreview(); }}
              >
                {t('migration.clearFile')}
              </button>
            {/if}
            <button type="button" class="btn" disabled={busy} onclick={doExportSide}>
              {t('migration.exportSide')}
            </button>
          </div>
          {#if sideExportSummary}
            <p role="status">
              {t('migration.exportSideDone', {
                tests: sideExportSummary.testCount,
                suites: sideExportSummary.suiteCount,
                path: sideExportSummary.outPath,
              })}
            </p>
          {/if}
          {#if !sideFilePath}
            <label class="field">
              <span>{t('migration.pasteSide')}</span>
              <textarea rows="6" bind:value={payload} disabled={busy}></textarea>
            </label>
          {/if}
        {:else if tab === 'katalon'}
          <div class="row">
            <button
              type="button"
              class="btn"
              class:pri={katalonMode === 'folder'}
              disabled={busy}
              onclick={() => { katalonMode = 'folder'; resetPreview(); }}
            >
              {t('migration.katalonModeFolder')}
            </button>
            <button
              type="button"
              class="btn"
              class:pri={katalonMode === 'script'}
              disabled={busy}
              onclick={() => { katalonMode = 'script'; resetPreview(); }}
            >
              {t('migration.katalonModeScript')}
            </button>
            <button type="button" class="btn" disabled={busy} onclick={doExportKatalon}>
              {t('migration.exportKatalon')}
            </button>
          </div>
          {#if katalonExportSummary}
            <p role="status">
              {t('migration.exportKatalonDone', {
                count: katalonExportSummary.fileCount,
                path: katalonExportSummary.outDir,
              })}
            </p>
          {/if}
          {#if katalonMode === 'folder'}
            <div class="zip-row">
              <label class="field zip-field">
                <span>{t('migration.katalonFolderLabel')}</span>
                <input
                  type="text"
                  bind:value={katalonFolderPath}
                  placeholder="Absolute path to Katalon Studio project folder"
                  disabled={busy}
                />
              </label>
              <button type="button" class="btn" disabled={busy} onclick={pickKatalonFolder}>
                {t('migration.chooseFolder')}
              </button>
            </div>
          {:else}
            <label class="field">
              <span>{t('migration.testName')}</span>
              <input type="text" bind:value={katalonName} disabled={busy} />
            </label>
            <label class="field">
              <span>{t('migration.pasteKatalon')}</span>
              <textarea rows="6" bind:value={payload} disabled={busy}></textarea>
            </label>
          {/if}
        {:else}
          <div class="zip-row">
            <label class="field">
              <span>{t('migration.languageLabel')}</span>
              <select
                bind:value={seleniumLang}
                disabled={busy}
                onchange={() => { seleniumFilePath = null; resetPreview(); }}
              >
                <option value="python">{t('migration.languagePython')}</option>
                <option value="java">{t('migration.languageJava')}</option>
              </select>
            </label>
            <label class="field zip-field">
              <span>{t('migration.testName')}</span>
              <input type="text" bind:value={seleniumName} disabled={busy} />
            </label>
            <button type="button" class="btn" disabled={busy} onclick={pickSeleniumCodeFile}>
              {t('migration.chooseFile')}
            </button>
          </div>
          {#if seleniumFilePath}
            <div class="row">
              <code>{seleniumFilePath}</code>
              <button
                type="button"
                class="btn"
                disabled={busy}
                onclick={() => { seleniumFilePath = null; resetPreview(); }}
              >
                {t('migration.clearFile')}
              </button>
            </div>
          {:else}
            <label class="field">
              <span>{t('migration.pasteSeleniumCode')}</span>
              <textarea rows="6" bind:value={payload} disabled={busy}></textarea>
            </label>
          {/if}
        {/if}

        <div class="row">
          <button
            type="button"
            class="btn pri"
            disabled={busy || !canPreview}
            onclick={runPreview}
          >
            {busy ? t('migration.working') : t('migration.previewImport')}
          </button>
          {#if preview}
            <button
              type="button"
              class="btn pri"
              disabled={busy || !canCommit}
              onclick={runCommit}
            >
              {t('migration.importAction', { count: preview.tests.length })}
            </button>
          {/if}
        </div>

        {#if preview}
          <div class="stack">
            <p class="muted">
              {t('migration.countsSummary', {
                tests: preview.tests.length,
                elements: preview.elementCount,
                suites: preview.suiteCount,
                environments: preview.environmentCount,
                dataFiles: preview.dataFileCount,
              })}
            </p>
            <h3>Mapped Tests ({preview.tests.length})</h3>
            {#if preview.tests.length === 0}
              <div class="empty-state">No mappable tests found in this input.</div>
            {:else}
              <ul>
                {#each preview.tests as item (item.relPath)}
                  <li><code>{item.relPath}</code> — {item.name} ({item.stepCount} steps)</li>
                {/each}
              </ul>
            {/if}
            {#if preview.warnings.length > 0}
              <h3>Warnings</h3>
              <ul>
                {#each preview.warnings as w, i (i)}<li>{w}</li>{/each}
              </ul>
            {/if}
            {#if preview.unmapped.length > 0}
              <h3>{t('migration.unmappedTitle', { count: preview.unmapped.length })}</h3>
              <div class="table-scroll">
                <table class="data-table">
                  <thead><tr><th>Test</th><th>Command</th><th>Target</th><th>Reason</th></tr></thead>
                  <tbody>
                    {#each preview.unmapped as u, i (i)}
                      <tr>
                        <td>{u.testName}</td>
                        <td><code>{u.command}</code></td>
                        <td><code>{u.target}</code></td>
                        <td>{u.reason}</td>
                      </tr>
                    {/each}
                  </tbody>
                </table>
              </div>
            {/if}
            {#if preview.conflicts.length > 0}
              <h3>{t('migration.conflictsTitle')}</h3>
              {#each preview.conflicts as c (c)}
                <label>
                  <input type="checkbox" bind:checked={overwrite[c]} disabled={busy} />
                  <code>{c}</code>
                </label>
              {/each}
            {/if}
          </div>
        {/if}

        {#if commitSummary}
          <p role="status">
            {t('migration.commitSummary', {
              tests: commitSummary.writtenTests.length,
              elements: commitSummary.writtenElements.length,
              suites: commitSummary.writtenSuites.length,
              environments: commitSummary.writtenEnvironments.length,
              dataFiles: commitSummary.writtenDataFiles.length,
              skipped: commitSummary.skipped.length,
            })}
          </p>
        {/if}

        {#if activeExportWarnings.length > 0}
          <div class="stack">
            <h3>Warnings</h3>
            <ul>
              {#each activeExportWarnings as w, i (i)}<li>{w}</li>{/each}
            </ul>
          </div>
        {/if}

        {#if activeExportSkipped.length > 0}
          <div class="stack">
            <h3>{t('migration.skippedTitle', { count: activeExportSkipped.length })}</h3>
            <div class="table-scroll">
              <table class="data-table">
                <thead><tr><th>Step</th><th>Action</th><th>Reason</th></tr></thead>
                <tbody>
                  {#each activeExportSkipped as s, i (i)}
                    <tr>
                      <td><code>{s.stepId}</code></td>
                      <td><code>{s.action}</code></td>
                      <td>{s.reason}</td>
                    </tr>
                  {/each}
                </tbody>
              </table>
            </div>
          </div>
        {/if}
      {:else}
        <div class="stack">
          <h3>Export Workspace (.zip)</h3>
          <p class="muted">Excludes <code>.noj-test/</code> history, artifacts, and secret values.</p>
          <div class="zip-row">
            <label class="field zip-field">
              <span>Export zip path</span>
              <input
                type="text"
                placeholder="Absolute path e.g. C:\exports\workspace.zip"
                bind:value={exportZipPath}
                disabled={busy}
              />
            </label>
            <button type="button" class="btn pri" disabled={busy || !exportZipPath.trim()} onclick={doExportZip}>
              Export Zip
            </button>
          </div>
          {#if exportSummary}
            <p role="status">Exported {exportSummary.fileCount} files to <code>{exportSummary.outPath}</code>.</p>
          {/if}

          <h3>Import Workspace (.zip)</h3>
          <div class="zip-row">
            <label class="field zip-field">
              <span>Import zip path</span>
              <input
                type="text"
                placeholder="Absolute path to .zip"
                bind:value={importZipPath}
                disabled={busy}
              />
            </label>
            <div class="btn-group">
              <button type="button" class="btn" disabled={busy || !importZipPath.trim()} onclick={doPreviewZip}>
                Preview Zip
              </button>
              {#if zipPreview}
                <button type="button" class="btn pri" disabled={busy} onclick={doImportZip}>
                  Import Zip
                </button>
              {/if}
            </div>
          </div>
          {#if zipPreview}
            <p>Archive contains {zipPreview.files.length} files.</p>
            {#if zipPreview.conflicts.length > 0}
              <h4>Conflicting Files (check to overwrite)</h4>
              {#each zipPreview.conflicts as c (c)}
                <label>
                  <input type="checkbox" bind:checked={zipOverwrite[c]} disabled={busy} />
                  <code>{c}</code>
                </label>
              {/each}
            {/if}
          {/if}
          {#if zipSummary}
            <p role="status">Written: {zipSummary.written.length}; skipped: {zipSummary.skipped.length}.</p>
          {/if}
        </div>
      {/if}
    </div>

    <div class="dialog-foot">
      <button type="button" class="btn" onclick={onclose} disabled={busy}>Close</button>
    </div>
  </div>
</div>

<style>
  .zip-row { display: flex; gap: var(--space-2); align-items: flex-end; flex-wrap: wrap; }
  .zip-field { flex: 1; min-width: 220px; }
  .dialog-body code { overflow-wrap: anywhere; }
</style>
