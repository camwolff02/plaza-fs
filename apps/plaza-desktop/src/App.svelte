<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- REQ-UI-001 -->
<script lang="ts">
  import { onMount } from 'svelte';
  import ActivityView from './lib/components/ActivityView.svelte';
  import DevicesView from './lib/components/DevicesView.svelte';
  import FolderView from './lib/components/FolderView.svelte';
  import Icon from './lib/components/Icon.svelte';
  import JoinSheet from './lib/components/JoinSheet.svelte';
  import Onboarding from './lib/components/Onboarding.svelte';
  import ShareSheet from './lib/components/ShareSheet.svelte';
  import Sidebar from './lib/components/Sidebar.svelte';
  import Toolbar from './lib/components/Toolbar.svelte';
  import { app } from './lib/stores/app.svelte';

  onMount(() => {
    void app.start();
    return () => app.stop();
  });
</script>

{#if !app.loaded}
  <div class="empty" role="status">Starting Plaza...</div>
{:else if app.startError}
  <div class="empty" role="alert">
    <Icon name="warning" size={28} />
    <h2>Plaza could not start</h2>
    <p>{app.startError}</p>
    <button class="btn" onclick={() => location.reload()}>Try again</button>
  </div>
{:else if app.needsOnboarding && app.sheet.kind === 'none'}
  <Onboarding />
{:else}
  <div class="shell">
    <Sidebar />
    <main class="main">
      {#if app.selection.kind === 'folder' && app.selectedFolder}
        <FolderView folder={app.selectedFolder} />
      {:else if app.selection.kind === 'devices'}
        <DevicesView />
      {:else if app.selection.kind === 'activity'}
        <ActivityView />
      {:else}
        <Toolbar title="Plaza" />
        <div class="empty">
          <Icon name="folder" size={28} />
          <h2>Choose a folder</h2>
          <p>Pick a folder in the sidebar, or join one with an invitation.</p>
          <button class="btn" onclick={() => app.openJoin()}>Join with invitation</button>
        </div>
      {/if}
    </main>
  </div>
{/if}

{#if app.client && app.sheet.kind === 'share'}
  <ShareSheet client={app.client} folderId={app.sheet.folderId} name={app.sheet.name} path={app.sheet.path} onclose={() => app.closeSheet()} />
{:else if app.client && app.sheet.kind === 'join'}
  <JoinSheet
    client={app.client}
    onclose={() => app.closeSheet()}
    onjoined={async (f) => {
      app.closeSheet();
      await app.refresh();
      app.select({ kind: 'folder', id: f.id });
    }}
  />
{/if}

{#if app.notice}
  <div class="toast" role="status">{app.notice}</div>
{/if}

<style>
  .shell { display: flex; height: 100%; }
  .main { flex: 1; min-width: 0; display: flex; flex-direction: column; background: var(--bg); }
  .toast {
    position: fixed; bottom: 16px; left: 50%; transform: translateX(-50%); background: var(--text); color: var(--bg);
    padding: 8px 14px; border-radius: 8px; box-shadow: var(--shadow); z-index: 20;
  }
</style>
