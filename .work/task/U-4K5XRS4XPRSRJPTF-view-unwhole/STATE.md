---
phase: execute
parent: U-X5SCOV2KF2G6VDXU
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - A view rung run that is void only because its measured window closed with the view not whole (no other reason in its window line, none from its own gate) is run again as any void, and the third such in a row at a rung is a cap of the view trial, `capped-whole`, which bounds every limit below that rung as `capped-join` does, where three voids would have ended the trial void (the lead, 2026-12-11); a unit test in the harness shows it for the window line, the walk and the report word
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
The lead applies this text to the limits slice's DESIGN.md on main, in the merge, as `join_capped` is gone:
- Shape (about line 48): "(of a void view rung run it asks the run's own gate whether the view's not being whole alone voided it: `capped-join`, or, the third time in a row, `capped-whole`, below)".
- The trials table, the view row's Cap cell: "the last rung, a view not whole in the measured window's longest wait, a view not kept whole over its window three runs in a row, or memory".
- Walking the rungs, item 4: "A void rung run (exit 3) is re-run, at most twice; a third void ends the trial as void, unless all three were the view not kept whole over its window, each on a host its own gate found quiet, which caps the trial there (`capped-whole`). A failed rung run (exit 1) ends it as failed, with its log."
- The states table: the `breaks-at-floor` row's "capped by memory or the join" becomes "capped by memory or the view"; the `capped-join` row cites verdict.rs `view_capped`; a row after it: "`capped-whole` | the third view rung run in a row whose measured window opened with the view whole and closed with it not whole, not short of its frames, where its own gate finds no other reason (verdict.rs `view_capped`); the limit is then 'below this rung, bound by keeping the view whole'; the first two show as `void-unwhole`. The join's cap is taken on one run, as its window waited the longest wait and a join past it breaks the join budget anyway; this one rests on one sample at the window's close, so it is confirmed by three in a row".
- Measurement validity, The view whole (about line 298): "a rung run whose window opened short of them, or closed with them short, is void; on the view trial either may be the view's cap (`capped-join`, `capped-whole`)".

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- The path (criterion 3): frames.sh still voids the run (exit 3; only a comment tying it to the reader changed); logs.rs `Logs::unwhole` reads the window line's own word against it, `Unopened` or `AtClose` (the latter only where the line is not also `short of`); rung.rs `void_outcome` asks the one gate, verdict.rs `view_capped` (the join cap's `join_capped`, renamed as it now serves both), and maps the answer to `CappedJoin`, or `VoidUnwhole` (`void-unwhole`), a void; walk.rs `attempt` reruns `VoidUnwhole` as any void, and reads the third in a row as `CappedWhole`, marked `Capped(State::CappedWhole)` as the join's cap is, telling the runner (`Rungs::reread`) so the report's rung says it; `Outcome::stamp_counted`, an exhaustive match beside `Outcome::ALL`, is the one home of which outcomes' stamps count (report.rs `pressure_at`, mod.rs `evidence`).
- Final `env -u MORK_OUT mise run check` and `mise run test` on the tip: see Log's last line for the commit and figures.
- Review 1 (Fable, pi, at 99671c8c): no blockers; its fixes in 0786e81f. Review 2 (pi, at 0786e81f, review-unwhole/review.out): MERGE once its fixes are in; S1 decided by the lead (three in a row), S2 is Next, S4 the backlog note, N1 to N6 done.
- Recheck (pi, at 7b313c9e, review-unwhole/recheck.out): MERGE, no Must; its S1 (a cap at the lower boundary rung in Confirm comes out `unsettled`, for every cap kind, predating this unit) is held as it is by walk.rs `a_cap_at_the_lower_boundary_rung_in_confirm_leaves_the_limit_unsettled` and filed as B-WE6BMSOP6SZZ4XLC; S2 and N1 to N4 done (`Outcome::Unwhole` renamed `VoidUnwhole`, apart from logs.rs's `Unwhole`, whose scope is both window cases).
- Tests (criteria 1, 2), `cargo test` in tools/harness, 109 passed: rung.rs `a_void_view_rung_is_read_as_the_view_only_where_its_window_and_gate_say_so` (unopened to `capped-join`, not whole at close to `VoidUnwhole`, void where the gate finds more, where the window is also short, whole, unread, or the trial is not the view's; the gate asked only where the window says so); logs.rs `a_window_says_the_view_was_not_whole_only_where_nothing_else_is_against_it` (unopened, not whole at close, not whole and short, short alone); walk.rs `the_third_view_not_kept_whole_in_a_row_caps_the_trial_there` (one or two then a whole run carry on, the runner told nothing; three in a row at the top of nine rungs cap both limits at 7/8, only the third reread; mixed with a plain void, the trial ends void), `a_view_not_kept_whole_among_the_confirm_runs_caps_only_as_the_third_in_a_row` (one among the upper rung's Confirm runs leaves the limit settled; three in a row cap it), `a_first_rung_that_does_not_hold_without_breaking_keeps_its_own_state` (three in a row at the first rung are `capped-whole`, not the floor) and `each_state_has_its_word` (`capped-whole`); verdict.rs `a_view_not_whole_is_the_view_cap_only_where_the_gate_finds_nothing_else` (busy, composited, off-powersave or a changed power line stays void); mod.rs `a_trial_holds_on_each_counted_stamp_but_for_those_of_runs_it_did_not_count` (a `capped-whole` rung in report.json counts its stamp).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] perf: no performance surface: the change is how the trial driver names a void view rung run's outcome; no figure, budget or measured run changes, and no measured run was taken (none answers anything here)
- [ ] decision (the lead, 2026-12-11): a view rung run void only because its window closed with the view not whole, on a host its own gate found quiet, is run again as any void; the third in a row at a rung is the view trial's `capped-whole`, where three voids would have ended the trial void. Why three, not one: it rests on one sample at the window's close, of a cause no run has shown and with no budget behind it, so one run could turn a rerun that heals into a limit that stops the ascent or overrides a settled budget limit; three in a row keeps the Stop rule (DESIGN.md, Walking the rungs, item 4) and still ends the trial as a limit. `capped-join` keeps its single run: its window waited the longest wait, 60 s of the view not filling, and a join past it breaks the 5 s join budget anyway. Apart from `capped-join`, as the join may have held; a window also short of its frames stays void, as too few frames is not the view's alone (refs tools/harness/src/trial/walk.rs#attempt, tools/harness/src/trial/logs.rs#unwhole, tools/harness/src/trial/rung.rs#void_outcome)
- [ ] backlog: the view trial caps a void rung run (`capped-join`, `capped-whole`) without knowing whether its client and server ended well, as frames_judge voids before it reads the run's status (D-V5L3RY3OGNJDL3DT) and the stamp does not keep it; until it is fixed, `capped-whole` reads a client or server that failed with the view not whole as the machine's view limit, which three in a row makes less likely, not impossible. The run's status beside its void verdict, where the driver can read it, closes it (review of task/view-unwhole, finding 1)
- [ ] process: the lead pulled this unit from B-6ABBTLP6ZIG22BS7 before any trial showed the case its Notes waited on (pull rule, AGENTS.md Drive); the lead's call, recorded so the closing commit says so

