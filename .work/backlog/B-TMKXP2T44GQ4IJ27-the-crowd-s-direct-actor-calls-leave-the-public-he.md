---
created: 2026-12-08
---

# B-TMKXP2T44GQ4IJ27 The crowd's direct actor calls leave the public header once the server drives mobs

## Why
TODO: the need or problem, and who has it.

## Notes
`mork_core_actor_set_locomotion`, `_start_attack`, `_start_flinch` and `_set_head_yaw` exist for the crowd bench. Once the server drives mobs (shared-world slice 12) they leave the public header; due before slice/avatar task 3 merges.
