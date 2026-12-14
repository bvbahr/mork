---
created: 2026-12-14
---

# B-VXFH7TNEBEOFEL3L Share the scenario wait helpers through support and hold every test target to nextest

## Why
Scenario wait and setup helpers in `server/tests/scenarios/walk.rs` diverge from `server/tests/support/mod.rs` (missing fail-fast checks on `MorkConnState::Failed`, private/duplicated helpers, and a single-rate `fill` on a laying desk), and `tools/harness/src/suite_times.rs` only enforces `.config/nextest.toml` priority overrides for `world` binary targets while silently ignoring unparsed `mork-server` filter forms.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
From Overarching review 52, Finding 4 (`.work/milestone/U-BGHIMD6A7ESFRYR4-shared-world/review-overarching-2026-12-14g.md`):
- Check `view.state != MorkConnState::Failed` on each pump in `wait_fresh_tick_pair` and `settle_impaired_chunks` (`server/tests/scenarios/walk.rs`), or share a `Failed`-checking multi-client wait helper in `server/tests/support/mod.rs`, so a failed connection fails immediately instead of waiting out the 60 s `HangGuard`.
- Move `stop_and_settle` (`server/tests/scenarios/walk.rs`) and the duplicated `hold` helper (`server/tests/scenarios/walk.rs` and `server/tests/scenarios/keys.rs`) into `server/tests/support/mod.rs`.
- Switch `walk_through_a_wall_taken_down_while_replaying` (`server/tests/scenarios/walk.rs:507`, when run on `laying_desk`) from single-rate `support::fill` to `support::lay` (companion to `B-4SWJ5N2RWJ2GKI2X` for remaining `support::level` callers).
- Tighten `the_world_group_runs_the_targeted_tests_and_keeps_their_phases` and `exact_server_tests` in `tools/harness/src/suite_times.rs` so every `.config/test-targets.txt` entry (not only `binary == "world"`) requires an explicit `.config/nextest.toml` override and unparsed `mork-server` filter forms fail loudly.

From Overarching review 53, Finding 3 (`.work/milestone/U-BGHIMD6A7ESFRYR4-shared-world/review-overarching-2026-12-14h.md`):
- Cover `server/tests/world.rs#open_predict_build_clients` and `server/tests/world.rs#predict_build` in the shared `MorkConnState::Failed`-checking wait-helper pass (their three `HangGuard` + `sleep` pump loops omit `v.state != MorkConnState::Failed`).
