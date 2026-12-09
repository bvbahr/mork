---
phase: finalize
parent: U-X5SCOV2KF2G6VDXU
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - play.sh given a shot path with no MORK_DISPLAY exits 2 before it stamps or starts a server, with the frame runs' wording, unless MORK_SOFTWARE_RENDER=1 asks for a software run; the frame runs, ui-screen and play.sh refuse through one helper in env.sh
  - shot is in bundle-run.sh's drawn list, so budget_run_measures answers "does not measure" for a shot with no MORK_DISPLAY and MORK_SOFTWARE_RENDER=1, and "measures" for a shot on a display; stamp-test.sh holds both
  - A software shot still writes a complete stamp naming its render path, as a software frame run does, so deploy's verify-folder over --measurements holds for it unchanged
  - No caller of play.sh or of the shot run (mise tasks, CI, scripts) runs a shot with no display without asking for software
  - CI (linux, windows) is green on the branch
---

# task/shot-display

## Purpose
A shot drawn with no display is drawn in software, yet counted as a measurement. D-NBONQOCRU2UWE2FN settles it: a drawing measurement runs on a real display unless a software run is asked for by name, so the shot joins the frame runs' rule.

## Scope
In: scripts/play.sh's refusal, bundle-run.sh's drawn list, one display check in env.sh shared by frames.sh, ui-screen.sh and play.sh, the stamp-test cases, comments that name where software is asked for.
Out: frames.sh's asset refusal lines (task/unpack-once changes them); play without a shot, which measures nothing.

## Context & constraints
budget_run_measures (scripts/budget.sh) already answers "does not measure" for a drawn measurement under MORK_SOFTWARE_RENDER=1 with no MORK_DISPLAY; it only needs shot in the drawn list. play.sh's shot calls window_client, which falls back to Xvfb without MORK_DISPLAY, and stamps the run with the render path either way.

### Origin
Promoted from backlog: B-U3GCQ3S5BU3KTJ2W A shot with no display is drawn in software yet counts as a measurement

### Why
shot without MORK_DISPLAY draws under a virtual X server (play.sh), a software rasteriser, yet counts as a measurement: budget_run_measures (scripts/budget.sh) says yes, it waits for quiet, and deploy verifies its stamp. It is not in bundle-run.sh's drawn list, as it does not read MORK_SOFTWARE_RENDER.

### Notes
- From task/evidence-runs. Decide whether a shot with no display is refused or is not a measurement.
- Settled by D-NBONQOCRU2UWE2FN (a drawing measurement runs on a real display unless a software run is asked for by name; its Context names this defect), so not the owner's: shot joins bundle-run.sh's drawn list, and play.sh refuses a shot with no MORK_DISPLAY unless MORK_SOFTWARE_RENDER=1, as frames.sh does; a software shot then measures nothing (budget_run_measures). Fable-checked.


## Next
CI on the branch; then the lead's review

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Refusal through one helper: env.sh#display_needed (exit 2, "<who> draws on a real display: set MORK_DISPLAY, or MORK_SOFTWARE_RENDER=1 for a software run"), called by frames.sh#frames_run, ui-screen.sh and play.sh before it stamps or makes its run folder (bdd46ddc). stamp-test.sh: display_needed refuses with the wording and passes with a display or software asked; `play.sh <shot>` with neither exits 2 and leaves no run folder behind.
- shot is in bundle-run.sh's drawn list; stamp-test.sh `measures yes shot :0 ""`, `measures no shot "" 1`. Local stamp-test (under rob1.lock shared) green; with the drawn entry or play.sh's refusal reverted it fails on exactly those cases ("shot (display '', software '1') measures: exit 0, not 1", "a shot with no display was not refused before it began").
- Stamp unchanged for a software shot: play.sh still begins and ends its stamp with `draws` and window_client's render_path ("window under Xvfb; …"), as frames_run does for a software frame run, so deploy.sh's verify-folder over `--measurements` (shot still listed) checks it the same way. budget_run_measures needed no change.
- Callers: mise-tasks/shot (play.sh with a path) now needs MORK_DISPLAY or MORK_SOFTWARE_RENDER=1; mise-tasks/run (no path) is play, untouched; bundle-run.sh's shot runs under deploy, whose reference env gives MORK_DISPLAY=:0; CI's Scenarios step runs doll-close, crowd and pitch with MORK_SOFTWARE_RENDER=1 and no shot; test.sh and the window-* scripts call window_client directly with MORK_DISPLAY="" and are not measurements. shellcheck as check.sh runs it: clean.
- CI 48252034201 on bdd46ddc: linux and windows green.
- After the review: origin/main merged (b6a6a0e9; ui-screen.sh resolved to display_needed, then unpack-once's assets_needed), the refusal reworded to "draws on a real display" with stamp-test's greps (277fcb25); local stamp-test green; CI 48254196524 on the merged tip 277fcb25: linux and windows green.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: D-I3IQ65MTM54VNXKW Consequences, line 37: replace "while evidence runs (doll-close, pitch) and software frame runs are neither waited for nor judged; bench and shot wait for a quiet target" with "while evidence runs (doll-close, pitch) and software-drawn runs (the frame runs and the shot alike, asked for by MORK_SOFTWARE_RENDER=1, env.sh's display_needed) are neither waited for nor judged; bench and a shot on a display wait for a quiet target"; add scripts/env.sh#display_needed to its refs
- [x] decision: D-NBONQOCRU2UWE2FN: append to Consequences "The check is one, env.sh's display_needed, which the frame runs, ui-screen and the shot make before they stamp (task/shot-display)."; add the refs scripts/env.sh#display_needed and scripts/play.sh
- [x] backlog: B-AHDLGENGYCIIONZC Notes: "bench and shot" means a shot on a display; a software shot measures nothing since task/shot-display (budget_run_measures), so it is neither waited for nor judged
- [x] backlog: B-G6JAVPO2P37ETLD6 Notes: play.sh has no verdict, so budget_stamp_end there needs the gate B-4CGACVPFSUQR2DTH adds for the non-frame runs (a shot on a display must still fail or be void on a refused stamp outside deploy); do the play.sh part with that gate.
- [x] perf: no runtime surface; a shot with no display is refused before it stamps or starts a server, and a software shot (MORK_SOFTWARE_RENDER=1) no longer waits for a quiet target under deploy. No caller runs a shot today without a display: the reference machine's deploy env gives MORK_DISPLAY=:0 (D-I3IQ65MTM54VNXKW), CI runs no shot, and `mise run shot` on a host without one now needs MORK_SOFTWARE_RENDER=1

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 display_needed in env.sh: frames.sh, ui-screen.sh and play.sh's shot refuse through it; shot in bundle-run.sh's drawn list; stamp-test cases (local run green; reverting the drawn entry or play.sh's refusal fails them)
- 2026-12-09 harvested: D-I3IQ line 37 and ref, D-NBON Consequences and refs, B-AHDL note; the B-G6JA note is carried by task/measure-gate, which does B-G6JA's play.sh part and retires the item. perf: no runtime surface; a software shot no longer waits for a quiet target under deploy
- 2026-12-09 phase execute → finalize
