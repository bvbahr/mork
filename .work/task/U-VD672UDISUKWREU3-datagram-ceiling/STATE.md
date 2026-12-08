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

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-08 initialized
- 2026-12-08 phase initialize → execute
