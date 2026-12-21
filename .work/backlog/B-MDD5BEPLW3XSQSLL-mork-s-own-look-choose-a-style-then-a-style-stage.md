---
created: 2026-12-21
needs: owner
---

# B-MDD5BEPLW3XSQSLL mork's own look: choose a style, then a style stage of our own over the skelly-assets source

## Why
The owner, 2026-12-21: mork uses skelly-assets, "but i think we should explore building an asset pipeline inside mork for mork's own stylistic approach".

What mork draws today does not read as one style. Measured at skelly-assets v0.16.0: terrain is flat-coloured half-metre blocks, the three mobs are voxels of 5 to 7 cm (about 2000 to 2800 triangles each), and the player's doll parts are mostly on a 6 mm grid. mork takes few models from the release (three mobs and the doll) but depends deeply on its rigs, clips and composer (D-BRIC4XEFD4VCJ7SO).

## Done-when
- The owner has chosen a style from looks drawn in the real client, terrain and actors in one frame, by day and by night.
- A decision says which of shape, rig, motion and look mork owns, and which stay skelly-assets'.
- The chosen look's cost is judged on the reference machine against the terrain and actor budgets.

## Notes
The lead's first take, not yet reviewed: skelly-assets keeps shape, rigs and clips, so the composer's fixtures still hold; mork owns a style stage (grain, palette, surface) and makes its own block surfaces. A full pipeline of our own would replace generators of about 70,000 lines. mobgen already takes a voxel size as an override; whether its shapes hold at a coarser grain is untested.

Terrain's GPU time has 4 % headroom at the shipped view (B-4DRR7ZRHKC6N355G), so a look that adds cost per terrain pixel needs that room found first.

If the stage runs at load, a mod's model gets the look too, as actor LOD does (D-R37EWRSJYI4E3JIJ); if it runs at build, start-up pays nothing.
