---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-04
success_criteria:
  - On join the server announces build id, protocol version, worldgen version, both content identities (D-2SMYAVH65PNJUJ37) and the pack list; what a build id is, and whether its mismatch refuses, is recorded as a decision
  - A client of another protocol version is refused with a reason the player sees, not a connect failure (review F7)
  - Refusals reach the client through the view as codes whose text comes from content; the core's fixed-size last-error lands if a call needs detail (B-CIGVZOGUCJ4RVU6V's first item)
  - The world drops its stub announcement and the session block is sized from the real one (D-VJ4AJBXXRDPTBKNA)
  - Scenario tests cover a match and each kind of skew and refusal, in the suite within its budget
---

# slice/handshake

## Purpose
A client and server agree on build, protocol, worldgen and content before play, and a player told no learns why

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-2L4LMHKG57WACNU5 Refuse version skew with a reason the player sees

### Why
The protocol version travels only in ALPN, so a skewed peer looks like an unreachable server, and refusals arrive through the view with no channel for a reason; criterion 4 asks for a message, and slices 9 and 11 need the same path. Review F7 (.work/milestone/U-BGHIMD6A7ESFRYR4-shared-world/review-whole-picture.md).

### Notes
For slice 5a's handshake: version in Hello and Welcome or the ALPN alert mapped to its own failure; refusal codes in the view with text from content. Folds in B-CIGVZOGUCJ4RVU6V's last-error item.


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
- 2026-12-04 initialized
- 2026-12-04 phase initialize → execute
