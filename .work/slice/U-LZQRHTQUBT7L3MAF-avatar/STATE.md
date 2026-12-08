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
In: the tasks of DESIGN.md, in order: 0 datagram ceiling (done), 1 doll-load, 2 doll-mesh, 3 locomotion, 4 pitch, 5 action, 6 first-person, 7 measure; 1 starts once slice/content is on main (it reshapes kinds).
Out: dressing (a later slice), mouse look, third-person view, the downlink budget (B-2A7BOWBMRMBGMAOP).

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-WLWEKLYAZ3VRUC53 A player avatar: the skelly player doll, animated by what the player does

### Why
Players are drawn as the shambler stand-in; the two-player session of slice 13 should show real players.

### Notes
Owner, 2026-12-07: the skelly-assets default player doll, not UAL (D-L5Z3CAXLHO5IQNRE). Proposed as a shared-world slice after content (which keys the player kind's model and body) and before 13: the player kind's own model; animation states (idle, walk, jump, dig, place) driven by server movement and builds, the same on every client; first-person body or arms; eight-player budget on rob1. Out: held items (slice 10), a third-person camera unless the owner wants one. Open for the owner: arms only or full body in first person; third-person view; any clips to request from skelly-assets.


## Next
Fold in before task 1 the second overarching review's avatar items (review-overarching-2026-12-08b.md beside shared-world): part 2 item 8 (D-BRIC's amendment for the doll's clips, owner call: doll-clips) and item 9 (DESIGN §0's model against D-X2RP3UPR2HQ62XAI); part 2's unit-docs bullets for slice/avatar STATE and avatar DESIGN.md (habitus not body, the fired gate, the empty Harvest, +4 B, D-L5Z3's amended Why, habitus.rs, eye height 1.708 against the shipped 1.6, the tagged model form, the answered owner list); part 4 C5-C9.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Design pass (Opus, 2026-12-08): DESIGN.md. The player doll is five part models on a 50-bone rig with its own clips (doll.locomotion, doll.melee), not a mob: the core gains a rig reader, a doll assembler and a doll figure. Clips exist for idle, walk, run, jab; jump/fall/land/place missing. Locomotion derived per client from replicated state; pitch and action added to the wire (+3 B an actor). First person: the camera at the gameplay eye, the own body shifted so its eye sits on it, head and neck hidden by a per-row region mask. Estimates: 0.2 ms pump for 9 dolls, about 1 ms GPU.
- Fable review of DESIGN.md (2026-12-08): build after amendments. Verified against v0.16.0 (manifest sha matches the pin): five parts on the 50-bone rig revision 15, no usable mob form (parts lack the COLOR_0/TEXCOORD_1 glb.rs needs), 14,914 triangles, clip speeds and strides, no jump/fall/land/place, wire 962 B ceiling and 31 -> 28 actors, QUIC floor 1150-1162 B. Must-amend: the shipped rig has no eye (only the bust's eye anchors, 1.708 m); three-axis anchoring floats the feet (run root 12.6 cm a stride, about 20 cm looking down), needs a vertical policy and a sole-height sweep; D-L5Z3CAXLHO5IQNRE's Why is false (a second rig, clip format and conformance set are needed); the near-plane test radius is the corner distance (~0.17 m); a path camera must not drag the own body (explicit nullable first-person eye). Should-amends on the mask, time base, datagram ceiling as its own first task, naming against Locomotion/ActorInput, content scope of presentation fields, fixtures, earlier measurement. Sheet revised (doll-form question added, shift-doll option removed); designer amending.
- DESIGN.md amended per the review (2026-12-08): eye from the bust's eye anchors (1.708 m), request to export it; own body anchored horizontally, soles on the ground, camera up to ~0.21 m above the posed eye, sweep asserts sole height; near-plane test at the corner radius (expects near_m 0.05); an explicit nullable first-person eye in the pump; head and neck hidden by collapsing their palette bones (region mask deferred to dressing); one frame-dt clock, actions re-anchored per snapshot; derived motion replaces Locomotion, 'pitch layer', BREAK/PLACE tags, doll a figure variant in the one table; presentation-only fields in a client-local file; tasks 0 datagram, 1 doll-load, 2 doll-mesh, 3 locomotion, 4 pitch, 5 action, 6 first-person, 7 measure.
- Owner's calls (avatar sheet, 2026-12-08): keep the doll, assembled in the core (D-L5Z3CAXLHO5IQNRE amended); content's eye height raised to the doll's 1.708 m with a test that they agree; clips requested from skelly-assets (issues 497 jump/fall/land, 498 place and dig, 499 the eye exported with the rig) and built meanwhile with the interims; pitch and action on the wire with the datagram ceiling from the transport; walk_speed stays 5 m/s, the run paced by distance (owner: the speed must be tunable, growing by skill later; backlogged); bare doll now, dressing a later slice. The name 'body' for content's per-kind movement, size, eye and reach is back with the owner (conflicts with the composer's Body, the skelly.body pack and the first-person own body).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-07 initialized
