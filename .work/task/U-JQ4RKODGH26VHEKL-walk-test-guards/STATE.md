---
phase: finalize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-14
success_criteria:
  - The determinism test's slow case fails deterministically when the slow side is not behind (no reliance on a sleeping thread being late), shown fail-first
  - A sim-level test pushes a late input and checks the tick it applies at, failing first against a planted off-by-one; the late-input scenario's weak bound is dropped or tightened
  - check, the suite and dev-proc check pass; servers.txt unchanged or shrunk
---

# task/walk-test-guards

## Purpose
The walk's determinism test and its late-input guard fail when what their names promise breaks, not only by luck of a thread's timing.

## Scope
In:
- Deterministic lateness control for `server/src/sim.rs#the_same_inputs_give_the_same_actor_states_whatever_the_generation_threads_do` via a `#[cfg(test)]` waiter hook on `server/src/residency.rs#Loads`.
- New sim-level late-input and refusal test `server/src/sim.rs#a_late_input_applies_at_the_next_tick_and_one_too_far_ahead_is_refused`.
- Dropping the weak upper bound (`..=told_at`) in `server/tests/scenarios/walk.rs#a_late_input_is_applied_and_counted_and_one_too_far_ahead_is_refused`.
Out:
- `server/src/residency.rs`'s own two sleeping slow-load tests (`a_chunk_is_held_exactly_load_ticks_after_it_is_sent_whatever_the_thread_did` and `tops_are_absent_until_load_ticks_after_send_whatever_the_thread_did`), recorded in Harvest as a backlog candidate.

## Context & constraints
- `the_same_inputs_give_the_same_actor_states_whatever_the_generation_threads_do` in `server/src/sim.rs` previously used `Building::Slowly(Duration::from_millis(3))` with `thread::sleep`.
- The late-input scenario in `server/tests/scenarios/walk.rs` had already been folded as a phase of `a_player_stands_where_it_spawns_walks_and_is_stopped_by_a_wall` (no standalone `servers.txt` entry of its own); it still asserted the weak `(heard + 1..=told_at).contains(&player.applied_tick)` upper bound.
- `Loads` waiter hook is `#[cfg(test)]`-only (zero overhead in non-test builds) and uses a `Drop` guard (`StopWaiting`) inside `thread::scope` so a panicking assertion cannot hang the worker (`L-Q7Y2ZKIDZFEMTR64`).

### Origin
Promoted from backlog: B-SBHINB5CTBPSP2HO Tighten the two walk tests that guard less than their names

### Why
Two walk tests guard less than their names say.

### Notes
- The slow case of the determinism test relies on a sleeping thread being behind; it can only fail if that thread is never late.
- The late-input scenario's upper bound can hardly fail; the pilot unit test is the real guard. A sim-level test that pushes a late input and checks the tick it applied at would close it.


## Next
Ready for review and integration.

## Evidence
- Criterion 1 (determinism test slow case fails deterministically when slow side is not behind):
  - Replaced `Building::Slowly(Duration)` and `thread::sleep` with `Building::Behind` driven by `Loads::next_waited` / `Loads::stop_waiting` notified from `Loads::wait_built`.
  - Review 1 fix: `Loads::wait_built` now calls `self.note_waiting(slot)` once before the `Condvar::wait` loop when `handoff.phase() != Phase::Done`, so a spurious wakeup cannot re-arm `waiting` after `Loads::next_waited` has taken it.
  - Fail-first: passing `Building::Promptly` as the slow side failed deterministically at `server/src/sim.rs#the_same_inputs_give_the_same_actor_states_whatever_the_generation_threads_do` (`assertion left == right failed: every due load overran and was waited for: left: 0, right: 152`).
  - Pass: with `Building::Behind`, all 152 due loads overran and matched `Building::Promptly` tick-for-tick in 0.09 s.
