#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only
# /// script
# requires-python = ">=3.11"
# dependencies = ["pyyaml>=6,<7"]
# ///
"""Deterministic conformance checker for Open Knowledge Format (OKF) v0.3.

Implements the §11.1 conformance rules:
  1. Each frontmatter block in a `.md` file under the bundle root parses as a
     YAML 1.2 mapping (§4).
  2. Each reserved file (`index.md`, `log.md`) agrees with §8 and §9 when
     present.

Everything else in the spec is consumer guidance, so it is reported as a
warning and never fails the run unless `--strict` is given. In particular:
  - a `.md` file without frontmatter, or without a non-empty `type`, is not a
    concept (§3.2) and does not make the bundle non-conformant (§11.1);
  - broken links are tolerated (§6.1: "it can be knowledge that nobody has
    written yet");
  - unknown `type` values, extension keys, and missing optional families are
    never rejected (§11.2).

File handling follows §3.2: dot-paths are not part of the bundle, non-`.md`
files are assets, and symbolic links that go outside the bundle root are never
followed.

Run:  uv run scripts/okf_validate.py <bundle-dir>
        [--strict | --max-warnings N] [--json]
"""
from __future__ import annotations

import argparse
import json
import os
import re
import sys
from dataclasses import dataclass, field
from datetime import date, datetime
from pathlib import Path

import yaml

OKF_VERSION = "0.3"
RESERVED = {"index.md", "log.md"}
STATUS_VALUES = {"draft", "stable", "deprecated"}
# Bundle-root index.md frontmatter keys, §8.1. Extension keys (`x-...`) are
# also permitted there and are exempted below.
ROOT_INDEX_KEYS = {"okf_version", "title", "description", "license"}
# RFC 3339, in the two forms §5 admits: a date-time with an offset, or a
# full-date (which means the start of that day in UTC). A date-time *without*
# an offset is invalid (§13.2), so the offset is mandatory here.
DATE_ONLY = re.compile(r"^\d{4}-\d{2}-\d{2}$")
DATE_TIME = re.compile(
    r"^\d{4}-\d{2}-\d{2}[Tt]\d{2}:\d{2}(?::\d{2}(?:\.\d+)?)?"
    r"(?:[Zz]|[+-]\d{2}:?\d{2})$")
URI_SCHEME = re.compile(r"^[a-z][a-z0-9+.-]*://")
# §7 gives two actor shapes. The spec's own examples show the `<scheme>:<id>`
# family is open (it defines `human:`, `team:`, `process:` and says consumers
# MUST accept other schemes), so this is deliberately not a whitelist. It
# catches the one failure that is silent and costly: a near-miss of `human:`,
# which §5.3 keys trust tiers off. `human/dana` or `Human:dana` reads as an
# agent and downgrades the tier with no other symptom.
ACTOR_SHAPE = re.compile(r"^(?:[^\s:/]+:\S+|\S+/\S+)$")
# Anything that opens with human/process in any case. The lookahead keeps
# `humanoid_agent/v1` out: only a non-identifier boundary makes it a near-miss.
ACTOR_HUMANISH = re.compile(r"^(?:human|process)(?![A-Za-z0-9_])", re.IGNORECASE)
FENCE_RUN = re.compile(r"^ {0,3}(`{3,}|~{3,})")
CODE_SPAN = re.compile(r"(?<!`)(`+)(?!`)((?:(?!\n[ \t]*\n).)+?)(?<!`)\1(?!`)", re.DOTALL)
# markdown inline link target capture: [text](target) - ignores images ![...]
LINK = re.compile(r"(?<!\!)\[[^\]]*\]\(([^)\s]+)(?:\s+\"[^\"]*\")?\)")
# a footnote *reference* in the body; the definition line `[^id]: ...` matches
# too, which is harmless - both carry the same label, the join key into
# `sources` (§5.1).
FOOTNOTE = re.compile(r"\[\^([^\]\s]+)\]")
LOG_DATE_HEADING = re.compile(r"^##[ \t]+(.+?)[ \t]*$")


class _DuplicateKeyError(Exception):
    def __init__(self, key: object) -> None:
        super().__init__(f"duplicate key {key!r}")


