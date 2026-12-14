---
phase: finalize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-14
success_criteria:
  - 'a test read of the actors frame never sees a frame cut by the pump cap: it pumps the split frame to its end before reading, or the core says the frame is incomplete'
  - a capi module test splits Event::Actors from its trailing Event::Actor at the pump cap and is seen to fail before the fix
  - Crowd::hunt reads the hunter through that path; the suite and dev-proc check pass
---

# task/hunt-split-frame

## Purpose
The crowd hunt aborts runs (a measured suite on 4ce42c15, and it runs in scenario-world on the reference machine): ScriptedClient::told_actor reads CoreApi::told_actors after one capped pump, which can end between an Actors header and its trailing Actor events, so the hunter (the frame's last actor) reads as absent (overarching review 53, finding 1).

## Scope
In: `capi/src/state.rs` (`FrameActors`, `CoreApi::told_actors`, capi split-frame unit test), `server/tests/support/mod.rs` (`ScriptedClient::told_actors` and `told_actor` docstrings).
Out: `Bystanders::frame_full` prediction guard (already handles split frames), `Crowd::hunt` logic (already reads through `ScriptedClient::told_actor`).

## Context & constraints
- `CoreApi::pump_untimed` drains at most `pump.events` events per pump, so a pump can end between `Event::ActorsFrame` and its trailing `Event::Actor` events.
- `FrameActors` is used by `Bystanders` (which checks `received < expected` in `frame_full`) and by `CoreApi::told_actors` (test-only, `#[cfg(any(test, feature = "test-inputs"))]`).
- No wall-clock sleeps in the new capi unit test (`L-N4C5LEJ6XSARLJVV`).

### Origin
Promoted from backlog: B-ESKC5RMST2NMGDNH The crowd's hunt can lose the hunter from the watcher's frame `mork-server::world crowd` aborted on the measuring host (suite-measure of 4ce42c15, 2026-12-14) with `hunter still in frame` at `server/tests/support/world.rs` (`Crowd::hunt`, the `told_actor(hunter.id)` after the timed ticks): the hunter left player 0's actors frame during the hunt window. The branch measured changed nothing under `server/` but a comment, so it is a flake of the test as it stands; CI and earlier measured runs passed. Why it matters: a measured run that fails on it is retaken, which costs a slot on the measuring host.

Likely fixes to weigh: keep the hunter within the watcher's frame for the window (place the prey nearer, or bound the hunt's range), or judge the hunt from the server's own record instead of the watcher's frame.

### Why
`ScriptedClient::told_actor` and `told_actors` pump once (`self.view()`) and read `CoreApi::told_actors()`. Because `FrameActors::begin` resets `received` to 0, a pump cut by `pump.events` mid-frame hid trailing actors (including the hunter) from callers that read once, aborting `mork-server::world crowd` and `scenario-world`.

### Done-when
- `CoreApi::told_actors` returns the last complete actors frame so every caller of `told_actor` and `told_actors` is immune to pump-cap splits.
- A capi module test reproduces the split at `pump.events` without wall-clock sleeps and fails before the fix.
- `mise run check`, `mise run analysis`, `mise run test`, and `dev-proc check` pass.

### Notes
Design choice: `CoreApi::told_actors` returns the last complete frame (stored in `FrameActors::complete`, gated under `#[cfg(any(test, feature = "test-inputs"))]`) rather than exposing an `is_complete` flag and looping in `ScriptedClient`.
Why:
- Enforces the invariant in one place (`FrameActors`), so every caller of `CoreApi::told_actors`, `ScriptedClient::told_actors`, and `ScriptedClient::told_actor` is protected without having to remember to poll in a loop.
- Avoids extra pumps, `replica.advance()` side-effects, spin-waiting, or hang-guards in `ScriptedClient` when a frame is still arriving from the network task.
- Zero memory and zero CPU cost in shipped builds, since `CompleteFrame` is compiled only under `#[cfg(any(test, feature = "test-inputs"))]`, and `Bystanders::frame_full` keeps observing the live in-progress frame unchanged.


## Next
Merge to main, finalize and close.

## Evidence
- Before-fix reproduction: `state::tests::told_actors_holds_last_complete_frame_when_pump_cap_splits_frame` failed at `capi/src/state.rs` with `told_actors()` returning `(100, [own])` (missing trailing hunter) instead of `(0, [])` when `pump.events = 2` split a 2-actor frame.
- After-fix unit test: `cargo test -p mork-capi --lib told_actors_holds_last_complete_frame_when_pump_cap_splits_frame` passed in 0.00s.
- `mise run check`: passed (22 s of 60 s budget; 34 s wall).
- `mise run analysis`: passed (13 s of 60 s budget; 14 s wall).
- `mise run test`: passed (92 s of 151 s budget; 199 s wall including builds, unmeasured).
- `dev-proc check`: passed (2 s).
- Carbon review: merge; its one Nit (test step-narration comments) applied in dec0ecb2.
- CI 49342937296 (01d33c49): check 20 s, analysis 18 s, suite 103 s.
- Measured suite on dec0ecb2, reference machine: 117 s of 151 s, other processes 2.7 % before and 2.5 % during.
- Merged tree on main: check 5 s, analysis 11 s, unit-test 1564, ui-test 631, suite 93 s (build host, unmeasured), dev-proc check ok.

## Harvest
- [x] perf: no performance surface; `CompleteFrame` is gated under `#[cfg(any(test, feature = "test-inputs"))]` so shipped builds add zero bytes and zero work.

## Log
- 2026-12-14 initialized
- 2026-12-14 phase initialize → execute
- 2026-12-14 chose last-complete-frame retention in `FrameActors`/`CoreApi::told_actors`; reproduced split-frame failure in capi unit test, verified fix, and passed check, analysis, test, and dev-proc check
- 2026-12-14 carbon review: merge, one Nit (test step-narration comments) applied
- 2026-12-14 phase execute → finalize