- Criterion 2 (sim-level late-input test fail-first + scenario weak bound dropped):
  - Added `server/src/sim.rs#a_late_input_applies_at_the_next_tick_and_one_too_far_ahead_is_refused`, checking `ActorsHeader.applied_tick == applied_at`, `applied_seq`, `inputs_late`, actor movement/yaw on `applied_at`, and refusal past the lead window.
  - Review 1 fix: gave `too_far` a distinct yaw (`23_456`) and stepped through `next + lead + 1` (`too_far_tick`) before asserting `applied_seq == 1`, `applied_tick == applied_at`, and `yaw == 12_345`.
  - Fail-first (late tick): planting `(self.applied_seq, self.applied_tick) = (last.seq, tick + 1)` in `server/src/pilot.rs#Pilot::apply_due` failed at `assertion left == right failed: the tick it applied at, not the tick it was stamped for: left: 62, right: 61`.
  - Fail-first (refusal never applies): planting a fault in `server/src/pilot.rs#Pilot::receive` that queued a refused input into `self.waiting` while still returning `Received::Refused` failed at `server/src/sim.rs:2031:9` (`assertion 'left == right' failed: the refused input never applied: left: 2, right: 1`).
  - Pass: after removing the planted faults, passes cleanly.
  - Dropped the weak `..=told_at` upper bound in `server/tests/scenarios/walk.rs#a_late_input_is_applied_and_counted_and_one_too_far_ahead_is_refused` (kept the wire-level `applied_tick > heard`, `inputs_late`, and `inputs_refused` checks as a phase of `a_player_stands_where_it_spawns_walks_and_is_stopped_by_a_wall`).
- Criterion 3 (checks, suite, dev-proc check, `servers.txt` unchanged or shrunk):
  - `mise x -- mise run check`: passed in 18 s (budget 60 s), including `wall check` (1 s).
  - `timeout 10m mise x -- mise run test`: passed in 89 s suite time / 121 s wall (unmeasured; 1160 Rust tests, doc tests, C/UI/window/ASan suites, `server/tests/servers.txt` unchanged at 51 entries).
  - Stress run (`cargo nextest run --stress-count 20` on `the_same_inputs_give_the_same_actor_states_whatever_the_generation_threads_do` and `a_late_input_applies_at_the_next_tick_and_one_too_far_ahead_is_refused`): 20/20 passed in 2.09 s.
  - `dev-proc check`: `ok (1 root)`.
- Merged 12d69a35: branch CI 49260958055 check 41 s, suite 97 s; measured run 702db5ba 114 s of 151 s, other CPU 2.9 %; main check 18 s, suite 90 s. Carbon verify: merge, no findings; both sim tests 20/20 under stress.

## Harvest
- [x] perf: no performance surface — test-only changes (`#[cfg(test)]` hook on `Loads`, sim unit tests, scenario assertion cleanup); removing `thread::sleep(3ms)` from the walk determinism test speeds it up from ~0.5 s to 0.09 s.
- [x] backlog (B-72NRDOCU5NUHQBFW): switch `server/src/residency.rs`'s two sleeping slow-load tests (`a_chunk_is_held_exactly_load_ticks_after_it_is_sent_whatever_the_thread_did` and `tops_are_absent_until_load_ticks_after_send_whatever_the_thread_did`) to `Loads::next_waited` / `Loads::stop_waiting` so they also drop `thread::sleep` and assert exact overruns.

## Log
- 2026-12-14 initialized
- 2026-12-14 phase initialize → execute
- 2026-12-14 tightened walk determinism slow case, added sim-level late-input test (both verified fail-first), and dropped the weak upper bound in the late-input scenario phase; check, suite, and dev-proc check green
- 2026-12-14 addressed review 1: note waiter once before condvar loop in Loads::wait_built; gave too_far distinct yaw and stepped through next + lead + 1 (verified fail-first against planted Pilot::receive fault); check, suite, stress-count 20, and dev-proc check green
- 2026-12-14 phase execute → finalize
