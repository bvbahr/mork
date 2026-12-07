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
