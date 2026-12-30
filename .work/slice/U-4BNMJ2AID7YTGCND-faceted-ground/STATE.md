---
phase: execute
parent: U-PCVPSGR2BQ3ZLP6E
owner:
  - BR
  - claude
created: 2026-12-23
success_criteria:
  - 'A player''s and a mob''s body walk, land and stand, and a player''s jumps, on facets and on dug or placed blocks without sticking, sinking in or passing through: in low tunnels and across the seam between facets and blocks, with the server and prediction agreeing'
  - On gentle natural ground a player and a mob walk up a single block, wherever it stands, and two are a wall
  - 'Natural ground is one surface: it is drawn, walked, shot at, dug and built against where it is seen, and in dug ground within about 10 cm of it; far hills are drawn as facets too'
  - Natural ground is walked up to a steepness that content sets, 50 degrees to start with, the same for players and zombies
  - A mob far from players stands on the same ground, and does not jump when a player comes near
  - The generator gives the same ground on every platform, checked by hash, and the owner has judged its hills from the real client
  - What several players dig and build at once lands whole or not at all, looks the same to all of them, and survives a save and a rejoin
  - Its cost to draw, to walk on and to rebuild after a dig is within the standing budgets on the reference machine at its performance setting, or a budget the owner rules
---

# slice/faceted-ground

## Purpose
The facets become the ground of the game: what one sees is what one stands on, shoots at and digs. The owner chose it on 2026-12-23 (D-BBQJOQ6UQIO44Q34).

## Scope
In:
- a body's box against facets and blocks, first and alone: nothing after it starts before it works
- the generator as a depth at the nodes of a lattice, in whole numbers, with the relief of D-EMEOATUI2UBTABFN and a roughness that follows from the place (D-NX5OKNFBX6N4WQQT)
- drawing near and far, rays, sight, light, digging, placing, saving and prediction on that ground
- what each part costs, measured as it is built and from the box on, and what could make it cheaper, weighed before the part is settled
- the base game's change from the old ground to this one, and then taking out the slopes that slice/ramps derives: task/base-on-facets. On main since 2026-12-30 the new ground is a content set of its own, and the base set is as it was
Out:
- how maps are laid out, with their kinds of country and roads: designed in task/map-design (U-B3DYJFH5EUPAZBQV), and DESIGN-map.md here is what the generator is built to
- vehicles and the engine decision (milestone/vehicles)
- ground left hanging (U-NKRKKR4ZQKDC7326)
- a way for a player to build a slope: a goal of milestone/vehicles

## Context & constraints
- The owner said yes to the success criteria, to their order and to far hills in facets on 2026-12-23 (sheet rough-ground, plan = yes), with "let's also measure and see if there are choices we can make to improve performance".
- The box has to hold on ground as rough as the trial's, the roughest drawn so far, and on calm ground: the owner wants terrain of every kind (D-NX5OKNFBX6N4WQQT).
- The design is task/look-study's DESIGN.md, "The ground", with what its trial showed and what is not worked out. The trial's code (task/look-ground) is thrown away, not merged.
- Worldgen is bit-exact on every platform (D-276Z5EFVMZJ73CIW). The trial's hills are not: they are worked out in floating point.
- Every mob near a player takes the same step as a player (D-PEN2IMC2LDAPWBO2). Far mobs read ground nobody holds within a bound of reads, and how they find the facets there is open.
- Main's voxels are the ground until this one replaces them. slice/tiers is built against them.
- The owner approved for the horde that a zombie "walks up single blocks" (sheet straight-zombies, goal, 2026-12-23), and zombies do not jump. On facets a placed block's height depends on where the ground passes through the grid. Counted over the trial's fields where they lean less than 12 degrees, for a body before each side of each block: today's step_height of 0.6 m fails at 27 to 31 % of the single blocks and walks 0.1 to 0.5 % of two. At 0.75 m it is 3 to 7 % and 3 to 7 %, at 0.7 m 10 to 13 % and 0.4 to 3 %. So no step_height keeps both, and a horde that slides along a wall finds the low place. The rule to try in the box's proof counts blocks: one marked cube on natural ground is a step whatever its height, two are a wall. It would amend D-4DJW22T654YXHX4K, which goes by the rise. The owner was told so on the sheet rough-ground; if the rule does not hold, they are asked again.
- Main's ground changing under slice/tiers and slice/bashing means measuring their runs on the reference machine again. So the box is proved on a branch beside them, and the new ground lands after the first version of bashing (the owner, 2026-12-23, sheet rough-ground, plan = yes).
- A kind of enemy that finds routes would need the walkability graph worked out anew on facets. The horde's zombie does not (D-4CAVBY52XNUR55NB).
- Slice/bashing comes right after slice/tiers: zombies break blocks, natural ground included, with a toughness for each block. What one broken voxel takes away on facets is the same question as a dig (the voxel and the slivers it owns), and needs its word here.