def _construct_mapping_no_dup(loader: yaml.SafeLoader, node: yaml.MappingNode) -> dict:
    mapping: dict = {}
    for key_node, value_node in node.value:
        key = loader.construct_object(key_node)
        if key in mapping:
            raise _DuplicateKeyError(key)
        mapping[key] = loader.construct_object(value_node)
    return mapping


class _NoDupLoader(yaml.SafeLoader):
    pass


_NoDupLoader.add_constructor(
    yaml.resolver.BaseResolver.DEFAULT_MAPPING_TAG, _construct_mapping_no_dup)


@dataclass
class Report:
    errors: list[str] = field(default_factory=list)
    warnings: list[str] = field(default_factory=list)
    concepts: int = 0
    non_concepts: int = 0
    indexes: int = 0
    logs: int = 0
    assets: int = 0

    def err(self, rel: str, msg: str) -> None:
        self.errors.append(f"{rel}: {msg}")

    def warn(self, rel: str, msg: str) -> None:
        self.warnings.append(f"{rel}: {msg}")


def split_frontmatter(text: str) -> tuple[str | None, str]:
    """Return (raw_yaml, body). raw_yaml is None when no frontmatter block.

    The delimiters must be lines that are exactly `---` (§4); trailing
    whitespace and CRLF line endings are tolerated, leading whitespace is not.
    An unterminated block is treated as absent.
    """
    if not text.startswith("---"):
        return None, text
    lines = text.splitlines(keepends=True)
    if lines[0].rstrip() != "---":
        return None, text
    for i in range(1, len(lines)):
        if lines[i].rstrip() == "---":
            return "".join(lines[1:i]), "".join(lines[i + 1:])
    return None, text  # unterminated block → treated as absent


def _read_text(path: Path, rel: str, report: Report) -> str | None:
    """Read a bundle file, reporting (not raising) on a bad file.

    A binary or non-UTF-8 `.md` file must fail as a per-file error, not crash
    the whole validation run.
    """
    try:
        return path.read_text(encoding="utf-8").lstrip("\ufeff")
    except (UnicodeDecodeError, OSError) as exc:
        report.err(rel, f"cannot read file: {exc}")
        return None


def _is_instant(value: object) -> bool:
    """§5 - one of the two admitted forms: a date-time with an offset, or a
    full-date. YAML-native date/datetime values are admitted by rule (§5)."""
    if isinstance(value, (date, datetime)):
        return True
    s = str(value).strip()
    return bool(DATE_ONLY.match(s) or DATE_TIME.match(s))


def check_instant(value: object, where: str, rel: str, report: Report) -> None:
    if value is None:
        return
    if not _is_instant(value):
        report.warn(rel, f"§5 `{where}` `{value}` is not an RFC 3339 date-time "
                         f"with offset or a full-date")


def check_actor(value: object, where: str, rel: str, report: Report) -> None:
    """§7 - the actor convention shared by `generated.by`, `verified[].by` and
    `sources[].author`."""
    actor = str(value).strip()
    if not actor:
        return
    if ACTOR_HUMANISH.match(actor) and not actor.startswith(("human:", "process:")):
        report.warn(rel, f"§7 `{where}` `{actor}` is a near-miss of "
                         f"`human:`/`process:` - §5.3 keys trust tiers off that exact "
                         f"lowercase prefix, so this silently reads as an agent")
    elif not ACTOR_SHAPE.match(actor):
        report.warn(rel, f"§7 `{where}` `{actor}` matches no actor shape "
                         f"(`<producer>/<version>` or `<scheme>:<id>`)")


def _looks_like_path(value: str) -> bool:
    """§5.1 / §6 - a `sources[].resource` may be a scope descriptor that a
    consumer cannot follow. A path that contains a space (or non-ASCII) MUST be
    percent-encoded (§6 identifiers are URI references), so a value with
    literal spaces or non-ASCII characters is a descriptor, not a path."""
    return all(0x20 < ord(c) < 0x7F for c in value) and " " not in value


