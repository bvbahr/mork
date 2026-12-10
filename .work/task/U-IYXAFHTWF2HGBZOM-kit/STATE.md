---
phase: execute
parent: U-UPRHFJO5K7EPJW3G
owner:
  - BR
  - claude
created: 2026-12-10
success_criteria:
  - 'the spawn kit comes from content (items.json in mork.chemical-lights, the kit in mork.deadvox''s composition): a new or replaced character''s kit row is the spawn kit with the glowstick wielded first; a character taken up again keeps both (characters.rs unit tests and night.rs''s spawn-kit, reconnect and replacement tests)'
  - 'every client sees each actor''s wielded item: the wire half of every_client_sees_the_glowstick_wielded passes, and capi''s actor rows and MorkPlayer carry it'
  - 'content tests: refusals with their detail; names and kit_slots move the structural identity, light values and the spawn kit only the full digest; round trips'
  - kits are plain data in the server's block, no allocation in steady ticks (allocation.rs with the kit table); CI green on linux and windows
  - 'the perf line: the server block''s bytes and the actors datagram before and after, the steady send rate on the reference machine; terrain''s GPU p99 measured interleaved with main on rob1''s Radeon as task 1''s was, staying within its 7 ms share'
---

# task/kit

## Purpose
Night task 2 (slice/night PLAN.md, '2. kit'), the tracer's second step: a spawn kit from content with the glowstick wielded and seen by every client

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.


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
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
