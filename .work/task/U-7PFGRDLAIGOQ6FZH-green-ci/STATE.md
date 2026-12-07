---
phase: finalize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-07
success_criteria:
  - 'The roof relight test settles on a GitHub runner: it waits on the light it expects, not on wall time, and passes on three dispatched CI runs in a row'
  - The edit-cost tick-share test judges a build it can hold to its share (release, or a share sized for debug), with the reason recorded, and passes on CI
  - A failing test no longer aborts its whole test binary, so CI names every failing test, shown by a deliberately failing test in a throwaway CI run
  - ci.yml on main is green on a dispatched run and on the push of the merge
---

# task/green-ci

## Purpose
Main's CI is the suite on this host, and it is red: make it green and keep one failing test from hiding the rest.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-TESLV6XRRVS6STP5 Main's CI fails on the roof relight test

### Why
TODO: the need or problem, and who has it.

### Notes
CI on main failed on 2026-12-05 (run 47456174038) and 2026-12-07 (run 47859785091), both in server/tests/world.rs roof::a_roof_above_the_interest_volume_darkens_the_client_below_it_and_removing_it_lights_it_again: "the client did not settle after the sky open again" (world.rs:643, settled_light). It passes locally, so it is likely a settle deadline that a slow shared runner misses. CI is now the suite on this host (owner, 2026-12-07), so main must be green: find why it does not settle on the runner and make the test wait on the event, not on wall time.
- 2026-12-07: a second test is red and hidden behind the roof panic: world::an_edit_costs_the_tick_no_more_than_its_share_of_the_budget fails in debug builds on main (2.18 ms locally, 1.59-1.92 ms on CI, against a 1.39 ms share); it passes in release on rob1. Also: one panic ends the whole test binary through the panic hook (SIGABRT), so a red test hides the rest. CI dispatch run 47917417781 on task/input-stream shows it.


