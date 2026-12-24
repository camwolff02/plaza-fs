<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
  import type { Client } from '../api';
  import { errorMessage, expiresIn, roleName, scopeSentence } from '../format';
  import { defaultRoot, joinPath, pickFolder } from '../platform';
  import type { FolderSummary, InvitationInfo } from '../types';
  import Sheet from './Sheet.svelte';

  let {
    client,
    onclose,
    onjoined,
  }: { client: Client; onclose: () => void; onjoined: (f: FolderSummary) => void } = $props();

  let text = $state('');
  let info = $state<InvitationInfo | null>(null);
  let location = $state('');
  let busy = $state(false);
  let error = $state<string | null>(null);
  const now = Math.floor(Date.now() / 1000);

  async function inspect() {
    busy = true;
    error = null;
    try {
      info = await client.inspectInvitation(text.trim());
      location = joinPath(await defaultRoot(), info.folder_label);
    } catch (e) {
      error = errorMessage(e);
    } finally {
      busy = false;
    }
  }

  async function choose() {
    const picked = await pickFolder(location);
    if (picked && info) location = joinPath(picked, info.folder_label);
  }

  async function join() {
    busy = true;
    error = null;
    try {
      onjoined(await client.join({ invitation: text.trim(), path: location }));
    } catch (e) {
      error = errorMessage(e);
      busy = false;
    }
  }

  const where = $derived(location.split('/').filter(Boolean).slice(-2).join(' / '));
</script>

<Sheet title={info ? 'Join this folder?' : 'Join with an invitation'} {onclose}>
  {#if !info}
    <p class="secondary">Paste the invitation you were sent. You will see who it is from before anything is added to this computer.</p>
    <textarea rows="4" aria-label="Invitation" bind:value={text} placeholder="Paste the invitation here"></textarea>
  {:else}
    <p>
      <strong>{info.inviter_name}</strong> invited you to
      <strong>{scopeSentence(info.folder_label, info.path_prefix)}</strong>.
    </p>
    <ul class="facts">
      <li>You will be able to: <strong>{roleName(info.role)}</strong></li>
      <li>{expiresIn(info.expires_at, now)}</li>
      <li>It will be kept in: <strong>{where}</strong> <button class="btn plain" onclick={choose}>Choose...</button></li>
    </ul>
    <details class="advanced">
      <summary>Advanced</summary>
      <dl><dt>Invited from</dt><dd>{info.inviter_device}</dd><dt>Location</dt><dd>{location}</dd></dl>
    </details>
  {/if}
  {#if error}<p class="banner error" role="alert">{error}</p>{/if}

  {#snippet footer()}
    <button class="btn" onclick={onclose}>Cancel</button>
    {#if !info}
      <button class="btn primary" onclick={inspect} disabled={busy || !text.trim()}>Continue</button>
    {:else}
      <button class="btn primary" onclick={join} disabled={busy}>Join folder</button>
    {/if}
  {/snippet}
</Sheet>

<style>
  .facts { margin: 0; padding-left: 18px; display: grid; gap: 4px; }
</style>
