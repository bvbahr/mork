---
created: 2026-12-28
---

# B-VSPMPJUZJS4LNA6J A lamp behind a wall lights a tree or rock it does not reach

## Why
A tree or rock takes the light of the nearest lamps by distance alone (`core/src/world/plants/glow.rs`): a lamp behind a wall lights one it can't reach. It is too bright then, never too dark. The new ground's own houses have no lamps, and plants keep 4 m from what is built, so it takes a player's lamp and a player's wall. Right behind a wall it may be some ten levels too bright; that was not looked at.

## Done-when
- A tree behind a closed wall is not lit by the lamp on the other side, and none is drawn darker than the sim

## Notes
- Looked at in task/never-darker with lamps put into the generated houses and the 4 m taken away: 5 levels at most, on a crown before a lit window, and it looks right at eye height. Pictures on the shelf: `never-darker/lamp-in-house-south.png` and `lamp-in-house-north.png`.
- The flood in the mesh job has the true light of each voxel under the plant; what is missing is a glow that ends at a wall.
