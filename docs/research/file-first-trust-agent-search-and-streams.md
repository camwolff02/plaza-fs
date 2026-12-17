---
type: Research Finding
title: "File-first data, local trust, agent context, and streams"
description: "How file-first ownership, friend-mediated trust, agent interoperability, discovery, and live streams refine Plaza's core-versus-extension boundary."
tags: [research, architecture, file-first, trust, agents, search, streams]
status: stable
generated: { by: codex/gpt-5, at: "2026-12-17T01:19:08Z" }
stale_after: "2027-06-17T01:19:08Z"
sources:
  - id: ango-file
    resource: https://stephango.com/file-over-app
    title: "File over app"
  - id: ango-colophon
    resource: https://stephango.com/about
    title: "About me"
  - id: did-core
    resource: https://www.w3.org/TR/did/
    title: "Decentralized Identifiers (DIDs) v1.0"
  - id: openai-skydive
    resource: https://openai.com/index/meet-skydive/
    title: "Meet Skydive"
  - id: openai-astra
    resource: https://openai.com/index/introducing-gpt-6-3-astra/
    title: "Introducing GPT-6.3 Astra"
  - id: openai-ive
    resource: https://openai.com/sam-and-jony/
    title: "A letter from Sam & Jony"
  - id: interoperable-context
    resource: https://interoperable-context.org/letter
    title: "Interoperable Context"
  - id: mcp-spec
    resource: https://modelcontextprotocol.io/specification/2025-11-25
    title: "Model Context Protocol Specification"
  - id: firecrawl-alexandria
    resource: https://www.firecrawl.dev/blog/introducing-alexandria-series-b
    title: "Introducing Alexandria and our $75M Series B"
  - id: moqt
    resource: https://datatracker.ietf.org/doc/html/draft-ietf-moq-transport
    title: "Media over QUIC Transport"
  - id: moq-charter
    resource: https://datatracker.ietf.org/wg/moq/about/
    title: "Media Over QUIC Working Group"
  - id: mcap
    resource: https://github.com/foxglove/mcap/blob/main/website/docs/spec/index.md
    title: "MCAP Format Specification"
  - id: ipfs-dht
    resource: https://specs.ipfs.tech/routing/kad-dht/
    title: "IPFS Kademlia DHT Specification"
  - id: p2p-architecture
    resource: https://www.rfc-editor.org/info/rfc5694
    title: "Peer-to-Peer (P2P) Architecture: Definition, Taxonomies, Examples, and Applicability"
---

# Summary

Steph Ango describes "file over app" as making durable digital artifacts into files a user
can control and retrieve with readable formats, instead of making an application the lasting
home of the data.[^ango-file] His own site is authored in plain-text Obsidian files, compiled
with Jekyll, and hosted through Netlify.[^ango-colophon]

OpenAI describes Skydive as a computer-use interface, and GPT-6.3 Astra as supporting native
audio and video input plus persistent work across tool calls.[^openai-skydive][^openai-astra]
The Interoperable Context initiative names knowledge bases, skills, instructions, and artifacts
as context that should move between AI tools, while leaving conversation history, memory,
personalization, and internal state outside that portability goal.[^interoperable-context]

MOQT remains an Internet-Draft for publish-subscribe delivery over QUIC or WebTransport, and
its working group does not define discovery or signaling.[^moqt][^moq-charter] MCAP is a
durable container for timestamped publish-subscribe messages that may carry optional summary
and index sections.[^mcap]

Analysis: Plaza should be a durable, encrypted, user-controlled artifact layer, not a universal
application, social graph, search engine, agent runtime, or media stack. The present file,
manifest, grant, epoch, replica, receipt, and transport primitives remain the core. Typed
records, publishing, agent access, discovery, and streams belong above it as independently
replaceable extensions.

# File-first artifacts and publishing

Ango's philosophy treats the artifact as more durable than the application that edits it and
asks tool makers to preserve user ownership of data.[^ango-file] A personal publishing workflow
can be a file-to-site transformation rather than a property of a storage provider, as shown by
his files compiled to static pages.[^ango-colophon]

Analysis: Plaza should preserve opaque bytes, stable paths, immutable versions, portable
manifests, and explicit export. A frontend may add schemas or indexes, but it must leave a user
with usable files and documented metadata independent of that frontend. Publishing should be an
opt-in transformation over a selected readable collection, with a separately chosen destination:
self-hosting, a friend's relay, a static host, or another deployment. Hosting, domains,
templates, and search ranking must not be authority-bearing Plaza primitives.

# Friends, identity, and trust

DID Core defines decentralized identifiers and documents for verification methods and services,
without requiring a centralized registry.[^did-core]

Analysis: The user's "internet of friends" vision is a product value, not evidence for a
global trust score. Plaza's existing signed identities and scoped grants should remain
authorization facts. A later optional typed `attestation` record could let one identity make a
signed, scoped, expiring statement about another key. Each client would decide locally whether
to use those statements for contact display, invitation warnings, or discovery. Plaza must not
equate an attestation with read/write authority, impose a DID method, rank people globally, or
silently publish the social graph. The supplied XKCD comic and its quoted dialogue are useful
product inspiration, but are not technical evidence or a protocol specification.

# Agents and interoperable context

Skydive accepts spoken or typed direction and can operate a desktop computer, while its safety
material describes user interruption and confirmation around some consequential actions.[^openai-skydive]
OpenAI's Astra announcement describes direct audio and video inputs and a persistent mode, but
does not disclose enough implementation detail to establish claims about hidden encoders or a
private multimodal reasoning stream.[^openai-astra] OpenAI confirmed its hardware-development
team with Jony Ive's io team, but its announcement does not establish a camera smart-speaker
product, capabilities, or release date.[^openai-ive]

