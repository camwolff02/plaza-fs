---
id: dft-abhx
status: open
deps: [dft-w9a0]
links: []
created: 2026-12-30T00:26:09Z
type: research
priority: 3
assignee: Cameron Wolff
parent: dft-vlgf
tags: [research, apps, selfhosted, interoperability, licensing, idea]
---
# Research whether Immich, Navidrome, Jellyfin and Home Assistant can run on Plaza as is, need forking, or need replacing

Owner goal (2026-12-29): "Research if we can use the current open source app ecosystem for Plaza (Immich, Navidrome, Jellyfin, HomeAssistant, etc.), or if we need to fork these apps or roll our own." Per app, record license, what lives in originals versus the app database, whether its media folder can be read-only or on a synced folder, and what breaks. Found so far: Immich is AGPL-3.0 (https://github.com/immich-app/immich); external libraries can be mounted ro, otherwise Immich can delete files, and metadata added in Immich "is only stored inside Immich" (https://docs.immich.app/features/libraries/); auto-watching is experimental and likely fails on network drives; its PostgreSQL should ideally be on local SSD storage, "never a network share of any kind" (https://docs.immich.app/install/requirements). Navidrome is GPL-3.0 (https://github.com/navidrome/navidrome); MusicFolder "Can be read-only", the database is in DataFolder, Scanner.WatcherWait 0 disables the watcher (https://www.navidrome.org/docs/usage/configuration/options/). Jellyfin server is GPL-2.0 (https://github.com/jellyfin/jellyfin); jellyfin.db is in the data directory (https://jellyfin.org/docs/general/administration/configuration/). Home Assistant core is Apache-2.0 (https://github.com/home-assistant/core); configuration is YAML in the config directory (https://www.home-assistant.io/docs/configuration/); its state database location is not yet verified. Questions: (1) pattern A, the app reads a Plaza folder on local disk and keeps its database outside: test each on a synced folder, including partial files and conflict copies; (2) pattern B, the app state also syncs: likely unsafe for PostgreSQL and SQLite, so find which state is rebuildable; (3) license: Analysis, to confirm against the license texts: a GPL or AGPL app run as a separate process is not combined with Plaza code, a bundled distribution may change that, and GPL-2.0-only code cannot be merged into AGPL-3.0 code; (4) fork cost versus a thin Plaza-native app per category; (5) Home Assistant fits as YAML files but needs device access, not folder access. Links: pf-ay31 (closed, patterns only), pf-mijh, pf-x5px, rr-jv4l.

## Acceptance Criteria

A cited research concept gives, per app, the license, the originals-versus-state split, a synced-folder test result and a verdict of use as is, fork or replace, with any Plaza-side changes filed as tickets


## Notes

**2026-12-30T00:26:48Z**

No requirement covers this yet; the research may propose fluid requirements. It depends on dft-w9a0, the WebDAV mapping.
