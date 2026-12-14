---
phase: finalize
parent: U-ZNOMEY6DKQTPHO2G
owner:
  - agent (Gemini 4 Neon)
created: 2026-12-14
success_criteria:
  - The phase seeds a cursor before it ignores actors, or it waits for one, and a stress run of the impaired walk shows no failure at this check.
---

# task/walk-cursor

## Purpose
Eliminate the flaky failure in `server/tests/scenarios/walk.rs#lose_each_stream_of_the_tick` where the no-actors phase can start with no live predictor cursor after a lost `Actors` frame during the preceding `settle`.

## Scope
In: `server/tests/scenarios/walk.rs` (`ignore_actors_with_cursor`, `lose_each_stream_of_the_tick`, `end_world_returns_shown_pose_to_authority`).
Out: `core/src/predict.rs` (`Why::Overtaken` clearing the cursor when `target < base.tick` is intended predictor behaviour, covered by unit tests).

## Context & constraints
- `Predictor::rebase` clears `self.cursor` and enters `Shown::Authority(Why::Overtaken)` when `target < base.tick` (`core/src/predict.rs`).
- `Predictor::extend` returns `None` when `self.cursor` is `None`.
- The test must guarantee its own precondition before calling `client.ignore_actors(true)`.

### Origin
Promoted from backlog: B-OTCHUS6JUEIIBV3F The impaired walk's no-actors phase can start with no cursor after a lost actors frame

### Why
Under 2% server-to-client loss on the rtt-100 link, `scenarios::walk`'s `lose_each_stream_of_the_tick` can fail at its no-actors phase with no stall. It failed once in 60 stress runs.

If `Actors` for the walk's last tick is lost, `settle` ends on a later tick. The rebase then takes `Why::Overtaken`, which clears the predictor's cursor. The next phase ignores actors, so nothing seeds a cursor again, nothing is shown ahead, and the check "shown apart from the told pose" fails. It predates predict-build: it came in with d0e41cac.

### Done-when
The phase seeds a cursor before it ignores actors, or it waits for one, and a stress run of the impaired walk shows no failure at this check.

### Notes
- server/tests/scenarios/walk.rs#lose_each_stream_of_the_tick
- Seen again 2026-12-14 on the merge of predict-build: SIGABRT at walk.rs:393, 'rtt-100: shown 0 m from a word that did not come', unmatched_overtaken 4.


## Next
Ready for unit review and merge.

## Evidence
- **Deterministic failing-first repro:** Temporarily dropping `Actors` frames across `played.last().walked.tick` before `settle` in `lose_each_stream_of_the_tick` forced `settle` to end on a later tick (`Why::Overtaken`), reproducing the exact panic (`rtt-100: shown 0 m from a word that did not come`, SIGABRT). With `ignore_actors_with_cursor` in place under the same forced drop, `a_player_predicted_over_an_impaired_link_walks_to_the_wall_and_settles_where_the_server_says` passed.
- **Stress run:** `mise x -- cargo nextest run -p mork-server --test scenarios walk::a_player_predicted_over_an_impaired_link --stress-count 60` passed 60/60 in 13m19s (0 failures).
- **Checks:**
  - `mise x -- mise run check`: passed in 36 s (budget 60 s).
  - `timeout 10m mise x -- mise run test`: passed in 80 s (budget 151 s; 1110 Rust tests, all client/unit/ui/window/asan suites passed; unmeasured).
  - `chirp /home/agent1/.claude/skills/dev-proc/scripts/dev-proc.janet check`: `ok (1 root)`.
- Carbon: merge (cause verified in predict.rs rebase and Overtaken; the helper is a precondition, not a hiding wait; bounded by HangGuard). Measured on the measuring host at 112 s of 151 (other CPU 2.7 %); CI 49211220352 passed (check 41 s, suite 91 s); merged check 17 s, suite 92 s.

## Harvest
- [x] perf: no performance surface — test-only precondition helper in `server/tests/scenarios/walk.rs` adding one or two ticks (33 to 67 ms) at each of its three uses in two existing scenarios.

## Log
- 2026-12-14 initialized
- 2026-12-14 confirmed cause with deterministic repro, added `ignore_actors_with_cursor` in `server/tests/scenarios/walk.rs`, verified with 60/60 stress run, `check`, `test`, and `dev-proc check`
- 2026-12-14 phase execute → finalize
