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
In: the light curve's shape and values, the carried light's blend on terrain faces, the glowstick's light values;
the shots and the night tests that hold the chosen look; its cost on the reference machine.
Out: perception's threshold of "seen" (slice 12), brightness and gamma settings (B-JY4HKYVLDYMUESVT), the GPU check's
return (B-3KNEWSGNVUHM32VD), coarse faces' pooled lighting.

## Context & constraints
The cause and the options are in DESIGN.md, with prototype patches in `looks/`. These must stay true: the picture is
never darker than the sim (D-DN5S2O3ILYK6OQWP); unlit places are black (the owner's unlit-black, always); carried
lights merge on the CPU (D-DM4OXZNMGQ7R2LQA); the world draws nearest first (D-U7L7SO3U36QOEKYE). Budgets on the
reference machine: GPU 14 ms, terrain 7 ms; seven carriers in view already sit at both.

## Next
Held for the owner's sheet, which the lead hands out once pi has checked its recommendations. The sheet is on the
mork shelf at drive-calls/2026-12-10-night-tune/2026-12-10-night-tune.ask.json, and its shots are beside it. When it
is answered, build the chosen look with its tests and measure it on the reference machine as DESIGN.md's C says.

## Evidence
- Cause (DESIGN.md, "Why it reads janky"): across the glowstick's pool, today's curve steps about 0.035 of full
  brightness a voxel, then drops 0.24 to black at its edge. The carried light also stays flat over half of each
  square. Both show in the baseline shots, which look like the owner's.
- Four looks, A to D, prototyped as patches on 11bc1eda (`looks/`). Every look and today's were shot in software on
  the build host (gpc21) from six places: the carrier on the pad from a corner and from the side, at the tunnel's end
  from behind and from above, and its own eyes on the pad and in the tunnel. 30 shots are on the sheet's shelf folder.
  The run folders are on gpc21:/scratch/agent1/U-C6Q227MPER5U6YTO, one per look.
- C with the curve's exponent at 1.5 (`looks/even15-smooth.diff`) shot from the same six places, for `dim-end`.
- pi checked the sheet: `look` sound with four wording fixes; `dim-end` and `blend-cost` revised as it asked (the
  threshold in shared content, the rule's wording, the 1.5 option; measure the prototype first, absolute memory, the
  GPU budget, the slab-edge spill confirmed at up to one voxel from the corner semantics). The revised sheet passes
  `dert check` (sound). Recommended: C (even curve + smooth blend), perception-threshold, measure-prototype.

## Harvest
- [ ] learning: the picture's light curve made a carried light's edge its largest step: today's curve gives the glowstick's last lit voxel 0.24 of full brightness, then black, about seven times the average step inward (0.035); when picking a curve, judge its step at level 0, not only its falloff (refs client/src/sky.h, content/local/view.libsonnet)
- [ ] learning: glow-cave's viewpoints are shot while its carrier is still walking, and how far it has walked depends on the host's load, so its shots cannot be compared from one run to the next; a held first viewpoint (looks/shots.diff, night-tune-cave) shoots it standing still (refs content/sets/glow-cave.jsonnet, scripts/glow.sh)
- [ ] learning: the never-darker rule is tested on light levels, so it passes under any curve; a curve that draws low levels near black meets its letter and not its purpose, and the curve, in each client's local view.json, is not something the server can judge by (refs core/src/content/view.rs, core/src/world/mesh.rs)
- [ ] decision: the look the owner picks on the night-tune sheet, and why (after the sheet)
- [ ] decision: on dim-end's perception-threshold, a record amending D-DN5S2O3ILYK6OQWP: perception counts a voxel as seen from a threshold light level in shared content, chosen against the shipped curve (slice 12); the exponent stays local, its home B-JY4HKYVLDYMUESVT's (after the sheet)
- [ ] perf: the curve change costs nothing measurable by design. The corner blend reads 9 grid voxels per light, against 4 today, estimated at +0.5 to 1.5 ms of terrain p99 per grid that covers the view; seven carriers draw as two grids, so +1 to 3 ms, probably over. To measure the prototype on the reference machine: glow's frame run and the seven-carrier run, ten interleaved runs against main, terrain against 7 ms and GPU against 14 ms. The fallback is the corner grid: 28,276 to 30,887 bytes a carried light, +244 KB of session block and +162 KB on the GPU (DESIGN.md, A)

## Log
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
- 2026-12-10 cause found and four looks prototyped and shot; sheet written for the lead's pi check (not handed out)
- 2026-12-10 sheet revised after pi's check: dim-end's threshold in shared content and a 1.5 exponent shot; blend-cost measures the prototype first
