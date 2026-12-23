---
phase: initialize
parent: U-PCVPSGR2BQ3ZLP6E
owner:
  - BR
  - claude
created: 2026-12-23
success_criteria:
  - 'A player''s and a mob''s body walk, jump, land and stand on facets and on dug or placed blocks without sticking, sinking in or passing through: in low tunnels, across the seam between facets and blocks, and up onto a block standing 0.25 to 0.75 m, with the server and prediction agreeing'
  - 'Natural ground is one surface: it is drawn, walked, shot at, dug and built against where it is seen, and in dug ground within about 10 cm of it'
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
- the generator as a depth at the nodes of a lattice, in whole numbers, with the relief of D-EMEOATUI2UBTABFN
- drawing, rays, sight, light, digging, placing, saving and prediction on that ground
- taking out the slopes that slice/ramps derives, once the box is shown to work
Out:
- vehicles and the engine decision (milestone/vehicles)
- ground left hanging (U-NKRKKR4ZQKDC7326)
- a tool with which a player builds a slope, until the owner says what it should be

## Context & constraints
- The success criteria are a proposal. None is the owner's yet, and the slice does not leave initialize before they are.
- The design is task/look-study's DESIGN.md, "The ground", with what its trial showed and what is not worked out. The trial's code (task/look-ground) is thrown away, not merged.
- Worldgen is bit-exact on every platform (D-276Z5EFVMZJ73CIW). The trial's hills are not: they are worked out in floating point.
- Every mob near a player takes the same step as a player (D-PEN2IMC2LDAPWBO2). Far mobs read ground nobody holds within a bound of reads, and how they find the facets there is open.
- Main's voxels are the ground until this one replaces them. slice/tiers is built against them.
- Slice/bashing comes right after slice/tiers: zombies break blocks, natural ground included, with a toughness for each block. What one broken voxel takes away on facets is the same question as a dig (the voxel and the slivers it owns), and needs its word here.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
1. When the car spike on task/look-ground has reported: one sheet for the owner, reviewed first. It asks for these criteria, and for new words for slice/ramps' first and fifth criteria and milestone/vehicles' first two, with its Purpose and Scope. It also asks whether far ground is drawn in facets.
2. The first step after the owner's yes is the box, tested on low tunnels, the seam between facets and dug or placed blocks, a step up onto a block standing 0.25 to 0.75 m, cliff edges, roofs of rock, and the server and prediction agreeing on all of it. It needs a rule for going down, jumping or falling onto ground past the limit.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
None of the criteria is met. What the car spike has shown so far (task/look-ground at 24a1f0d9, Rapier, one 1.9 t 4x4 on cast wheels tuned on flat ground; physics only, not timed), over the same 71 gentle lines of 40 m:

| Ground | Finished at 5 / 10 / 15 m/s | Ride at 5 m/s, median g RMS | Climbs of 30 to 35 degrees made at 5 m/s |
|---|---|---|---|
| the trial's facets, as the owner saw them (nodes moved by up to 0.45 m) | 76 / 35 / 15 % | 1.05 | 9 % |
| the same hill as ramps | 76 / 44 / 30 % | 0.87 | 5 % |
| facets, half the noise and half the bumps | 99 / 94 / 73 % | 0.54 | not run |
| facets, a third of the noise and no bumps | 100 / 100 / 94 % | 0.24 | 73 % |
| that last hill as ramps | 100 / 99 / 87 % | 0.28 | 40 % |

So the roughness of the field decides whether one can drive, and facets do no worse than ramps on the same calm hill. A field that is calm where it is gentle and rough where it is steep (D-EMEOATUI2UBTABFN) is being tried.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
