<script lang="ts">
  import { t } from '../../i18n/i18n.svelte';
  import * as ipc from '../../ipc';
  import type {
    SignatureKeyMetaDto,
    SignatureProfileSummaryDto,
    SignatureTemplateDto,
  } from '../../ipc';
  import InheritanceBadge from '../collections/InheritanceBadge.svelte';
  import PemImportDialog from './PemImportDialog.svelte';
  import SignaturePreviewPanel from './SignaturePreviewPanel.svelte';
  import SignatureProfileEditor from './SignatureProfileEditor.svelte';
  import SignatureSelfTestModal from './SignatureSelfTestModal.svelte';
  import SignatureTemplateGallery from './SignatureTemplateGallery.svelte';
  import SignatureVerifyPanel from './SignatureVerifyPanel.svelte';
  import {
    defaultSignatureProfileSpec,
    extractInlineSpec,
    toInlineAttachment,
    type SignatureAttachment,
    type SignatureProfileSpec,
  } from './types';

  interface Props {
    attachment: SignatureAttachment;
    onChange: (next: SignatureAttachment) => void;
    method: string;
    url: string;
    headers: Array<[string, string]>;
    bodyJson?: string | null;
    bodyRaw?: string | null;
    envName?: string | null;
    inheritedFrom?: string;
    inheritedSourceKind?: 'collection' | 'folder';
    variables?: string[];
    secretNames?: string[];
    disabled?: boolean;
    latestHistoryId?: string | null;
  }

  let {
    attachment,
    onChange,
    method,
    url,
    headers,
    bodyJson = null,
    bodyRaw = null,
    envName = null,
    inheritedFrom,
    inheritedSourceKind = 'collection',
    variables = [],
    secretNames = [],
    disabled = false,
    latestHistoryId = null,
  }: Props = $props();

  let subTab = $state<'configure' | 'verify'>('configure');

  let profiles = $state<SignatureProfileSummaryDto[]>([]);
  let loadedProfileSpec = $state<SignatureProfileSpec | null>(null);
  let loadedProfileName = $state('');
  let loadedProfileDescription = $state('');
  let saveProfileId = $state('');
  let saveProfileName = $state('');
  let statusNotice = $state<string | null>(null);
  let errorMessage = $state<string | null>(null);
  let busy = $state(false);

  let templateModalOpen = $state(false);
  let selfTestModalOpen = $state(false);
  let pemDialogOpen = $state(false);
  let rsaFingerprint = $state<string | null>(null);

  const activeSpec = $derived.by((): SignatureProfileSpec | null => {
    if (attachment.type === 'inline') return extractInlineSpec(attachment);
    if (attachment.type === 'profile') return loadedProfileSpec;
    return null;
  });

  const activeSourceLabel = $derived.by((): string => {
    if (attachment.type === 'disabled') return t('signature.sourceDisabled');
    if (attachment.type === 'inherit') {
      return inheritedSourceKind === 'folder'
        ? t('signature.sourceFolder')
        : t('signature.sourceCollection');
    }
    return t('signature.sourceRequest');
  });

  async function refreshProfiles(): Promise<void> {
    if (typeof ipc.signatureProfileList !== 'function') return;
    try {
      const page = await ipc.signatureProfileList();
      profiles = page.items;
    } catch (e) {
      errorMessage = ipc.normalize(e).message;
    }
  }

  async function loadProfile(id: string): Promise<void> {
    if (!id || typeof ipc.signatureProfileGet !== 'function') {
      loadedProfileSpec = null;
      return;
    }
    busy = true;
    errorMessage = null;
    try {
      const dto = await ipc.signatureProfileGet(id);
      loadedProfileSpec = dto.spec as SignatureProfileSpec;
      loadedProfileName = dto.name;
      loadedProfileDescription = dto.description ?? '';
    } catch (e) {
      loadedProfileSpec = null;
      errorMessage = ipc.normalize(e).message;
    } finally {
      busy = false;
    }
  }

  $effect(() => {
    void refreshProfiles();
  });

  $effect(() => {
    if (attachment.type === 'profile' && attachment.profile_id) {
      void loadProfile(attachment.profile_id);
    } else {
      loadedProfileSpec = null;
    }
  });

  function setMode(mode: SignatureAttachment['type']): void {
    statusNotice = null;
    errorMessage = null;
    if (mode === 'inherit') {
      onChange({ type: 'inherit' });
    } else if (mode === 'disabled') {
      onChange({ type: 'disabled' });
    } else if (mode === 'profile') {
      const firstId = profiles[0]?.id ?? '';
      onChange({ type: 'profile', profile_id: firstId });
    } else {
      const base = loadedProfileSpec ?? extractInlineSpec(attachment) ?? defaultSignatureProfileSpec();
      onChange(toInlineAttachment(base));
    }
  }

  function handleSpecChange(next: SignatureProfileSpec): void {
    if (attachment.type === 'inline') {
      onChange(toInlineAttachment(next));
    } else if (attachment.type === 'profile') {
      loadedProfileSpec = next;
    }
  }

  function handleTemplateSelected(spec: SignatureProfileSpec, template: SignatureTemplateDto): void {
    statusNotice = null;
    errorMessage = null;
    saveProfileId = template.id;
    saveProfileName = template.name;
    onChange(toInlineAttachment(spec));
  }

  async function saveUpdatedProfile(): Promise<void> {
    if (attachment.type !== 'profile' || !attachment.profile_id || !loadedProfileSpec) return;
    busy = true;
    errorMessage = null;
    statusNotice = null;
    try {
      const saved = await ipc.signatureProfileUpdate({
        id: attachment.profile_id,
        name: loadedProfileName.trim() || attachment.profile_id,
        description: loadedProfileDescription.trim() || null,
        spec: loadedProfileSpec,
      });
      statusNotice = t('signature.profileSaved', { name: saved.name });
      await refreshProfiles();
    } catch (e) {
      errorMessage = ipc.normalize(e).message;
    } finally {
      busy = false;
    }
  }

  async function createNewProfile(): Promise<void> {
    if (!activeSpec) return;
    const id = saveProfileId.trim() || saveProfileName.trim().toLowerCase().replace(/[^a-z0-9_-]+/g, '-');
    const name = saveProfileName.trim() || id;
    if (!id) return;
    busy = true;
    errorMessage = null;
    statusNotice = null;
    try {
      const created = await ipc.signatureProfileCreate({
        id,
        name,
        description: null,
        spec: activeSpec,
      });
      statusNotice = t('signature.profileSaved', { name: created.name });
      await refreshProfiles();
      onChange({ type: 'profile', profile_id: created.id });
    } catch (e) {
      errorMessage = ipc.normalize(e).message;
    } finally {
      busy = false;
    }
  }

  async function deleteSelectedProfile(): Promise<void> {
    if (attachment.type !== 'profile' || !attachment.profile_id) return;
    const targetId = attachment.profile_id;
    busy = true;
    errorMessage = null;
    statusNotice = null;
    try {
      await ipc.signatureProfileDelete(targetId);
      statusNotice = t('signature.profileDeleted', { id: targetId });
      loadedProfileSpec = null;
      await refreshProfiles();
      onChange({ type: 'inherit' });
    } catch (e) {
      errorMessage = ipc.normalize(e).message;
    } finally {
      busy = false;
    }
  }

  function handlePemImported(meta: SignatureKeyMetaDto): void {
    rsaFingerprint = meta.sha256FingerprintHex;
    if (activeSpec && activeSpec.algorithm.type === 'rsaPkcs1v15') {
      handleSpecChange({
        ...activeSpec,
        algorithm: {
          ...activeSpec.algorithm,
          private_key_ref: {
            name: meta.secretRef.name,
            ...(meta.secretRef.scope ? { scope: meta.secretRef.scope } : {}),
          },
        },
      });
    }
  }
