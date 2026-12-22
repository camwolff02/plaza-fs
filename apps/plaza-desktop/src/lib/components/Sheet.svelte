<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
  import { onMount, type Snippet } from 'svelte';

  let { title, onclose, children, footer }: { title: string; onclose: () => void; children: Snippet; footer?: Snippet } =
    $props();

  let panel: HTMLDivElement;
  let opener: Element | null = null;

  const FOCUSABLE = 'button:not(:disabled), [href], input:not(:disabled), select:not(:disabled), textarea:not(:disabled), summary, [tabindex]:not([tabindex="-1"])';

  onMount(() => {
    opener = document.activeElement;
    const first = panel.querySelector<HTMLElement>('input, textarea, select') ?? panel.querySelector<HTMLElement>(FOCUSABLE);
    first?.focus();
    return () => (opener as HTMLElement | null)?.focus?.();
  });

  function onkeydown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.stopPropagation();
      onclose();
    } else if (e.key === 'Tab') {
      const items = [...panel.querySelectorAll<HTMLElement>(FOCUSABLE)].filter((el) => el.offsetParent !== null || el === document.activeElement);
      if (items.length === 0) return;
      const first = items[0];
      const last = items[items.length - 1];
      if (e.shiftKey && document.activeElement === first) {
        e.preventDefault();
        last.focus();
      } else if (!e.shiftKey && document.activeElement === last) {
        e.preventDefault();
        first.focus();
      }
    }
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="scrim" onclick={(e) => e.target === e.currentTarget && onclose()}>
  <div class="sheet" role="dialog" aria-modal="true" aria-label={title} bind:this={panel} {onkeydown} tabindex="-1">
    <h2 class="sheet-title">{title}</h2>
    <div class="body">{@render children()}</div>
    {#if footer}<div class="footer">{@render footer()}</div>{/if}
  </div>
</div>

<style>
  .scrim { position: fixed; inset: 0; background: rgba(0, 0, 0, 0.28); display: flex; justify-content: center; align-items: flex-start; z-index: 10; animation: fade 0.2s ease-out; }
  .sheet {
    width: min(440px, calc(100vw - 32px)); max-height: calc(100vh - 24px); overflow: auto; background: var(--sheet-bg);
    border-radius: 0 0 var(--radius) var(--radius); box-shadow: var(--shadow); padding: 20px; display: grid; gap: 14px;
    animation: drop 0.28s cubic-bezier(0.2, 0.9, 0.3, 1);
  }
  .sheet-title { text-align: center; font-size: 15px; }
  .body { display: grid; gap: 12px; }
  .footer { display: flex; justify-content: flex-end; gap: 8px; }
  @keyframes drop { from { transform: translateY(-100%); } to { transform: none; } }
  @keyframes fade { from { opacity: 0; } to { opacity: 1; } }
</style>
