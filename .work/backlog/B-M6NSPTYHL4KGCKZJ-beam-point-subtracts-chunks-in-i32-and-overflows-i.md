---
created: 2026-12-23
---

# B-M6NSPTYHL4KGCKZJ Beam::point subtracts chunks in i32 and overflows in a debug build at extreme chunks

## Why
A debug build panics there; a release build wraps. Both ends of the world's chunk range are needed at once, so no played session meets it.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
core/src/replica/beams.rs. Found by task/lit-draw's review; not made by it.