## Next

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
Criterion by criterion, on task/building-plans at afaa9ffc3 (2026-12-29). The figures and their commits stand in the tasks named. It is on main since d8aeb9d69 (2026-12-30); what was left over is in the backlog items named here.

1. **Bodies walk, land, stand and jump without sticking, sinking in or passing through: met.** task/facet-body: every named fault was seen red in its test; roaming bodies stay clear of the ground in every tick asked (`roaming_bodies_stay_clear_of_the_ground…`), and of 1.31 million walks on the game's own ground 365 are held for 5 s with a way open at an angle (B-CS47RJHDLV6YOIJP; the owner left the narrow gullies as they are, 2026-12-28). The server's step and the prediction's replay agree, over edits too (`predict/faceted_tests`), and the client guesses only what the server will do since task/guess-agrees (D-UV44YD77AUGKZZXN).
2. **One block is walked up and two are a wall: met,** as the owner amended it on 2026-12-25: a hanging block counts as two (D-MFMGBNQYWUHHQKIB). Under 28 degrees all single blocks on calm ground and 99.9 % on rough are walked up, the rest being hanging ones; two blocks stood before, never. Slid along, a row of twos is got over at 0 to 2 % on calm ground and 0.4 to 6 % on rough.
3. **One surface: met but for what is listed.** Drawing, body, rays, digging and placing read the same depth field (D-BBQJOQ6UQIO44Q34); tests hold the drawn surface closed, near and far, dug or built on. A client walked 57.5 m with no correction and 71.9 m with six digs. The known specks (a thin sliver's tip and very narrow openings, B-HGZFMUDSAIBXUTBX; the aim's box on a slope, B-PZGGUBA2H4EBOI2P) are in the backlog.
4. **The steepness limit: met.** Players and zombies share one rule (D-6ADMZFXJIZQU42TI), and the shared content names it: `walk_slope_sq`, compiled from 50 degrees, at most 64. On one hillside a player, a near and a far zombie climb at 50 and stop at its foot at 30 (server/src/sim/walk_slope_tests.rs).
5. **Far mobs stand on the same ground: met.** A zombie near a player and one far from any, promoted on its way, end within 15 cm of each other among trees, and take the same way over roofs and porches (`sim/plants_tests.rs`, `shaped_tests.rs`, `porch_tests.rs`); hordes come out on that ground (D-4QEZNISSYN2OVJCL).
6. **The same ground everywhere, and the owner's judgement: met.** The map's places, roads, tunnels and depths, and finished chunks with their plants at a border, two tunnels' mouths, a porch and a wood, are pinned and checked on CI's Windows as well (`the_ground_is_pinned_across_builds`, U-UXPCUMYHEOROTCVJ, 5704b651d). The owner played it in the real client on 2026-12-26 (sheet new-looks): moving, digging and building feel right, and yes to bends, spacing, tunnels and floors; crags and mountains became rock on their word (D-NUPQAH6Q7KKYPVIN).
7. **Several players dig and build at once: met.** Three players, one on a bad link, dig and build over a corner and an edge of chunks in four rounds: every build lands whole or is refused, all three hold, draw and walk the same ground, and find it again after a restart (`scenarios::dig_together`, in the named suite). Three builds of one tick do what they do one after another, and a save never holds a build in part (`sim/torn_build_tests.rs`). No fault of the game was found (U-2BXAJTDY42O36JUX, 51147f943). Not shown over sockets: one build over four chunks, for which the ground there has no place.
8. **The cost: met, but for flashlights in three views.** The body's step, a siege at steep ground, a chase, the shipped view and the squares of the map hold their limits on the reference machine, and the whole load scenario, the lit horde at arm's length in it, holds all 20 budgets on the code that goes to main, 507250ae8 (2026-12-30, `20261230T003552Z-scenarios` in the shelf's store): worst tick p99 4.35 of 8 ms, GPU p99 9.1 of 14, join 2.81 s of 5, a player's edits 496 of 500 kbit/s. One flashlight before a house and at its porch is within terrain's 7 ms (D-MWGTGN6IT2ARCEVZ). Zombies at arm's length by night take 3.1 ms of their 4 since the new figure (77982174c). Over a limit, of terrain's 7 ms: a friend's flashlight from behind by 0.02, one flashlight under a building's overhang with the body out of the picture, 8.0 (6.9 with it), and two flashlights at a porch, 7.6 (the whole frame there 9.2 of 14). The owner lets the two flashlights at the porch stand while the whole frame stays within 14 ms (the shelf's sheet `graphics-limits`), and since 2026-12-30 the other two by the same rule, once the whole frame is measured there, which it isn't yet: B-7F7MUNTXV7CETW2H.

