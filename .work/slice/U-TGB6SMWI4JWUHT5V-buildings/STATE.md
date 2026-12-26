---
phase: execute
parent: U-5CYSGGUJYWKSCQW2
owner:
  - BR
  - claude
created: 2026-12-25
success_criteria:
  - A reviewed design says what kinds of building stand at the map's places and alone, how content describes one so that a mod can add its own, and how the generator lays it on faceted ground from the seed alone
  - 'It says what roofs, doors, windows and stairs are in the world: what they stop, how they open and break, what falls with a broken wall, what is sent and saved, and what it all costs client and server'
  - Pictures from the real client show one place of each size built by that description, near and far, by day and by night, and the owner has said what they think of them
  - What has to be built is written down as work of its own
---

# slice/buildings

## Purpose
Say what a building in the game is. The new map has farms, villages and towns whose houses are stand-ins, and the owner has approved a look for buildings that so far exists as single models and as walls of blocks without real roofs or doors.

## Scope
In:
- the kinds of building, by the size of a place and for those that stand alone, and what each gives in play
- how content describes a building: its rooms, storeys, openings, blocks and trim
- roof, door, window, stairs and ladder as things in the world, for players, zombies, shots, sight and light
- how a building meets sloping ground, a street and its neighbours, as far as one building goes
- a trial for the owner's eyes, never merged

Out:
- the wall's finish: designed, and built by task/wall-finish (U-HG42FPJ3L3D4QEKZ)
- where places, roads and lone buildings lie: slice/faceted-ground's DESIGN-map.md
- streets and junctions (B-GACNBKTOZVA42XTA): here only what a building asks of them
- loot tables and what is in them (B-EBVNDH3P7QDR55NL, milestone/survival-loop): here only that a kind names one
- the building of what is designed here

## Context & constraints
- The owner, 2026-12-23: yes to building on the study's houses, garages and government buildings (sheet look-things); a few plain lone buildings of little worth, "a simple little cattle shack in the middle of nowhere" (D-JIDMXODZFTHDWVYM).
- The owner, 2026-12-25: walls of real blocks in the look as tried; bare brick in half-metre blocks; a wall the same inside and out for now (task/wall-finish, DESIGN.md, section 6).
- The owner's wish of 2026-12-18: lower floors joined by stairs, the top one or two only by a ladder (B-4DLQXVVWARCWELCG).
- A player can break any block. An ordinary zombie breaks what is no tougher than wood, so brick, concrete and stone hold against it (D-SZX7757CNX3HFAQY). Every building's walls and floors do today; a floor or a wall that is to give way is laid of wood. Any built block is a target (D-3SOHCVQ423MB7P2D).
- A changed generator starts worlds anew, so this goes with the new map's.

- Asked by milestone/first-game (its PLAN.md on main, slice 7; mork-game-2, 2026-12-26): a plan can name spots (bed, counter, board) and say which cells are a room. The save holds goods and claims by map square, building, and spot or room, so these names must be stable. Leave room for it when the plans' format changes for the look, and agree the format with that session before it is settled. A spot belongs to a layout, in the plan's own cells before stretch, mirror and turn, so that every variant carries it along. Also asked: for each door, where a person comes to it from the road, and how long that last stretch is. The roads themselves, as lines, come from the ground's map (mork-core-2).
- One design for all of it was reviewed twice and found not sound twice, so what held is in DESIGN.md and what did not is a unit each. The order is DESIGN.md's section 6, top to bottom: what can overturn the rest comes first.

## Evidence
- Criterion 1, in part: which kinds, and how one is placed on facets, stood both reviews (shelf, `building-kinds/design-review.md` and `design-check.md`). How content describes one is open.
- Criterion 2, in part: what a town of bare blocks costs to draw, on the reference machine: at most 3.97 ms of terrain's 7 (trial/town-cost; shelf, `town-cost/rob1-summary.txt`).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
