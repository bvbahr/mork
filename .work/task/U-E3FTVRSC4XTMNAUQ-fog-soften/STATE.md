---
phase: finalize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - The last stretch of the fog blends to the sky where sky light reaches, continuously in the sky light, so the owner's marked edge stays softened; places no sky light reaches stay dark to the end, lit or not, and cave fog's darkening holds nearer in
  - Before and after horizon shots from the frame run's horizon view, and the owner's marked view, set side by side for the owner's look; glow-cave-day's tunnel at the base share shows the lit walls still dark
  - The cost on the reference machine's terrain step stays inside its share, judged or argued from the shader change
  - Check and the suite pass
---

# task/fog-soften

## Purpose
At the shipped fog, terrain the sky only partly reaches ends a few levels darker than the sky where the view ends, an edge the owner marked; the owner's call is to soften it.

## Scope
In: the last stretch of fog blends to the sky's own colour where the place's sky light reaches, continuously in it (a place no sky light reaches stays dark to the end; the owner, 2026-12-12, lit-cave: narrow), in the terrain and actor shaders (SKY_GLSL's `fade`), the stretch a content tunable (`view.json`'s `fog.to_sky`); shots of the frame run's horizon view before and after on the reference machine, and the owner's marked crop.
Out: cave fog's darkening nearer in (D-UHPLHWSKSBGO7K5L, kept); unlit places, black at any distance (D-DN5S2O3ILYK6OQWP); the fog's distances and curve (the floating crown, a backlog item).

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
- The sheet's first option let the last stretch of fog blend to the sky regardless of sky light; review 41's lit-cave call narrowed it to where sky light reaches. Cave fog's darkening stays as the owner picked it (darken) nearer in.


