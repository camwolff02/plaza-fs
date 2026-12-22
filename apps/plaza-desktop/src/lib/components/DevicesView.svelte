<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
  import { deviceStatus, errorMessage, expiresIn } from '../format';
  import { app } from '../stores/app.svelte';
  import type { LinkCode } from '../types';
  import Icon from './Icon.svelte';
  import Toolbar from './Toolbar.svelte';

  let code = $state<LinkCode | null>(null);
  let entered = $state('');
  let error = $state<string | null>(null);
  let busy = $state(false);
  const now = $derived(Math.floor(Date.now() / 1000));

  const mine = $derived(app.devices.filter((d) => d.mine));
  const others = $derived(app.devices.filter((d) => !d.mine));

  async function makeCode() {
    error = null;
    try {
      code = await app.client!.linkCode();
    } catch (e) {
      error = errorMessage(e);
    }
  }

  async function link() {
    busy = true;
    error = null;
    try {
      await app.client!.link(entered.trim());
      entered = '';
      await app.refresh();
      app.say('This device is now linked.');
    } catch (e) {
      error = errorMessage(e);
    } finally {
      busy = false;
    }
  }
</script>

<Toolbar title="Devices" />
<div class="scroll">
  <section class="pane" aria-labelledby="mine">
    <h3 id="mine">My devices</h3>
    <ul class="list">
      {#each mine as d (d.id)}
        <li class="row">
          <Icon name="laptop" />
          <div class="grow">
            <div class="name">{d.name}{d.id === app.system?.device_id ? ' (this device)' : ''}</div>
            <div class="small secondary"><span class="dot {deviceStatus(d, now).tone}"></span> {d.id === app.system?.device_id ? 'This device' : deviceStatus(d, now).text}</div>
          </div>
        </li>
      {/each}
    </ul>

    <div class="card">
      <h2>Add another device of yours</h2>
      <p class="secondary">Create a code here, then enter it in Plaza on your new device. The code works once and expires soon.</p>
      {#if code}
        <p class="code selectable" aria-label="Link code">{code.code}</p>
        <p class="small secondary">{expiresIn(code.expires_at, now)}</p>
      {/if}
      <p><button class="btn" onclick={makeCode}><Icon name="plus" /> {code ? 'New code' : 'Create a code'}</button></p>
    </div>

    <div class="card">
      <h2>Use a code from another device</h2>
      <p class="secondary">On this device, enter a code made on your other device to join your folders.</p>
      <div class="inline">
        <input type="text" aria-label="Link code" placeholder="Code" bind:value={entered} autocomplete="off" />
        <button class="btn primary" onclick={link} disabled={busy || !entered.trim()}>Link this device</button>
      </div>
    </div>
    {#if error}<p class="banner error" role="alert">{error}</p>{/if}
  </section>

  {#if others.length > 0}
    <section class="pane" aria-labelledby="others">
      <h3 id="others">Other people's devices</h3>
      <ul class="list">
        {#each others as d (d.id)}
            <li class="row">
            <Icon name="laptop" />
            <div class="grow"><div class="name">{d.persona_name}'s {d.name}</div><div class="small secondary"><span class="dot {deviceStatus(d, now).tone}"></span> {deviceStatus(d, now).text}</div></div>
          </li>
        {/each}
      </ul>
    </section>
  {/if}

  <section class="pane">
    <details class="advanced">
      <summary>Advanced</summary>
      <dl>
        <dt>This device's ID</dt><dd>{app.system?.device_id}</dd>
        <dt>Addresses</dt><dd>{app.system?.addresses.join(', ')}</dd>
        <dt>Version</dt><dd>{app.system?.version}</dd>
      </dl>
    </details>
  </section>
</div>

<style>
  .scroll { overflow-y: auto; flex: 1; }
  .card { display: grid; gap: 8px; padding: 14px; border-radius: var(--radius); background: var(--bg-2); }
  .code { font: 600 24px ui-monospace, Menlo, monospace; letter-spacing: 0.08em; }
  .inline { display: flex; gap: 8px; }
</style>