def check_path_field(value: object, where: str, rel: str, path: Path, bundle: Path,
                     declared: str | None, report: Report) -> None:
    """§6.2 - path fields resolve per §6. A target that resolves inside the
    bundle but does not exist is warned about (a pointer that rots: the concept
    keeps validating while the file it names moves). A target outside the
    bundle root is external and MUST NOT be read from the local FS, so it is
    skipped. §12.1 fallback: for bundles declaring ≤ 0.2 (or no version), a
    value without a leading `/` may also resolve from the bundle root."""
    t = str(value).strip()
    if not t:
        return
    if URI_SCHEME.match(t) or t.startswith("mailto:"):
        return  # absolute URL - external
    if not _looks_like_path(t):
        return  # scope descriptor (§5.1), not a path
    candidates = [bundle / t.lstrip("/")] if t.startswith("/") else [path.parent / t]
    if not t.startswith("/") and (declared is None or declared < OKF_VERSION):
        candidates.append(bundle / t)
    for cand in candidates:
        try:
            inside = cand.resolve().is_relative_to(bundle.resolve())
        except OSError:
            continue
        if inside:
            if not cand.exists():
                report.warn(rel, f"§6.2 `{where}` points at `{t}`, which does not "
                                 f"exist in the bundle")
            return
    # resolves outside the bundle root - external, do not touch the local FS


def check_window(window: object, where: str, rel: str, report: Report) -> None:
    """§5.1 - a `usage_window` is a `{from, to}` pair of RFC 3339 values."""
    if window is None:
        return
    if not isinstance(window, dict):
        report.warn(rel, f"§5.1 `{where}` `usage_window` must be a `{{from, to}}` mapping")
        return
    for bound in ("from", "to"):
        value = window.get(bound)
        if value is None:
            report.warn(rel, f"§5.1 `{where}` `usage_window` is missing `{bound}`")
        elif not _is_instant(value):
            report.warn(rel, f"§5.1 `{where}` `usage_window.{bound}` `{value}` "
                             f"is not an RFC 3339 value")


def check_generated(meta: dict, rel: str, report: Report) -> None:
    """§5.2 - `generated`. Absence is meaningful (unverified) and fine."""
    gen = meta.get("generated")
    if gen is None or gen == "" or gen == []:
        return  # absent (§11.2 rule 1)
    if not isinstance(gen, dict):
        report.warn(rel, "§5.2 `generated` must be a `{by, at}` mapping")
        return
    by = gen.get("by")
    if by is None or str(by).strip() == "":
        report.warn(rel, "§5.2 `generated.by` is required within `generated`")
    else:
        check_actor(by, "generated.by", rel, report)
    check_instant(gen.get("at"), "generated.at", rel, report)


def check_verified(meta: dict, rel: str, report: Report) -> None:
    """§5.2 - `verified`. Both `by` and `at` are REQUIRED in an event;
    consumers ignore an event missing either (§11.2 rule 3). A bare mapping is
    one event (§5.2)."""
    ver = meta.get("verified")
    if ver is None or ver == "" or ver == []:
        return
    entries = [ver] if isinstance(ver, dict) else ver
    if not isinstance(entries, list):
        report.warn(rel, "§5.2 `verified` must be a `{by, at}` mapping or a list of them")
        return
    for i, entry in enumerate(entries):
        if not isinstance(entry, dict):
            report.warn(rel, f"§5.2 `verified[{i}]` must be a `{by, at}` mapping")
            continue
        by = entry.get("by")
        if by is None or str(by).strip() == "":
            report.warn(rel, f"§5.2 `verified[{i}]` is missing the required `by` "
                             f"(consumers ignore such an event)")
        else:
            check_actor(by, f"verified[{i}].by", rel, report)
        if entry.get("at") is None:
            report.warn(rel, f"§5.2 `verified[{i}]` is missing the required `at` "
                             f"(consumers ignore such an event)")
        else:
            check_instant(entry["at"], f"verified[{i}].at", rel, report)


