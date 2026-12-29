<script lang="ts">
  import { onMount } from 'svelte';
  import { openFocus, trapTab } from './dialog';
  import { modules } from '../state/modules.svelte';
  import { describeError } from '../ipc/errors';

  let { onclose = () => (modules.settingsOpen = false) }: { onclose?: () => void } = $props();

  let web = $state(modules.effective.web);
  let api = $state(modules.effective.api);
  let saving = $state(false);
  let root: HTMLDivElement;

  const onlyWeb = $derived(web && !api);
  const onlyApi = $derived(!web && api);
  const invalid = $derived(!web && !api);

  onMount(() => openFocus(root, 'input[type="checkbox"]:not(:disabled)'));

  function onkeydown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.preventDefault();
      if (!saving) onclose();
    } else {
      trapTab(root, e);
    }
  }

  async function save(e: SubmitEvent) {
    e.preventDefault();
    if (invalid || saving) return;
    saving = true;
    const ok = await modules.saveOverride({ web, api });
    saving = false;
    if (ok) onclose();
  }
</script>

<div class="backdrop">
  <div
    class="dialog"
    role="dialog"
    aria-modal="true"
    aria-labelledby="settings-title"
    tabindex="-1"
    bind:this={root}
    {onkeydown}
  >
    <form onsubmit={save}>
      <div class="dialog-head">
        <h2 id="settings-title">Settings</h2>
      </div>
      <div class="dialog-body stack">
        <fieldset class="module-fieldset">
          <legend>Enabled modules</legend>
          <label>
            <input
              type="checkbox"
              bind:checked={web}
              disabled={saving || onlyWeb}
            />
            <span>NOJ Web Test</span>
          </label>
          <label>
            <input
              type="checkbox"
              bind:checked={api}
              disabled={saving || onlyApi}
            />
            <span>NOJ API Test</span>
          </label>
          <p class="meta" role="note">At least one module must stay enabled.</p>
        </fieldset>
        {#if modules.error}
          <p class="error" role="alert">{describeError(modules.error, 'Save settings')}</p>
        {/if}
      </div>
      <div class="dialog-foot">
        <button type="button" class="btn" onclick={onclose} disabled={saving}>Cancel</button>
        <button type="submit" class="btn pri" disabled={saving || invalid}>Save</button>
      </div>
    </form>
  </div>
</div>

<style>
  .module-fieldset {
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    padding: var(--space-3);
    margin: 0;
    display: grid;
    gap: var(--space-2);
  }
  .module-fieldset legend {
    padding: 0 var(--space-1);
    color: var(--fg-2);
    font-size: var(--text-xs);
    font-weight: var(--weight-semibold);
  }
</style>