The Interoperable Context letter is a collaboration among OpenAI, Notion, Microsoft, and NVIDIA,
and identifies MCP, AGENTS.md, Agent Skills, and Agent Plugins as foundations, but it does not
publish a wire specification, version, governance process, or delivery timeline.[^interoperable-context]
MCP specifies a JSON-RPC architecture with hosts, clients, servers, resources, prompts, tools,
and capability negotiation, while placing consent and access-control responsibilities on
implementations.[^mcp-spec]

Analysis: Plaza should make selected durable artifacts portable agent context: instructions,
skills, documents, datasets, project state, and signed handoffs. An optional local-only MCP
adapter can expose capability-scoped handles to those artifacts and record agent actions. It
must require explicit delegation and preserve grant revocation and auditability. Ephemeral model
memory, provider-side conversation history, screen capture, microphone input, and live media
must remain distinct from Plaza data unless a user explicitly records them through a separate
extension. Plaza should not make a remote agent platform, an external context standard, or a
vendor's data-retention promise part of its trust boundary.

# Search, discovery, and data providers

Firecrawl describes Alexandria as a service combining data providers, custom connectors,
Firecrawl indexes, and the live web for agent access.[^firecrawl-alexandria] The IPFS Kademlia
DHT specification uses provider records to associate a content identifier with peer identities
that advertise availability.[^ipfs-dht] RFC 5694 treats enrollment, peer discovery, and data
indexing as distinct P2P functions.[^p2p-architecture]

Analysis: Alexandria is inspiration for explicit provider and capability descriptions, not a
Plaza dependency or a decentralized discovery design. Plaza should start with local search over
data a user can decrypt. Direct friend sharing remains invitation based. A future extension may
exchange signed index advertisements only among chosen peers. Any relay or wider DHT advertisement
must be opt-in, scope-limited, and threat-modeled because availability, timing, and relationship
metadata can reveal sensitive information. Crawling, public-web ingestion, ranking, vector
indexes, and external data contracts are rebuildable application projections, never authoritative
file-system state.

# Streams, devices, and recordings

MOQT defines a publish-subscribe transport that can use QUIC streams, datagrams, priorities,
and partial reliability, and is intended to be media agnostic.[^moqt] Its charter explicitly
excludes discovery and signaling from the protocol's scope.[^moq-charter] MCAP stores
timestamped pub-sub messages with arbitrary serialization and can include indexes for efficient
access.[^mcap]

Analysis: A live stream is not simply a rapidly changing file. Plaza should eventually offer a
separate capability-scoped stream extension with a signed publisher, scope, typed tracks or
topics, lifetime policy (`ephemeral`, `buffered`, or `recorded`), and transport profile. Recording
is a transformation from stream to ordinary encrypted files, with MCAP an early general-purpose
candidate. Playback, transcoding, mixing, codecs, camera drivers, robotics actuators, and device
semantics are plug-in runtimes, not trusted file-system behavior. MoQT merits an adapter spike
only after stable Iroh peer sessions exist; it cannot solve friend discovery or authorization by
itself.

# Concrete follow-up

Analysis: This finding produces five deliberately separate items: portable export and
publish transforms (`pf-dymz`); a privacy and threat-model study for locally evaluated trust
attestations (`pf-cwxr`); a local capability-scoped agent-context adapter (`pf-q7i0`); a stream
extension contract (`pf-glkg`); and privacy-preserving trusted-network discovery research
(`pf-3zq6`). These remain unscheduled behind the current transport and CLI work. The stream
runtime and consumer applications may ultimately belong in the broader `plaza` project rather
than the narrowly scoped `plaza-fs` repository.

# See also

* [A decentralized programmable data layer](decentralized-programmable-data-layer.md) - typed
  documents, agent workspaces, and rebuildable projections.
* [Capability governance and future-access revocation](capability-governance-and-revocation.md)
  - the existing scoped-authority and epoch boundary.
* [Decentralized transport comparison](decentralized-transport-comparison.md) - the existing
  Iroh baseline and replaceable transport adapter.

[^ango-file]: [File over app](https://stephango.com/file-over-app)
[^ango-colophon]: [About me](https://stephango.com/about)
[^did-core]: [Decentralized Identifiers (DIDs) v1.0](https://www.w3.org/TR/did/)
[^openai-skydive]: [Meet Skydive](https://openai.com/index/meet-skydive/)
[^openai-astra]: [Introducing GPT-6.3 Astra](https://openai.com/index/introducing-gpt-6-3-astra/)
[^openai-ive]: [A letter from Sam & Jony](https://openai.com/sam-and-jony/)
[^interoperable-context]: [Interoperable Context](https://interoperable-context.org/letter)
[^mcp-spec]: [Model Context Protocol Specification](https://modelcontextprotocol.io/specification/2025-11-25)
[^firecrawl-alexandria]: [Introducing Alexandria and our $75M Series B](https://www.firecrawl.dev/blog/introducing-alexandria-series-b)
[^moqt]: [Media over QUIC Transport](https://datatracker.ietf.org/doc/html/draft-ietf-moq-transport)
[^moq-charter]: [Media Over QUIC Working Group](https://datatracker.ietf.org/wg/moq/about/)
[^mcap]: [MCAP Format Specification](https://github.com/foxglove/mcap/blob/main/website/docs/spec/index.md)
[^ipfs-dht]: [IPFS Kademlia DHT Specification](https://specs.ipfs.tech/routing/kad-dht/)
[^p2p-architecture]: [Peer-to-Peer (P2P) Architecture: Definition, Taxonomies, Examples, and Applicability](https://www.rfc-editor.org/info/rfc5694)
