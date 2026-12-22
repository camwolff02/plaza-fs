<!-- SPDX-License-Identifier: CC-BY-4.0 -->
# Index entries

Where: the `index.md` of the directory that contains the concept (for `docs/research/foo.md`
that is `docs/research/index.md`). If the directory has no `index.md`, create one with a
heading, then add the entry.

Format (one line per concept, grouped under a heading):

```markdown
# Research

* [Syncthing architecture](syncthing.md) - How Syncthing organizes devices, blocks, and discovery.
* [Conflict resolution](conflict-resolution.md) - Vector clocks, last-write-wins, and CRDTs for files.
```

Rules:

- `* [Title](relative/path) - description`
- The title is the concept's `title` (or filename); the text after ` - ` is its
  `description`.
- New directories go into the parent's `index.md` with the directory as the link target:
  `* [Research](research/) - Research findings for the design phase.`
- Keep entries current when a concept's `description` changes.
- The root `index.md` may carry the bundle metadata frontmatter (`okf_version: "0.3"`,
  `title`, `description`); keep it when regenerating.
