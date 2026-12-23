<!-- SPDX-License-Identifier: CC-BY-4.0 -->
# Plaza Discovery, version 1

Status: draft for the 0.1 release. Serves REQ-NET-003 and REQ-NET-004.

Discovery tells a device where to reach another device whose `DeviceId` it already
knows. It never decides who may connect; the transport authenticates the device and
[pxp-v1](pxp-v1.md) authorizes it. A device learns addresses from four places, in
this order of preference: addresses stored from earlier sessions and invitations;
`DeviceHint`s from fellow members; local discovery; and global discovery servers named
in its configuration. The key words MUST, SHOULD and MAY are used as in RFC 2119.

## 1. Addresses

An address is a string:

- `<ip>:<port>`, or `[<ipv6>]:<port>`, for a direct UDP (QUIC) address;
- `relay:<url>`, for a relay that forwards packets for this device.

Receivers MUST ignore forms they do not know.

## 2. Announcements

An announcement is a `Signed(Announcement)` with context `plaza/announce/v1`, signed by
the device key. `device` MUST equal `signer`; receivers MUST drop announcements where it
does not, or whose signature fails. `instance_id` is random per process start, so a
receiver can tell a restart from a replay. `timestamp` is the sending time in Unix
seconds.

## 3. Local discovery

REQ-NET-003.

A device with local discovery enabled sends its announcement at start and then every
30 seconds:

- to the IPv4 broadcast address `255.255.255.255`, UDP port 21029;
- to the IPv6 multicast group `ff12::8384`, UDP port 21029.

Each datagram holds the magic number `0x504C5A41` ("PLZA") as 4 bytes in big-endian
order, followed by the encoded `Signed` message. A datagram MUST NOT exceed 1400 bytes.

A receiver keeps the addresses from the newest valid announcement per device for 90
seconds. For a direct address whose IP is unspecified (`0.0.0.0` or `::`), the receiver
SHOULD use the datagram's source IP instead.

## 4. Global discovery

REQ-NET-004.

A global discovery server is an HTTP service. A deployment SHOULD put it behind TLS.

| Request | Body | Answers |
|---|---|---|
| `POST /v1/announce` | the encoded `Signed(Announcement)`, `application/octet-stream` | `204`: stored. `400`: malformed. `403`: bad signature or the device does not match the signer. `429`: rate limited. |
| `GET /v1/lookup/<DeviceId text form>` | none | `200` with `{"addresses": [...], "timestamp": n}`. `404`: unknown or expired. |
| `GET /healthz` | none | `200` |

The server MUST verify every announcement. It MUST reject a timestamp more than 600
seconds in the future. It MUST keep an announcement no longer than 3600 seconds. A full
server MAY drop the announcement it stored first to make room for a new device. A server
SHOULD limit announcements per client address and answer `429` past the limit; the
reference allows 20 a minute per IPv4 address or IPv6 /64, serves at most 1024
connections at once, and gives a client 10 seconds to send a request head.

Devices that use servers announce every 30 minutes, and again when their addresses
change. No server is configured by default (REQ-FLT-004).

## 5. Security considerations

Anyone can look up a device's addresses if they know its id. A device id is not a
secret, but users who want to hide where they are should not configure global
discovery. A server operator learns which addresses a device uses and who looks it up.
An attacker on the LAN can replay old local announcements, which costs the receiver
only failed dials.
