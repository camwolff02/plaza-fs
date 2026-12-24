<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
  import { folderStatus } from '../format';
  import { app } from '../stores/app.svelte';
  import Icon from './Icon.svelte';

  const isFolder = (id: string) => app.selection.kind === 'folder' && app.selection.id === id;
</script>

<nav class="sidebar" aria-label="Plaza">
  <div class="drag" data-tauri-drag-region></div>

  <section aria-labelledby="h-folders">
    <h3 id="h-folders">Folders</h3>
    <ul class="list">
      {#each app.ownFolders as f (f.id)}
                <li>
          <button class={["item", { sel: isFolder(f.id) }]} aria-current={isFolder(f.id) ? 'page' : undefined} onclick={() => app.select({ kind: 'folder', id: f.id })}>
            <Icon name="folder" />
            <span class="label">{f.label}</span>
            <span class="dot {folderStatus(f).tone}" title={folderStatus(f).text}></span>
            <span class="sr-only">{folderStatus(f).text}</span>
          </button>
        </li>
      {:else}
        <li class="none secondary">No folders yet</li>
      {/each}
    </ul>
  </section>

  <section aria-labelledby="h-shared">
    <h3 id="h-shared">Shared with me</h3>
    <ul class="list">
      {#each app.sharedFolders as f (f.id)}
                <li>
          <button class={["item", { sel: isFolder(f.id) }]} aria-current={isFolder(f.id) ? 'page' : undefined} onclick={() => app.select({ kind: 'folder', id: f.id })}>
            <Icon name="person" />
            <span class="label">{f.label}</span>
            <span class="dot {folderStatus(f).tone}" title={folderStatus(f).text}></span>
            <span class="sr-only">{folderStatus(f).text}</span>
          </button>
        </li>
      {/each}
      <li>
        <button class="item secondary" onclick={() => app.openJoin()}>
          <Icon name="plus" /><span class="label">Join with invitation</span>
        </button>
      </li>
    </ul>
  </section>

  <section aria-label="More">
    <ul class="list">
      <li>
        <button class={["item", { sel: app.selection.kind === 'devices' }]} aria-current={app.selection.kind === 'devices' ? 'page' : undefined} onclick={() => app.select({ kind: 'devices' })}>
          <Icon name="devices" /><span class="label">Devices</span>
        </button>
      </li>
      <li>
        <button class={["item", { sel: app.selection.kind === 'activity' }]} aria-current={app.selection.kind === 'activity' ? 'page' : undefined} onclick={() => app.select({ kind: 'activity' })}>
          <Icon name="clock" /><span class="label">Activity</span>
        </button>
      </li>
    </ul>
  </section>

  {#if !app.online}<p class="offline small">Plaza is not responding. Trying again...</p>{/if}
</nav>

<style>
  .sidebar {
    width: 220px; flex: none; display: flex; flex-direction: column; gap: 14px; padding: 0 10px 12px; overflow-y: auto;
    background: var(--sidebar); border-right: 0.5px solid var(--line);
  }
  :global(html.vibrancy) .sidebar { background: color-mix(in srgb, var(--sidebar) 35%, transparent); }
  .drag { height: 52px; flex: none; }
  h3 { padding: 0 8px 4px; }
  .item {
    display: flex; align-items: center; gap: 7px; width: 100%; text-align: left; border: 0; background: transparent;
    padding: 4px 8px; border-radius: 6px; min-height: 26px;
  }
  .item:hover { background: var(--hover); }
  .item.sel { background: var(--selected); }
  .item :global(svg) { color: var(--accent); flex: none; }
  .label { flex: 1; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .none { padding: 4px 8px; }
  .offline { padding: 6px 8px; color: var(--warn); }
</style>