def check_sources(meta: dict, body: str, rel: str, path: Path, bundle: Path,
                  declared: str | None, report: Report) -> None:
    """§5.1 - the `sources` provenance family and its footnote join keys."""
    srcs = meta.get("sources")
    if srcs is None or srcs == "" or srcs == []:
        return
    entries = [srcs] if isinstance(srcs, dict) else srcs
    if not isinstance(entries, list):
        report.warn(rel, "§5.1 `sources` must be a list of entries")
        return
    ids: set[str] = set()
    for i, src in enumerate(entries):
        if not isinstance(src, dict):
            report.warn(rel, f"§5.1 `sources[{i}]` must be a mapping")
            continue
        resource = src.get("resource")
        if resource is None or str(resource).strip() == "":
            report.warn(rel, f"§5.1 `sources[{i}]` is missing the required `resource`")
        else:
            check_path_field(resource, f"sources[{i}].resource", rel, path, bundle,
                             declared, report)
        if "id" in src and src["id"] is not None:
            ids.add(str(src["id"]))
        if src.get("author") is not None:
            check_actor(src["author"], f"sources[{i}].author", rel, report)
        last_mod = src.get("last_modified")
        if last_mod is not None and not _is_instant(last_mod):
            report.warn(rel, f"§5.1 `sources[{i}].last_modified` `{last_mod}` "
                             f"is not an RFC 3339 value")
        # §5.1 - a `usage_count` is framed by a `usage_window`, written once as a
        # sibling of `sources` or overridden on the entry. Without one the count
        # is a number with no units.
        window = src.get("usage_window", meta.get("usage_window"))
        if src.get("usage_count") is not None and window is None:
            report.warn(rel, f"§5.1 `sources[{i}].usage_count` has no `usage_window` "
                             f"framing it (a sibling of `sources`, or on the entry)")
        check_window(window, f"sources[{i}]", rel, report)
    # Attribution joins on the label, not on position (§5.1) - a footnote whose
    # label names no source silently attributes a claim to nothing.
    for label in sorted(set(FOOTNOTE.findall(strip_code(body))) - ids):
        report.warn(rel, f"§5.1 footnote `[^{label}]` matches no `sources[].id`")


def check_lifecycle(meta: dict, path: Path, bundle: Path, declared: str | None,
                    rel: str, report: Report) -> None:
    """§5.4 / §5.5 - `status`, `superseded_by`, `stale_after`."""
    status = meta.get("status")
    if status is not None and status not in STATUS_VALUES:
        report.warn(rel, f"§5.4 unknown `status` `{status}` (expected "
                         f"{'|'.join(sorted(STATUS_VALUES))}); it is not `stable` "
                         f"and is not rejected (§11.2)")
    sup = meta.get("superseded_by")
    if sup is not None and str(sup).strip() != "":
        if status != "deprecated":
            report.warn(rel, "§5.4 `superseded_by` has a meaning only with "
                             f"`status: deprecated` (found {status!r})")
        check_path_field(sup, "superseded_by", rel, path, bundle, declared, report)
    stale = meta.get("stale_after")
    if stale is not None and stale != "" and stale != [] and not _is_instant(stale):
        report.warn(rel, f"§5.5 `stale_after` `{stale}` is not an RFC 3339 value; "
                         f"a consumer MUST NOT treat it as fresh")


def check_tags(meta: dict, rel: str, report: Report) -> None:
    """§4.1 / §11.2 rule 2 - a scalar `tags` value is one tag; a list of
    strings is normal."""
    tags = meta.get("tags")
    if tags is None or tags == "" or tags == []:
        return
    if isinstance(tags, str):
        return
    if isinstance(tags, list):
        if not all(isinstance(t, str) for t in tags):
            report.warn(rel, "§4.1 `tags` entries must be strings")
        return
    report.warn(rel, "§4.1 `tags` must be a string or a list of strings")


def check_attested(meta: dict, path: Path, bundle: Path, declared: str | None,
                   rel: str, report: Report) -> None:
    """§10.2 / §10.3 - the Attested Computation contract."""
    if not str(meta.get("runtime", "")).strip():
        report.warn(rel, "§10.2 `runtime` is REQUIRED for an Attested Computation "
                         "concept")
    attester = meta.get("attester")
    if attester is None:
        report.warn(rel, "§10.2 no `attester`: consumers MUST NOT show a value as "
                         "attested without one")
    params = meta.get("parameters")
    if params is not None and params != "" and params != []:
        entries = [params] if isinstance(params, dict) else params
        if isinstance(entries, list):
            for i, p in enumerate(entries):
                if not isinstance(p, dict):
                    report.warn(rel, f"§10.2 `parameters[{i}]` must be a "
                                     f"`{{name, type, required}}` mapping")
                    continue
                if p.get("name") is None or p.get("type") is None:
                    report.warn(rel, f"§10.2 `parameters[{i}]` is missing the "
                                     f"required `name` or `type`")
        elif not isinstance(params, (str, int, float, bool)):
            report.warn(rel, "§10.2 `parameters` must be a list of entries")
    check_path_field(meta.get("computation"), "computation", rel, path, bundle,
                     declared, report)
    for key in ("executor", "attester"):
        block = meta.get(key)
        if isinstance(block, dict) and block.get("resource") is not None:
            check_path_field(block["resource"], f"{key}.resource", rel, path,
                             bundle, declared, report)


