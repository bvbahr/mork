---
phase: execute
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
Built on task/measure-gate's gate (budget_run_wait, budget_run_verdict, budget_run_measures), merged into local main (a725e8a8) and not yet on origin/main, so the branch starts there.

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
Write renderer_needed in env.sh, call it from budget_run_verdict, drop frames_gates' check, add stamp-test cases

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
