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
never darker than the sim (D-DN5S2O3ILYK6OQWP); a place no sky light and no source reaches is black (the owner's
night-tune answer, revising unlit-black); carried lights merge on the CPU (D-DM4OXZNMGQ7R2LQA); the world draws
nearest first (D-U7L7SO3U36QOEKYE). Budgets on the reference machine: GPU 14 ms, terrain 7 ms; seven carriers in
view already sit near both.

## Next
The owner answered (DESIGN.md, "The owner's answers"): D with the floor as the sky's, perception-threshold,
measure-prototype. Built, merged with main, shot, reviewed by pi and through CI. Held on two things:
- the night floor's value, on the sheet drive-calls/2026-12-10-night-floor (recommended 2), which the lead hands
  out; the answer is a content value in `content/packs/mork.day-cycle.libsonnet`;
- the lead's call on the blend's cost: measured on the reference machine (Evidence), seven carriers put terrain's
  p99 at the 7 ms budget (6.98 and 7.10 ms, main 6.02 and 6.08); GPU and one carrier fit. Ship the shader blend as
  it is, or build the corner grid, with a shot of its slab-edge spill for the owner before it merges.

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
- The owner answered: look D (the floor as moonlight, a sealed cave black), dim-end perception-threshold, blend-cost
  measure-prototype.
- Built and tested: Rust tests under nextest, `mise run check` and the suite (`mise run test`, 73 s of 120) pass; the
  glow run (software) draws the new look. Merged with main (1399b8b5): check, the suite (73 s of 120) and CI
  (run 48648759279) pass.
- The built look shot from the six places (software, gpc21), on the sheet's shelf folder as `final-*.png`: open
  ground dim under the moon, the sealed tunnel black past the glowstick's pool.
- Measuring, 2026-12-10 22:00: walkers failed (the watching client) and frame outlived its 720 s guard on main
  (7b8e800d) and the branch alike; rob1's `xset q` says "Monitor is Off" (DPMS, 600 s), which holds presentation to
  about once a second (L-BPTSVAKYFEEHHH7C). Nothing measured.
- Measured once rob1's desktop was on screen, two rounds, main (7b8e800d) and the branch (c6eb6253) interleaved,
  from clean clones; the frame runs valid (others 0.0 to 0.6 % of the CPU). p99 in ms:
  - walkers (seven carriers): terrain 6.02 and 6.08 → 7.10 and 6.98; GPU 12.03 and 12.03 → 12.80 and 12.93; actors
    4.16 and 3.84 → 4.06 and 4.67.
  - frame (one carrier): terrain 4.10 and 4.10 → 4.10 and 4.10; GPU 7.30 and 7.30 → 7.36 and 7.23; actors 0.69 →
    0.69.
  - So the nine reads cost seven carriers about 1 ms of terrain, which then sits at its 7 ms budget, one round over
    by a bucket; GPU stays 1 ms inside 14; one carrier costs nothing measurable.
- pi reviewed look D: the logic and shader sound; must, the measurement; shoulds and nits applied: the floor's value
  put to the owner, the blend's brightness over the sim stated as the mesh's corners have it, draft 1 leaving "seen"
  to draft 2, a float test of the floor's ramp, the curve's free slot moved last.
- The night floor shot in software at glow-cave's pit by night with no light carried (`looks/floor-shots.diff`),
  floors 1, 2 and 3 and main, from above, at the tunnel's mouth and under the rock; 12 shots on the sheet's shelf
  folder. Under the rock the mean brightness is 0.077 on main, 0.031, 0.042 and 0.057 at floors 1, 2 and 3; the
  other two places barely change, being open to the moon at level 4. The sheet passes `dert check` (sound).

