---
id: dft-omhz
status: open
deps: [dft-w9a0]
links: []
created: 2026-12-30T00:26:09Z
type: research
priority: 3
assignee: Cameron Wolff
parent: dft-vlgf
tags: [research, feeds, rss, atom, publishing, idea]
---
# Research RSS and Atom feed-like functionality in Plaza

Owner goal (2026-12-29): "RSS feed-like functionality in Plaza." Decide what a feed means without a web server: (a) publish, a folder of entries a chosen set of peers can read; (b) subscribe, a reader app that shows new entries from folders shared to you; (c) import and export of RSS 2.0 or Atom feeds. Sources: RSS 2.0 (https://www.rssboard.org/rss-specification): channel title, link and description are required; guid is an opaque string aggregators use to detect new items; enclosure needs url, length and type. Atom, RFC 4287 (https://www.rfc-editor.org/rfc/rfc4287): each entry needs id, title and updated; entries with the same id are the same entry, and identical ids can be spoofed, so Plaza should check the publisher signature. Questions: (1) is a feed a folder of entry files with the XML feed as a rebuildable projection (docs/research/ui-platform-observability-and-file-first-apps.md); (2) how a subscriber learns of new entries, by folder sync events or a stream (pf-glkg); (3) how publishing to non-Plaza readers works without making hosting an authority (pf-dymz); (4) how podcast-style enclosures map to on-demand folders (REQ-RMT-001). Analysis: sync already gives the push half of RSS, so the new work is likely an entry-file convention and a reader projection, not a protocol. Links: pf-dymz, pf-glkg, pf-dynq (closed), pf-cwxr.

## Acceptance Criteria

A cited research concept proposes an entry-file layout, the subscribe and publish flow and the RSS or Atom import and export boundary, and says whether a new requirement is needed


## Notes

**2026-12-30T00:26:48Z**

No requirement covers this yet; the research may propose fluid requirements. It depends on dft-w9a0, the WebDAV mapping.
