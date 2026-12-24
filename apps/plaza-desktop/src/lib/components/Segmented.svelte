<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts" generics="T extends string">
  let {
    options,
    value = $bindable(),
    label,
  }: { options: { value: T; label: string }[]; value: T; label: string } = $props();

  function onkey(e: KeyboardEvent, i: number) {
    let n = i;
    if (e.key === 'ArrowRight' || e.key === 'ArrowDown') n = (i + 1) % options.length;
    else if (e.key === 'ArrowLeft' || e.key === 'ArrowUp') n = (i - 1 + options.length) % options.length;
    else return;
    e.preventDefault();
    value = options[n].value;
    (e.currentTarget as HTMLElement).parentElement?.querySelectorAll<HTMLElement>('[role=radio]')[n]?.focus();
  }
</script>

<div class="seg" role="radiogroup" aria-label={label}>
  {#each options as o, i (o.value)}
    <button
      type="button"
      role="radio"
      aria-checked={value === o.value}
      tabindex={value === o.value ? 0 : -1}
      class={{ on: value === o.value }}
      onclick={() => (value = o.value)}
      onkeydown={(e) => onkey(e, i)}
    >{o.label}</button>
  {/each}
</div>

<style>
  .seg { display: flex; padding: 2px; gap: 2px; background: var(--hover); border-radius: 8px; }
  button {
    flex: 1; border: 0; background: transparent; padding: 3px 10px; border-radius: 6px; white-space: nowrap;
  }
  button.on { background: var(--bg); box-shadow: 0 0.5px 2px rgba(0, 0, 0, 0.25); font-weight: 500; }
  @media (prefers-color-scheme: dark) { button.on { background: #636366; } }
</style>
