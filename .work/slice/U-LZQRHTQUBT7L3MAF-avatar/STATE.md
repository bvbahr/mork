---
phase: initialize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-07
success_criteria:
  - The player kind is drawn as skelly-assets' player doll, with no stand-in model
  - Idle, walk, jump, dig and place are animated from skelly's clips, chosen from the server's movement and builds, and every client shows the same state for a player
  - In first person the player sees their own full body (legs, torso, arms), without the camera clipping into the head
  - Eight animated players hold the frame and tick budgets on rob1 (D-CBCY4M2MH23FPM7A)
  - Shots of first person and of another player in each state, judged by the owner
---

# slice/avatar

## Purpose
Players are drawn as skelly-assets' player doll (D-L5Z3CAXLHO5IQNRE), animated by what they do, and each player sees their own full body in first person.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-WLWEKLYAZ3VRUC53 A player avatar: the skelly player doll, animated by what the player does

### Why
Players are drawn as the shambler stand-in; the two-player session of slice 13 should show real players.

### Notes
Owner, 2026-12-07: the skelly-assets default player doll, not UAL (D-L5Z3CAXLHO5IQNRE). Proposed as a shared-world slice after content (which keys the player kind's model and body) and before 13: the player kind's own model; animation states (idle, walk, jump, dig, place) driven by server movement and builds, the same on every client; first-person body or arms; eight-player budget on rob1. Out: held items (slice 10), a third-person camera unless the owner wants one. Open for the owner: arms only or full body in first person; third-person view; any clips to request from skelly-assets.


## Next
Design pass running (Opus designer): clips per state, how states reach clients, playback in the composer, the first-person full body and camera, C API, budgets, tasks. Then the owner's calls on a sheet, then build; the build merges after content.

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
- 2026-12-07 initialized
