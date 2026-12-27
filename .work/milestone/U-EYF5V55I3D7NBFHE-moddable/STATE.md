---
phase: initialize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-04
success_criteria:
  - A mod stack loads with typed field patches that fail closed on conflict, and third-party packs travel through the content handshake built in shared-world
  - CEL rules in typed envelopes run on the server from engine events
  - A Luau UI mod, installed by the player, changes a screen on the client and can act only through the player's intents
---

# milestone/moddable

## Purpose
Make mork moddable on the declarative pipeline, with typed patches, pure rules and client-side UI scripts.

## Scope
In: Attribute each content change to the mod that supplied its overlay (D-AMIDXHPWYNKEHYTE).
Out: TODO

## Context & constraints
- Judged against two games, not one (D-3POLEMZNRYHNLS6C): deadvox, and a 3D terrarioid whose rope and per-block anchor properties should come as content plus general mechanisms, without touching deadvox's content.
- Criterion 2, the CEL rules, is built by milestone/first-game's slice 3 (U-HLJBDN6AJI7YF3GW, PLAN.md), as that game needs them first. The horde's lead has no other plans for it (2026-12-26).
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
- 2026-12-04 initialized
- 2026-12-04 owner (BR) ruled on review-1 finding 7: own-movement and block prediction and the content handshake move into shared-world; horde keeps only widening prediction; moddable keeps third-party packs
