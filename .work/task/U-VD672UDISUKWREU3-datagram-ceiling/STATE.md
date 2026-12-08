---
phase: execute
parent: U-LZQRHTQUBT7L3MAF
owner:
  - BR
  - claude
created: 2026-12-08
success_criteria:
  - The datagram ceiling is its own constant derived from what QUIC carries (quinn's 1200-byte initial MTU less the 1-RTT overhead, the floor across connection-id lengths), not copied from the digest message; MAX_DIGESTS and MAX_ACTORS derive from it, with the eight-players-and-mobs assert kept
  - A test on a real connection asserts max_datagram_size() is at least the ceiling, so a too-large send can never read as a gone connection (Ticker::send)
  - The server block's total is restated with the lane buffers' new size, and the allocation tests pass
  - Protocol version bumped; CI green
---

# task/datagram-ceiling

## Purpose
The datagram ceiling was copied from the digest message's size (962 B), not from what QUIC carries; the avatar slice
grows each actor record by 4 bytes, which at 962 B leaves 27 actors against the eight-players-and-mobs floor of 31.
This gives the ceiling its own source, so the counts follow from the transport.

## Scope
In: `MAX_DATAGRAM_BYTES` derived from quinn's floor in core/src/protocol.rs; `MAX_DIGESTS` and `MAX_ACTORS` derived from
it; a real-connection test of the ceiling against `max_datagram_size()`; the server block restated; protocol bump.
Out: the avatar's new actor fields (slice/avatar tasks 4 and 5).

## Context & constraints
quinn-proto 0.11.19: `Datagrams::max_size` is the path MTU (initial and least 1200) less the 1-RTT overhead for any
packet number (1 flags + remote connection id + 4 + 16 tag) less `Datagram::SIZE_BOUND` (9). `Ticker::send`
(core/src/net/server.rs) reads any refused send, too large included, as the connection gone. The server block counts
heap only (D-NQZOY45L24TQMRQ7): the lanes' outboxes of `Datagram`s grow with the ceiling; the sim's inline digest and
actor arrays are not heap.


## Next
Review (Fable) of task/datagram-ceiling at 525645c; CI green.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Ceiling: `MAX_DATAGRAM_BYTES` = 1200 - (1 + 20 + 4 + 16) - (1 + 8) = 1150, the floor over every connection-id length
  (quinn's own 8-byte ids give 1162); `MAX_DIGESTS` 40 → 47, `MAX_ACTORS` 31 → 37 (33 at the avatar's 34-byte record);
  const asserts hold `MAX_ACTORS >= 31` and both counts within their count byte. Protocol 11 → 12.
- Real connection (`net::server::tests::a_connection_from_a_client_carries_a_datagram_of_the_ceiling_whole`, the
  core's `Listener` and a `socket::open` client endpoint with `client_config`): `max_datagram_size()` >= the ceiling,
  and a `Ticker::send` of a ceiling-sized datagram arrives whole. With the ceiling raised by 13 locally it fails with
  "a connection carries datagrams of 1162 bytes", matching the derivation for 8-byte ids.
- `protocol::tests::every_datagram_message_at_its_fullest_fits_a_datagram`: tick, full actors, edit, full digests,
  column edit and full column digests fit; one more actor or digest does not.
- Server block (shipped content, 8 seats, `mork-server` prints it): 32,455,988 → 32,550,196 bytes (+94,208 = 8 seats ×
  64 outbox datagrams × 184 B, `Datagram` 976 → 1160 B), 11,776 B more a seat; server block tests pass locally
  (`block::tests`, 8 passed with lane and actors).
- CI 47949787285 at 525645c: success, linux and windows; nextest 350 of 350 passed (62.7 s), the suite 109 s of its
  120 s budget, check 16 s of 60.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] decision: the server's datagram ceiling is quinn's floor for any path and any connection id (1150 B), and every
  datagram count derives from it; a datagram over it is a send error the server reads as the connection gone
  (amend D-X64KZJS6PXJEYSZI's consequences, or a record of its own)
- [ ] learning: quinn's `max_datagram_size()` is 1200 - (1 + remote CID length + 4 + 16) - 9 at the least MTU: 1162 with
  quinn's 8-byte ids, 1150 with 20-byte ones; `send_datagram` refuses larger with `TooLarge`, which an `is_ok()` caller
  cannot tell from a closed connection

## Log
- 2026-12-08 initialized
- 2026-12-08 phase initialize → execute
- 2026-12-08 ceiling from the transport, counts derived, real-connection test; protocol 12
- 2026-12-08 CI 47949787285 green, suite 109 s of 120
