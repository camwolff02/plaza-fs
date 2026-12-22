<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
  import { eventSentence, relativeTime } from '../format';
  import { app } from '../stores/app.svelte';
  import Icon from './Icon.svelte';
  import Toolbar from './Toolbar.svelte';

  const now = $derived(Math.floor(Date.now() / 1000));
  const items = $derived(
    app.events
      .map((e) => ({ e, text: eventSentence(e, { folders: app.folders, devices: app.devices }) }))
      .filter((x): x is { e: typeof x.e; text: string } => x.text !== null),
  );
</script>

<Toolbar title="Activity" />
<div class="scroll">
  {#if items.length === 0}
    <div class="empty"><Icon name="clock" size={28} /><h2>Nothing yet</h2><p>Changes to your folders and devices show up here.</p></div>
  {:else}
    <ul class="list" aria-label="Recent activity">
      {#each items as { e, text } (e.seq)}
        <li class="row">
          <div class="grow">{text}</div>
          <span class="small secondary">{relativeTime(e.time, now)}</span>
        </li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .scroll { overflow-y: auto; flex: 1; }
</style>
