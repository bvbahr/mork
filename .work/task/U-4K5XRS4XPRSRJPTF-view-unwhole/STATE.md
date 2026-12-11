---
phase: execute
parent: U-X5SCOV2KF2G6VDXU
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - A view rung run that is void only because its measured window closed with the view not whole (no other reason in its window line, none from its own gate) comes out as a cap of the view trial, `capped-whole`, which bounds every limit below that rung as `capped-join` does; a unit test in the harness shows it for the window line, the walk and the report word
  - Such a run with any other reason (its window short of its frames, a busy, composited or off-powersave host) stays void, shown by the same tests
  - 'It goes through the join cap''s path: frames.sh still voids the run, and the driver asks the one gate (verdict.rs) that the join cap asks; no second void rule'
  - The new state's row and Shape's wording for the limits slice's DESIGN.md are handed to the lead, who edits other units' documents on main (AGENTS.md, Where unit records are edited); `env -u MORK_OUT mise run check` and `mise run test` pass
---

# task/view-unwhole

## Purpose
A view too far for the machine to keep whole should end the view trial as a limit ("below this rung, bound by keeping the view whole"), not void after three runs, so the trial says where the machine's view ends.

## Scope
In: the harness's reading of a `window:` line that ends `; not whole at close` (tools/harness/src/trial/logs.rs), the view rung's outcome (trial/rung.rs) through the join cap's gate (verdict.rs), the walk's and report's state (trial/walk.rs, trial/report.rs, trial/mod.rs's counted stamps), tests for each, and the text the limits slice's DESIGN.md needs, for the lead to apply on main.
Out: frames.sh's void verdict, which stays the run's own (D-V5L3RY3OGNJDL3DT); the client's window line; why a view stops being whole (no run has shown it yet).

## Context & constraints
- The driver never judges void itself; of a void view rung run it only asks the run's own gate whether the window's own reason is the only one (limits DESIGN.md, Shape).
- A window both not whole and short of its frames is void on two counts, and stays void: too few frames for a p99 is the host's or the run's, not the view's.
- No measured run is needed: no figure or budget changes, and no view trial has shown the case yet (Notes).

### Origin
Promoted from backlog: B-6ABBTLP6ZIG22BS7 A view not whole as its window closes is a limit of the view trial, not a void

### Why
A view rung run whose view is not whole as its measured window closes ("not whole at close") is void by frames_judge (scripts/frames.sh), so a view too far for the machine to keep whole ends the view trial void after three, not as a limit. The join cap already reads the analogous case, a window that never opened, as a limit (`capped-join`, verdict.rs `join_capped`, now `view_capped`).

### Notes
task/trial-driver. Not seen yet: the reference machine's four view trials (9 rung runs each, to 192 m) had no void rung run. If a trial shows it at the top rungs, judge it as the join cap is judged (tools/harness/src/trial/rung.rs), by the void rule alone: only where the run's own gate finds no other reason.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
Hand the lead the limits DESIGN.md text, which goes in with the merge as `join_capped` is gone: Shape's "whether the join alone voided it, `capped-join`" becomes "whether the view not whole alone voided it, `capped-join` or `capped-whole`"; the `breaks-at-floor` row's "capped by memory or the join" becomes "capped by memory or the view"; the `capped-join` row cites verdict.rs `view_capped`; a `capped-whole` row follows it: "a view rung run whose measured window opened with the view whole and closed with it not whole, and not short of its frames, where its own gate finds no other reason (verdict.rs `view_capped`); the limit is then 'below this rung, bound by keeping the view whole'"; the view trial's Cap cell adds "a view not kept whole over its window".

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- The path (criterion 3): frames.sh still voids the run (exit 3; only a comment tying it to the reader changed); logs.rs `Logs::unwhole` reads the window line's own word against it, `Unopened` or `AtClose` (the latter only where the line is not also `short of`); rung.rs `void_outcome` asks the one gate, verdict.rs `view_capped` (the join cap's `join_capped`, renamed as it now serves both), and maps the answer to `CappedJoin` or the new `CappedWhole`; walk.rs marks it `Capped(State::CappedWhole)` as it does the join; `Outcome::stamp_counted`, an exhaustive match, is now the one home of which outcomes' stamps count (report.rs `pressure_at`, mod.rs `evidence`), where the two lists were.
- `env -u MORK_OUT mise run check` exit 0 (37 s of its 60 s); `mise run test` exit 0 (90 s of its 151 s, unmeasured on the build host) at 99671c8c; after the review's fixes, check exit 0 (21 s) and test exit 0 (86 s).
- Review (Fable, pi): no blockers; should-fix 1 (a cap counted from a run whose client or server failed) is pre-existing for the join cap and goes to the backlog (Harvest), 2 is documented on `Outcome::CappedWhole` and in the decision, 3 is Next, 4 is `void_outcome`'s test; nits 5 to 9 and 11 fixed (view.rs's comment is not stale: it says how the window closes, not what voids it), 10 (the word `capped-whole`) left to the lead.
- Tests (criteria 1, 2), `cargo test` in tools/harness, 105 passed: rung.rs `a_void_view_rung_is_capped_by_the_view_only_where_its_window_and_gate_say_so` (unopened to `capped-join`, not whole at close to `capped-whole`, void where the gate finds more, where the window is also short, whole, unread, or the trial is not the view's; the gate asked only where the window says so); logs.rs `a_window_says_the_view_was_not_whole_only_where_nothing_else_is_against_it` (unopened, not whole at close, not whole and short, short alone); walk.rs `a_first_rung_that_does_not_hold_without_breaking_keeps_its_own_state` (a first rung `capped-whole` keeps that state) and `a_capped_rung_stops_the_ascent_and_bounds_every_limit_without_confirming` (`CappedWhole` at the top of nine rungs bounds both limits at 7/8, no void end); verdict.rs `a_view_not_whole_is_the_view_cap_only_where_the_gate_finds_nothing_else` (busy, composited, off-powersave or a changed power line stays void); mod.rs `a_trial_holds_on_each_counted_stamp_but_for_those_of_runs_it_did_not_count` (a `capped-whole` rung in report.json counts its stamp).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] perf: no performance surface: the change is how the trial driver names a void view rung run's outcome; no figure, budget or measured run changes, and no measured run was taken (none answers anything here)
- [ ] decision: a view rung run void only because its window closed with the view not whole is the view trial's `capped-whole`, a cap like `capped-join` and apart from it, as the join may have held; a window also short of its frames stays void, as too few frames is not the view's alone; like the join's, the cap is taken on one run, and that no rung above stays whole is assumed, not observed (refs tools/harness/src/trial/logs.rs#unwhole, tools/harness/src/trial/rung.rs#void_outcome)
- [ ] backlog: the view trial caps a void rung run (`capped-join`, `capped-whole`) without knowing whether its client and server ended well, as frames_judge voids before it reads the run's status (D-V5L3RY3OGNJDL3DT) and the stamp does not keep it; a client or server that failed with the view not whole would read as the machine's view limit. The run's status beside its void verdict, where the driver can read it, closes it (review of task/view-unwhole, finding 1)

## Log
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
- 2026-12-11 `capped-whole`: the view rung's cap for a window not whole at close, through the join cap's gate (renamed `view_capped`)
- 2026-12-11 Fable review: no blockers; the outcome mapping a tested function, `stamp_counted` exhaustive, frames.sh and logs.rs tied by comments, measure.h's void list completed
