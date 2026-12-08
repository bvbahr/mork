---
phase: finalize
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
Merge to main (the review said merge after fixes; CI green on them). The downlink-budget point (a full `Actors`
of 37 at 30 Hz is about 286 kbit/s against D-CBCY4M2MH23FPM7A's 256) is the owner's, not changed here.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Ceiling: `MAX_DATAGRAM_BYTES` = 1200 - (1 + 20 + 4 + 16) - (1 + 8) = 1150, the floor over every connection-id length
  (quinn's own 8-byte ids give 1162); `MAX_DIGESTS` 40 → 47, `MAX_ACTORS` 31 → 37 (33 at the avatar's 34-byte record);
  const asserts hold `MAX_ACTORS >= 31` and both counts within their count byte. Protocol 11 → 12.
- Real connection (`net::server::tests::a_connection_from_a_client_carries_a_datagram_of_the_ceiling_whole`, the
  core's `Listener` and a client endpoint with `client_config` and 20-byte connection ids): right after the handshake,
  at the 1200-byte MTU floor, `max_datagram_size()` equals the ceiling exactly, and a `Ticker::send` of a ceiling-sized
  datagram arrives whole; 30 of 30 local runs pass. Before the review's fix the test used quinn's 8-byte ids, and with
  the ceiling raised by 13 it failed with "a connection carries datagrams of 1162 bytes", matching the derivation.
- The ceiling's precondition is stated (protocol.rs, `Ticker::send`): the client must take DATAGRAM frames of 1159
  bytes (`max_datagram_frame_size`); this core's client takes 65535, a client taking less is forgotten as gone.
- `protocol::tests::every_datagram_message_at_its_fullest_fits_a_datagram`: tick, full actors, edit, full digests,
  column edit and full column digests fit; one more actor or digest does not.
- Server block (shipped content, 8 seats, `mork-server` prints it): 32,455,988 → 32,550,196 bytes (+94,208 = 8 seats ×
  64 outbox datagrams × 184 B, `Datagram` 976 → 1160 B), 11,776 B more a seat; server block tests pass locally
  (`block::tests`, 8 passed with lane and actors).
- CI 47949787285 at 525645c: success, linux and windows; nextest 350 of 350 passed (62.7 s), the suite 109 s of its
  120 s budget, check 16 s of 60.
- Fable review (2026-12-08): merge after fixes. 1150 verified as a floor against quinn-proto 0.11.19 (MTU never below 1200, client cid capped at 20, 4-byte pn and 16-byte tag for None, frame bound 9, a Ticker exists only after the handshake), for a peer advertising max_datagram_frame_size >= 1159 (mork's advertises 65535). Must: content.rs:23's '// 40'. Should: state the peer precondition; pin the test with 20-byte ids and assert_eq. Owner call: a full Actors at 30 Hz is ~286 kbit/s (289 after the avatar) against the 256 kbit/s downlink budget, asserted nowhere: on the sheet. Fixes sent to the worker.
- Owner, 2026-12-08: the 256 kbit/s downlink is a placeholder estimate (D-CBCY4M2MH23FPM7A says so); the ceiling merges, and setting the budget from a target connection with a test is backlog. Not reachable before mobs.
- CI 47951979963 at 5e490f2 (the review's fixes, main merged): success, linux and windows; nextest 350 of 350 passed
  (61.6 s), the suite 112 s of its 120 s budget, check 17 s of 60.
- Main's CI at 08a1954 (the merge plus records): 349/350, one scenario saw a session end lost (inputs_out_of_order..., sessions_ended_lost 1); under task/inputs-scenario-lost (U-FPYII22GSJIMAZQZ). The task closes once that is understood.
- Main's red after the merge was a race in the inputs scenario, not the ceiling (task/inputs-scenario-lost, merged e1252fc).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision (D-36K4AQOLEWBYYNCE): the datagram ceiling is quinn's floor for any path and client connection id, for a peer that takes datagrams that large; every datagram count derives from it (its own record, refs protocol.rs#MAX_DATAGRAM_BYTES)
- [x] lead at finalize (fixed): B-AKJYSKDQR6PKSYQO says at most 31 actors a datagram (now 37); DESIGN.md of the avatar names the 962 B ceiling
- [x] learning (recorded): quinn's `max_datagram_size()` is 1200 - (1 + remote CID length + 4 + 16) - 9 at the least MTU: 1162 with
  quinn's 8-byte ids, 1150 with 20-byte ones; `send_datagram` refuses larger with `TooLarge`, which an `is_ok()` caller
  cannot tell from a closed connection

## Log
- 2026-12-08 initialized
- 2026-12-08 phase initialize → execute
- 2026-12-08 ceiling from the transport, counts derived, real-connection test; protocol 12
- 2026-12-08 CI 47949787285 green, suite 109 s of 120
- 2026-12-08 Fable review: merge after fixes; fixed the stale count comment, stated the frame-size precondition, the
  test pins the ceiling exactly with 20-byte ids, `QUIC_SHORT_HEADER_OVERHEAD_BYTES`
- 2026-12-08 CI 47951979963 green on the fixes, suite 112 s of 120
- 2026-12-08 phase execute → finalize
