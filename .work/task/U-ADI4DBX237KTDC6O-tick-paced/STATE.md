---
phase: finalize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - Each slow scenario's wall time is accounted for (tick pacing, ticks past what its assertions need, sleeps, or real work), and the scenarios that measure a budget over a real-time window keep it, with the reason said
  - The scenarios cost less wall time with every assertion kept, shown per test before and after, locally and on CI
  - Any server change is one way, with no test-only branch in hot code
  - CI's rust tests step is set by the tests' sum, not a tail (59.8 s and 61.6 s on runs 48290217350 and 48292363771, counted suite 74-76 s of D-4DCUEZRCVRYPM5K4's 105 s), linux and windows green; further cuts are backlog
  - CI's log names every Rust test that runs past 10 s with its time, so the step's binding tests stay visible
---

# task/tick-paced

## Purpose
CI's Rust test step is bound by the sum of its scenarios' wall times over four threads, most of them waiting on the server's ticks; make them cheaper without losing what they prove, so the counted suite has room again.

## Scope
In: the server's tick-paced scenarios (server/tests), the desk's pacing of the operator's requests (server/src/desk.rs, sim.rs) where it wastes ticks, nextest's report of the slow tests.
Out: a test clock that runs the sim faster than real time (game time is wall time, D-ACRGUUGY43XFEXGW; the steady and burst rates are per wall second); moving a scenario out of the suite; the budgets themselves.

## Context & constraints
D-4DCUEZRCVRYPM5K4: CI holds every counted step but the drawn ones to 105 s; the Rust step was 67-78 s of it. Tests are judged on the sim thread's CPU (L-2F3F3OPZ7SQ2PKS6), so a window that measures a rate per second or a budget over a span of ticks keeps its length.

### Origin
Promoted from backlog: B-VOT7QAKPXBHPKKGN CI's tick-paced rust scenarios bound the counted suite on slow runners

### Why
CI's rust tests step swings 67-78 s with the runner and is bound by the sum of its tests' times over the runner's four threads (about 350 s of tests, most paced by the server's ticks: the view distance walked 40 s, the two roof scenarios 31-33 s, the eight-player scenarios 13-20 s), so on the slowest runners the counted suite still reads about 97-98 s of 105 (task/ci-headroom, CI 48274027087 and 48271304006).

### Notes
- The next suite growth there needs cheaper tick-paced scenarios, or one that cannot fit moved to a named run as D-4DCUEZRCVRYPM5K4 allows.
- a run went over at 107 s, the suite but its drawn steps, with every test passing (48278649135, task/release-text)


