# What a building in the game is

This holds what two reviews found in order. What they did not is left out here and has a unit of its own (section 6), so that nothing is built on it by mistake. The whole text they judged, with its figures, is on the shelf: `building-kinds/design-after-fixes.md`, `design-review.md` and `design-check.md`.

**Central rule.** Whatever stops a body, a shot, a look or light is a block. A model only covers it, and never hides a usable opening, hints at an obstacle that is not there, or conceals a broken block. Without this a horde would break one thing and a player would see another.

## 1. Which buildings

Storeys are 3.0 m, 2.5 m of it clear. Outer sides are an even number of half-metre voxels. Every building can be entered.

| Kind | Storeys and ways up | What it gives in play |
|---|---|---|
| **Hut**, 4×4 m | one room, one door | a trap while something stands at its door |
| **House**, 8–10×6 m | one storey with a loft up a ladder, or two joined by a stair | a short hold; a front and a back door in line, to run through |
| **Barn**, 10×8 m | open gates opposite each other; a hay loft inside, up a ladder | a hall to draw a horde through, a gallery above it |
| **Shop**, 10×8 m | glazed front, a back room out of sight from it, a ladder to a flat roof | shut to the street; a low lookout all round |
| **Block**, 12×10 m, 3–5 storeys | stairs below, a ladder for the top one or two (the owner's wish, B-4DLQXVVWARCWELCG), a flat roof | the stronghold of a town |

Barn and shop differ by their ways through and not by their names. Towers wait for models that stop a body.

**The weakest way in** is always the door, or a gate that stands open: with a strength of 12 blows, which is a guess, a door takes less than any window. A window takes one hunter 40 blows (*worked out* from the packs' strengths). Walls and floors of brick, concrete and stone hold for good against an ordinary zombie, and wood gives way (the owner, 2026-12-25, task/walls-that-hold). So a house is taken by its doors, its windows and its wood, and what each part is built of is a choice about play: a loft or a barn wall of wood is a way in, a slab of concrete is not. What a stooping hunter saves by stepping on a sill is not known: its blows go to the sill as well.

**How safe a high place is, no choice of buildings settles.** By bashing's rules a hunter hits the lowest *solid* block above its head, within 1.5 m of it, and breaks it only where it is strong enough for it: a floor of wood falls to an ordinary zombie, one of brick, concrete or stone holds. It never climbs through a hole. A ladder is not solid, so a player on a ladder's top over an open hatch is out of reach in a hut's loft as on a tall block, and on any ladder a player builds. Capping the height of buildings would not change it. It is the horde's matter, and the horde's milestone knows.

## 2. How content describes one

**Drawn plans**, one letter a voxel column, beat rooms made by rules, whose odd results nobody has looked at, and pieces that are joined, whose roofs show seams. Load can check every variant of a drawn plan, and an author keeps the ways through a building in hand.

**The order that makes a plan come out twice alike:** pick the storeys, stretch by whole even slices, mirror, turn by quarters, then set the corner on an even voxel. A second order would give another building from the same seed.

What a building holds stays on the server (D-FM5HROUS7T3JWQNK). Its blocks and look follow from the seed on both sides.

## 3. Placing on faceted ground

1. The variant is chosen first, since the door's place hangs on it.
2. The corner goes on even voxels inside the plot. The plot's margin grows from 4 to 11 voxels for the plants' sake, so 12 here.
3. The floor goes on the whole metre nearest to the ground before the front door: then no building stands perched on flat ground, and its blocks sit on the grid of the far mesh.
4. The ground may lie at most 1.0 m over a floor, as in DESIGN-map.md today, so that a window's sill is never buried, and at most 2.0 m under it, where it is 1.5 m today: the rounding takes up to 0.5 m of what a slope needs. The foundation goes 2.5 m down.
5. Every door outside gets its steps and a landing of 1 m, and a body has to be able to walk to it over the real facets. Otherwise the next spot is tried: four for a lone building, a bounded number in a place.

Natural ground is cleared inside rooms and on landings. A building stays up when the ground under it is dug away, as everything built does today.

**What this changes in DESIGN-map.md,** which takes it with map-squares' figures: "Which" and `lone`'s content name plans in place of sides and height; "Where" takes the five points above; a lone building's entry packs its variant into the bits of its turn and door; the density and door checks run again.

## 4. What parts are made of

| Part | Stops a body, a shot, a look, light | Breaks or opens |
|---|---|---|
| Flat roof, floor, stair | all four | as its material |
| Door, 1×2 m | all four shut, none open | a player uses it, a zombie breaks it |
| Window | body and shot, not look and light | two blows a voxel of glass |
| Ladder | none | as today |
| Sill, porch, trim | none | goes with the block it hangs on, and comes back with it |

Nothing about a cover is sent or saved, as it follows from the blocks.

**A window has no pane.** The ground's shader writes no transparency, and a pane that a player cannot see through while a zombie can would be a lie. So glass blocks draw no faces up close, and a cover shows sash, bars and a glint. This gives a free view through the opening and no more: what a zombie notices hangs on the light on its target, so a player in a lit room may be seen by one they do not see.

### To be answered by the design of the doors
It is written just before doors are built, once bashing is on main.
- **Eight blocks that act as one.** A door can lie in two chunks. One of them may not be loaded, may be refused by a full store, or may be saved or received without the other, and a server that edits one voxel at a time leaves half a door.
- **Damage** has to last through opening and shutting, digging, a crash and a restart, or a door is mended by using it.
- **Four doors broken in a tick** are 32 edits, against four breaks a tick today.
- **Two who use a door at once** undo each other, a hand can reach through a wall, an open doorway leaves nothing to aim at, and a body can step in while the answer is on its way.
- **Room to store and send.** A town of the trial holds 417 doors in hundreds of chunks. A door left open differs from the seed for good, so nothing is won back, and it has to be said what happens when the store is full.
- **A pack at a door 1 m wide,** and a hole three blocks high that lets a stooping zombie in and no player.
- **A leaf that lies open** needs a stretch of wall beside it that no way crosses.

## 5. Far off

A building's chunks are never drawn coarser than 1 m: at 2 m a wall of 3 m ends at 4 m and pokes through its roof.

**A rule for plans:** doors, gates and windows begin and end on even voxels in all three directions, with one voxel of air behind them. In a far cell the topmost block wins, so a step or an inner wall in the same cell would fill the door or take the window's place.

**A far face takes its block from the outer half of its cell.** Today floors and inner walls show as stripes on the outside (*counted*: 48 to 980 cells a kind).

**A town fits, so the kinds, their rooms and how densely they stand can stay as they are** (L-DGMFRUBAOGZIK6KN). As bare blocks on flat ground, 72 buildings leave terrain and sky some 3 ms of their 7. That room is not free: trim, cracks, the new light, plants and the ground's own slopes all want it, and a town's edge with hills behind it was not measured. If they ask for more than there is, half the buildings give back 0.8 ms on a walk, and rooms left out beyond 48 m give 0.3 there and 0.5 to one who stands. So the rooms go first, which nobody sees, and the buildings only after.

## 6. What is open, and who settles it

| Open | Why it is not settled | Where |
|---|---|---|
| The format of a plan | The example and the counting program were two formats: hinges, open leaves, bulkheads and turns stood in one and not in the other, so its "no errors" says nothing about what content would hold | task/building-plans |
| Whether bodies get through | The program tried links between chosen spots and not the step the game uses, which has no ladders on facets yet | task/building-plans |
| The pitched roof | Steps under flat slates hide feet and the block one digs. Slanted blocks touch the step, the ray, light, sight, the far mesh and a mod's blocks, and none of it was worked out | task/roof-shape |
| A window block on its own, or with a missing neighbour | Its bars have no wall to take a direction from | with the covers, after building-plans |
| Doors in use | Section 4's list | its own unit, once bashing is on main |

The pictures for the owner, one place of each size near and far, by day and by night, come when the first three are settled. Two questions go with them: the first five kinds, and whether every building can be entered even if that means fewer of them.

**No stopgap on today's plots** (the owner: "we shall not do stop gap measures"). Plans and covers are built and tested on their own. They come into a world once, with the new map's generator.
