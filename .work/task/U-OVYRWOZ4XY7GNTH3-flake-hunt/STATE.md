---
phase: execute
parent: U-ZNOMEY6DKQTPHO2G
owner:
  - BR
  - claude
created: 2026-12-12
success_criteria:
  - Each of the three failures seen 2026-12-12 (steady allocation 60 s wait, link join, world lossy-link edit lost) has a named cause, shown by evidence
  - A real defect is fixed with a test that fails without the fix; a margin that flakes moves to measurement per D-XZPKTZAKR3B25SHE, with no added slack and no fewer threads
  - check passes, and the suite passes on deb19 under the measure lock
---

# task/flake-hunt

## Purpose
Find what the three test failures seen on 2026-12-12 under six test-threads are: a real defect or a loaded margin

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-43HEZHLN7VXEVTIQ A flake under six test-threads points first at the allocation steady test, then walk, world, link and night

### Why
The suite profile runs six tests at once on the measuring host's four cores (`.config/nextest.toml`), so waits overlap and margins that held at one test per core are loaded more. No run failed at six, timing assertions included, but a flake in the suite now points first at the contention, in the review's order: the steady allocation test above all, then walk's same-inputs test, world's pushed-back test, link's join test and night. Per D-XZPKTZAKR3B25SHE a margin that flakes moves to measurement; it does not gain slack, and the thread count is not lowered to hide it.

### Notes
From task/suite-headroom's harvest (U-IXPNAXXWYP56L62F). Not a defect: a place to look first. B-ZLEIEQYW7GMNR3LV carries the edit scenario's side of it.
- 2026-12-12, observed: on the loaded build host (load about 44) task/devtools-keys-reserved's suite failed steady_ticks_allocate_nothing_on_the_sim_and_generation_threads twice (SIGABRT at its 60 s wait) and link's a_client_joins_hears_the_ticks_and_leaves_cleanly once; CI run 48975320822 failed world's clients_agree_on_every_chunk_after_edits_on_a_lossy_link ("no edit was lost on a link that loses a fifth", server/tests/world.rs:287). Each passed alone, and the counted run on deb19 passed (141 of 151 s). The change touched only content key validation.


## Next
Open: the steady test's hunt stall under load (see Evidence, steady (B)), and the counted suite on deb19.

## Evidence
Reproduced on gpc21 with 100 CPU spinners and `--test-threads 6`; logs in /scratch/agent1/mork/U-OVYRWOZ4XY7GNTH3-*.log.