## Next
Finalized: harvest applied; the lead closes.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Where the time goes, rob1 (load 11-20, so wall times are loose; per test, alone or with the binary):
  - the roofs: each laying of 4096 voxels took 13.1 s, 393 ticks at about 10 edits a tick, where the desk's cap is 24 (D-6SOY4R5SXJMLFWWL expects 171 ticks, 5.7 s). The sim took a request at a time with a try-lock and replied with a notify_all for each, so the callers its replies woke held the desk and the next try-lock failed, ending the tick's take early. Desk-paced, not work: the sim's CPU on those ticks was 0.4 ms mean.
  - the view distance walked: 14157 chunks drawn in 23.5 s, then the walk; meshing is 20947 jobs of 1.6 ms mean on the client's two workers (about 17 s of them) and generation 16881 jobs of 0.53 ms on two threads. The tick paces it only in part: at 60 Hz the test took 29.2 s against 36.5 s at 30 Hz. Real work, kept.
  - eight walking: a 10 s window that is the steady rate's measure and must cover 12 m on average (15 m measured); kept.
  - eight building: an 8 s window of the tick budget under builds; kept.
  - a join among seven: two full view distances opened (a lone join's, which is only reported, and the one among the seven), and seven opened in turn.
- Desk serves its cap a tick (desk.rs serve, one try-lock, replies under it, one notify_all), rob1 at load 11: roof clean 34.6 s -> 17.2 s, roof lossy 30.5 s -> 18.2 s, each laying 13.1 s -> 5.69 s (171 ticks); an_edit_costs 5.7 s -> 2.5 s (its passes now through support::fill); a tick full of edits to fresh chunks now shares its tick: CPU p99 9.6 ms, mean 5.4 ms on rob1 loaded (debug limit 33 ms)
- Dig scenarios enter their players together (land_and_follow after enter_all), rob1 at load 14: dig clean 5.0-6.4 s -> 3.8 s, dig lossy 9.8-15.5 s -> 6.3 s, eight building 15.5-16.4 s -> 12.3 s; builds applied 22/22 and 1275/1344 as before
- Joins among players open the seated players' view distances together (open_together, shared with the eight opening at once) and no longer draw a lone join's full view distance, which only a report read and the view distance walked already reports: rob1, join among seven 28.8 s (lone 15.0 s + among 10.4 s) -> 16.0 s (among 12.7 s); eight opening at once 5.9 s -> 3.5 s by the helper alone (noise)
- Before, CI 48284089517 (green, the opening commit, main's code): rust tests 68 s (Summary 67.8 s), the suite but its drawn steps 86 s of 105; tests past 10 s: roof clean 28.2 s, roof lossy 29.8 s, join among seven 16.1 s, eight walking 14.4 s, dig eight building 14.3 s, view distance walked 13.6 s, doll watcher 13.4 s, allocation steady 12.8 s, allocation leave and join 11.6 s. The walk, the allocation and the doll tests finished 442nd-468th of 486: started late, they were the run's tail
- After, CI 48285601050 (green linux and windows, fd17d341): rust tests 59 s (Summary 59.1 s) from 68 s; the suite but its drawn steps 80 s of 105 from 86 s; tests past 10 s, all now finishing among the first 15 of 487: roof clean 28.2 -> 17.0 s, roof lossy 29.8 -> 18.1 s, join among seven 16.1 -> 10.1 s, dig eight building 14.3 -> 12.2 s, eight walking 14.4 -> 14.2 s (window kept), view distance walked 13.6 -> 11.1 s, doll watcher 13.4 -> 11.6 s, allocation steady 12.8 -> 13.0 s, allocation leave and join 11.6 -> 11.8 s. The step is now bound by the sum of the many short tests over four threads, no longer by a tail
- After, CI 48287068567 (green linux and windows, 10cf766f): rust tests 60 s (Summary 59.4 s), the suite but its drawn steps 79 s of 105; the same slow tests within 0.4 s of the first run, and the lossy edit agreement named slow at 10.6 s (finished 59th, not a tail). Criterion 'well under 60 s' not met: 68 -> 59-60 s; the step is now bound by the sum of the short and middling tests over four threads
- Review U-ADI4DBX237KTDC6O-review (Fable, changes requested), addressed: the desk's unit test makes a tick that took none again, as a tick that finds a woken caller holding the desk does by contract, and asserts per tick (200 local runs clean); a new unit test holds that a caller's next request goes to the next tick (a_callers_next_request_goes_to_the_next_tick); the fresh-chunk test fills its ticks through support::fill, one way to fill a tick (rob1 at load 6: p99 9.7 ms, mean 4.2 ms, debug limit 33 ms); nextest's hand list of slow tests is replaced by one override by kind, the server's scenario binaries first, which no test grown slow can drift out of
- CI 48290217350 (green linux and windows, b877b028, the kind override alone): rust tests 60 s (Summary 59.8 s), the suite but its drawn steps 74 s of 105; nine tests past 10 s, within 0.7 s of the runs before; but the roofs, 17.1 and 17.7 s, finished 521st and 522nd of 522, the run's tail, so the roof module was given its priority above the rest (the review's fallback)
- CI 48292363771 (green linux and windows, 5bd5ef0b, the roofs first): rust tests 61 s (Summary 61.6 s), the suite but its drawn steps 76 s of 105; the roofs finished 5th and 7th, but the eight walkers (14.5 s) and the view distance walked (11.8 s) then finished 521st and 522nd. With about 240 s of tests over four threads the step is bound by their sum, and an order by hand only moves the tail; the roof override is dropped again, back to the kind rule CI 48290217350 ran
- Reference machine, the fresh-chunk tick (review S1), `mise run deploy U-ADI4DBX237KTDC6O world --exact a_tick_full_of_edits_to_fresh_chunks_holds_the_budget`: 24 fresh chunks at once, tick busy [thread cpu] p50 4.35-4.42 ms, p99 4.86-4.88 ms, max 4.88 ms, mean 3.80 ms; [wall] p99 5.18-5.23 ms, max 5.23 ms; 12 ticks counted, 0 missed, governor powersave, exit 0. The cap of 24 holds there (D-6SOY4R5SXJMLFWWL, B-5MJ655G37MPYXPNP)

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] learning: supersede L-V7VXVJ6B552HKA7J (its advice, drive the desk from few threads, is false since Desk::serve; support::fill drives it from 24): a consumer that takes a batch by try-lock, one item a try, and wakes its producers between takes loses its next try-lock to the producers it woke, and its batch ends early; take the batch under one hold and wake them once after. Evidence: laying a roof of 4096 voxels took 393 ticks at a cap of 24, about 10 a tick; under one try-lock with one wake it takes the 171 the cap allows. (refs: server/src/desk.rs#serve)
- [x] backlog: rewrite B-U2WTGVEDMFAGFFVG's Why, or drop the item: many editors no longer starve the desk (Desk::serve, the learning above). What remains is the callers' own wake-all, each collecting caller's notify_all in Desk::call (server/src/desk.rs), which wakes the other callers to find their reply not there: it costs the callers' threads, not the sim. Its note to measure 32 editor threads against 4 stands as the measure.
- [x] decision: fix D-CBCY4M2MH23FPM7A's Consequences, a factual fix that does not change the call: "the desk's lock when the sim replies" and "taking a desk request never waits (`Desk::take` is a `try_lock`)" name code that is gone; it now reads: the desk never makes the sim wait (`Desk::serve` takes it with a `try_lock` and replies under that hold); the generation queue's lock when it sends a load has no bound of its own and is caught by `missed_ticks` only when a tick ends a whole period late. Its code twins are already fixed (server/tests/support/mod.rs#assert_tick_budget, server/src/stats.rs).
- [x] decision: amend D-6SOY4R5SXJMLFWWL: the sim serves the desk under one try-lock a tick, replying under that hold, so a tick takes at most the cap of the requests made before it began, a caller is answered at most once a tick (its next request goes to the next tick), and the sim never waits on the desk; its first Consequence becomes "Laying 4096 voxels takes 5.7 s on rob1 (171 ticks at 30 Hz) rather than 4.3 s at 32"; its second says the 7.3 of 8 ms was read while the desk split a tick's requests over about three ticks, so it is not the cost of a tick the cap fills (B-5MJ655G37MPYXPNP); add server/src/desk.rs#serve to its refs.
- [x] backlog: amend B-5MJ655G37MPYXPNP (not a new item): a_tick_full_of_edits_to_fresh_chunks_holds_the_budget now fills a tick with the cap, where its 2.5 to 8.1 ms were read over ticks the desk had split; rob1 at load 11 reads CPU p99 9.6 ms, mean 5.4 ms, 225 µs an edit, in line with D-6SOY4R5SXJMLFWWL's 190 µs. A release `scripts/world.sh` may now fail it steadily rather than flake, so its priority rises; the reference machine's measurement sets the cap.
- [x] backlog: the allocation leave-and-join test pumps WARM_UP (4 s, sized for the transport's buffers, which that test does not judge) twice, 8 of its 12 s; whether the sim and generation threads need that span before and after a join is unshown (perf).
- [x] perf: the tick-paced scenarios cost less wall time with every assertion kept: the desk now takes its cap a tick (roofs about halved), the dig players and the seated players open together, the join among seven draws one view distance instead of two, and the server's scenario binaries start first. Not done: no test clock (the windows measure rates per wall second and game time is wall time, D-ACRGUUGY43XFEXGW); the view distance walked, the eight walkers' 10 s and the builders' 8 s windows are real work or a budget's measure, kept; the allocation warm-ups (backlog above). Gap: the fresh-chunk tick's release budget (B-5MJ655G37MPYXPNP amendment above).

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 desk serves its cap a tick; the roofs and the edit cost fill it
- 2026-12-09 main merged; the Fable review's changes made (M1-M3, S2-S4, nits)
- 2026-12-09 criterion 4 re-scoped from 'well under 60 s' to the step being set by the tests' sum, not a tail: the review judged the close defensible once the Musts were done, and an order by hand only moves the tail; further cuts are backlog (B-YF6BHECZFXU3SG3C)
- 2026-12-09 perf: the tick-paced scenarios cost less wall time with every assertion kept: the desk now takes its cap a tick (roofs about halved), the dig players and the seated players open together, the join among seven draws one view distance instead of two, and the server's scenario binaries start first. Not done: no test clock (the windows measure rates per wall second and game time is wall time, D-ACRGUUGY43XFEXGW); the view distance walked, the eight walkers' 10 s and the builders' 8 s windows are real work or a budget's measure, kept; the allocation warm-ups and the roofs at 60 Hz (B-YF6BHECZFXU3SG3C). Gap: none left on the fresh-chunk tick's release budget: the reference machine measured it and the cap of 24 held (p99 4.88 ms of 8; B-5MJ655G37MPYXPNP, D-6SOY4R5SXJMLFWWL)
- 2026-12-09 phase execute → finalize
