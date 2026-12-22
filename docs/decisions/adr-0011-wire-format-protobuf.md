<!-- SPDX-License-Identifier: CC-BY-4.0 -->
# ADR-0011: Wire format: protobuf

Status: accepted. Date: 2026-12-22. Decided by: agent (design).

## Context

Every message between peers needs one exact byte form, so that two implementations agree and signatures verify. The prototype spec used CBOR and signed a re-serialized body, which breaks when two encoders differ.

## Decision

- The wire schema is protobuf (proto3) in `spec/proto/plaza.proto`.
- Rust types are generated at build time by `prost` with `protox`. No wire struct is written by hand.
- A signed envelope carries the exact body bytes and a context string. The signature covers the context and those bytes. A verifier never re-serializes.
- Rejected: CBOR (the prototype spec), because canonical form is easy to get wrong across encoders. Rejected: JSON, because it is large and has no canonical form.

## Consequences

- Test vectors in `spec/vectors/` pin the bytes and signatures.
- Additive fields do not need a new version. Other changes need a new ALPN and context string.
- The build needs no external `protoc` binary.

Serves: REQ-PRJ-001, REQ-SEC-002
