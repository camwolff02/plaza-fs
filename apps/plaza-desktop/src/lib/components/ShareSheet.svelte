<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
  import type { Client } from '../api';
  import { errorMessage, INVITE_ROLES } from '../format';
  import { qrSvg } from '../qr';
  import type { InviteRole } from '../types';
  import Icon from './Icon.svelte';
  import Segmented from './Segmented.svelte';
  import Sheet from './Sheet.svelte';

  let {
    client,
    folderId,
    name,
    path = '',
    onclose,
  }: { client: Client; folderId: string; name: string; path?: string; onclose: () => void } = $props();

  let role = $state<InviteRole>('viewer');
  let expiry = $state('0');
  let invitation = $state<string | null>(null);
  let busy = $state(false);
  let error = $state<string | null>(null);
  let copied = $state(false);

  const hint = $derived(INVITE_ROLES.find((r) => r.role === role)?.hint ?? '');
  const options = INVITE_ROLES.map((r) => ({ value: r.role, label: r.name }));

  async function create() {
    busy = true;
    error = null;
    try {
      const days = Number(expiry);
      const res = await client.share(folderId, {
        role,
        ...(path ? { path_prefix: path } : {}),
        ...(days > 0 ? { expires_at: Math.floor(Date.now() / 1000) + days * 86400 } : {}),
      });
      invitation = res.invitation ?? null;
      if (!invitation) error = 'Plaza did not return an invitation.';
    } catch (e) {
      error = errorMessage(e);
    } finally {
      busy = false;
    }
  }

  async function copy() {
    if (!invitation) return;
    await navigator.clipboard?.writeText(invitation);
    copied = true;
  }
</script>

<Sheet title={`Share "${name}"`} {onclose}>
  {#if !invitation}
    <p class="secondary">
      {path ? 'Invite someone to this one item.' : 'Invite someone to this whole folder.'} They see who invited them before they join.
    </p>
    <div class="field-group">
      <span>What can they do?</span>
      <Segmented {options} bind:value={role} label="What can they do?" />
      <p class="small secondary" aria-live="polite">{hint}</p>
    </div>
    <label class="field">
      <span>Invitation lasts</span>
      <select bind:value={expiry}>
        <option value="0">Until I remove it</option>
        <option value="1">1 day</option>
        <option value="7">7 days</option>
        <option value="30">30 days</option>
      </select>
    </label>
    {#if error}<p class="banner error" role="alert">{error}</p>{/if}
  {:else}
    <p class="secondary">Send this invitation to the person. It works once.</p>
    <div class="qr" aria-hidden="false">{@html qrSvg(invitation)}</div>
    <textarea readonly rows="3" aria-label="Invitation" value={invitation} onfocus={(e) => e.currentTarget.select()}></textarea>
    <button class="btn" onclick={copy}><Icon name={copied ? 'check' : 'copy'} /> {copied ? 'Copied' : 'Copy invitation'}</button>
  {/if}

  {#snippet footer()}
    {#if !invitation}
      <button class="btn" onclick={onclose}>Cancel</button>
      <button class="btn primary" onclick={create} disabled={busy}>Create invitation</button>
    {:else}
      <button class="btn primary" onclick={onclose}>Done</button>
    {/if}
  {/snippet}
</Sheet>

<style>
  .field-group { display: grid; gap: 6px; }
  .field-group > span { font-weight: 500; }
  .qr { width: 180px; height: 180px; margin: 0 auto; background: #fff; color: #000; padding: 8px; border-radius: 8px; }
  .qr :global(svg) { width: 100%; height: 100%; display: block; }
</style>
