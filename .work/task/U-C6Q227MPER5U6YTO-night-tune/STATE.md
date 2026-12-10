---
phase: execute
parent: U-UPRHFJO5K7EPJW3G
owner:
  - BR
  - claude
created: 2026-12-10
success_criteria:
  - Options for a smoother night look with a carried light are shown to the owner as shots on a dert sheet (recommendations checked through pi)
  - The owner's chosen look is built, held by the night tests, and inside the GPU and terrain budgets on the reference machine
  - check, the suite and CI green
---

# task/night-tune

## Purpose
The owner judged night's look on main d75e88cb: tune it. With a glowstick, the pitch black next to lit voxels reads janky (blocky, hard-edged light steps into black). Shot: shelf drive-calls/2026-12-10-eyeball-main/owner-glowstick-2047.png, day 0 20:47, sky level 4.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.


## Next
Owner answered (drive-calls/2026-12-10-night-floor): floor 2, ship the shader blend. The worker finishes on task/night-tune; then review and merge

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
- 2026-12-10 owner (sheet drive-calls/2026-12-10-night-tune, dert shelf): look D, 'moonlight is not unlit … pitch black is only when there are no ambient light nor light sources' (NVGs later show shadows at night); dim-end perception-threshold; blend-cost measure-prototype
- 2026-12-10 2026-12-10 owner (drive-calls/2026-12-10-night-floor): floor-2; blend ship-blend (over the corner grid recommended)
