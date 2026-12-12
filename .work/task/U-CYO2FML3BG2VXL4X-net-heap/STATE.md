---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-12
success_criteria:
  - The listener rejects connections past the content's player capacity, with a test
  - Quinn's stream windows, datagram buffers and connection limits come from content and bound the network heap per connection; a test drives a hostile client (many streams, oversized or flooding datagrams) and the server's network heap stays within the content's bound
  - The bound and its measure (per B-HFQL4VYHNZAJF3MU) are recorded; mise run check, the suite and CI pass
---

# task/net-heap

## Purpose
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-7YKVF46JR7RUJEPJ Bound tokio's and quinn's heap from content

### Why
D-NQZOY45L24TQMRQ7 lets tokio's and quinn's heap be the one allocation outside the server block, bounded from content. It is unbounded today, so connections and traffic can grow the server's memory past anything the block states, and a hostile client chooses how far.

### Notes
perf. Before slice 13: the listener rejects connections past the player capacity, stream windows and datagram buffers come from content, and pooled Bytes are tried; measure per B-HFQL4VYHNZAJF3MU. This is also the budget for that third-party heap.
- Quinn's receive path allocates about twice per datagram received, client and server (server/tests/allocation.rs; was B-QT3VLXEBVDOZI5X5): part of what the bound covers.
- The network runtime copies each datagram it sends (a Bytes::copy_from_slice, counted by server/tests/allocation.rs); the sim and generation threads allocate nothing and each client's outbox is fixed. Merged from B-KW4EBVR2F5X5OMTY.
- The connection cap, the listener rejecting connections past the player capacity, came here from the join-deadline item, whose deadline D-KYR4DJWGXA6T6D4N delivered.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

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
- 2026-12-12 initialized
- 2026-12-12 phase initialize → execute