- world lossy ("no edit was lost"), not a defect. Edits go out as unreliable datagrams and a lost one always ends in a refetch, so `refetches == 0` after agreement only says the link's dice dropped none of the few packets the edits made. 150 runs of the old test: refetches min 2, mean about 11, never 0; CI hit it once. Fixed by making the scenario edit on until a loss and a differing digest are seen (HangGuard-bounded). No deterministic fail-without-fix test exists for a dice outcome.
- link ("ticks went missing", left 40, right 43): the sim numbers a period it overran and does not run it (D-ACRGUUGY43XFEXGW), counted in `missed_ticks`. Under load the tick numbers run ahead of the datagrams sent: received 40 against 41 to 62 numbered, outbox drops 0, kernel UDP receive errors unchanged. The assertion now allows `span - missed_ticks <= heard <= span`.
- `Shared::ticks()` read its two counters with two loads, so the pair could tear. A real defect, not the link's cause (the repro still failed with it fixed). Fixed with a mutex over the pair; `the_ticks_counted_and_the_highest_tick_are_read_together` fails on a torn read (left 0, right 9).
- steady (A), `want` NoRoom at allocation.rs:111: the walk turned by the server's tick number, so skipped periods sent the same walk down another path, to more columns than the session holds. 6 of 6 loaded runs failed on it before. The walk now turns by the inputs each player has sent, counted across the spans, which did not end it: deb19's first suite run failed on NoRoom at 10.7 s, and a loaded stress run did too. What the session fills is the chunks the aim wants (the player's chunk and its neighbours above and below, each span, never let go), whose count and columns follow how far the walk wandered, which the inputs the sim took decide. They are now let go after the build, and the session's columns hold the aim's own column and its ring wherever the walk ended (40, from 36), which the compile-time assertion states.
- steady (B), the 60 s "hunter sees c0" / "hunter arrives at last_seen" waits: the hunter is spawned by column (`spawn_mob(kind, x, z)`) on the column's surface, and the test assumes that surface is the pad it lays at c0's floor. Where c0's walk ended decides it: with a walk that ended on a hill's foot the hunter stood at chunk y -2 while c0 stood at y -4, the chunks around it were not held (`holds_around`), the mob stalled for good (`mobs_stalled` +1 a tick, perception `NotEvaluated`) and the wait ran out. Seen unloaded (3 of 3) when the walk turned by steps counted per span, and on deb19 in the first suite run of this change (SIGABRT, 77.7 s); not seen with steps counted across the spans. The original failures were the same wait, with a walk that varied with the host's tick numbers. The hunt setup is still not independent of where the walk ends; that is backlog.
- steady under 100 spinners and six threads still fails 2 of 4: NoRoom once more and `hide_behind_corner`'s "missed perception sample between last Seen tick and Hidden tick" once (a skipped period between samples). Not fixed.
- doll (a): seen only as SLOW in the other worker's log, no failure text; not analysed.
- dig "round 1 changed nothing" (b), clean link: `taken.edits_applied > before` fails when every build of a round is ignored or denied, builds being judged where the player stands (L-E6KBK27TNMYCECM4). A different mechanism from the lossy loss; not analysed further.
- suite-targets viewer 21.9 s over 19.8 s (c), CI run 48979337212: world tests under load; passed on rerun.
- Under the same load other tests failed too and were not analysed: walk's `the_same_inputs_take_every_seat_to_the_same_place` ("an input missed its tick or was sent too early"), `walk::two_clients_see_each_other_move_and_leave` (SIGTERM).
- `env -u MORK_OUT mise run check` passes. `mise run suite-measure 2827ddbf` on deb19: 934 of 934 passed, 136 of 151 s, other processes 3.3 %. Two earlier measured runs of this branch failed the steady test (the hunt stall, then NoRoom), which the later commits answer.

## Harvest
- [ ] learning: the sim numbers an overrun period without running it (D-ACRGUUGY43XFEXGW), so a test must not read a tick number or a difference of them as a count of ticks run, heard or sent; `stats.missed_ticks` bounds the gap.
- [ ] learning: a test that asserts an outcome of the link conditioner's dice must keep playing until the outcome comes, bounded by a HangGuard; a fixed scenario only makes it likely.
- [ ] backlog: the steady allocation test's hunt setup depends on where the walk ended: the hunter spawns on its column's surface, not on the pad, so a hill there leaves it in chunks the sim does not hold and it stalls for good. Spawn it on the pad or pick the column from the ground, make `hide_behind_corner` hold its samples against skipped periods, find the walk's remaining NoRoom, then prove it with loaded runs at six threads.
- [ ] backlog: `dig::..._on_a_lossy_link` (`refetches + digests_differing > 0`) and the roof lossy test assert a dice outcome as the world lossy test did; give them the edit-until-seen loop.
- [ ] backlog: walk's `the_same_inputs_take_every_seat_to_the_same_place` ("an input missed its tick or was sent too early") and `two_clients_see_each_other_move_and_leave` fail under load; probably the same skipped-period family.
- [ ] backlog: dig's "round 1 changed nothing" on a clean link: a round whose builds are all ignored or denied where the player stands.
- [ ] backlog: doll's `a_watcher_derives_the_walkers_doll_...` failed once under load on gpc21; no cause named.
- [ ] backlog: world's `viewer` suite target (19.8 s) was exceeded at 21.9 s in CI run 48979337212; the world tests are load sensitive.

## Log
- 2026-12-12 initialized
- 2026-12-12 phase initialize → execute
- 2026-12-12 causes named for link, world lossy and steady (A); steady (B) open
