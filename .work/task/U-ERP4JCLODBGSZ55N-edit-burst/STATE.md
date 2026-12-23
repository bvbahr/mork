---
phase: execute
parent: U-B532JDNQTHES4YSY
owner:
  - BR
  - claude
created: 2026-12-22
success_criteria:
  - 'The world scenario measures an edit burst denser than the harness dig''s, apart from the steady figures: the server''s own tool at its cap and eight players building, each checked to have done its share.'
  - The busiest player's rate in that burst is within 500 kbit/s on average over the burst, by both steps of the fix; beside a horde far zombies give way, and only the server's own tool there may reach about 530 (the owner, 2026-12-22).
---

# task/edit-burst

## Purpose
A player on the connection the owner named keeps within 500 kbit/s while others build as fast as the rules allow: the heaviest building is measured, and what breaks the limit is mended.

## Scope
In: the edit burst of the world scenario and its checks; the fix the owner chooses (step 1 in the client, step 2 one message a tick, step 3 far actors giving way); the limit's entry in tools/harness/trials.json, with the fix.
Out: the steady uplink and the joins' rates (task/link-budgets), any change of a limit.

## Context & constraints
- Split from task/link-budgets (U-2EF3AOO3THK7NDPC, its third criterion) on 2026-12-22, when the verification of that change found new faults in its fixes.
- The design and the owner's questions: drive-calls/2026-12-22-edit-bursts of the shelf.
- The measurement is built on branch task/link-budgets at 7197df1c, unmerged. It reads 1040 to 1660 kbit/s for the busiest player. Open there: the callers' stop guard is made only after all 24 are spawned, so a failed spawn hangs the run (briefs/link-budgets-verify-result.md); the uplink's raising is redone on task/steady-uplink, so take only the burst from it.
- The uplink in a burst reads 57 to 81 kbit/s, over the steady limit of 64. Whether that limit covers a burst is not settled; measure it after step 1 before asking.


## Next
- Steps 0 to 2 are built and reviewed on task/edit-burst (0c60cb06). It merges after corner-grid: main in again, CI.
- Then step 3, actors yield to edits: their byte budget falls by what edits need, never under the 790 B reservation (core/src/told/budget.rs), judged with eight builders beside the 256 zombies, then with the desk. Design: drive-calls/2026-12-22-edit-bursts/design.md of the shelf.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- The owner, 2026-12-22 (sheet edit-bursts): fix-plan = both-steps, beside-horde = zombies-yield, how-judged = average, with peaks and repairs reported beside it.
- Step 1 (e90e6cd4, gpc21, loaded host): the busiest player's average in the gathered burst 1342 -> 587 kbit/s, in the spread one 1605 -> 591, limit 500; chunk refetches 4188 and 8023 -> 0 and 0. In a second run on a busier host the spread burst read 730 with 1177 refetches, as the clients' workers fell behind and the pool of 512 waiting edits filled 758 times: the run on the reference machine must watch `edit_pool_full`. Of three runs after the change one stopped before the bursts, a player short of the crowd's gathering, cause unknown.
- Step 2 (b8c5147c, gpc21, loaded, the desk at 24): the busiest player's average is 243 kbit/s in the gathered burst and 376 in the spread one, peaks 472 and 753, uplink 28 and 30; chunk refetches 0 and 4, no dropped datagram, 13 edits found the pool full in the spread burst. check, analysis and the suite (2027) pass. Of two world scenarios one stopped before the bursts: a player 8.21 m from the crowd's midpoint did not gather, with every chunk held, no refetch and no differing digest, so it is no fault of the replica.
- Review of step 2 (b8c5147c): OPEN 5, all closed at ff8afbff, with B-C47WX2AYJN75M2QP; check, analysis and the suite (2035) pass. Its verification left one point open, rated high: an edit that comes after a newer one of its chunk is not read by the aim. Main has the same rule (on_edit drops what is older than the server's known version) and read no edit past a gap at all, so the change is no worse there and better elsewhere: a backlog item of its own, and no second round.
- rob1, ff8afbff and b903a3c0 (20261223T052200Z and 20261223T053914Z-scenario-world): both stopped before the bursts, so no figure. Player 7 of the crowd that had paced among the horde jumped for the whole wait of the bursts' gather in one spot, at the place of a stop on gpc21 too. Going round (b903a3c0) did not free it, so the spot is closed on all sides: a hole, by inference one the `build` phase dug near the spawn (not looked at). Since 4e78de0e the bursts have a crowd of their own, as the phases before do. The run is repeated.
- rob1, 4e78de0e (20261223T055748Z-scenario-world, desk still at 24): the busiest player's average is 255 kbit/s in the gathered burst and 385 in the spread one, limit 500, peaks 542 and 809, uplink 27 and 29; no chunk or column refetched, the pool of waiting edits never full, no datagram dropped, no missed tick, tick p99 1.7 and 1.1 ms. So the refetches seen on gpc21 were that host's load. The run fails world.tick only: the desk's 17.4 ms, which main has since mended (0f3144bb), and the horde's (hunt32 10.9, hunt128 14.0, r128.concentrated 11.4 ms p99), over on main too (B-IZCKTFB64LTVZQRD). Steps 1 and 2 can merge; step 3 follows.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] learning: cbindgen exports a `pub` associated const of an internal type; `pub(super)` keeps it out of the C header
- [ ] learning: with a tick's edits batched and the outbox's least size holding the worst tick, only a network task that lags fills an outbox, so no test with valid content can provoke it end to end
- [ ] backlog: the world scenario's crowd now and then does not gather: one player stays 8 m from the midpoint with a whole world about it (2 of 6 runs on a loaded host, e90e6cd4 and b8c5147c)
