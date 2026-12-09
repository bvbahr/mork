---
date: 2026-12-09
read_if:
  - you pin a golden value or fixture
  - you change worldgen or its pinned test
refs:
  - core/src/world/worldgen.rs#worldgen_is_pinned_across_builds
---

# L-6DHJHC7BSF6ZVBJG A pin covers a rule only once a change to it is seen to move the pin

## Observation
The worldgen pin's comment said its box spanned the first plot's building, but with its seed (0x5eed) plot 0 0 had none, so no building rule was pinned: raising the door left its hash unchanged. Moved onto a door (seed 5), a 3-voxel door moves the hash.

## Why it matters
A pin covers a rule only once a change to that rule is seen to move it; a comment saying what a pin spans is a claim until then.
