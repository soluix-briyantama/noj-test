<script lang="ts">
  import { onMount } from 'svelte';
  import Welcome from './lib/views/Welcome.svelte';
  import Workspace from './lib/views/Workspace.svelte';
  import SettingsModal from './lib/components/SettingsModal.svelte';
  import { modules } from './lib/state/modules.svelte';
  import { workspace } from './lib/state/workspace.svelte';
  import { theme } from './lib/theme.svelte';

  onMount(() => {
    theme.init();
    void modules.init();
  });

  $effect(() => {
    const unsub = workspace.init().catch((e: unknown) => {
      workspace.fail(e, 'Start');
      return () => {};
    });
    return () => void unsub.then((f) => f());
  });
</script>

{#if workspace.info}<Workspace />{:else}<Welcome />{/if}
{#if modules.settingsOpen}<SettingsModal />{/if}
