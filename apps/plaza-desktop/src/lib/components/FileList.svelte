<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
  import { ApiError } from '../api';
  import { canEdit, canManage, entryStatus, formatSize, leaseSentence, relativeTime } from '../format';
  import { app } from '../stores/app.svelte';
  import type { Entry, FolderSummary } from '../types';
  import Icon from './Icon.svelte';

  let { folder }: { folder: FolderSummary } = $props();

  let dir = $state('');
  let entries = $state<Entry[]>([]);
  let loading = $state(true);
  let failed = $state(false);

  const crumbs = $derived(dir ? dir.split('/') : []);
  const now = $derived(Math.floor(Date.now() / 1000));

  async function load() {
    if (!app.client) return;
    try {
      const list = await app.client.files(folder.id, dir);
      entries = list.sort((a, b) => Number(b.kind === 'directory') - Number(a.kind === 'directory') || a.name.localeCompare(b.name));
      failed = false;
    } catch (e) {
      failed = true;
      app.fail(e);
    } finally {
      loading = false;
    }
  }

  $effect(() => {
    void folder.id;
    void dir;
    void app.tick;
    void folder.need_files;
    load();
  });

  function up(to: number) {
    dir = crumbs.slice(0, to).join('/');
  }

  async function lease(e: Entry, action: 'acquire' | 'release') {
    try {
      await app.client?.lease(folder.id, e.path, action);
      await load();
    } catch (err) {
      if (err instanceof ApiError && err.code === 'conflict' && e.lease) {
        app.say(`${e.lease.holder_name} is still editing this file. Try again in a moment.`);
      } else app.fail(err);
    }
  }
</script>

<div class="files">
  <nav class="crumbs" aria-label="Location in this folder">
    <button class="btn plain" onclick={() => up(0)} disabled={!dir}>{folder.label}</button>
    {#each crumbs as c, i (i)}
      <Icon name="chevron" size={12} />
      <button class="btn plain" onclick={() => up(i + 1)} disabled={i === crumbs.length - 1}>{c}</button>
    {/each}
  </nav>

  {#if loading}
    <p class="secondary pad" role="status">Loading files...</p>
  {:else if failed}
    <p class="secondary pad">Could not load these files.</p>
  {:else if entries.length === 0}
    <div class="empty"><Icon name="doc" size={28} /><h2>No files here yet</h2><p>Files you add to this folder appear here and on every device that has it.</p></div>
  {:else}
    <ul class="list" aria-label="Files">
      {#each entries as e (e.path)}
        <li class="row">
          <Icon name={e.kind === 'directory' ? 'folder' : 'doc'} />
          <div class="grow">
            {#if e.kind === 'directory'}
              <button class="btn plain name-btn" onclick={() => (dir = e.path)}>{e.name}</button>
            {:else}
              <div class="name">{e.name}</div>
            {/if}
            {#if e.lease}<div class="small editing"><Icon name="pencil" size={11} /> {leaseSentence(e)}</div>{/if}
          </div>
          {#if e.kind === 'file'}
            <span class="small secondary size">{formatSize(e.size)}</span>
            <span class="small secondary when">{relativeTime(e.modified, now)}</span>
            <span class="status small"><span class="dot {entryStatus(e).tone}"></span>{entryStatus(e).text}</span>
          {/if}
          <span class="acts">
            {#if e.kind === 'file' && folder.write_mode === 'leased' && canEdit(folder.role)}
              {#if !e.lease}
                <button class="btn" onclick={() => lease(e, 'acquire')} aria-label={`Edit ${e.name}`}>Edit</button>
              {:else if e.lease.me}
                <button class="btn" onclick={() => lease(e, 'release')} aria-label={`Finish editing ${e.name}`}>Done editing</button>
              {:else}
                <button class="btn" onclick={() => lease(e, 'acquire')} aria-label={`Ask to edit ${e.name}`}>Ask to edit</button>
              {/if}
            {/if}
            {#if canManage(folder.role)}
              <button class="btn plain icon" aria-label={`Share ${e.name}`} title="Share" onclick={() => app.openShare(folder.id, e.name, e.path)}><Icon name="share" /></button>
            {/if}
          </span>
        </li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .crumbs { display: flex; align-items: center; gap: 2px; padding: 6px 10px; border-bottom: 0.5px solid var(--line); }
  .pad { padding: 16px; }
  .row :global(svg) { color: var(--text-2); }
  .name-btn { padding-left: 0; font-weight: 500; }
  .editing { color: var(--accent); display: flex; align-items: center; gap: 4px; }
  .size, .when { width: 84px; text-align: right; flex: none; }
  .when { width: 100px; }
  .status { display: flex; align-items: center; gap: 5px; width: 140px; flex: none; }
  .acts { display: flex; gap: 4px; width: 130px; justify-content: flex-end; flex: none; }
</style>
