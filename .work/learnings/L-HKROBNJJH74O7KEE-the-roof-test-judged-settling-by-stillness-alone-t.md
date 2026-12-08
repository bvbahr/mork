---
date: 2026-12-08
read_if:
  - a world test waits for light or meshes to settle
refs:
  - server/tests/world.rs
---

# L-HKROBNJJH74O7KEE The roof test judged settling by stillness alone, timed from before the roof was laid

## Observation
roof::a_roof_above_the_interest_volume_darkens_the_client_below_it_and_removing_it_lights_it_again failed on GitHub runners only: its 20 s settle limit was counted from before laying the roof, which the desk paces at 24 voxels a tick (about 6 s of it), and it took a still frame for settled with no expected light, so a pause in remeshing could end it early or late.

## Why it matters
A settle on a slow runner must wait on the state it expects, light that matches, agreed and still, counted from when settling starts; stillness alone or a limit that includes the setup is a race against the host's speed.