**The car spike, before the slice's own work** (task/look-ground at ba7b8dfd, Rapier 0.36.1; one 1.9 t 4x4 on cast wheels, tuned on flat ground and then frozen; no driver's skill), over the same 71 gentle lines of 40 m and 102 climbs of 30 to 35 degrees:

| Ground | Finished at 5 / 10 / 15 m/s | Ride, median g RMS | Climbs made at 5 / 10 m/s |
|---|---|---|---|
| `facets`: the trial's, as the owner saw them (nodes moved by up to 0.45 m) | 76 / 35 / 15 % | 1.05 / 1.86 / 2.43 | 9 / 26 % |
| the same hill as ramps | 76 / 44 / 30 % | 0.87 / 1.67 / 2.48 | 5 / 15 % |
| `half`: half the noise and half the bumps | 99 / 94 / 73 % | 0.54 / 1.28 / 2.03 | 66 / 79 % |
| that hill as ramps | 100 / 87 / 73 % | 0.46 / 1.18 / 1.92 | 25 / 56 % |
| `mixed`: calm up to a lean of 12 degrees, the trial's from 28 | 94 / 92 / 83 % | 0.33 / 0.70 / 1.23 | 20 / 42 % |
| that hill as ramps | 100 / 94 / 83 % | 0.34 / 0.75 / 1.44 | 7 / 26 % |
| `calm`: a third of the noise and no bumps | 100 / 100 / 94 % | 0.24 / 0.48 / 1.09 | 73 / 93 % |
| that hill as ramps | 100 / 99 / 87 % | 0.28 / 0.60 / 1.37 | 40 / 68 % |
| half-metre steps | 1 / 0 / 0 % | - | not run |

- The roughness of the field decides whether one can drive. On `calm` facets do as well as ramps or better, and climb better on every field.
- A car sprung better for it closes 14 % of the gap in ride between the trial's facets and `calm` at 5 m/s and 20 % at 10. So it is mostly the ground.
- Across a hill (one course) only `calm` is finished at all three speeds. `mixed` stops the car where the hill is steep, as it is meant to; 54 % of the trial's stage is steeper than 28 degrees and 10 % gentler than 12, so it shows more of the rough than a world would.
- The limit said before the first drive was 0.30 g over the gentle and the hill course at 5 m/s: `calm` 0.16 and 0.31, `mixed` 0.36 on the gentle one and stuck on the hill.
- One voxel placed on natural ground and driven over at 5 m/s: 0.85 g on `calm`, 0.36 g on its ramps.
- `calm` loses the knolls and the bare rock of the trial's hill near by; `mixed` looks like it there and keeps the lumps of the steep hills.

What the spike says of Rapier is milestone/vehicles' evidence (U-PCVPSGR2BQ3ZLP6E).
- CI at 507250ae8, run 52642304328, 2026-12-30: Linux, Windows and the run on Windows pass. The suite on deb19 at 77982174c, whose code is the same: 3,634 tests in 139 s of 158. The named suite at dc0943e42, which differs in the harness alone: 4 of 4.
- The owner on the damage marks on trees and rocks as built, 2026-12-30: "yes, the marks are okay".

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
