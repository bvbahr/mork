---
phase: finalize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - agent (drive coder)
created: 2026-12-09
success_criteria:
  - One check of the renderer that drew, in env.sh beside display_needed and window_client, reads the client's `gpu` line and refuses a run on MORK_DISPLAY drawn by a software renderer; frames.sh keeps no renderer check or list of its own (`frames_software_renderers` gone)
  - 'Every drawn run calls it in one place, budget.sh''s gate (budget_run_verdict, given the render path), before its void verdict and before its client''s failure: the frame runs, ui-screen.sh and play.sh''s shot'
  - 'stamp-test.sh: a shot and a ui-screen whose gpu line is llvmpipe on a named display are refused; the same runs on a GPU renderer pass that check (negative control); a software run asked for by MORK_SOFTWARE_RENDER=1 without a display, llvmpipe and all, stays as it is, not judged'
  - stamp-test.sh passes locally and under shellcheck as check.sh runs it; ci.yml passes on task/renderer-check
---

# task/renderer-check

## Purpose
Close the gap D-NBONQOCRU2UWE2FN leaves: only frame runs check which renderer drew, so a shot or ui-screen on a display whose GL is llvmpipe passes as a measurement.

## Scope
In: the renderer check in env.sh, its one call in budget.sh's gate, frames.sh's own check folded into it, comments that name the checks, stamp-test.sh cases.
Out: the compositor judgement and the gate's other rules (task/measure-gate's); the stamp's format.

## Context & constraints
Built on task/measure-gate's gate (budget_run_wait, budget_run_verdict, budget_run_measures), on main since a725e8a8, which the branch starts from.

### Origin
Promoted from backlog: B-LUZWIX56M2TJTF5F A shot or ui-screen on a display that draws in software passes as a measurement

### Why
D-NBONQOCRU2UWE2FN refuses a software renderer unless asked for by name, but only frames.sh's frames_gates checks what drew (`frames_software_renderers`); play.sh's shot and ui-screen.sh on a MORK_DISPLAY whose GL is llvmpipe end a full stamp and pass.

### Notes
- From overarching review 18. After task/measure-gate, on its gate.
- One check, beside display_needed and window_client in env.sh, of the client's `gpu` line on MORK_DISPLAY, which frames_gates, ui-screen.sh and play.sh's shot all call; a software run asked for by MORK_SOFTWARE_RENDER=1 stays valid and unjudged.
- stamp-test.sh: a shot and a ui-screen with a llvmpipe gpu line on a named display fail.
- Harvest: D-NBONQOCRU2UWE2FN's sentence "The check is one, env.sh's display_needed…" gains the renderer check.


## Next
Done in execute; awaits the lead's merge and harvest.

## Evidence
- Criterion 1: env.sh's `renderer_needed <who> <gpu line>` and `software_renderers` sit after display_needed, before window_client; frames.sh's `frames_software_renderers` and frames_gates' check are gone (`rg frames_software_renderers` finds nothing).
- Criterion 2: budget_run_verdict, given a non-empty render path, reads the gpu line its stamp keeps (`stamp.sh part <stamp> gpu`) and calls renderer_needed before it asks budget_run_measures or judges void; frames_judge, ui-screen.sh and play.sh each pass their render path (stamp-test.sh greps the three). A refusal is exit 2, as display_needed's.
- Criterion 3: stamp-test.sh, for shot and ui-screen: llvmpipe on :0 refused (exit 2, says "<run> drew with a software renderer on X display :0"), also measured on a loaded host (2, not void); Radeon on :0 counts (control); software asked for by name (no display, MORK_SOFTWARE_RENDER=1, llvmpipe) exits 0 and prints nothing. A frame run, llvmpipe on :0, loaded, client failed: exit 2. Mutants bite: renderer_needed always passing fails 13 checks (refusals read 0 or 3); renderer_needed judging runs without a display fails the 6 software checks.
- Criterion 4: `flock -s rob1.lock mise x -- scripts/stamp-test.sh` exit 0 (25 s); shellcheck -x --source-path=SCRIPTDIR over the changed executable scripts clean.
- CI 48272383967 on c5d7645b green: linux (check, shellcheck, stamp-test, suite) and windows
- Review fixes: doll-close drawn by llvmpipe on :0 refused (2), off any display passes (0); a softpipe shot on :0 refused. The review's suggested '! printf | grep -Eq || return 0' inverts the check (! negates the pipeline): stamp-test failed 49 checks on it, so the line is the plain 'printf | grep -Eq || return 0'. stamp-test exit 0 locally after the fix; shellcheck clean.
- CI 48275603676 on 9a7d3a47 (review fixes, origin/main merged) green: linux and windows

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: D-NBONQOCRU2UWE2FN, Consequences, its last sentence becomes: "The check is one, env.sh's display_needed, which the frame runs, ui-screen and the shot make before they stamp (task/shot-display), made again once the client has named what drew: env.sh's renderer_needed, in budget.sh's gate (budget_run_verdict, given the run's render path), refuses (exit 2) a drawn run on MORK_DISPLAY whose stamp's gpu line names a software renderer, before its void verdict and its client's failure, while a software run asked for by MORK_SOFTWARE_RENDER=1 without a display is not judged (task/renderer-check)." Its refs gain `scripts/env.sh#renderer_needed` and `scripts/budget.sh#budget_run_verdict`.
- [x] decision: D-I3IQ65MTM54VNXKW, Consequences, after "software-drawn runs (the frame runs and the shot alike, asked for by MORK_SOFTWARE_RENDER=1, env.sh's display_needed) are neither waited for nor judged" insert, before the full stop: "; a drawn run on MORK_DISPLAY whose client drew with a software renderer is refused (exit 2) at the verdict, before it is judged void (env.sh's renderer_needed, D-NBONQOCRU2UWE2FN)". Its refs gain `scripts/env.sh#renderer_needed`.
- [x] backlog: B-O3PMNQODPBSEHZOK, Notes, gains: "pitch.sh keeps no stamp, so it never reaches budget_run_verdict and env.sh's renderer_needed: on a MORK_DISPLAY whose GL is a software renderer it passes where doll-close is refused (task/renderer-check). When pitch gains display_needed, it also reaches the renderer check, through the gate rather than by a call of its own."
- [x] perf: none; the check reads one stamp line per drawn run, no measured run's numbers move.

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 Fable review's S1-S3 and nits 1, 2, 4, 5 done; origin/main merged
- 2026-12-09 harvested: D-NBON and D-I3IQ amended with refs; B-O3PM noted. perf: none, one stamp line read per drawn run
- 2026-12-09 phase execute → finalize
