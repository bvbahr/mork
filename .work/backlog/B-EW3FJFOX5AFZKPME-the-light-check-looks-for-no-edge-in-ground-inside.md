---
created: 2026-12-29
---

# B-EW3FJFOX5AFZKPME The light check looks for no edge in ground inside a flashlight's cone

## Why
The light check leaves ground inside a flashlight's cone out of its count of edges, as the cone has an edge of its own. A step in the baked light there is not looked for either, even where the beam does not reach the ground.

## Done-when
- A step of three quarters of a level in the baked light inside a cone fails the check, and the cone's own edge does not

## Notes
- Views with no flashlight on such ground are in the suite and cover it today: `glow-slates` (ridge), `yard-light-lamp` and `tunnel-lamp`. Drop none of them before this is done.
- `core/src/replica/check.rs`; found by a review of `task/never-darker`.
