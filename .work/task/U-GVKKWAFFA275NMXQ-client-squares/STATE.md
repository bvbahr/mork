---
phase: execute
parent: U-4BNMJ2AID7YTGCND
owner:
  - BR
  - claude
created: 2026-12-27
success_criteria:
  - The client's chunks, meshes and prediction read their squares from room taken when the session starts, the frame never waits for a square, and a session ends with no work left behind
  - The old store of squares is gone from the server and the client
---

# task/client-squares

## Purpose
The client keeps the squares of the new ground's map in room of a fixed size, as the server does, instead of keeping every square it ever visited.

## Scope
In: section 3 of the design (`briefs/squares-for-clients.md` on the shelf) and its steps 3, 4a, 4b and 5: slots in lent room, what the client holds follows the squares its view touches, the client's four slots, the old store goes; the client's half of the run that counts
Out:
- when a client first asks, and what the server answers (task/squares-for-clients, which this was split from on 2026-12-27; the two criteria came along unchanged)
- how a square is made (task/square-table)

## Context & constraints
- It needs task/squares-for-clients and the roof's step 1d, since `core/src/world/ground.rs`, `core/src/workers.rs` and `capi/src/state.rs` are the looks lead's till then. How a square's buildings, doors and roads lie in lent room is for that lead to shape.
- Nothing is allocated after the start (D-PSG42SGCEEZ762OS).

## Next
All six steps are in building-plans (step 6 at 91d5186e2), measured, and DESIGN-map.md and D-KFVSEX4SLQPSYIIH say what is built. Nothing is left to build. It closes when the new ground goes to main, with the harvest below.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Step 4a, 392037779 in building-plans (2026-12-28): the gate passed on the merged tree, 3,338 tests; astra's review found one medium and one low, both mended and verified (`briefs/client-squares-4a-review-answer.md` on the shelf).
- Step 4b, 1161fffd4 in building-plans (2026-12-28): the gate passed on the merged tree, 3,358 tests. Astra's review found one high, two medium and two low faults; its check of the mending closed four and left one, the reach of the test's small server (13 chunks where 25 is right). Counted as low, since the client doesn't know that reach, and mended before the merge (2684cc87a): the test now asks from both sides of the reach, all 200 seeds pass, and each of the three old ways of waiting fails on a seed of its own (`briefs/client-squares-4b-verify-result.md` on the shelf). The pass that wakes what waits takes 0.63 to 0.72 ms with all 27,783 entries in one square and 0.07 to 0.13 ms with 1,764, on the loaded build host; not measured on the reference machine yet. The session is 371,264 bytes larger on the new ground and unchanged on the old.
- Step 3, 315a29ff7 in building-plans (2026-12-28): the gate passed on the merged tree, 3,341 tests, the suite in 148 s; astra's review found nothing at medium or above, its three low findings are mended (e685c7a1c). A slot takes 62,720 bytes in lent room and a maker 120,192, so four and one take 370,944 with the base game's room (292 buildings, 584 doors). A chunk of ground costs what it did: three pairs in turns, -8 to +4 %.
- Step 5, 1e7e17dca in building-plans (2026-12-28): the old store of squares is gone from the server, the client and the tests, 48 files, 1,401 lines in and 1,661 out; the running game had stopped reaching it with step 4b. The gate passed on the same tree, 3,358 tests. Astra's review found no change of behaviour and two low points: one is mended, the other had no cost (`briefs/client-squares-5-review-result.md` on the shelf). The far zombie's test takes 0.08 s where it took 18.4, the two tests of the source lists 0.11 and 0.13 s where they took 2.3 each, on the loaded build host.
- Step 6, 91d5186e2 in building-plans (2026-12-28), measured on the reference machine in turns with the state before step 4a, by rules set down before each reading (`briefs/squares-for-clients.md` on the shelf, section 6). The state measured is without the light by the lamp (task/never-darker).
  - Holds: no frame over 14 ms that the old side hasn't too, at most 7.7 ms while a square is made; the pass that wakes what waits takes 0.17 ms at most; over sixty rejoins a side a player is let in after 2145 ms at the median (2329 before) and all is settled after 2772 (3189); resident memory grows by at most 0.08 MB from the tenth rejoin to the twentieth. On the server a player who asks far off, or for its own ground anew, costs the others nothing.
  - Missed: a square's first chunk was to be drawn within 200 ms of the view distance reaching it, and 3 of 20 took up to 201.5. Any row of chunks at the edge takes as long (rows that begin a square differ by -5 and +9 ms at the median from the others), and the old side took 22 to 25 ms more, so the limit asked the wrong thing.
  - Missed by the letter: resident memory over one walk grows by 4 to 14 MB at its last crossing. The rule was ill made, as that memory also takes the pages and chunks the walk still fills; the rejoins show that a session levels off, the walk alone doesn't show it.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] learning (L-R2QQLCL74AYZI2IV, on task/building-plans): a C API test can't read the command queue of a core made by `init`: the network runtime (`core/src/net/client.rs#drive`) takes the commands
- [x] backlog (B-I6DYU2P5OWB6DSD4, on task/building-plans): `scripts/wall-check.sh` looks in the wrong folder for a test module that is declared inside an inline module
- [x] learning (L-IEZKAYZMQTAU6UMO, on task/building-plans): a random walk that tests a limit must be shown to come near it: the waits' small server had a wrong reach and none of 200 seeds noticed, since its players never stood between 14 and 40 chunks from the other square
- [x] backlog (B-BWFTHBHBQCG3WACP, on task/building-plans): a square that is touched, left and touched again before the view reaches it has no first-draw time (`core/src/replica/squares.rs#want_squares`, on task/squares-run); the walk over the border isn't concerned
- [x] learning (added to L-OKVYIDJNZLCOUX5O, on task/building-plans): a mesh job's price moved by a quarter between two builds whose source for it was the same, and in one trial a side joins took 136 ms longer to playable and some 360 to settled; a cheaper LightVolume::lay_slot cured the joins, the cause was never found