def strip_code(body: str) -> str:
    """The body with fenced blocks and inline code spans removed.

    A regex class such as `[^#?/]` in a code span or fence is code, not a
    footnote reference, so it must not join against `sources[].id`.
    """
    kept: list[str] = []
    fence = ""
    for line in body.splitlines():
        m = FENCE_RUN.match(line)
        if fence:
            if m and m.group(1)[0] == fence[0] and len(m.group(1)) >= len(fence) \
                    and not line[m.end():].strip():
                fence = ""
            continue
        if m and not (m.group(1)[0] == "`" and "`" in line[m.end():]):
            fence = m.group(1)
            continue
        kept.append(line)
    return CODE_SPAN.sub("", "\n".join(kept))


def check_concept_file(path: Path, rel: str, bundle: Path, declared: str | None,
                       report: Report) -> None:
    """A non-reserved `.md` file. It is a concept when it has a frontmatter
    mapping with a non-empty `type` (§3.2); otherwise it is not a concept and
    the bundle stays conformant (§11.1), with a warning."""
    text = _read_text(path, rel, report)
    if text is None:
        return
    raw, body = split_frontmatter(text)
    if raw is None:
        report.warn(rel, "§3.2 no frontmatter block: not a concept (bundle stays "
                         "conformant; add frontmatter with a `type` to make one)")
        report.non_concepts += 1
        return
    try:
        meta = yaml.safe_load(raw)
    except yaml.YAMLError as exc:
        report.err(rel, f"§11.1 frontmatter block does not parse as YAML: "
                        f"{exc}".replace("\n", " "))
        return
    if not isinstance(meta, dict):
        report.err(rel, "§11.1 frontmatter block does not parse as a YAML mapping")
        return
    # §4: producers MUST NOT write duplicate keys; consumers MAY reject. We
    # keep the value and warn (the block still parses as a mapping, so the
    # bundle stays conformant).
    try:
        yaml.load(raw, Loader=_NoDupLoader)
    except _DuplicateKeyError as exc:
        report.warn(rel, f"§4 duplicate frontmatter key: {exc}")
    except yaml.YAMLError:
        pass  # already reported above as an error
    type_val = meta.get("type")
    if not (isinstance(type_val, str) and type_val.strip()):
        report.warn(rel, "§3.2 frontmatter has no non-empty `type`: not a concept "
                         "(bundle stays conformant)")
        report.non_concepts += 1
        return
    report.concepts += 1
    check_generated(meta, rel, report)
    check_verified(meta, rel, report)
    check_sources(meta, body, rel, path, bundle, declared, report)
    check_lifecycle(meta, path, bundle, declared, rel, report)
    check_tags(meta, rel, report)
    if meta.get("resource") is not None and str(meta.get("resource")).strip():
        check_path_field(meta["resource"], "resource", rel, path, bundle,
                         declared, report)
    if type_val.strip() == "Attested Computation":
        check_attested(meta, path, bundle, declared, rel, report)


