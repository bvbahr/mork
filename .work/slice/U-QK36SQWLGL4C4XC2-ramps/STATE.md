---
phase: finalize
parent: U-PCVPSGR2BQ3ZLP6E
owner:
  - BR
  - claude
created: 2026-12-15
success_criteria:
  - A slope forms only where both blocks ease, the ground accepts the raised block's slopes and the shorter run governs; a rise of two or more stays a wall, the residual step where a rise meets a drop is allowed, fine boundaries are crack-free across chunk edges and corners, and the seam to a coarse stepped mesh shows no hole
  - 'The slope is one surface: drawn, walked, flown against, landed on, stood on at spawn, aimed at, broken, placed against and seen through the same heights, with the server and prediction (overlays, accepted and rejected edits) agreeing'
  - An edit that changes the surface under or into an actor is resolved by one stated rule for every actor it reaches
  - Dug and placed ground stays square, and a player's tool sets a block's ramp mode (off, on with a length, default); explicit modes survive a retune, persist, replicate, are hashed and survive a rejoin
  - Which blocks ease, and how far, is typed, validated content, gated until every consumer meets slopes; every natural block eases, and a new easing block needs no code
  - The drawn cost on scenarios with ramp-bearing content and the world-side cost on scenario-world, both on the reference machine, are within the standing budgets or a budget the owner rules
---

# slice/ramps

## Purpose
Ease each one-block rise of natural ground into a slope over the flat cells before it, as one surface every system meets, so vehicles, bodies and a prone player can later cross terrain that plain steps stop (skelly's ADR 0013, ported as reference, not source). The smoothed ground is also the base of the game's own look (D-CY5FH4CY3BX7P2ZV).

## Scope
In:
- the slope model in the core, derived from blocks and per-voxel ramp modes
- block content fields (ramp length, which slopes a block takes), with every natural block easing
- per-voxel ramp modes: dig and place set off, and a player tool sets off, on or a ramp length; stored, versioned, hashed, replicated and predicted
- drawing in the terrain's single paged draw; distant (coarse) meshes keep plain steps
- movement for every actor and kind, prediction included; aim, break, place and gameplay sight
- the measured runs, the demo, the client manual

Out:
- vehicles, rapier bodies and prone stance: sibling slices of milestone/vehicles, which consume this slice's surface
- beam lighting: keeps its opaque-voxel walk (owner, 2026-12-15: revisited if it looks bad in play)
- manufactured blocks, asphalt among them (eased by default when added), and stair blocks (B-M2JZ2DIJE4SPQOWB)
- pathing (milestone/horde)

## Context & constraints
- **Stopped by the owner, 2026-12-23** (gpc21:/opt/coding/share/mork/rough-ground/rough-ground.ask.json, ramps = stop): steps 4 to 7 are not built, the player's ramp tool among them. The facets replace the slopes (slice/faceted-ground), and building a slope is a goal of milestone/vehicles. What is built stays on main, switched off, until a body is shown to move well on facets, and slice/faceted-ground takes it out. The mark for what a player dug or placed stays for good. The slice is scrapped, by D-BBQJOQ6UQIO44Q34, once its last child is merged or dropped. What follows is as it stood
- Owner's calls, 2026-12-15, on the ramps sheet (gpc21:/opt/coding/share/mork/ramps/ramps.ask.json, its answers beside it):
  - setup: create the slice
  - scope: a slice of a vehicles milestone, opened and started now
  - player work: dug and placed cells stay square, and the marks never expire, amended so that a player tool toggles a block's ramp mode (on or off, and its ramp length)
  - coarse: plain steps
  - beams: the voxel walk stays, "if it looks real bad, we'll revise"
  - materials: all natural blocks ease; manufactured blocks will be mostly square, road asphalt eased by default
- Owner's calls, 2026-12-16, on the reach sheet (gpc21:/opt/coding/share/mork/ramps/reach.ask.json): the longest ramp is derived from the loaded content with movement and aim guaranteed, 5 cells today, to start there and revisit after play
- The owner, 2026-12-21: "Keep voxel terrain, but make it ramps (like deadvox in skelly) so the terrain becomes 'smoothed'". Whether distant ground may still keep plain steps under that look is asked again with the look study's sheet (U-KZHVP37SBDUUYH37)
- The owner, 2026-12-23 (gpc21:/opt/coding/share/mork/look-ground/look-ground.ask.json): the facets are to be the real ground ("but we should spike vehicles on the ground. Can we use rapier?"), walked up to 50 degrees, cuts rough-hewn; ground left hanging gets a slice of its own. So steps 4 and 5 are not built as planned. Nothing of the ramps on main is removed until a body's box against the facets is shown to work. The decision and the vehicle spike are the look session's (U-KZHVP37SBDUUYH37)
- The owner, 2026-12-23 (sheet look-study, distant-ground = steps): distant ground keeps its plain steps; anti-aliasing it is tried in task/look-study.
- Reference: skelly's ramps on origin/main (decision 0013-ramps-over-voxel-steps.md, packages/engine/src/core/ramp*.ts), cited as https://github.com/roobie/skelly, reference not source
- D-4DJW22T654YXHX4K holds for hard edges: one voxel is stepped, two are a wall
- D-ZS43UVPNS5JBWJAV: terrain stays one paged draw
- D-PSG42SGCEEZ762OS: caches are pools sized from declared capacities
- D-276Z5EFVMZJ73CIW: worldgen is bit-exact; the slope model is not worldgen but its corners are shared, so it uses fixed point
- The plan's first draft had an astra review; its findings are folded into DESIGN.md and PLAN.md (gpc21:/opt/coding/share/mork/ramps/astra-review.md)


## Next

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] (dropped: the ramps are never activated) process: review 62 finding 4 (review-overarching-2026-12-17a.md on the shelf): the activation plan must carry the navigation gate it agreed to; joint geometry and quad contracts go into the ramps tasks before implementation, and task 6 waits on navigation's cells and transitions verified over the same surfaces

## Log
- 2026-12-15 initialized
- 2026-12-15 design review round 2 (astra, gpc21:/opt/coding/share/mork/agent-herder/mork.ramps-design-review.01M9XXS6R7EXQ49V7S9BVKC8KV.8.md): 5 blockers, 4 should-fix, 1 nit, all folded in (explicit modes never normalised, the mode storage contract, the combined read radius, standing at spawn, the encoding contract and chunk bounds, edits under actors, the activation gate, the coarse seam, the milestone's physics and budget criteria)
- 2026-12-16 design verify round 3 (gpc21:/opt/coding/share/mork/agent-herder/mork.ramps-design-verify.01M9XYXWB71A3R0VXDJH0CQHRN.6.md): 8 of 10 resolved, 2 corrected (task 1 already breaks the structural and protocol digests; agreement rests on canonical geometry, not identical builds), ready for execute; point-height query with normal added at the owner's request, relayed by mork2ag2
- 2026-12-16 phase initialize → execute
- 2026-12-16 drive: slice/flow (U-XFKJDTOISW6S4YUI) shares two contracts with ramps: the ground query beside Solids and the quad's spare encoding bits (flow DESIGN.md, sequencing with ramps). Both are agreed before either side implements its part, and ramps' activation (task 6) verifies navigation over its ground query