## Log
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
- 2026-12-11 `capped-whole`: the view rung's cap for a window not whole at close, through the join cap's gate (renamed `view_capped`)
- 2026-12-11 Fable review: no blockers; the outcome mapping a tested function, `stamp_counted` exhaustive, frames.sh and logs.rs tied by comments, measure.h's void list completed
- 2026-12-11 the lead's S1: `capped-whole` only on the third not-whole void in a row (`Outcome::Unwhole`, walk.rs `attempt`, `Rungs::reread`); the DESIGN.md text in Next widened (S2); `Outcome::ALL`
- 2026-12-11 at 7b313c9e, a clean tree: `env -u MORK_OUT mise run check` exit 0 (25 s of 60), `mise run test` exit 0 (85 s of 151, unmeasured on the build host), harness `cargo test` 108 passed; the commit after it changes only this file
- 2026-12-11 pi's recheck: MERGE; `Outcome::VoidUnwhole`, the lower-rung Confirm cap held by a test and filed (B-WE6BMSOP6SZZ4XLC), `void-unwhole` in the DESIGN text, the evidence test's void-unwhole rung
- 2026-12-11 at d74b4ad9, a clean tree: `env -u MORK_OUT mise run check` exit 0 (23 s of 60), `mise run test` exit 0 (83 s of 151, unmeasured on the build host), harness `cargo test` 109 passed; the commit after it changes only this file
