---
phase: finalize
parent: U-H5C44NOYC7ZSJ7F6
owner:
  - BR
  - claude
created: 2026-12-14
success_criteria:
  - each client-test scenario names its content set at its start; session start/end scenarios run on test or an overlay of it (D-AMIDXHPWYNKEHYTE), base-world checks stay on base with the reason beside them
  - 'no client-test process carries a literal guard: every client and server guard, the background full server''s included, is derived from content plus one named margin (PLAN.md Q4)'
  - content.sh compiles the new test overlays; base overlays left without a user are deleted or kept with the user named; short-view-distance's header names each remaining user
  - the suite's client linux and client asan steps and MORK_WINE=1 windows client-test are green; check, analysis and the suite pass, and the measured suite stays within 151 s
---

# task/harness-client-test-content

## Purpose
harness-process step S2: client-test's sessions on test content, and its guards derived from content (PLAN.md S2, the rest of B-MAD5VM4UTP2MHXDP).

## Scope
In:
- `tools/harness/src/run/guards.rs`: content-derived hang guard helpers (`ClientTiming`, `ServerTiming`, `GUARD_MARGIN`, `ticks_span`, `visit_span`, `client_guard`, `no_join_client_guard`, `server_span`, `server_guard`) and unit tests.
- `tools/harness/src/run/client_test.rs`: move every session scenario onto `test` or a `test` overlay, naming each set at the scenario's start, replace all literal guards (`GUARD`, `FULL_SERVER_GUARD`) with content-derived guards, and pin the scenario server guards in unit tests.
- `tools/harness/src/server.rs`: `Player::join` takes a caller-supplied `guard: Duration` instead of a literal `PLAYER_JOIN_TIMEOUT`; `Server::start` records spawn time and `Server::end` waits only for the remaining spawn-to-exit guard; expose `SERVER_START_TIMEOUT`.
- `tools/harness/tests/supervise.rs`: update stand-in client-test layout to provide `test` and `test-short-view-distance` JSON files.
- `content/sets/`: add `test-short-view-distance.content.ts`, `test-short-idle.content.ts`, `test-one-seat.content.ts`; delete unused base overlays `one-seat.content.ts` and `scenario.content.ts`; update `short-view-distance.content.ts` and `skewed.content.ts` headers to name their remaining users.

Out:
- Windowed client runs (S3–S4) and frame/evidence runs (S5, S7–S8).
- Other harness modules, scripts, or CI workflows.
- Records outside this unit's `STATE.md` (edited on main by the lead).

## Context & constraints
- Follows S1 (`693596ec`), which ported `scripts/client-test.sh` one-to-one into `tools/harness/src/run/client_test.rs` with literal guard constants.
- Runs in parallel with S3 (windowed client); changes stay scoped to `client_test.rs`, `guards.rs`, `server.rs#Player::join`, `tests/supervise.rs`, and `content/sets/`.
- All 10 content-using scenarios in `client-test` test session lifecycle mechanisms (clean visit, conditioned link, kit-slot bounds, Windows APPDATA, content fetch/cache, full-server capacity, changed key, exposed key permissions, abrupt ends); none checks the base world.
- `tools/harness` depends on nothing in the workspace; `serde_json` is already a dependency.

## Next
Ready for unit review and merge.

## Evidence
- Content sets (`scripts/content.sh`): compiled 51 sets (50 before, −2 deleted `one-seat`/`scenario`, +3 added `test-short-view-distance`/`test-short-idle`/`test-one-seat`).
- Guard derivation (`tools/harness/src/run/guards.rs`, `tools/harness/src/run/client_test.rs`, `tools/harness/src/server.rs`): `GUARD_MARGIN = 30 s`; `ClientTiming` reads `client.json#visit.timeout_ms`, `ServerTiming` reads `server.json#{tick_hz, idle_timeout_ms}`; `Server::start` records spawn `Instant` and `Server::end` waits for `guard.saturating_sub(started.elapsed())`; `server_guard` sums content spans plus `idle_timeout` plus one `GUARD_MARGIN` (pinned by `client_test::tests::scenario_server_guards_match_content_spans_plus_one_margin`: single visit 70.334 s, fetched 100.668 s, abrupt 122.334 s, full 237.002 s including 2×`SERVER_START_TIMEOUT` and `DEFAULT_GRACE`). 3 unit tests in `guards::tests` and 1 in `client_test::tests` pass.
- `rg` over the tree (including `.work/`): zero remaining code/script/content/record references to `one-seat`, `scenario.content`, or `PLAYER_JOIN_TIMEOUT` (only historical S1/S2 notes in `PLAN.md`).
- `mise x -- mise run check`: 4 s of 60 s budget (wall 5.2 s).
- `mise x -- mise run analysis`: 11 s of 60 s budget (wall 11.5 s).
- `mise x -- mise run test` (local unmeasured): suite 98 s of 151 s (wall 2m 8s including builds; `rust tests`: 49 s, 1214 tests; `client linux`: 6 s; `client asan`: 6 s).
- Windows under Wine (`MORK_WINE=1 mise x -- mise run harness -- run client-test windows`): green in 9.4 s (including `APPDATA named in more than ASCII` on `test` / `test-short-view-distance`).
- `dev-proc check`: clean.
- Integration (lead): carbon review fix first (margin stacked per visit), verify merge with no findings; CI 49337423754 green (check 20 s, analysis 17 s, suite 110 s); measured suite on c87f6a63 125 s of 151 (others 2.3 % / 2.7 %; client linux 7 s, client asan 7 s as before; rust tests 64 -> 71 s, untouched by S2); merged tree check 7 s, analysis 12 s, suite 90 s, dev-proc check ok

## Harvest
- [x] perf: no performance surface in game code; suite time moved from 96 s to 89 s unmeasured (`client linux` 6 s → 5 s, `client asan` 6 s → 6 s), and the measured suite is checked by CI and S9's counted `suite-measure`. No performance gaps left.

## Log
- 2026-12-14 initialized
- 2026-12-14 phase initialize → execute
- 2026-12-14 added `test-short-view-distance`, `test-short-idle`, and `test-one-seat` overlays; deleted unused `one-seat` and `scenario` base overlays; updated `short-view-distance` and `skewed` headers
- 2026-12-14 added `tools/harness/src/run/guards.rs`, updated `Player::join` to take a guard, moved all `client_test.rs` scenarios onto `test` overlays with content-derived guards, and updated `tests/supervise.rs`
- 2026-12-14 verified check (5 s), analysis (11 s), suite (89 s; `client linux` 5 s, `client asan` 6 s), and Wine `client-test windows` (9.4 s)
- 2026-12-14 addressed review findings: spawn-to-exit remaining guard in `Server::end`, single-margin `server_guard` with `visit_span`/`server_span`, `full_server` counting inner server starts and stop grace, pinned scenario guard unit test, dropped `(PLAN.md Q4)` comments, named scenario sets at scenarios 8–10, dropped unused `changed_server_guard`, `Drop` guard on `guards::tests` temp dir, why-comment on `ContentSet`
- 2026-12-14 re-verified check (4 s), analysis (11 s), suite (98 s; 1214 rust tests, `client linux` 6 s, `client asan` 6 s), Wine `client-test windows` (9.4 s), and `dev-proc check`
- 2026-12-14 phase execute → finalize
