---
created: 2026-12-08
---

# B-TMKXP2T44GQ4IJ27 The crowd's direct actor calls leave the public header once the server drives mobs

## Why
Four actor calls exist only so the crowd bench can steer mobs from the client. Once the server drives mobs, a public call that sets an actor's motion or starts its attack lets a client steer what the server owns; since task 3 the call sets the derived motion (`actors::motion::Motion`) directly.

## Notes
`mork_core_actor_set_motion`, `_start_attack`, `_start_flinch` and `_set_head_yaw` exist for the crowd bench. Once the server drives mobs (shared-world slice 12) they leave the public header; due before slice/avatar task 3 merges.
