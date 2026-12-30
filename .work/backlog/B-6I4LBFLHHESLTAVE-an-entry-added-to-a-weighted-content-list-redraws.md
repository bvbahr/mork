---
created: 2026-12-29
---

# B-6I4LBFLHHESLTAVE An entry added to a weighted content list redraws what the world picks from it

## Why
The world picks from several content lists by weight, from a draw of the seed and the place. An entry added to such a list, ours or a mod's, changes what the same draw gives, so the same seed makes another world, also where the new entry does not stand. Read in the code on task/wall-pattern, not tried in a run.

The draw is taken modulo the sum of the weights, or the list's length, so an entry can change any pick:
- a place's building plans, `buildings.plans` and `buildings.along_road` (`pick_weighted_plan`, `core/src/world/ground.rs`)
- a plan's `layouts` and `looks` (`pick_weighted_index`, `core/src/world/buildings/compile.rs`; `pick_weighted` in `expand.rs`)
- the odds of the kinds of lone building (`core/src/world/map/lone.rs`)
- the `walls` role, of the buildings `worldgen.rs` makes itself (`building_at`)

The draw is under a fixed 256, against running sums, so an entry changes the picks from its place in the list on:
- a country's trees and rocks (`WeightTable::pick`, `core/src/world/plants/mod.rs`); the weights must add to 256, so an entry also takes weight from others
- a country's `sizes`, the kinds of place (`core/src/world/map/places.rs`)

**Kept chunks beside new ones: not today.** All of these lists are in the structural identity, and a save of another structural identity is refused whole (`server/src/storage/codec.rs`, D-D6P6OYIFXHKOTV7Z). So a world made before the entry does not open with it, and nothing in it moves. If a save is ever let through such a change, the two would meet: an edited chunk is stored whole and any other is made anew from the seed (D-XKHGXTMKAA3T5NQO), so a kept piece of a house could stand beside another house or none.

## Done-when
- It is decided, with save compatibility at the 1.0 horizon, whether an added entry may redraw the world, or picks are made so that it takes only the places it wins.

## Notes
Found while a block's pattern was moved from its id to its name (8a7ba6f9e). That was drawing only; this is the world itself.
