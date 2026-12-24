<!-- SPDX-License-Identifier: CC-BY-4.0 -->
# Plaza specifications

These documents define Plaza, so that anyone can write a compatible implementation.
The Rust code in this repository is the reference implementation. Where it disagrees
with these documents, the documents win and the code has a defect.

| Document | What it covers |
|---|---|
| [pxp-v1.md](pxp-v1.md) | Plaza Exchange Protocol: sessions, indexes, blocks, conflicts, leases, authorization |
| [identity-v1.md](identity-v1.md) | Keys, ids, signatures, devices and personas, folders, the access-control log, invitations, linking |
| [discovery-v1.md](discovery-v1.md) | Address formats, local discovery and global discovery servers |
| [fleet-v1.md](fleet-v1.md) | Optional remote administration and signed updates for development fleets |
| [control-v1.md](control-v1.md) | The local HTTP API through which apps and tools operate a node |
| [proto/plaza.proto](proto/plaza.proto) | The wire schema for every message (normative) |
| [vectors/](vectors/) | Test vectors for ids and signatures |

## Conventions

- The key words MUST, SHOULD and MAY are used as in RFC 2119.
- A section that a requirement depends on names its ID, for example REQ-SYN-003 (see
  [docs/requirements](../docs/requirements/index.md)).
- Versions: each document has a version in its name. A change that an older
  implementation could misread creates a new version and a new ALPN or context string.
  Additive protobuf fields do not.

## License

The specifications are licensed under the Creative Commons Attribution 4.0
International license (`LICENSES/CC-BY-4.0.txt`), so that other implementations may
reuse the text. The reference implementation is AGPL-3.0-only.

## Acknowledgements

The exchange protocol, device id format and discovery design follow Syncthing's Block
Exchange Protocol v1, Local Discovery Protocol v4 and Global Discovery Protocol v3. The
device linking flow follows Signal's linked devices.