## Next
Waiting on CI 47939306720 for the trim; if green, merge. Raised with the owner:  Then records (D-UMDLUXUBCEDIXSMV, B-LCRKFUSRH743OFQ5, L-EDBQ3FABVUVCSD5K) and finalize.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- task/green-ci at 3503d05 (pushed, no PR). Causes: mork-server built unoptimised in debug (an edit to a fresh chunk 2.2 ms of a 1.39 ms share locally, 0.52 optimised; roof tick p99 34 of 33 ms), the roof test timed its settle from before laying the roof (about 6 s of its 20 s) and judged settling by stillness without an expected light, and the deliberate panic-hook abort killed the whole test binary. dacb26b: mork-server opt-level 2 in dev (assertions and overflow checks stay); 16fc591: roof::settled_light takes the expected light, limit counted from the settle's start, timeout reports what was drawn; 3503d05: Rust tests under cargo-nextest, one process a test (.config/nextest.toml, scripts/test.sh, mise pin). CI dispatches 47923363540, 47925027750, 47926492483 at 3503d05: green, 332/332 Rust tests each, suite 115/111/118 s of 120. Throwaway proof 47923447039 at 1eddc92: 334 run, 2 deliberate failures named (one FAIL, one SIGABRT through the hook), the rest pass; branch deleted. terrain::an_edit_is_drawn_within_a_few_frames_of_its_arrival passed in all four runs, unchanged.
- Fable review of main...3503d05 (2026-12-07): merge after fixes. Sound: the optimised dev server hides no debug-only failure (debug-assertions and overflow checks are profile-level and stay on; cfg!(debug_assertions) still picks the loose limits; asserted limits unchanged; matches the core); the roof settle is correct and bounded; CI runs only mise run test, so nothing diverges. Must-fix: the 120 s budget (mise.toml TEST_BUDGET_SECONDS, scripts/budget.sh, step lines only) has 2-9 s of margin while the Rust step alone varies 6 s, so the merge push can go red on time alone. Records (lead, at finalize): amend or supersede D-UMDLUXUBCEDIXSMV for the server (refs server/tests/world.rs), B-LCRKFUSRH743OFQ5 to name the edit-cost bound too, L-EDBQ3FABVUVCSD5K true now only for direct binary runs, criterion 2's route (optimised dev server, share sized for debug kept) with its reason. Should-fix: the expected-light settle returns on the first matching frame without stillness, so remesh leftovers can pollute the printed jobs count (require agreed, stillness and the expected light); ONE_AT_A_TIME mutexes (allocation.rs:28, interest.rs:24, test-support lib.rs:6) and scenarios/main.rs's one-binary rationale are moot under nextest (drop them, or a max-threads=1 test group if being alone matters); scripts/world.sh:18 still aborts on first panic and the support comment overclaims; nextest.toml has no slow-timeout terminate-after (a stuck desk runs to the job's 15 min); nits: world.rs:841 and :34 wording, the 'debug' stamp label; rebase on main.
- Review fixes at df52a4c (rebased on 4f8b5c2): settle needs agreement, stillness and the expected light; one-at-a-time locks dropped (group naming behind a Once); slow-timeout 60 s, terminate after 2; world.sh and support comments say a direct run still ends at its first panic; stamp label 'test' replaces 'debug'; world scenarios start first (priority 10, roof 20). CI green at df52a4c (47932837511) and 0799428 (47931043035); Rust step 64-69 s, suite 104-115 s of 120. Slowest: roof lossy 32.8 s, edit-cost 30.0 s (15.8 s in another run), roof above interest 29.9 s, eight builders 14.3 s, eight walkers 14.2 s. Merged to main as e5508b8; main CI dispatch 47934497632 running (criterion 4). Budget and the terrain frame bound are on the owner's sheet /home/agent1/.local/state/dert/shelf/-home-agent1-devel-mork/identity-forget/identity-forget.ask.json.
- Criterion 4: main's CI at e5508b8 (dispatch 47934497632) is green, linux and windows.
- Owner on /home/agent1/.local/state/dert/shelf/-home-agent1-devel-mork/identity-forget/identity-forget.ask.json (2026-12-07): cut the edit-cost test to 64 edits and keep the 120 s budget; terrain::an_edit_is_drawn_within_a_few_frames_of_its_arrival asserts on CI only that the edit is drawn, and the frame count is held in the rob1 measurement.
- Trim on task/green-ci-trim at f13b2ed (from 8499886): ca50e93 edit-cost test 64 edits a pass; 6388bbe the edit-drawn test moves to server/tests/world.rs's drawn module with REMESH_FRAMES_LIMIT 4 frames in release (rob1's world.sh) and no bound in debug (CI waits up to 600 frames and prints the count), frames_until moves to ScriptedClient; f13b2ed capi/tests/c_api.rs's one_core_at_a_time lock dropped. Release run of world drawn:: on rob1: drawn in 3 frames of 4 (load 13, not a stamped deploy run). CI 47937575667: 343 Rust tests pass, Rust step 64 s (main 73 s), suite 125 s of 120: the software-drawn window smoke step took 31 s (usual 16-18 s) on a runner slow throughout (build 108 s vs 99). Re-dispatched as 47939306720. Records naming the old test place to update at finalize: D-UMDLUXUBCEDIXSMV, fit's and this unit's STATE.
- CI 47939306720 at f13b2ed: green, suite 102 s of 120. Merged to main as a965b2b. All four criteria hold (roof settles on three runs in a row, 47923363540/47925027750/47926492483; edit-cost judged on the optimised server with the debug share and now 64 edits; one process a test, proven by 47923447039; main green on dispatch 47934497632).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: the suite runs Rust tests under nextest, one process a test, so the deliberate abort costs one test, not the binary
- [x] decision: amend D-UMDLUXUBCEDIXSMV: mork-server is optimised in dev like the core, since its tests measure the game's timing
- [x] learning: the roof test's limit included laying the roof, paced by the desk, and judged settling by stillness with no expected light
- [x] learning: nextest does not run doctests; there are none today, a later one would be skipped silently (in D-LBWFFPODJ6TRMWGB's consequences)
- [x] backlog: the suite takes 111-118 s of its 120 s budget on CI; raise it deliberately, tune test-threads, or trim the slowest tests (owner: trim the edit-cost test, keep 120 s; runner variance now B-RNOIDG55YKMDHTQQ)
- [x] backlog: terrain::an_edit_is_drawn_within_a_few_frames_of_its_arrival bounds client workers' wall time at 4 frames with one to spare on a 2-core runner; move the frame bound to the rob1 measurement or keep it as a CI design budget (owner: moved to rob1, done in the trim)
- [x] perf: nothing changed at run time; the test build compiles the server optimised (slower build, outside the budget); gap: the suite's 120 s budget headroom, backlogged
- [x] backlog: capi/tests/c_api.rs's one_core_at_a_time lock is moot under nextest too; drop it as the server tests' were (done in the trim, f13b2ed)

## Log
- 2026-12-07 initialized
- 2026-12-07 phase initialize → execute
- 2026-12-08 phase execute → finalize
