---
created: 2026-12-29
---

# B-R26GV5AF67JAVZI2 A crowd that follows routes doesn't come to rest when its bodies are three voxels high

## Why
A crowd that follows routes doesn't come to rest when its bodies are under 1.5 m high. With `height: 1.48, eye_height: 1.34` in the test pack's `pursuer` kinds, `sim::pack::a_crowd_that_follows_routes_comes_to_rest` has a member (20) restless on 0.137 of its ticks, where 0.10 is allowed. It fails from 1.3 to 1.48 m with the same share and passes from 1.55 to 1.9 m with 0.000, so the step lies between a body of three voxels and one of four. Why isn't known (task/zombie-in-game, 2026-12-29).

The game's zombie has been 1.48 m since then, but walks straight. Only kinds that state `navigation` are hit: the test pack's navigators, which stay 1.8 m, and the `routing` set, whose zombie now has the 1.48 m body with routes.

## Done-when
- The cause is known, and a routed crowd of 1.48 m bodies comes to rest within the 0.10 in a standing test, before any zombie of the game follows routes.

## Notes
- mork-core-2, the horde's lead, agreed on 2026-12-29 that this doesn't hold main.
