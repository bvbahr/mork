---
phase: initialize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-04
success_criteria:
  - Two clients and one server on a LAN share a generated cubic-chunk world, streamed as seed plus edits with hash checks
  - Players break and place blocks with predicted actions that the server acknowledges or refuses, and every client sees the result
  - Own movement and block actions are predicted against voxel collision, and feel is measured under 100 ms latency with 2 % loss
  - The server announces its content identity and pack list, and a client with a mismatched cache refuses or refetches before play
  - The zombie is posed by the composer in the core, held to conformance fixtures generated from skelly-assets' JavaScript
  - One zombie perceives players (light-aware) and chases them, simulated by the server
  - Night is pitch black without light sources and moonlit blue in good weather; the spawn kit's glowstick comes from content
  - The server world saves and restores with identity checks (save-format version, worldgen version, content identity), and a save whose identities mismatch is refused with a message saying why
  - A character persists across a reconnect, keyed by the player's identity (a client keypair)
  - Gameplay is proven by headless scenario tests against the server, and a frame budget is measured on turd1
---

# milestone/shared-world

## Purpose
First playable: prove server authority, streaming, persistence and the content pipeline with two players before any depth system.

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
- 2026-12-04 initialized
- 2026-12-04 owner (BR) ruled on review-1 finding 7: own-movement and block prediction and the content handshake move into shared-world; horde keeps only widening prediction; moddable keeps third-party packs