def check_index(path: Path, rel: str, is_root: bool, report: Report) -> None:
    """§8 / §8.1 - reserved file. A subdirectory index has no frontmatter; the
    bundle-root index MAY carry `okf_version`, `title`, `description`,
    `license`, plus extension keys."""
    report.indexes += 1
    text = _read_text(path, rel, report)
    if text is None:
        return
    raw, _ = split_frontmatter(text)
    if raw is None:
        return
    if not is_root:
        report.err(rel, "§8 a subdirectory `index.md` has no frontmatter")
        return
    try:
        meta = yaml.safe_load(raw)
    except yaml.YAMLError as exc:
        report.err(rel, f"§11.1 root `index.md` frontmatter does not parse as YAML: "
                        f"{exc}".replace("\n", " "))
        return
    if not isinstance(meta, dict):
        report.err(rel, "§11.1 root `index.md` frontmatter must be a YAML mapping")
        return
    extra = set(meta) - ROOT_INDEX_KEYS - {k for k in meta if str(k).startswith("x-")}
    if extra:
        report.warn(rel, f"§8.1 root `index.md` frontmatter may carry "
                         f"`{', '.join(sorted(ROOT_INDEX_KEYS))}` plus extension "
                         f"keys (found {sorted(str(k) for k in extra)}; unknown keys "
                         f"are tolerated, §11.2)")
    declared = meta.get("okf_version")
    if declared is not None:
        if not isinstance(declared, str):
            report.warn(rel, f"§8.1 `okf_version` should be a quoted string (found "
                             f"{declared!r})")
        elif str(declared) != OKF_VERSION:
            report.warn(rel, f"§12 bundle declares `okf_version: \"{declared}\"`; "
                             f"checked against v{OKF_VERSION}")


def check_log(path: Path, rel: str, report: Report) -> None:
    """§9 - reserved file. No frontmatter; date headings MUST be
    `YYYY-MM-DD`, newest date first."""
    report.logs += 1
    text = _read_text(path, rel, report)
    if text is None:
        return
    raw, _ = split_frontmatter(text)
    if raw is not None:
        report.err(rel, "§9 `log.md` has no frontmatter")
    dates: list[str] = []
    for line in text.splitlines():
        m = LOG_DATE_HEADING.match(line)
        if not m:
            continue
        heading = m.group(1)
        if not DATE_ONLY.match(heading):
            report.err(rel, f"§9 date heading `{heading}` is not ISO 8601 YYYY-MM-DD")
            continue
        dates.append(heading)
    for earlier, later in zip(dates, dates[1:]):
        if earlier < later:
            report.err(rel, f"§9 log dates must be newest first "
                            f"(`{later}` follows `{earlier}`)")
            break


def collect_bundle_files(bundle: Path) -> tuple[list[Path], int]:
    """The bundle's `.md` files, per §3.2: dot-paths are not part of the
    bundle, symbolic links that go outside the bundle root are never followed,
    and non-`.md` files are assets (counted, not validated)."""
    md_files: list[Path] = []
    assets = 0
    root_resolved = bundle.resolve()
    for dirpath, dirnames, filenames in os.walk(bundle, followlinks=False):
        # Prune dot-directories in place so os.walk does not descend into them.
        dirnames[:] = sorted(d for d in dirnames if not d.startswith("."))
        for name in filenames:
            if name.startswith("."):
                continue
            p = Path(dirpath) / name
            if p.is_symlink():
                try:
                    if not p.resolve().is_relative_to(root_resolved):
                        continue  # outside the bundle root: MUST NOT follow (§3.2)
                except OSError:
                    continue
            if not p.is_file():
                continue
            if name.endswith(".md"):
                md_files.append(p)
            else:
                assets += 1
    return sorted(md_files), assets


def check_links(bundle: Path, md_files: list[Path], report: Report) -> None:
    """Broken bundle-internal links are warnings only (§6.1: consumers MUST
    accept broken links). Both in-bundle forms resolve (§6): a leading `/` from
    the bundle root, anything else from the file's directory."""
    existing = {p.relative_to(bundle).as_posix() for p in md_files}
    for path in md_files:
        rel = path.relative_to(bundle).as_posix()
        try:
            text = path.read_text(encoding="utf-8")
        except (UnicodeDecodeError, OSError):
            continue  # already reported by the per-file check
        in_fence = False
        for line in text.splitlines():
            if FENCE_RUN.match(line):
                in_fence = not in_fence
                continue
            if in_fence:
                continue
            for target in LINK.findall(line):
                t = target.split("#", 1)[0]
                if not t or t.endswith("/"):
                    continue
                if URI_SCHEME.match(t) or t.startswith("mailto:"):
                    continue  # external
                if not t.endswith(".md"):
                    continue  # an asset or directory: valid, not a concept
                resolved = t.lstrip("/") if t.startswith("/") else None
                if resolved is None:
                    cand = (path.parent / t).resolve()
                    try:
                        if not cand.is_relative_to(bundle.resolve()):
                            continue  # external
                        resolved = cand.relative_to(bundle.resolve()).as_posix()
                    except OSError:
                        continue
                if resolved not in existing:
                    report.warn(rel, f"§6.1 cross-link target not found: `{target}` "
                                    f"(tolerated under §6.1)")