</script>

<div class="sig-tab" data-testid="signature-tab">
  <div class="sig-header">
    <div class="sig-mode-group">
      <label class="sig-mode-label">
        <span>{t('signature.modeLabel')}</span>
        <select
          class="sig-select"
          aria-label={t('signature.modeLabel')}
          data-testid="sig-mode-select"
          value={attachment.type}
          {disabled}
          onchange={(e) =>
            setMode((e.currentTarget as HTMLSelectElement).value as SignatureAttachment['type'])}
        >
          <option value="inherit">{t('signature.modeInherit')}</option>
          <option value="disabled">{t('signature.modeDisabled')}</option>
          <option value="profile">{t('signature.modeProfile')}</option>
          <option value="inline">{t('signature.modeInline')}</option>
        </select>
      </label>

      <span class="sig-source-pill" data-testid="sig-source-pill">{activeSourceLabel}</span>

      {#if inheritedFrom}
        <InheritanceBadge
          sourceName={inheritedFrom}
          sourceKind={inheritedSourceKind}
          overridden={attachment.type !== 'inherit'}
          onRevert={() => setMode('inherit')}
        />
      {/if}
    </div>

    <div class="sig-toolbar-actions">
      <button
        type="button"
        class="sig-btn"
        data-testid="sig-new-from-template-btn"
        {disabled}
        onclick={() => (templateModalOpen = true)}
      >
        {t('signature.newFromTemplate')}
      </button>
      <button
        type="button"
        class="sig-btn"
        data-testid="sig-selftest-btn"
        onclick={() => (selfTestModalOpen = true)}
      >
        {t('signature.selfTestVectors')}
      </button>
    </div>
  </div>

  <div class="sig-subtabs" role="tablist" aria-label={t('signature.modeLabel')}>
    <button
      type="button"
      role="tab"
      class="sig-subtab-btn"
      class:active={subTab === 'configure'}
      aria-selected={subTab === 'configure'}
      data-testid="sig-subtab-configure"
      onclick={() => (subTab = 'configure')}
    >
      {t('signature.subtabConfigure')}
    </button>
    <button
      type="button"
      role="tab"
      class="sig-subtab-btn"
      class:active={subTab === 'verify'}
      aria-selected={subTab === 'verify'}
      data-testid="sig-subtab-verify"
      onclick={() => (subTab = 'verify')}
    >
      {t('signature.subtabVerify')}
    </button>
  </div>

  {#if statusNotice}
    <div class="sig-notice" role="status" data-testid="sig-status-notice">{statusNotice}</div>
  {/if}
  {#if errorMessage}
    <div class="sig-error" role="alert" data-testid="sig-error">{errorMessage}</div>
  {/if}

  {#if subTab === 'verify'}
    <SignatureVerifyPanel
      {method}
      {url}
      {headers}
      body={bodyJson ?? bodyRaw ?? ''}
      {envName}
      spec={activeSpec}
      {latestHistoryId}
    />
  {:else if attachment.type === 'inherit'}
    <p class="sig-hint" data-testid="sig-inherit-hint">{t('signature.inheritHint')}</p>
  {:else if attachment.type === 'disabled'}
    <p class="sig-hint" data-testid="sig-disabled-hint">{t('signature.disabledHint')}</p>
  {:else if attachment.type === 'profile'}
    <div class="sig-profile-bar">
      <label class="sig-field">
        <span class="sig-label">{t('signature.savedProfileLabel')}</span>
        <select
          class="sig-select"
          aria-label={t('signature.savedProfileLabel')}
          data-testid="sig-profile-select"
          value={attachment.profile_id}
          disabled={disabled || busy}
          onchange={(e) =>
            onChange({
              type: 'profile',
              profile_id: (e.currentTarget as HTMLSelectElement).value,
            })}
        >
          <option value="">{t('signature.selectProfilePlaceholder')}</option>
          {#each profiles as prof (prof.id)}
            <option value={prof.id}>{prof.name} ({prof.algorithmKind})</option>
          {/each}
        </select>
      </label>

      {#if attachment.profile_id && loadedProfileSpec}
        <label class="sig-field">
          <span class="sig-label">{t('signature.profileNameLabel')}</span>
          <input
            type="text"
            class="sig-input"
            bind:value={loadedProfileName}
            aria-label={t('signature.profileNameLabel')}
            disabled={disabled || busy}
          />
        </label>
        <button
          type="button"
          class="sig-btn"
          data-testid="sig-profile-save-btn"
          disabled={disabled || busy}
          onclick={() => void saveUpdatedProfile()}
        >
          {t('signature.saveProfile')}
        </button>
        <button
          type="button"
          class="sig-btn sig-btn-danger"
          data-testid="sig-profile-delete-btn"
          disabled={disabled || busy}
          onclick={() => void deleteSelectedProfile()}
        >
          {t('signature.deleteProfile')}
        </button>
      {/if}
    </div>

    {#if profiles.length === 0}
      <p class="sig-hint" data-testid="sig-no-profiles">{t('signature.noProfiles')}</p>
    {/if}
  {:else if attachment.type === 'inline'}
    <div class="sig-profile-bar">
      <label class="sig-field">
        <span class="sig-label">{t('signature.profileIdLabel')}</span>
        <input
          type="text"
          class="sig-input mono"
          bind:value={saveProfileId}
          placeholder="my-hmac-profile"
          aria-label={t('signature.profileIdLabel')}
          data-testid="sig-save-as-id"
          disabled={disabled || busy}
        />
      </label>
      <label class="sig-field">
        <span class="sig-label">{t('signature.profileNameLabel')}</span>
        <input
          type="text"
          class="sig-input"
          bind:value={saveProfileName}
          placeholder="My HMAC Profile"
          aria-label={t('signature.profileNameLabel')}
          data-testid="sig-save-as-name"
          disabled={disabled || busy}
        />
      </label>
      <button
        type="button"
        class="sig-btn"
        data-testid="sig-save-as-profile-btn"
        disabled={disabled || busy || (!saveProfileId.trim() && !saveProfileName.trim())}
        onclick={() => void createNewProfile()}
      >
        {t('signature.saveAsProfile')}
      </button>
    </div>
  {/if}

  {#if subTab === 'configure' && activeSpec}
    <SignatureProfileEditor
      spec={activeSpec}
      onChange={handleSpecChange}
      {variables}
      {secretNames}
      {rsaFingerprint}
      {disabled}
      onOpenPemImport={() => (pemDialogOpen = true)}
    />

    <SignaturePreviewPanel
      {method}
      {url}
      {headers}
      {bodyJson}
      {bodyRaw}
      {envName}
      profileId={attachment.type === 'profile' ? attachment.profile_id : null}
      spec={activeSpec}
    />
  {/if}

  <SignatureTemplateGallery
    open={templateModalOpen}
    onSelect={handleTemplateSelected}
    onClose={() => (templateModalOpen = false)}
  />

  <SignatureSelfTestModal
    open={selfTestModalOpen}
    onClose={() => (selfTestModalOpen = false)}
  />

  <PemImportDialog
    open={pemDialogOpen}
    initialKeyName={activeSpec?.algorithm.type === 'rsaPkcs1v15'
      ? activeSpec.algorithm.private_key_ref.name
      : 'rsa_private_key'}
    onImported={handlePemImported}
    onClose={() => (pemDialogOpen = false)}
  />
</div>

<style>
  .sig-tab {
    display: grid;
    gap: var(--space-3);
  }
  .sig-header {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    align-items: center;
    gap: var(--space-2);
  }
  .sig-mode-group,
  .sig-toolbar-actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
  }
  .sig-subtabs {
    display: flex;
    gap: var(--space-1);
    border-bottom: 1px solid var(--border-soft);
    padding-bottom: var(--space-1);
  }
  .sig-subtab-btn {
    border: 1px solid var(--btn-border);
    background: var(--btn-bg);
    color: var(--btn-fg);
    border-radius: var(--radius-sm);
    padding: 4px var(--space-2);
    font-size: var(--text-xs);
    cursor: pointer;
  }
  .sig-subtab-btn.active {
    border-color: var(--accent);
    color: var(--accent);
    font-weight: 600;
  }
  .sig-mode-label {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    font-size: var(--text-xs);
    color: var(--muted);
  }
  .sig-source-pill {
    display: inline-flex;
    align-items: center;
    padding: 2px var(--space-2);
    border-radius: var(--radius-pill, 999px);
    border: 1px solid var(--border);
    font-size: var(--text-xs);
    color: var(--fg);
  }
  .sig-profile-bar {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    align-items: flex-end;
  }
  .sig-field {
    display: grid;
    gap: var(--space-1);
    flex: 1 1 160px;
  }
  .sig-label,
  .sig-hint {
    margin: 0;
    font-size: var(--text-xs);
    color: var(--muted);
  }
  .sig-select,
  .sig-input {
    padding: var(--space-1) var(--space-2);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--bg);
    color: var(--fg);
    font-size: var(--text-xs);
  }
  .sig-notice {
    padding: var(--space-2);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    font-size: var(--text-xs);
    color: var(--fg);
  }
  .sig-error {
    padding: var(--space-2);
    border: 1px solid var(--err);
    border-radius: var(--radius-sm);
    font-size: var(--text-xs);
    color: var(--err);
  }
  .sig-btn {
    padding: var(--space-1) var(--space-2);
    border: 1px solid var(--btn-border, var(--border));
    border-radius: var(--radius-sm);
    background: var(--btn-bg, var(--panel));
    color: var(--btn-fg, var(--fg));
    font-size: var(--text-xs);
    cursor: pointer;
  }
  .sig-btn-danger {
    color: var(--err);
  }
</style>
