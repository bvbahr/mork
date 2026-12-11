---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - The last stretch of the fog blends to the sky regardless of sky light, and cave fog's darkening holds nearer in
  - Before and after horizon shots from the frame run's horizon view, and the owner's marked view, set side by side for the owner's look
  - The cost on the reference machine's terrain step stays inside its share, judged or argued from the shader change
  - Check and the suite pass
---

# task/fog-soften

## Purpose
At the shipped fog, terrain the sky only partly reaches ends a few levels darker than the sky where the view ends, an edge the owner marked; the owner's call is to soften it.

## Scope
In: the last stretch of fog blends to the sky's own colour whatever the place's sky light, in the terrain and actor shaders (SKY_GLSL's `fade`), the stretch a content tunable (`view.json`'s `fog.to_sky`); shots of the frame run's horizon view before and after on the reference machine, and the owner's marked crop.
Out: cave fog's darkening nearer in (D-UHPLHWSKSBGO7K5L, kept); unlit places, black at any distance (D-DN5S2O3ILYK6OQWP); the fog's distances.

## Context & constraints
- D-UHPLHWSKSBGO7K5L: fog fades a lit place toward the sky by its sky light; fog is outside never-darker, so the light check is untouched.
- L-5GIKIV5HAOJP4F54: the change is checked against the horizon shot at the shipped fog.
- Records other than this unit's are the lead's to edit on main (AGENTS.md).

### Origin
Promoted from backlog: B-RSW46TYFXK223ED2 Soften cave fog to the sky at the view's far end

### Why
The owner, on the terrain-cull sheet's fog-horizon question (2026-12-11): soften. Cave fog darkened by sky light (task/cave-fog, U-FCCEKJST2FFYWIZF) leaves partly sheltered terrain at the shipped fog's far end (80-128 m) a few levels darker than the sky, so it shows a high-contrast edge where the view ends instead of melting into the sky. The owner's words: "a soften here is needed because of the high contrast seen as marked in the screen cap".

### Notes
- The owner's marked screen cap: drive-calls/2026-12-11-terrain-cull/owner-marked.png on the shelf (a tree crown and far slivers standing out from the fog); the sheet's horizon-before/after/changed shots beside it, 930 pixels changed in the frame run's horizon shot.
- The sheet's option: let the last stretch of fog blend to the sky regardless of sky light. Cave fog's darkening stays as the owner picked it (darken) nearer in.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
The frame run of the change on the reference machine, its horizon shot set beside the base's and the owner's marked crop, for the owner's look.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- The change: `fade` (client/src/sky.h#SKY_GLSL) takes the fog and the distance; its haze, the sky's colour at the place's sky light, turns linearly to the sky's own colour over the fog's last `to_sky` share of its depth, so at the fog's end it is the sky's whatever the sky light; unlit places stay black. The share is content, `view.json`'s `fog.to_sky`, 0.5 in the base set (104–128 m of the shipped 80–128 m fog); every set inherits it, the scaled fogs of the trial, enclosed and glow-cave-day sets included. Terrain and actors build the fog's uniform alike (`fog_of`).
- Cost, argued: per terrain and actor fragment, a subtract, a divide, a clamp and a mix more; no read, no branch, no further `pow` (the one the haze had stays). Against a fragment that evaluates the light curve and, under carried lights, up to nine grid reads per light, that is below what a frame run resolves; the frame runs below are a sanity check, not a measurement.
- `env -u MORK_OUT mise run check` passes (39 s of 60); `mise run test` passes (107 s of 151, unmeasured).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] decision: D-UHPLHWSKSBGO7K5L amended (the lead, on main): over the fog's last stretch, a content share, the haze turns to the sky's own colour whatever the sky light, so the view's end melts into the sky; its Consequences' "ends darker than the sky at the fog's end" no longer holds, and a lit place no sky light reaches hazes toward the sky over that stretch too
- [ ] learning: L-5GIKIV5HAOJP4F54's observation is answered by this change; the lead updates or retires it on main

## Log
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
- 2026-12-11 the base's frame run on the reference machine (88cc3781); fog's last stretch turns to the sky's colour, `fog.to_sky` 0.5
