<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
  type Name =
    | 'folder' | 'person' | 'devices' | 'clock' | 'share' | 'plus' | 'doc' | 'chevron'
    | 'back' | 'pause' | 'play' | 'reveal' | 'pencil' | 'lock' | 'copy' | 'check'
    | 'laptop' | 'warning' | 'link' | 'trash';
  let { name, size = 16 }: { name: Name; size?: number } = $props();

  const paths: Record<Name, string> = {
    folder: 'M2.5 5.5a1.5 1.5 0 0 1 1.5-1.5h3l1.5 1.5H12a1.5 1.5 0 0 1 1.5 1.5v5a1.5 1.5 0 0 1-1.5 1.5H4A1.5 1.5 0 0 1 2.5 12z',
    person: 'M8 8a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5zM3 13.5c.4-2.4 2.3-3.5 5-3.5s4.6 1.1 5 3.5',
    devices: 'M3 4.5h10v6H3zM1.5 12.5h13',
    clock: 'M8 2.5a5.5 5.5 0 1 0 0 11 5.5 5.5 0 0 0 0-11zM8 5v3.2l2 1.3',
    share: 'M8 10V2.5M5.2 5.2 8 2.5l2.8 2.7M3.5 8v4.5h9V8',
    plus: 'M8 3v10M3 8h10',
    doc: 'M4 2.5h5l3 3v8H4zM9 2.5v3h3',
    chevron: 'M6 3.5 10.5 8 6 12.5',
    back: 'M10 3.5 5.5 8l4.5 4.5',
    pause: 'M5.5 3.5v9M10.5 3.5v9',
    play: 'M5 3.5v9l7-4.5z',
    reveal: 'M2.5 5.5a1.5 1.5 0 0 1 1.5-1.5h3l1.5 1.5H12a1.5 1.5 0 0 1 1.5 1.5v5a1.5 1.5 0 0 1-1.5 1.5H4A1.5 1.5 0 0 1 2.5 12zM8 11V8M6.5 9.3 8 8l1.5 1.3',
    pencil: 'M3 13l.6-2.8L10.8 3a1.4 1.4 0 0 1 2 2L5.8 12.4z',
    lock: 'M4.5 7.5h7v5.5h-7zM6 7.5V5.5a2 2 0 0 1 4 0v2',
    copy: 'M5.5 5.5h7v7h-7zM3.5 10.5v-7h7',
    check: 'M3.5 8.5 6.5 11.5 12.5 4.5',
    laptop: 'M3.5 4h9v6.5h-9zM2 12.5h12',
    warning: 'M8 2.8 14 13H2zM8 6.5v3M8 11.2v.1',
    link: 'M6.8 9.2a2.5 2.5 0 0 0 3.5 0l2-2a2.5 2.5 0 0 0-3.5-3.5l-.7.7M9.2 6.8a2.5 2.5 0 0 0-3.5 0l-2 2a2.5 2.5 0 0 0 3.5 3.5l.7-.7',
    trash: 'M3.5 4.5h9M6.5 4.5v-1.5h3v1.5M4.5 4.5l.5 8.5h6l.5-8.5',
  };
</script>

<svg
  width={size}
  height={size}
  viewBox="0 0 16 16"
  fill="none"
  stroke="currentColor"
  stroke-width="1.4"
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
  focusable="false"
>
  <path d={paths[name]} />
</svg>
