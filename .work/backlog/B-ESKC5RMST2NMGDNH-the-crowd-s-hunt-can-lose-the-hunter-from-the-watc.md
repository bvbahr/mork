---
created: 2026-12-14
---

# B-ESKC5RMST2NMGDNH The crowd's hunt can lose the hunter from the watcher's frame `mork-server::world crowd` aborted on the measuring host (suite-measure of 4ce42c15, 2026-12-14) with `hunter still in frame` at `server/tests/support/world.rs` (`Crowd::hunt`, the `told_actor(hunter.id)` after the timed ticks): the hunter left player 0's actors frame during the hunt window. The branch measured changed nothing under `server/` but a comment, so it is a flake of the test as it stands; CI and earlier measured runs passed. Why it matters: a measured run that fails on it is retaken, which costs a slot on the measuring host.

Likely fixes to weigh: keep the hunter within the watcher's frame for the window (place the prey nearer, or bound the hunt's range), or judge the hunt from the server's own record instead of the watcher's frame.

## Why
TODO: the need or problem, and who has it.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
TODO
