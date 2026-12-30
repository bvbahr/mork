---
created: 2026-12-28
---

# B-CONUJP5UOJQ6VPWH A zombie sees in through a window's glass that a player cannot see out of

## Why
A player inside a house can't see out of its windows, while a zombie outside sees in through the same pane. Content says of glass that it is not opaque, so skylight, lamps and beams pass, and the server judges a zombie's sight by the same word (`viewer.judge_lit` in `server/src/sim.rs`, over `Residency::opaque`). The client draws every face solid: on main a light-blue block, with trim (U-S22RWLGRTF6KGFMH) a dark pane. So main has the same fault, and trim did not bring it; trim makes a window look like one, which makes it plainer.

## Done-when
- The owner has chosen a way, and what a player can see through a window agrees with what a zombie can, or is said to differ on purpose

## Notes
The ways, by reading only; nothing was built or timed.

1. **See through panes, both ways.** The sim stays as it is; the client changes.
   - With holes (frame and bars, no pane): no new pass. The mesher leaves out glass's own faces and the pane's triangles. Ground and walls behind glass keep their faces already, as glass is not opaque. Far levels, which merge blocks and draw glass as a solid cell, keep the dark pane, so the change from one to the other needs a distance.
   - Blended (a tint or a sheen on the pane): the world's pass has blended draws already, small ones: plants' cracks, drawn before the terrain, and the mark on the aimed block, last of all. Terrain itself has none. Panes would need a page kind and a pipeline of their own, drawn after actors, plants and terrain, with depth tested and not written, and sorted from far to near where one window is seen through another (or not sorted, if the tint is the same everywhere).
   - Either way rooms are drawn behind each window near by, which is what the frame would pay. That is unmeasured, and the town's street by night is the place to measure it.
2. **Panes stay dark, and zombies' sight stops at them; light passes still.** The server changes, and no picture does.
   - A block needs a second word beside `opaque`, for sight (`core/src/content/blocks.rs`, `MorkBlock` in the shared C interface, content's `Block`), and the sight line in `judge_lit`'s call reads that one. Light and beams go on reading `opaque`. A hunter's test for what stands in its way (`server/src/sim/states.rs`) reads `solid` and does not change.
   - Tests that stage sight through glass: `server/src/sim/staircase.rs` and `pursuit.rs` (the pursuer sees its player through a window, which is then made stone), `hearing.rs`, `states/tests.rs`, and the hunt in `server/tests/allocation.rs`. They use the test pack's glass and hold unchanged if that one stays clear to sight. The besieged run (`server/tests/support/world/besieged.rs`) uses the game's own glass, so its set would have to say that its glass is clear, or its hunters lose their prey. New: a test that a zombie does not see through a dark pane while light still passes.
   - It changes play: a house hides whoever is in it, and a lit window tells a zombie nothing.
3. **As now.** Nothing to do. A player at a window is seen and can't tell by whom.
