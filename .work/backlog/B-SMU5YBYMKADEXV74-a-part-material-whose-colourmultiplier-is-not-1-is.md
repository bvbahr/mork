---
created: 2026-12-08
---

# B-SMU5YBYMKADEXV74 A part material whose colourMultiplier is not 1 is an error at load (glb.rs relies on the pinned release)

## Why
The reader relies on a property of the pinned release that nothing checks; a new skelly-assets release that tints parts would draw them wrong without an error.

## Notes
From overarching review 4 (D13), 2026-12-08. core/src/actors/glb.rs (the comment on `extras.colourMultiplier`) ignores the multiplier because it is [1, 1, 1] at the pinned release; refuse a part material whose multiplier is not 1, naming the file, so a release that starts using it fails at load.
