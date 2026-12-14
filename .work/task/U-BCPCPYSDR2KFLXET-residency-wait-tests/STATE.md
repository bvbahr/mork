---
phase: finalize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-14
success_criteria:
  - '`a_chunk_is_held_exactly_load_ticks_after_it_is_sent_whatever_the_thread_did` and `tops_are_absent_until_load_ticks_after_send_whatever_the_thread_did` in `server/src/residency.rs` build their slow loads through `Loads::next_waited`, with no sleep, and assert the exact number of overruns, shown fail-first'
  - check, the suite and dev-proc check pass; servers.txt unchanged
---

# task/residency-wait-tests

## Purpose
The residency tests named for a late load show a late load on every machine.

## Scope
In: the two tests in `server/src/residency.rs`, the test-only waiter hook and shared `Building` / `Loads::with_builder` test harness in `server/src/residency.rs`, and its caller in `server/src/sim.rs` (`sim::tests::walked`).
Out: production code paths.

## Context & constraints
The hook (`Loads::next_waited`, `stop_waiting`, `#[cfg(test)]`) landed with walk-test-guards (12d69a35); the walk determinism test in `server/src/sim.rs` is the model.

### Origin
Promoted from backlog: B-72NRDOCU5NUHQBFW Residency's slow-load tests wait on the load instead of sleeping

### Why
Two residency tests make a load slow with a sleep, so a fast machine can finish the load in time and the test then no longer shows the late case it is named for. The walk determinism test already drives its slow case through the waiter hook on `Loads`, so the same hook can make these two exact.

### Done-when
- `a_chunk_is_held_exactly_load_ticks_after_it_is_sent_whatever_the_thread_did` and `tops_are_absent_until_load_ticks_after_send_whatever_the_thread_did` in `server/src/residency.rs` build their slow loads through `Loads::next_waited`, with no sleep, and assert the exact number of overruns.

### Notes
From task walk-test-guards (U-JQ4RKODGH26VHEKL).


## Next
Ready for review and integration.

## Evidence
- Criterion 1 (`a_chunk_is_held_exactly_load_ticks_after_it_is_sent_whatever_the_thread_did` and `tops_are_absent_until_load_ticks_after_send_whatever_the_thread_did` build slow loads via `Loads::next_waited`, no sleep, exact overrun count, shown fail-first):
  - Replaced `thread::sleep(Duration::from_millis(5))` and per-tick thread spawns in both tests in `server/src/residency.rs` with `Building::Promptly` / `Building::Behind` driven by `Loads::next_waited` and `StopWaiting` (`Loads::stop_waiting`), matching `server/src/sim.rs#walked`.
  - Both tests count due loads (`tick + LOAD_TICKS <= TICKS`) and assert `quick_overruns == 0`, `quick_due == slow_due`, exact due counts (`8` and `27 + 9 = 36`), and `slow_overruns == slow_due`.
  - Fail-first: passing `Building::Promptly` for the slow side failed both tests deterministically:
    - `a_chunk_is_held_exactly_load_ticks_after_it_is_sent_whatever_the_thread_did`: `assertion left == right failed: every due load overran and was waited for` (`left: 0`, `right: 8`).
    - `tops_are_absent_until_load_ticks_after_send_whatever_the_thread_did`: `assertion left == right failed: every due load overran and was waited for` (`left: 0`, `right: 36`).
  - Review 1 fix (deduplicated test harness): moved `Building` (`#[cfg(test)] pub(crate)`) and private `StopWaiting` beside `Loads` in `server/src/residency.rs`, added `#[cfg(test)] pub(crate) fn Loads::with_builder` (keeping `next_waited` and `stop_waiting` private), and switched both `residency::tests` tests and `sim::tests::walked` to use it.
  - Fail-first (after review 1 fix): passing `Building::Promptly` for the slow side failed all three slow-case tests deterministically:
    - `residency::tests::a_chunk_is_held_exactly_load_ticks_after_it_is_sent_whatever_the_thread_did`: `assertion left == right failed: every due load overran and was waited for` (`left: 0`, `right: 8`).
    - `residency::tests::tops_are_absent_until_load_ticks_after_send_whatever_the_thread_did`: `assertion left == right failed: every due load overran and was waited for` (`left: 0`, `right: 36`).
    - `sim::tests::the_same_inputs_give_the_same_actor_states_whatever_the_generation_threads_do`: `assertion left == right failed: every due load overran and was waited for` (`left: 0`, `right: 152`).
  - Pass: with `Building::Behind`, all three pass `--stress-count 20` (20/20 iterations in `1.890 s`).
- Criterion 2 (check, suite, `dev-proc check`, `servers.txt` unchanged):
  - `mise x -- mise run check`: passed in 18 s (budget 60 s), including `wall check` (2 s).
  - `timeout 10m mise x -- mise run test`: passed in 89 s suite time / 2m2s wall (unmeasured; 1176 Rust tests, doc tests, C/UI/window/ASan suites, `server/tests/servers.txt` unchanged at 51 entries).
  - `dev-proc check`: `ok`.
- merged b4d10644: CI 49267724510 (check 49 s, suite 109 s); measured 115 s of 151 on the measuring host at 1ff033b7, other CPU 3.2 %; main check 18 s, suite 90 s; carbon verify merge, no findings; fail-first shown for all three slow-case tests

## Harvest
- [x] perf (closing commit): no performance surface — test-only changes in `server/src/residency.rs` and `server/src/sim.rs` (`#[cfg(test)]`); removing `thread::sleep(5ms)` speeds up the two residency tests to 4 ms and 18 ms.

## Log
- 2026-12-14 initialized
- 2026-12-14 phase initialize → execute
- 2026-12-14 switched both residency slow-load tests to `Loads::next_waited` with exact overrun assertions (verified fail-first); check, suite, stress-count 20, and dev-proc check green
- 2026-12-14 review 1 fix: shared `Building`, `StopWaiting`, and `Loads::with_builder` in `server/src/residency.rs` across `residency::tests` and `sim::tests`; re-verified fail-first on all three slow-case tests, stress-count 20, check, suite, and dev-proc check
- 2026-12-14 phase execute → finalize
