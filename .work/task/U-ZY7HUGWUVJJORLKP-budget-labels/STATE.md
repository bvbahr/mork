---
phase: finalize
parent: U-X5SCOV2KF2G6VDXU
owner:
  - BR
  - claude
created: 2026-12-10
success_criteria:
  - no budget in tools/harness/trials.json carries a deferred label, and the harness neither reads nor reports one (no `deferred_by` in tools/harness)
  - a trial report names each budget with its record (D-CBCY4M2MH23FPM7A) the same way, and the harness tests that read the report pass on CI
  - slice/limits' DESIGN.md example and wording match the report's new shape
  - no code cites D-I3IQ65MTM54VNXKW; the measured-run gate's comments in scripts and tools/harness cite D-V5L3RY3OGNJDL3DT, which states it (`rg D-I3IQ65MTM54VNXKW --glob '!.work'` finds nothing)
---

# task/budget-labels

## Purpose
The owner confirmed D-CBCY4M2MH23FPM7A's GPU and memory budgets on rob1's Radeon (2026-12-10), so trial reports stop calling four of them deferred.

## Scope
In: trials.json's four labels; the field and its wording in tools/harness/src/trial (plan, report) and their tests; slice/limits' DESIGN.md lines 130-134, 209-212 and 228-231.
Out: any budget's value; other report fields; any wording of the gate's comments beyond the record's id.

## Context & constraints
On main the label is read in `tools/harness/src/trial/report.rs` (lines near 81, 235, 291-295) and declared with the plan's budgets. Validation on GitHub Actions (`ci.yml` on the branch); locally only targeted `cargo test -p` of the harness crate.

### Origin
Promoted from backlog: B-QBEDHTUZT6FDNUK2 The trials stop labelling the confirmed budgets deferred

### Why
The trials label four budgets as deferred (`deferred_by` in `tools/harness/trials.json`, carried into the report and its wording by `tools/harness/src/trial/report.rs`), from when the owner's GPU and memory call was open. The owner confirmed them on rob1's Radeon (2026-12-10, D-CBCY4M2MH23FPM7A), so a trial report that calls them deferred now says what is no longer so.

### Notes
Remove the label from the four budgets, and the field, its report entry and its wording from the harness, rather than leave a field nothing sets; slice/limits' DESIGN.md example (`"deferred_by"`) and its "qualifies it" line follow. One way: the report names the budget and its record, as for the others.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
Review by the lead, then merge and finalize.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Criterion 1: trials.json's four budgets carry only kpi, limit and ref; `Budget` has no deferral field, `Plan::budget` knows only kpi, limit_us, limit_bytes, ref and systems (so a stray label is refused as an unknown field), and the report writes none. `rg deferred tools/harness` finds nothing.
- Criterion 2: report.json's budgets are `{kpi, ref, limit_*[, systems]}` and a broken budget `{kpi, said}`; report.md's "Budgets judged" says each as `<kpi> at most <limit> (<record>)`, and a limit's qualifiers are the composited GPU bound, the queue's pressure and the trial cap (`tools/harness/src/trial/report.rs#budget_said`, `#qualified`). The tests read it: `the_report_names_each_limit_what_bound_it_and_both_spreads_and_renders_a_row_a_run` holds both budgets' lines and the broken budget's entry whole. Locally (targeted, 2026-12-10): `cargo test -p mork-harness trial::` 28 passed, `--test trial` 1 passed, `cargo fmt --check` clean.
- Criterion 3: slice/limits' DESIGN.md example drops the label from its budget and broken-budget entries, and its report.md wording says each budget is judged with its limit and its record.
- Criterion 4: the gate's comments in scripts/{world,bench,play,budget,ui-screen,frames}.sh and tools/harness/src/verdict.rs#run_verdict cite D-V5L3RY3OGNJDL3DT, the id alone changed. pi's review (2026-12-10, deb15) found D-RU5OXNOXJ2EKDEIZ, cited first, states only the machines, not the gate; the lead restored the gate's contract from D-I3IQ65MTM54VNXKW's consequences as D-V5L3RY3OGNJDL3DT, stating on purpose that the governor and compositor rules hold only under the exclusive lock (as since a6870c67) and that no power profile is judged. `rg D-I3IQ65MTM54VNXKW --glob '!.work'` finds nothing; the live records citing it were repointed (dated evidence and past reviews keep theirs). CI on the merge with main: run 48477458438 green.
- CI: ci.yml run 48470293982 on 86191531, linux (check, test, pinned assets, scenarios) and windows both green (2026-12-10); ci.yml run 48471770749 on f1e636e5 (main merged, criterion 4), linux and windows both green (2026-12-10).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] perf: none; the unit changes how a trial report labels its budgets, not what is measured or judged, and no budget's value.

## Log
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
- 2026-12-10 removed the deferral label from trials.json, the harness's plan and report and their tests, and slice/limits' DESIGN.md
- 2026-12-10 CI run 48470293982 green on linux and windows
- 2026-12-10 merged main (10c1c796, D-RU5OXNOXJ2EKDEIZ states the gate); criterion 4 added from the Harvest note; the gate's comments repointed from D-I3IQ65MTM54VNXKW to D-RU5OXNOXJ2EKDEIZ
- 2026-12-10 CI run 48471770749 green on linux and windows
- 2026-12-10 2026-12-10 lead (deb15): pi's review ran (one Must, one Should); D-V5L3RY3OGNJDL3DT restores the gate's contract and the comments cite it; live records citing the deleted decisions repointed
- 2026-12-10 phase execute → finalize
