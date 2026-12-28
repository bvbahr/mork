---
created: 2026-12-28
---

# B-FBLUEZY7KXXHXBH6 A new block reshuffles the pattern on every house

## Why
The pattern of light and dark pieces on a finished block (its panels, tones and dirt) is hashed from the block's id (`face_tone_dirt` and `panel` in `core/src/world/finish.rs`, on task/building-plans). Ids go by the blocks' names in order, so a new block whose name sorts before a finished one reshuffles that one on every house. It happened when `slab_stone` came in (4c1cb05dd): wood, `wall_stone`, `soiled_plaster` and `soiled_stone` got other patterns, and no test saw it. A mod that adds a block would do the same to the houses of the base game.

## Done-when
- A new block, of ours or of a mod, changes no other block's pattern, and a test holds it.

## Notes
- Seed by the block's name, hashed once when content is loaded, in place of its id. It reshuffles the patterns once more, so do it before the houses go to main.
- Fine, coarse and slanted faces must all take the seed from the same place.
- Pictures of a house before and after: `rock-colour/` on the looks' shelf.
