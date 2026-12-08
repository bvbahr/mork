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
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.


## Next
Opus coder on task/datagram-ceiling: the ceiling from the transport, derived limits, a real-connection test, the block restated.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Worker at 28d570e (525645c): MAX_DATAGRAM_BYTES = 1200 - (1+20+4+16) - (1+8) = 1150 from three named constants (quinn-proto 0.11.19), MAX_DIGESTS 40 -> 47, MAX_ACTORS 31 -> 37 (33 after the avatar's 34-byte record), compile-time checks; every-message-at-its-fullest test; real-connection test of max_datagram_size() and a ceiling-sized send (fails at +13, matching 1162 with quinn's 8-byte ids); server block 32,455,988 -> 32,550,196 B (+8 seats x 64 datagrams x 184 B); protocol 11 -> 12. CI 47949787285 green, linux and windows, 350/350, suite 109 s. Fable review running.
- Fable review (2026-12-08): merge after fixes. 1150 verified as a floor against quinn-proto 0.11.19 (MTU never below 1200, client cid capped at 20, 4-byte pn and 16-byte tag for None, frame bound 9, a Ticker exists only after the handshake), for a peer advertising max_datagram_frame_size >= 1159 (mork's advertises 65535). Must: content.rs:23's '// 40'. Should: state the peer precondition; pin the test with 20-byte ids and assert_eq. Owner call: a full Actors at 30 Hz is ~286 kbit/s (289 after the avatar) against the 256 kbit/s downlink budget, asserted nowhere: on the sheet. Fixes sent to the worker.
- Owner, 2026-12-08: the 256 kbit/s downlink is a placeholder estimate (D-CBCY4M2MH23FPM7A says so); the ceiling merges, and setting the budget from a target connection with a test is backlog. Not reachable before mobs.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] decision: the datagram ceiling is quinn's floor for any path and client connection id, for a peer that takes datagrams that large; every datagram count derives from it (its own record, refs protocol.rs#MAX_DATAGRAM_BYTES)
- [ ] lead at finalize: B-AKJYSKDQR6PKSYQO says at most 31 actors a datagram (now 37); DESIGN.md of the avatar names the 962 B ceiling

## Log
- 2026-12-08 initialized
- 2026-12-08 phase initialize → execute
