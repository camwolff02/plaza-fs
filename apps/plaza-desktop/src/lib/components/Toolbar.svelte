<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
  import type { Snippet } from 'svelte';
  let { title, subtitle, actions }: { title: string; subtitle?: string; actions?: Snippet } = $props();
</script>

<header class="toolbar" data-tauri-drag-region>
  <div class="spacer" data-tauri-drag-region></div>
  <div class="title" data-tauri-drag-region>
    <strong data-tauri-drag-region>{title}</strong>
    {#if subtitle}<span class="secondary small" data-tauri-drag-region>{subtitle}</span>{/if}
  </div>
  <div class="actions">{@render actions?.()}</div>
</header>

<style>
  .toolbar {
    display: grid; grid-template-columns: 1fr auto 1fr; align-items: center; gap: 8px;
    height: 52px; padding: 0 12px; flex: none; border-bottom: 0.5px solid var(--line); background: var(--bg);
  }
  .title { display: grid; justify-items: center; line-height: 1.2; }
  .actions { display: flex; gap: 6px; justify-content: flex-end; }
</style>
