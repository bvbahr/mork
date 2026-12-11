---
phase: finalize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - A bundled drawn run with no display exits 2 before it waits for a quiet target or starts anything
  - pitch.sh, walkers.sh, action.sh and first-person.sh call display_needed before they make a run folder or start a server
  - scripts/measure-test.sh holds both cases
  - Check and the suite pass
---

# task/no-display-refused

## Purpose
A run that draws with no display is refused (exit 2) before it waits or starts anything, bundled or not, rather
than ending void after a wait for a quiet machine, or drawing in software unasked.

## Scope
In: bundle-run.sh refusing every run that draws before budget_run_tell and budget_run_wait, through budget.sh,
and scenarios.sh and trial.sh before their first part or rung; bundle-run.sh's `drawn` holding every run that
draws; display_needed in pitch.sh, walkers.sh, action.sh and first-person.sh; deploy.sh saying a run was refused
rather than that its logs came back short; env.sh's display_needed comment and D-NBONQOCRU2UWE2FN's
Consequences; measure-test.sh's cases.
Out: giving the unstamped evidence runs the harness's renderer check (the lead's ruling: a Harvest backlog line).

## Context & constraints
The notes' line references were checked against the code: bundle-run.sh already sources env.sh before budget.sh,
so display_needed was reachable there; what it lacked was the gate's own call. budget.sh, always sourced after
env.sh, gains budget_run_display, which asks bundle-run.sh's `drawn` list and calls display_needed. `drawn` now
holds the evidence runs that draw too; budget_run_measures asks `measurements` first, so evidence stays
unmeasured.

### Origin
Promoted from backlog: B-O3PMNQODPBSEHZOK A drawn run with no display is refused before it waits or starts anything, bundled or not

### Why
display_needed is the one check every drawn run makes first (env.sh, D-NBONQOCRU2UWE2FN), but bundle-run.sh waits for a quiet target before the run's script makes it, so a run with no display can end void, to be run again, where it should be refused (exit 2); and pitch.sh never makes it, so pitch draws in software unasked where doll-close and doll-grounded are refused.

### Notes
- From overarching review 18. After task/measure-gate (same lines of bundle-run.sh).
- pitch.sh calls `display_needed pitch` before it starts its server.
- bundle-run.sh refuses before budget_run_tell and budget_run_wait. It needs every run that draws, evidence included: `drawn` can hold them all, since budget_run_measures asks `measurements` first. It sources budget.sh only, so display_needed must be reachable there.
- scripts/measure-test.sh: a bundled frame and shot with a lock and no display exit 2 without waiting; pitch with neither option exits 2 and starts no server.
- env.sh's display_needed comment says "the evidence a frame run draws"; pitch is not a frame run, so reword it.
- pitch.sh keeps no stamp, so it never reaches budget_run_verdict and the harness's renderer check (tools/harness/src/verdict.rs#run_verdict): on a MORK_DISPLAY whose GL is a software renderer it passes where doll-close is refused (task/renderer-check). When pitch gains display_needed, it also reaches the renderer check, through the gate rather than by a call of its own.
- scripts/walkers.sh has the same gap (task/locomotion, U-HHY4JEQIQJ7DFSUV).


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
The lead takes the review's fixes in, then finalizes.

## Evidence
- Bundled refusal: scripts/bundle-run.sh calls budget.sh's budget_run_display before budget_run_tell and
  budget_run_wait. measure-test.sh runs a stand-in bundle whose harness records each call, given
  MORK_MEASURE_LOCK and no display: frame, shot and pitch each exit 2 saying they draw on a real display, with the
  harness never called and no logs folder made. Negative control, run by hand on the build host: the same bundle
  without the call ran run-tell and run-wait for frame and shot (both counted as measuring) and run-tell for pitch.
- Unbundled refusal: pitch.sh, walkers.sh, action.sh and first-person.sh call display_needed before they make
  their run folder or start a server. measure-test.sh runs each with neither option: exit 2, the refusal's line,
  and no MORK_OUT folder made; so do `scenarios.sh all` and `trial.sh view`, before the world part's wait and
  the first rung (budget_run_display in each).
- Deploy: a run refused before it began (exit 2, no out/run on the target) is said to be refused and nothing is
  fetched. measure-test.sh deploys a shot with no display to the stand-in target: exit 2, the refusal and
  deploy's line said, no "did not come back whole", console.log and status kept.
- The renderer check: the first wording of criterion 2 said these scripts would "reach the renderer check";
  display_needed does not give them that, as the harness's run_verdict reads the gpu line from a stamp and these
  scripts keep none. The lead reworded the criterion; the stamp and verdict are a Harvest backlog line.
- Not added: the review's optional check that every run whose script draws is in `--drawn`; the run-to-script
  map lives in bundle-run.sh's case, so a check of it would parse that case or copy it.
- Build host, on the final tree: `dp check` ok; `env -u MORK_OUT mise run check` passed (29 s of 60); `mise run
  test` passed (103 s of 151, unjudged; the measurement glue step 5 s).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] backlog (B-HYBVQ3IN6YLZISO6): stamp the evidence runs that draw (pitch, walkers, action, first-person) and give them the gate's verdict, so they reach the renderer check (verdict.rs#run_verdict): on a MORK_DISPLAY with a software GL they pass where doll-grounded is refused; for instance pitch and walkers through frames_run with frames_seats
- [x] perf (in the closing commit): no performance surface. The refusal runs before anything is started; budget_run_display adds one `bundle-run.sh --drawn` listing (milliseconds) to each bundled run, scenarios run and trial, and deploy one ssh call after a run that exits 2. No work left undone and no gaps.
- [x] process (in the closing commit; dev-drive already asks that a backlog item's code be checked before promotion): B-O3PMNQODPBSEHZOK's note that bundle-run.sh "sources budget.sh only" was stale (it sources env.sh first), and its claim that display_needed brings the renderer check does not hold; a backlog note's mechanism, and not only its line numbers, needs checking against the code

## Log
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
- 2026-12-11 a run that draws with no display is refused before it waits, bundled or not; check and suite pass
- 2026-12-11 review (no Must): scenarios.sh and trial.sh refuse first, deploy says a run was refused, criterion 2 reworded by the lead
- 2026-12-11 merged to main (branch CI 48834742889; check and the suite at the merge, 104 s of 151)
- 2026-12-11 phase execute → finalize
