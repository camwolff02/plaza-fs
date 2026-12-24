<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
  import { canManage, folderProblem, folderStatus, roleName } from '../format';
  import { reveal } from '../platform';
  import { app } from '../stores/app.svelte';
  import type { FolderDetails, FolderSummary } from '../types';
  import FileList from './FileList.svelte';
  import Icon from './Icon.svelte';
  import Toolbar from './Toolbar.svelte';

  let { folder }: { folder: FolderSummary } = $props();

  let detail = $state<FolderDetails | null>(null);
  const status = $derived(folderStatus(folder));
  const problem = $derived(folderProblem(folder));

  $effect(() => {
    const id = folder.id;
    void app.tick;
    app.client?.folder(id).then(
      (d) => {
        if (d.id === id) detail = d;
      },
      () => {},
    );
  });

  async function togglePause() {
    try {
      await app.client?.patchFolder(folder.id, { paused: !folder.paused });
      await app.refresh();
    } catch (e) {
      app.fail(e);
    }
  }

  async function revoke(opId: string) {
    try {
      await app.client?.revoke(folder.id, opId);
      await app.refresh();
    } catch (e) {
      app.fail(e);
    }
  }

  async function leave() {
    try {
      await app.client?.deleteFolder(folder.id);
      app.select({ kind: 'activity' });
      await app.refresh();
    } catch (e) {
      app.fail(e);
    }
  }

  async function rescan() {
    try {
      await app.client?.rescan(folder.id);
    } catch (e) {
      app.fail(e);
    }
  }
</script>

<Toolbar title={folder.label} subtitle={status.text}>
  {#snippet actions()}
    {#if canManage(folder.role)}
      <button class="btn" onclick={() => app.openShare(folder.id, folder.label)}><Icon name="share" /> Share</button>
    {/if}
    <button class="btn icon" aria-label={folder.paused ? 'Resume syncing' : 'Pause syncing'} title={folder.paused ? 'Resume syncing' : 'Pause syncing'} onclick={togglePause}>
      <Icon name={folder.paused ? 'play' : 'pause'} />
    </button>
    <button class="btn icon" aria-label="Show in Finder" title="Show in Finder" onclick={() => reveal(folder.path)}><Icon name="reveal" /></button>
  {/snippet}
</Toolbar>

<div class="scroll">
  {#if problem}<div class="banner error" role="alert">{problem}</div>{/if}
  {#if folder.role === 'viewer'}<div class="banner secondary">You can view this folder but not change it.</div>{/if}

  {#key folder.id}<FileList {folder} />{/key}

  <section class="pane" aria-labelledby="people">
    <h3 id="people">People with access</h3>
    <ul class="list">
      {#each detail?.members ?? [] as m (m.op_id)}
        <li class="row">
          <Icon name="person" />
          <div class="grow">
            <div class="name">{m.me ? `${m.display_name} (you)` : m.display_name || 'Invited person'}</div>
            <div class="small secondary">{m.invite ? 'Invitation waiting. ' : ''}{roleName(m.role)}{m.path_prefix ? ' for one item' : ''}</div>
          </div>
          {#if canManage(folder.role) && !m.me && m.role !== 'owner'}
            <button class="btn" onclick={() => revoke(m.op_id)} aria-label={`Remove ${m.display_name || 'invitation'}`}>Remove</button>
          {/if}
        </li>
      {/each}
    </ul>

    <details class="advanced">
      <summary>Advanced</summary>
      <dl>
        <dt>Location</dt><dd>{folder.path}</dd>
        <dt>Folder ID</dt><dd>{folder.id}</dd>
        <dt>Mode</dt><dd>{folder.kind.replace('_', ' ')}, {folder.write_mode} writes</dd>
        <dt>Connected devices</dt><dd>{folder.devices_connected}</dd>
      </dl>
      <p class="actions">
        <button class="btn" onclick={rescan}>Check for changes now</button>
        <button class="btn danger" onclick={leave}>Stop syncing this folder</button>
      </p>
    </details>
  </section>
</div>

<style>
  .scroll { overflow-y: auto; flex: 1; }
  .banner { margin: 12px 16px 0; }
  .actions { margin-top: 10px; display: flex; gap: 8px; }
</style>