def declared_version(bundle: Path) -> str | None:
    """The `okf_version` declared in the bundle-root `index.md`, if any (§12)."""
    idx = bundle / "index.md"
    try:
        text = idx.read_text(encoding="utf-8").lstrip("\ufeff")
    except (UnicodeDecodeError, OSError):
        return None
    raw, _ = split_frontmatter(text)
    if raw is None:
        return None
    try:
        meta = yaml.safe_load(raw)
    except yaml.YAMLError:
        return None
    if isinstance(meta, dict) and meta.get("okf_version") is not None:
        return str(meta["okf_version"])
    return None


def validate(bundle: Path) -> Report:
    report = Report()
    declared = declared_version(bundle)
    md_files, assets = collect_bundle_files(bundle)
    report.assets = assets
    for path in md_files:
        rel = path.relative_to(bundle).as_posix()
        name = path.name
        if name == "index.md":
            check_index(path, rel, is_root=(path.parent == bundle), report=report)
        elif name == "log.md":
            check_log(path, rel, report)
        else:
            check_concept_file(path, rel, bundle, declared, report)
    check_links(bundle, md_files, report)
    return report


def _force_utf8_stdio() -> None:
    """Ensure stdout/stderr can emit the ✓/✗ glyphs this tool prints.

    Windows consoles default to cp1252, which raises UnicodeEncodeError on
    those characters and crashes an otherwise-successful run. Reconfiguring to
    UTF-8 (Python ≥3.7) fixes it; `errors="replace"` is a belt-and-suspenders
    fallback for any stream that still cannot encode a glyph.
    """
    for stream in (sys.stdout, sys.stderr):
        reconfigure = getattr(stream, "reconfigure", None)
        if reconfigure is not None:
            try:
                reconfigure(encoding="utf-8", errors="replace")
            except (ValueError, OSError):
                pass


def main() -> int:
    _force_utf8_stdio()
    ap = argparse.ArgumentParser(description=f"Validate an OKF v{OKF_VERSION} bundle.")
    ap.add_argument("bundle", type=Path, help="path to the bundle directory")
    ap.add_argument("--strict", action="store_true", help="treat warnings as errors")
    ap.add_argument("--max-warnings", type=int, default=None, metavar="N",
                    help="fail if warnings exceed N (--strict is the N=0 case)")
    ap.add_argument("--json", action="store_true", help="emit a JSON report")
    args = ap.parse_args()

    if not args.bundle.is_dir():
        print(f"error: {args.bundle} is not a directory", file=sys.stderr)
        return 2

    r = validate(args.bundle)
    conformant = not r.errors
    max_warn = 0 if args.strict else args.max_warnings
    failed = bool(r.errors) or (max_warn is not None and len(r.warnings) > max_warn)

    if args.json:
        print(json.dumps({
            "bundle": str(args.bundle),
            "conformant": conformant,
            "passed": not failed,
            "counts": {
                "concepts": r.concepts,
                "non-concepts": r.non_concepts,
                "indexes": r.indexes,
                "logs": r.logs,
                "assets": r.assets,
            },
            "errors": r.errors,
            "warnings": r.warnings,
        }, indent=2))
        return 0 if not failed else 1

    print(f"OKF v{OKF_VERSION} conformance - {args.bundle}")
    print(f"  concepts: {r.concepts}   non-concepts: {r.non_concepts}   "
          f"index.md: {r.indexes}   log.md: {r.logs}   assets: {r.assets}")
    for e in r.errors:
        print(f"  \033[31m✗ ERROR\033[0m  {e}")
    for w in r.warnings:
        print(f"  \033[33m! warn \033[0m  {w}")
    if conformant and not r.warnings:
        print("  \033[32m✓ conformant - no issues\033[0m")
    elif conformant:
        print(f"  \033[32m✓ conformant\033[0m ({len(r.warnings)} warning(s))")
    else:
        print(f"  \033[31m✗ non-conformant\033[0m ({len(r.errors)} error(s))")
    return 0 if not failed else 1


if __name__ == "__main__":
    raise SystemExit(main())
