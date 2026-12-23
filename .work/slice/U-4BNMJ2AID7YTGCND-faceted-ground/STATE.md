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
- taking out the slopes that slice/ramps derives, once the box is shown to work
Out:
- how maps are laid out, with their kinds of country and roads (task/map-design, U-B3DYJFH5EUPAZBQV), which the generator is built to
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
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
The box, on a branch of its own beside slice/tiers, and nothing else of the slice before it works. Its design is read by the reviewer before code.
1. It is tested on low tunnels, the seam between facets and dug or placed blocks, a step up onto a block standing 0.25 to 0.75 m, cliff edges, roofs of rock, and the server and prediction agreeing on all of it, on the trial's rough field and on the calm one. It needs a rule for going down, jumping or falling onto ground past the limit.
2. What a body's step costs on facets is measured against today's step on the same machine, for one player and for the horde's 256 hunters, whose tick has 8 ms at p99. What it may cost is written down before the first run.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
None of the criteria is met. What the car spike has shown (task/look-ground at ba7b8dfd, Rapier 0.36.1; one 1.9 t 4x4 on cast wheels, tuned on flat ground and then frozen; no driver's skill), over the same 71 gentle lines of 40 m and 102 climbs of 30 to 35 degrees:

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

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