## Next
Take the horizon and glow-cave-day tunnel shots on the reference machine (`mise run deploy U-E3FTVRSC4XTMNAUQ frame` and `mise run deploy U-E3FTVRSC4XTMNAUQ glow-cave-day`) to confirm the marked edge stays softened and the lit tunnel walls stay dark at the base `fog.to_sky` 0.5 on the reference GPU, then review, harvest and close.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- The change (narrowed per owner's 2026-12-12 `lit-cave = narrow` call): `fade` (`client/src/sky.h#SKY_GLSL`) takes the fog and the distance; its haze, the sky's colour at the place's sky light, turns linearly to the sky's own colour over the fog's last `to_sky` share of its depth, scaled by `min(sky_light_level, 1.0)` so that any place sky light reaches (`sky_light_level >= 1`) melts to the sky at the fog's end while places no sky light reaches stay dark to the end, lit or not, with a continuous transition across `[0, 1]`; unlit places stay black. The share is content, `view.json`'s `fog.to_sky`, 0.5 in the base set (104–128 m of the shipped 80–128 m fog); `glow-cave-day` no longer pins 0.05 and inherits the base 0.5 directly, as do the trial and enclosed sets with their scaled fogs. Terrain and actors build the fog's uniform alike (`fog_of`).
- Cost, argued: narrowing replaces `min(level, 1.0)` with `min(sky_light_level, 1.0)` — zero extra instructions over the previous shader (which itself added a subtract, a divide, a clamp and a mix per terrain and actor fragment, no read, no branch, no further `pow`). The earlier reference-machine frame runs (below) therefore still bound the cost; the lead's `frame` deploy on the reference machine re-checks it.
- Local verification on this host (`llvmpipe` under Xvfb, before vs after narrowing, both at `fog.to_sky` 0.5; shots in `/scratch/agent1/mork/U-E3FTVRSC4XTMNAUQ-shots/`):
  - `glow-cave-day` tunnel (`tunnel-before.png`, `tunnel-after.png`, `tunnel-changed.png`): 25,282 pixels differ, max channel diff 128; changed pixels' mean RGB moves from (20.0, 29.3, 29.2) (blue-grey haze) to (3.6, 9.1, 4.6) (dark near-black green); never-darker check passes with 0 darker across `tunnel`, `behind` and `open`.
  - `frame` horizon (`horizon-before.png`, `horizon-after.png`, `horizon-changed.png`): max channel diff 1 of 255 (59,527 pixels shifted by 1 from the game clock advancing between runs); the marked surface edge stays softened.
- After the narrowing: `env -u MORK_OUT mise run check` passes, within its 60 s budget on the loaded build host; `mise run test` passes (115 s of 151, unmeasured: 886 Rust tests passed / 9 skipped, 8 doc tests, 1461 C unit checks linux + ASan, 597/600 UI checks linux/ASan, client, window-without-assets, window-ui and window-play all green).
- Earlier reference-machine evidence (before narrowing, at `min(level, 1.0)`):
  - The review (pi, through the lead): no Must; S1–S4 and N2–N4 fixed in the review commit; N1 does not apply, as no test asserts the rendered blend (view.rs's tests read the base view and validate `to_sky` only).
  - The standing frame run on the reference machine (powersave; the run lock held; others 0.5 and 0.1 % of the CPU), one run each, the base 88cc3781 then be1f8f42, both exit 0. Shots in drive-calls/2026-12-11-fog-soften (dert shelf): {horizon,near,far,cave}-before.png, -after.png, -changed.png (every pixel that differs at all), and marked-before.png, marked-after.png, the owner's marked crop of the horizon view (drive-calls/2026-12-11-terrain-cull/owner-marked.png's frame).
    - horizon: 927 pixels differ, by at most 50 of 255, the slivers cave-fog darkened at the fog's far end, now the sky's colour; two runs of the same fog differ in 10 (the base against cave-fog's merge shot). In the marked crop the slivers in the owner's cyan box are gone; the floating crown in the magenta box is unchanged: it has the full sky, so sky light never darkened it, and its contrast is the fog's distance ramp, outside this call.
    - near and far differ only on the walking actors' poses (1014 and 1658 pixels), cave not at all.
    - After the review's fixes (ab501ed3), a third frame run (others 0.4 % of the CPU, exit 0): the horizon and cave shots are pixel-identical to be1f8f42's, near and far differ only on the walkers' poses (30 and 114 pixels), so the shelf's shots stand; GPU 6784 / 5489, terrain 4096 / 3450, actors 688 / 618, p99 in the same buckets. Logs: $MORK_OUT/deploy/U-E3FTVRSC4XTMNAUQ-ab501ed3a7/frame/.
    - p99 (bucket) / mean, µs, base then branch: GPU 6784 / 5491, 6784 / 5479; terrain 4096 / 3439, 4096 / 3422; actors 688 / 617, 688 / 618; the frame thread's CPU 3104 / 1583, 3232 / 1550. Every p99 the same bucket but the frame thread's, a CPU figure a shader does not move; inside D-CBCY4M2MH23FPM7A's budgets. Logs: $MORK_OUT/deploy/U-E3FTVRSC4XTMNAUQ-88cc378195/frame/ and -be1f8f420a/frame/.
  - A lit place no sky light reaches, for review 41's call: glow-cave-day's check run on the reference machine at main e411d620, once at its pinned `to_sky` 0.05 and once with 0.5 as a local, uncommitted change to the set (bundle e411d6200b-9aadd0f1), both exit 0. Its tunnel view, the carrier 9 m off in fog of 2–14 m, puts the glowstick-lit walls inside the half's stretch (8 m on), so no farther view was needed: 25036 pixels differ, by at most 103 of 255, all round the carrier. The lit walls, near black and green (about 5, 12, 6) at 0.05, turn dim blue-grey (about 22, 30, 32) at 0.5, a sixth of the way to the sky's (150, 185, 225); the steps above 60 are the carrier's own outline, which stands a little differently between runs. Of the set's other views, behind differs in 220 pixels (at most 25, the carrier) and open in 2128 (at most 4). Shots on the shelf: drive-calls/2026-12-11-fog-soften/litcave-pinned.png, litcave-half.png, litcave-changed.png. Logs: $MORK_OUT/deploy/U-E3FTVRSC4XTMNAUQ-e411d6200b/glow-cave-day/ and -e411d6200b-9aadd0f1/glow-cave-day/.
- Narrowed, on the reference machine (rob1, powersave, run lock held, others 0.5 % of the CPU; bundle 5e1a4b6c46), `mise run deploy U-E3FTVRSC4XTMNAUQ frame` and `glow-cave-day`, both exit 0. glow-cave-day's tunnel at the base to_sky 0.5: the glowstick-lit walls stay dark green, as at the old 0.05 pin (shelf drive-calls/2026-12-11-fog-soften/litcave-narrow.png beside litcave-half.png and litcave-pinned.png); frame's horizon keeps the marked edge softened (horizon-narrow.png beside horizon-after.png). Logs: $MORK_OUT/deploy/U-E3FTVRSC4XTMNAUQ-5e1a4b6c46/.
- Cost after narrowing (the same frame run): GPU p99 6720..6783 / mean 5333 µs, terrain p99 4096..4156 / mean 3426, actors p99 520..527 / mean 470: the base's buckets (GPU 6784, terrain 4096), means within 20 µs of it; inside D-CBCY4M2MH23FPM7A's budgets.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: D-UHPLHWSKSBGO7K5L amended: over the fog's last stretch, a content share, the colour turns to the sky's as far as the place's sky light reaches, and a lit place no sky light reaches stays dark to the end → amended on main with the owner's lit-cave = narrow call (2026-12-12)
- [x] learning: L-5GIKIV5HAOJP4F54's observation is answered by this change → marked resolved on this branch; slice/night DESIGN's "Fog in caves" item updated with it
- [x] perf (→ the closing commit): fog's last stretch adds a subtract, a divide, a clamp and a mix per terrain and actor fragment, no read or `pow`; narrowing replaces `min(level, 1.0)` with `min(sky_light_level, 1.0)` (zero extra instructions); argued trivial, and one frame run each side on the reference machine keeps GPU, terrain and actors p99 in the base's bucket, means within 20 µs (Evidence). No gap.
- [x] backlog: the floating crown in the owner's marked view stands out by the fog's distance ramp, not by sky light; if the owner wants it softened too, that is the fog's curve or distances, another call

## Log
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
- 2026-12-11 the base's frame run on the reference machine (88cc3781); fog's last stretch turns to the sky's colour, `fog.to_sky` 0.5
- 2026-12-11 the change's frame run on the reference machine; shots on the shelf, held for the owner's look
- 2026-12-11 pi's review through the lead: no Must; the Shoulds and Nits fixed, the decision, the learning and slice/night's DESIGN amended
- 2026-12-11 merged to main (branch CI 48838851125; check and the suite at the merge, 94 s of 151); held for the owner's look
- 2026-12-11 glow-cave-day's tunnel at `to_sky` 0.05 and 0.5 on the reference machine, for review 41's call; litcave shots on the shelf
- 2026-12-12 owner (2026-12-12, fog-soften sheet): look = ship: the far end stays softened at fog.to_sky 0.5
- 2026-12-12 owner (2026-12-12, fog-soften sheet): crown = backlog: the floating crown is its own fog-curve call, filed as B-I3YO6HHX7WEN5N2P
- 2026-12-12 owner (2026-12-12, fog-soften sheet): lit-cave = narrow: places no sky light reaches stay dark to the end; full far-end softening where sky light reaches, with a continuous transition; the shader's blend, this task's scope and criteria and the decision's consequences change, and the horizon and tunnel shots are retaken
- 2026-12-12 coder started on task/fog-soften (narrow the blend)
- 2026-12-12 narrowed `fade`'s `skyward` to `min(sky_light_level, 1.0)`, removed `glow-cave-day`'s `to_sky: 0.05` pin so it inherits the base 0.5, verified before/after tunnel and horizon shots on this host (`llvmpipe`), check and suite green
- 2026-12-12 review (gpt-6.3-astra): shader correct, no Must; the Harvest's stale decision line and two Evidence nits corrected
- 2026-12-12 reference machine at 5e1a4b6c: frame and glow-cave-day both exit 0; logs /scratch/agent1/mork/795c93c16bdb/deploy/U-E3FTVRSC4XTMNAUQ-5e1a4b6c46/
- 2026-12-12 merged to main (CI 48918367372 linux and windows)
- 2026-12-12 phase execute → finalize