## Harvest
- [ ] learning: the picture's light curve made a carried light's edge its largest step: today's curve gives the glowstick's last lit voxel 0.24 of full brightness, then black, about seven times the average step inward (0.035); when picking a curve, judge its step at level 0, not only its falloff (refs client/src/sky.h, content/local/view.libsonnet)
- [ ] learning: glow-cave's viewpoints are shot while its carrier is still walking, and how far it has walked depends on the host's load, so its shots cannot be compared from one run to the next; a held first viewpoint (looks/shots.diff, night-tune-cave) shoots it standing still (refs content/sets/glow-cave.jsonnet, scripts/glow.sh)
- [ ] learning: the never-darker rule is tested on light levels, so it passes under any curve; a curve that draws low levels near black meets its letter and not its purpose, and the curve, in each client's local view.json, is not something the server can judge by (refs core/src/content/view.rs, core/src/world/mesh.rs)
- [ ] decision (amends D-DN5S2O3ILYK6OQWP; revises the night slice's unlit-black call): "Pitch black only where neither sky light nor a light source reaches". Context: the owner's night-tune answer (look D, 2026-12-10): "moonlight is not unlit … pitch black is only when there are no ambient light nor light sources", with night-vision devices in view, which need dim shapes and shadows to show at night. Decision: each phase of the day in shared content (time.json) has a sky_floor, 0..=sky_level, interpolated through the day like the level; sky light that reaches a voxel at all is perceived (light::perceived) and drawn at no less than it, and a voxel no sky light reaches gets nothing from the sky. The base day's floor is level 1. Why: an overhang or a cave's mouth by night is moonlit, dimly; a sealed cave is not, so darkness keeps its meaning where it matters; the sim takes the floor as the picture does, one model, so the moonlit overhang is perceived at the floor; whether that level counts as seen is the perception threshold's (the decision below). Consequences: D-DN5S2O3ILYK6OQWP's "night is black without light" reads "black where no sky light and no light source reaches"; a sealed cave stays black by day and night; the floor is content, so a moonless night or another game sets its own (refs core/src/world/light.rs#perceived, core/src/content/time.rs#PhaseContent, client/src/sky.h#SKY_GLSL)
- [ ] decision (amends D-DN5S2O3ILYK6OQWP): "Perception counts a voxel as seen from a threshold light level in shared content". Context: the picture's curve now draws a level at its share of the brightest raised to an exponent (2.2 shipped), so level 1 draws at 0.07 of full brightness encoded, near black; the never-darker rule is tested on levels and passes under any curve, so its purpose (never look hidden while the game counts you lit) is not met at levels 1 and 2. The curve is in each client's local view.json and the server never has it (owner, night-tune dim-end, 2026-12-10). Decision: slice 12's perception counts a voxel as seen from a threshold light level in shared content, chosen against the shipped curve; until then nothing depends on it. The curve's exponent stays local; whether a player may change it is B-JY4HKYVLDYMUESVT's call. Why: only a level in shared content is something the server and every client agree on; choosing it against the shipped curve keeps "seen" where a player can see. Consequences: slice 12 adds the threshold to shared content, with tests that a level below it is not seen; the picture's never-darker test is unchanged in meaning (refs core/src/world/light.rs#perceived, client/src/sky.h#SKY_GLSL)
- [ ] decision: "Night's look: an even light curve, and carried light blended across voxel corners". Context: by night beside a glowstick the old curve (falloff 0.8, floor 0.04) stepped 0.035 a voxel across the pool and then 0.24 to black, and carried light was flat over half of each voxel's square (task/night-tune DESIGN); the owner picked look D on the night-tune sheet (2026-12-10). Decision: view.json's light.exponent replaces falloff and floor, a level drawn at (level / 15)^exponent, shipped at 2.2; a face of every voxel takes each corner of its square from the brightest of the four grid voxels in front around it and blends the corners, nine reads a light; coarse faces keep their pooled cells. Why: equal steps on screen down to black leave no cliff at a pool's edge; the corner blend is the mesh's own rule for sky and block light, so carried light is as smooth, and never below the voxel in front. Consequences: the pool draws brighter than the sim, as the mesh's corners do: half a level to a level mid-square, up to two at a corner where light falls along both of the face's directions, and fades across one voxel the sim calls unlit; dim levels draw darker than before (the moon under open sky 0.27 for 0.33 encoded), mid levels a little brighter; the blend's GPU cost is measured on the reference machine (perf line below) (refs client/src/sky.h#SKY_GLSL, client/src/terrain.c#TERRAIN_FS, core/src/content/view.rs#LightCurveContent)
- [ ] perf: rob1, two interleaved rounds against main 7b8e800d, p99: walkers (seven carriers) terrain 6.02-6.08 → 6.98-7.10 ms against its 7 ms budget, GPU 12.03 → 12.80-12.93 against 14; frame (one carrier) terrain 4.10 → 4.10, GPU 7.30 → 7.23-7.36. The corner blend's nine reads a light cost about 1 ms of terrain under two view-covering grids and nothing measurable under one; the curve and the floor nothing. The fallback that keeps four reads is the corner grid: 28,276 to 30,887 bytes a carried light, +244 KB of session block and +162 KB on the GPU (DESIGN.md, A)
- [ ] process: a drawn run deployed to rob1 while its monitor is in DPMS off fails late and unexplained (walkers' watching client exits; frame outlives its 720 s guard after its wait for a quiet host), main and branch alike; deploy, or bundle-run.sh before a drawn run, could ask `xset q` and refuse at once with "the target's monitor is off" (refs scripts/deploy.sh, scripts/bundle-run.sh)

## Log
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
- 2026-12-10 cause found and four looks prototyped and shot; sheet written for the lead's pi check (not handed out)
- 2026-12-10 sheet revised after pi's check: dim-end's threshold in shared content and a 1.5 exponent shot; blend-cost measures the prototype first
- 2026-12-10 owner (sheet drive-calls/2026-12-10-night-tune, dert shelf): look D, 'moonlight is not unlit … pitch black is only when there are no ambient light nor light sources' (NVGs later show shadows at night); dim-end perception-threshold; blend-cost measure-prototype
- 2026-12-10 built the curve, the blend and the sky's floor (look D with the floor as the sky's)
- 2026-12-10 shot and through CI; the measurement held: rob1's monitor is in DPMS off and no drawn run completes there
- 2026-12-10 pi's review of look D applied; the night floor's value put on a sheet for the owner (drive-calls/2026-12-10-night-floor)
- 2026-12-10 measured on rob1 once its desktop was on: seven carriers' terrain at the 7 ms budget; held for the lead's call
