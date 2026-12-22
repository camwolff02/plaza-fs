<!-- SPDX-License-Identifier: CC-BY-4.0 -->
# Trust, freshness, and conflict rules

The exact rules for reading concepts out of the bundle and reporting how far a reader can
trust them. Source: OKF v0.3 `SPEC.md`, sections 5.3, 5.4, 5.5, 6, and 11.2.

## Trust tier

A `verified` event is **current** when its `at` is equal to or later than `generated.at`,
or when `generated` is absent. Compute the tier only from current events:

| Current `verified` events | Tier |
|---|---|
| none | `unverified` |
| only non-`human:` actors (`team:`, `process:`, agent forms) | `machine-confirmed` |
| at least one `human:<id>` | `human-reviewed` |

- Earlier events stay in the file as history. You may show them as "verified before the
  last change", but they do not raise the tier.
- A concept with no trust frontmatter at all is `unverified`, and it is still consumable.
  Never reject a concept for missing trust fields.
- Trust tiers are advisory signals, not access control.

## Freshness

- Stale when `now >= stale_after`. Stale means "must be re-checked", not "false".
- No `stale_after` means no known review date; do not present it as fresh.
- A `stale_after` you cannot parse is malformed: report it as such, never as fresh.
- An empty or null `stale_after` is the same as absent.

## Status

- `status` absent means `stable`.
- `deprecated` concepts are kept for links and history. Use one only when it is the best
  match, and point the reader at `superseded_by`.
- `draft` concepts are not yet reviewed; say so when you rely on one.
- A value outside `draft | stable | deprecated` is not `stable`: show the raw value.

## Conflicts

When two concepts state different things about the same subject:

- Report both, with each one's path, tier, and freshness. Do not silently pick one.
- A higher tier or a newer `generated.at` is a signal, not a verdict; say which one you
  would weigh more and why.
- A conflict that blocks a decision becomes a ticket, with both concepts linked.

## Paths and links

- Resolve a link or path field relative to the directory of the concept that contains it.
  A value with a URI scheme (`https:`) is an absolute URL.
- Never read a value that resolves outside the bundle root from the local file system.
- Broken links are possible in a conformant bundle; note them and move on.
- `index.md` and `log.md` are never concepts; do not attribute facts to them.

## What to report

For every concept you used or wrote, state:

1. Path (bundle-relative).
2. Trust tier (`unverified` / `machine-confirmed` / `human-reviewed`).
3. Freshness (`fresh`, `stale since <instant>`, or `no review date`).
4. Status (`stable` / `draft` / `deprecated`, and `superseded_by` when present).
5. The `sources` entries behind the claims you used.
