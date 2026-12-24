<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
  import { errorMessage } from '../format';
  import { defaultRoot, joinPath, pickFolder } from '../platform';
  import { app } from '../stores/app.svelte';
  import Icon from './Icon.svelte';

  let step = $state<'name' | 'folder'>(app.system?.display_name.trim() ? 'folder' : 'name');
  let name = $state('');
  let label = $state('Documents');
  let parent = $state('');
  let busy = $state(false);
  let error = $state<string | null>(null);

  $effect(() => {
    defaultRoot().then((p) => (parent ||= p));
  });

  const where = $derived(joinPath(parent || '~/Plaza', label || 'Documents').split('/').filter(Boolean).slice(-2).join(' / '));

  async function saveName(ev: SubmitEvent) {
    ev.preventDefault();
    busy = true;
    error = null;
    try {
      app.system = await app.client!.patchSystem({ display_name: name.trim() });
      step = 'folder';
    } catch (e) {
      error = errorMessage(e);
    } finally {
      busy = false;
    }
  }

  async function choose() {
    const picked = await pickFolder(parent);
    if (picked) parent = picked;
  }

  async function create(ev: SubmitEvent) {
    ev.preventDefault();
    busy = true;
    error = null;
    try {
      const f = await app.client!.createFolder({ label: label.trim(), path: joinPath(parent, label.trim()) });
      await app.refresh();
      app.select({ kind: 'folder', id: f.id });
    } catch (e) {
      error = errorMessage(e);
    } finally {
      busy = false;
    }
  }
</script>

<main class="welcome" data-tauri-drag-region>
  <div class="card">
    <div class="mark" aria-hidden="true"><Icon name="folder" size={30} /></div>
    {#if step === 'name'}
      <form onsubmit={saveName}>
        <h1>What should we call you?</h1>
        <p class="secondary">People you share with will see this name.</p>
        <label class="field"><span class="sr-only">Your name</span><input type="text" bind:value={name} placeholder="Your name" autocomplete="name" /></label>
        {#if error}<p class="banner error" role="alert">{error}</p>{/if}
        <button class="btn primary big" type="submit" disabled={busy || !name.trim()}>Continue</button>
        <button class="btn plain" type="button" onclick={() => app.openJoin()}>I have an invitation</button>
      </form>
    {:else}
      <form onsubmit={create}>
        <h1>Create your first folder</h1>
        <p class="secondary">Files you put in it stay in sync on all your devices, and you can invite others.</p>
        <label class="field"><span>Folder name</span><input type="text" bind:value={label} /></label>
        <p class="where secondary">Kept in <strong>{where}</strong> <button class="btn plain" type="button" onclick={choose}>Choose...</button></p>
        {#if error}<p class="banner error" role="alert">{error}</p>{/if}
        <button class="btn primary big" type="submit" disabled={busy || !label.trim()}>Create folder</button>
        <button class="btn plain" type="button" onclick={() => app.skipOnboarding()}>Not now</button>
      </form>
    {/if}
  </div>
</main>

<style>
  .welcome { height: 100%; display: grid; place-items: center; background: var(--bg); padding: 24px; }
  .card { width: min(380px, 100%); display: grid; gap: 16px; justify-items: center; text-align: center; }
  form { display: grid; gap: 12px; width: 100%; justify-items: center; }
  h1 { font-size: 22px; font-weight: 700; }
  .mark { width: 64px; height: 64px; border-radius: 15px; background: var(--accent); color: #fff; display: grid; place-items: center; }
  .field { width: 100%; text-align: left; }
  .big { padding: 6px 24px; min-height: 30px; }
  .where { display: flex; align-items: center; gap: 4px; flex-wrap: wrap; justify-content: center; }
</style>
