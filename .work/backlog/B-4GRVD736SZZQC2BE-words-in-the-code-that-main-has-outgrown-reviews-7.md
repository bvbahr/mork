---
created: 2026-12-23
---

# B-4GRVD736SZZQC2BE Words in the code that main has outgrown (reviews 77 to 79)

## Why
Each tells a reader something the code no longer does.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
- core/src/content/server.rs and content/local/server.ts: the search budget is not a bound on a tick's work, since a follower look is charged after it and repaid on later turns (79.3).
- README.md and the opening comment of server/src/sim/doorway.rs: the first route at the doorway comes about 45 ticks after the first look, not a dozen seconds (79.4). Promise no number to the player.
- The queue comment in server/src/sim.rs and the test's name in server/src/pilot.rs: what is held is every build a client can predict, not every build it can send (79.5, B-SVMG73J5FYN2PMYR).
- client/src/window_main.c: a profile covers a session, not a view distance (78.4).
- core/src/content/client.rs: a teleport is placed, so not every other word is eased (77.2).
