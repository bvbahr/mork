---
phase: execute
parent: U-B532JDNQTHES4YSY
owner:
  - BR
  - claude
created: 2026-12-22
success_criteria:
  - 'The world scenario measures an edit burst denser than the harness dig''s, apart from the steady figures: the server''s own tool at its cap and eight players building, each checked to have done its share.'
  - The busiest player's rate in that burst is within 500 kbit/s on average over the burst, by both steps of the fix; beside a horde only the server's own tool may go over, to about 530 where its edits are gathered and 650 where they are spread widely (the owner, 2026-12-22 and 2026-12-23).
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
- Before the fix the busiest player read 1040 to 1660 kbit/s down and 57 to 81 up. After steps 1 and 2 the uplink reads 27 to 29, under the steady limit.


## Next
The owner answered (2026-12-23, sheet drive-calls/2026-12-23-edit-burst-limits): the desk's spread burst beside a horde may take up to 650 kbit/s. Built and reviewed on task/tiers-gates (660ebee5), which holds task/edit-yield, and passed on the reference machine. It merges with that branch, after task/far-slide, and this task closes.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- The owner, 2026-12-22 (sheet edit-bursts): fix-plan = both-steps, beside-horde = zombies-yield, how-judged = average, with peaks and repairs reported beside it.
- Step 1 (e90e6cd4, gpc21, loaded host): the busiest player's average in the gathered burst 1342 -> 587 kbit/s, in the spread one 1605 -> 591, limit 500; chunk refetches 4188 and 8023 -> 0 and 0. In a second run on a busier host the spread burst read 730 with 1177 refetches, as the clients' workers fell behind and the pool of 512 waiting edits filled 758 times: the run on the reference machine must watch `edit_pool_full`. Of three runs after the change one stopped before the bursts, a player short of the crowd's gathering, cause unknown.
- Step 2 (b8c5147c, gpc21, loaded, the desk at 24): the busiest player's average is 243 kbit/s in the gathered burst and 376 in the spread one, peaks 472 and 753, uplink 28 and 30; chunk refetches 0 and 4, no dropped datagram, 13 edits found the pool full in the spread burst. check, analysis and the suite (2027) pass. Of two world scenarios one stopped before the bursts: a player 8.21 m from the crowd's midpoint did not gather, with every chunk held, no refetch and no differing digest, so it is no fault of the replica.
- Review of step 2 (b8c5147c): OPEN 5, all closed at ff8afbff, with B-C47WX2AYJN75M2QP; check, analysis and the suite (2035) pass. Its verification left one point open, rated high: an edit that comes after a newer one of its chunk is not read by the aim. Main has the same rule (on_edit drops what is older than the server's known version) and read no edit past a gap at all, so the change is no worse there and better elsewhere: a backlog item of its own, and no second round.
- rob1, ff8afbff and b903a3c0 (20261223T052200Z and 20261223T053914Z-scenario-world): both stopped before the bursts, so no figure. Player 7 of the crowd that had paced among the horde jumped for the whole wait of the bursts' gather in one spot, at the place of a stop on gpc21 too. Going round (b903a3c0) did not free it, so the spot is closed on all sides: a hole, by inference one the `build` phase dug near the spawn (not looked at). Since 4e78de0e the bursts have a crowd of their own, as the phases before do. The run is repeated.
- rob1, 4e78de0e (20261223T055748Z-scenario-world, desk still at 24): the busiest player's average is 255 kbit/s in the gathered burst and 385 in the spread one, limit 500, peaks 542 and 809, uplink 27 and 29; no chunk or column refetched, the pool of waiting edits never full, no datagram dropped, no missed tick, tick p99 1.7 and 1.1 ms. So the refetches seen on gpc21 were that host's load. The run fails world.tick only: the desk's 17.4 ms, which main has since mended (0f3144bb), and the horde's (hunt32 10.9, hunt128 14.0, r128.concentrated 11.4 ms p99), over on main too (B-IZCKTFB64LTVZQRD). Steps 1 and 2 can merge; step 3 follows.
- Merged on 2026-12-23 as 43e67f58: the branch's CI (51271877677), the named suite and main's CI (51274632651) are green.
- rob1, a1ecb7e8 (20261223T100305Z-scenario-world): beside the 256 the busiest player's average is 427 kbit/s in the gathered burst and 430 in the spread one, and with the desk 482 and 585; limit 500, the owner took about 530 for the desk's. Actors take 330 of it, edits 31 to 192, digests 80. No actor lost, oldest word 14 ticks, no refetch, uplink 30 to 32. The run fails world.tick only: hunt128 8.4 ms p99, over on main too (B-IZCKTFB64LTVZQRD). gpc21 before and after the yield: 448 and 423, 462 and 427, 505 and 471, 617 and 599.
- The review of a1ecb7e8: OPEN 4 (3 medium, 1 low), all mended at 47856c4f, each with its fault seen: a new actor in a slot whose departure ran out waits afresh; repeats are judged by the ticks that had an edit, and a host too slow to tell fails and says so; hunters lost on the last tick are counted. check, analysis and the suite pass (2126, 131 s). Its verification waits for the owner's answer.
- rob1, scenario-world at 3d886106, 2026-12-23, powersave, others 0.0 % (/scratch/agent2/mork/edit-yield/U-ERP4JCLODBGSZ55N-lead-deploy-3.log): failed two checks, so its desk bursts are no evidence of the 620 kbit/s limit. Beside the desk's edits (21.9 a tick) the players' builds stopped: gathered sent 411 and 258 changed the world of 2400 due, spread sent none. gpc21 did not show it. With players' builds alone (r256.edits.spread) 1762 were sent, 4.11 a tick, 456 kbit/s. Read with the desk but without the players' builds: 492 and 592 kbit/s.
- deb15, the full world scenario on performance under the lock, at the fix round's cf221464 (/scratch/agent2/mork/edit-yield/U-ERP4JCLODBGSZ55N-full-deb15-final2.log): status 0, no failed check, no missed tick, refetch or lacking hunter. Busiest player, limit in brackets: edits.burst 253 (500), edits.spread 378 (500), r256.edits gathered 470 (500), spread 496 (500), with the desk gathered 515 (530), with the desk spread 636 (620). The desk's spread burst reads more than the 600 and 616 before it because the players now make every build: 2400 sent and about 2392 landed, where 1900 to 1950 were sent and 1100 to 1200 landed. Its edits went from 191 to 209 kbit/s, actors stayed at 335. The harness also reports join_to_playable at 5.26 s of 5 there; the reference machine, where that limit is judged, read 3.05 s the same day. check, analysis and the suite pass (2165, 22 skipped).
- The fix round's one verification (briefs/edit-yield-verify-result.md on the shelf): the check on lacking hunters and the missed ticks are closed. OPEN 1, medium: a burst passes with 1 build in 15 left out, and the 4.4 kbit/s its comment gives for that leaves out the datagrams that then are not sent at all, so a burst a little over its limit can pass. One low: refilling the holes falls inside the tick figures of the two bursts without a horde, though its comment says it is outside all that is judged.
- On performance, with main in (b27be4fa, run 20261223T195613Z-scenario-world): the desk's spread burst reads 637 of 620 kbit/s, 636 on the run before; the desk's gathered one 515 of 530, the players' own spread one 497 of 500.
- The verification's open point is closed (929249c4, 660ebee5): a burst that leaves out more than 1 build in 60 fails (the lead's call; the measuring host leaves out about 1 in 300), so one that passes reads at most 1.6 kbit/s low, and 4.8 with the desk, whose own check lets a fiftieth of its edits go. The least margins are 3 and 13. The refill has a call of its own after each burst. The review of that change (briefs/edit-burst-limits-verify-result.md on the shelf) corrected the figure, not the conclusion. Dropped by the lead: the refills still count in the tick figures of the whole run, half an hour long. check, analysis and the suite pass (2247).
- 660ebee5 on the reference machine, performance (20261223T233831Z-scenario-world, others 0.0 %): exit 0, every check held. Beside the horde the busiest player reads 469 kbit/s in the gathered burst and 496 in the spread one, of 500; with the desk 515 of 530 and 636 of 650. 2400 builds were sent in each burst, and 299 or 300 of each player's 300 landed. No missed tick.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] learning: cbindgen exports a `pub` associated const of an internal type; `pub(super)` keeps it out of the C header
- [x] learning: with a tick's edits batched and the outbox's least size holding the worst tick, only a network task that lags fills an outbox, so no test with valid content can provoke it end to end
- [x] backlog: the world scenario's crowd now and then does not gather → explained by a hole near the spawn and mended at 4e78de0e, the bursts having a crowd of their own
- [x] decision: the edit burst's limit → D-CBCY4M2MH23FPM7A; the edit the aim leaves out → D-A3PKFAYI5N7Q5QMI
