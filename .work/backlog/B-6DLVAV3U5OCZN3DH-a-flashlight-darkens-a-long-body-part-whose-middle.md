---
created: 2026-12-26
---

# B-6DLVAV3U5OCZN3DH A flashlight darkens a long body part whose middle lies past its light's box

## Why
A body's part (one bone's share of its mesh) is lit by a flashlight as a whole, by whether its middle can be seen from the light. `OpacityBox::sees` answers no for a middle past the box of voxels the light carries, which reaches one voxel beyond the light's range. So a part long enough to have its middle out there and its near end in the light is drawn dark, and the light check judges by the same answer and lets it pass. With a light of 20 m this takes a part of roughly 3.5 m or more: none today, but a mod's giant has one.

Answering yes there is no cure: a wall inside the box would then no longer darken the part, and it would be lit through that wall (found by the check of the fixes to overarching review 97, 2026-12-26).

## Done-when
- The walk goes up to the box's edge: something opaque inside it darkens the part, nothing found leaves it clear.
- A test with a wall inside the box and middles past its edge finds them dark, and clear without the wall.

## Notes
- `core/src/world/cone/shade.rs`, `OpacityBox::sees`; its test with a middle past the edge is in `core/src/world/cone/tests.rs`, `shade_actor_lights_limbs_by_wall_beside_wall_open_and_vertexless_bones`.
