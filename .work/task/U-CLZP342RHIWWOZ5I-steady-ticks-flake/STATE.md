---
phase: finalize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - the cause of steady_ticks' '3 builds ignored' failure is found and shown from the code
  - the test fails only on a real regression, with the cause fixed in the test or the code, not by retrying or loosening
  - CI green
---

# task/steady-ticks-flake

## Purpose
allocation.rs's steady_ticks test failed on CI with builds ignored on a change with no behaviour change. Find the cause in the code and fix it there, so the test fails only on a real regression.

## Scope
In: server/tests/allocation.rs's steady-play builds and walk check.
Out: the server's build judgment and the pilot (read, found right; unchanged).

## Context & constraints
The cause, from the code (no server determinism or ordering bug; the test's builds raced the server):
- The test built straight after its walk: `walk_to` and `hold_around_player` take less than `stale_after_ticks` (15), so the player was still walking on its last intent. `ScriptedClient::build` aims from the last heard position; `Sim::step_player` judges the build from `told_position` at the tick it applies, by when the player had walked on: Unseen, or, airborne, no aim at all.
- It never waited for the sim to hold the ground around the player: `step_player` holds a player whose `Residency::holds_around` fails, and `Pilot::hold` drops its builds (`builds_held`). Walking into new chunks is what the test does; on a slow runner loads lag longer.
- Break then place: the break went under the player's feet, so the placing, applied a tick later (`Pilot::apply_due`, one build a tick), was judged from a player falling into the hole, and later spans dug pits the player could not aim out of.
- `hold_around_player` held the feet's chunk and the one below, not the eyes' chunk above: a player standing near a chunk's top aimed from a chunk the client did not hold, so `aim` gave nothing.
Locally, before the fix: counted spans showed Unseen denials, unsettled residency at build time, and players at 2-5 m/s when they aimed; one run kept only 1 placing of 6, near the CI failure.

### Origin
Promoted from backlog: B-7O3VHXL2FPJVOL7R allocation's steady_ticks test flaked on CI with builds ignored

### Why
server/tests/allocation.rs:241 failed on CI 48170350947 (task/naming-calls-2, no behaviour change) with "4 breaks and 0 placings applied, 3 builds ignored"; it passes on main 7a9e076. A flaky test teaches readers to rerun instead of reading the failure.

### Notes
- Likely the scripted client's builds racing its hold, not a visit (that client has none). From task/keys-stop (U-2R7UII7LT5VR4EKM).


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
CI on task/steady-ticks-flake, then the lead's review and merge.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Cause shown from the code: see Context (server/tests/allocation.rs#play_span against server/src/sim.rs#step_player, server/src/pilot.rs#hold and #apply_due, core/src/build.rs#judge). Diagnostic runs on the old test: players aimed at 2-5 m/s or airborne, residency unsettled at 2 of 4 build spans, Unseen denials, 1 to 3 placings of 6.
- Fix in the test, at the cause: `stand_still` (player still and grounded, sim's residency settled, client current to the server's tick), `hold_around_player` holds the eyes' chunk too, each build waits for its input to apply, and a player places a block and breaks that block again, leaving the ground as it was. The assertion is stricter, not looser: every build sent must apply (`ignored == 0`), with held, unstored and denials by reason in the message. The walk check sums each span's walk instead of one displacement across spans whose arcs can close (a local run read 0.998 m).
- Locally, 13 runs of the final test: every one passed, 6 breaks and 6 placings in every diagnostic run, 0 ignored.
- Negative control: a judge that denies placings at odd x fails the test with "3 breaks and 3 placings applied, 6 builds ignored: 0 held, 0 unstored, denied [(Empty, 3), (Unseen, 3)]"; reverted.
- CI green: run 48227123414 on task/steady-ticks-flake, linux (check and test) and windows both passed.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] learning: A scripted client's build is judged where its player stands when the build applies, so a test that counts builds builds from a player standing still and grounded, on ground the sim holds (`residency_settled`), from a client current to the server's tick, and holds the chunk the eyes are in; a walking player's builds are denied and a held one's dropped (refs: server/tests/allocation.rs#stand_still, server/src/sim.rs#step_player)

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 CI 48226541534 failed at Check: clippy's float_cmp on comparing the velocity array to zeros; compared per component instead
- 2026-12-09 phase execute → finalize
