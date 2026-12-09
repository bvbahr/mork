---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - Each slow scenario's wall time is accounted for (tick pacing, ticks past what its assertions need, sleeps, or real work), and the scenarios that measure a budget over a real-time window keep it, with the reason said
  - The scenarios cost less wall time with every assertion kept, shown per test before and after, locally and on CI
  - Any server change is one way, with no test-only branch in hot code
  - CI's rust tests step reads well under 60 s on two runs, linux and windows green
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


## Next
Dispatch CI on the opening commit for per-test times before any change; then the desk and the scenarios.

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

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 desk serves its cap a tick; the roofs and the edit cost fill it
