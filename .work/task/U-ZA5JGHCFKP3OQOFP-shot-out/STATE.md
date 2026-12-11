---
phase: finalize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - mise run shot with no path saves to $MORK_OUT/shots/visit.png; a path given stays as given
  - mise run check and mise run test pass
---

# task/shot-out

## Purpose
A default shot lands in the checkout's own folder, beside its stamp, so two checkouts on one host never replace each other's picture.

## Scope
In: mise-tasks/shot's default path, and anything that names it.
Out: play.sh's shot handling and bundle-run.sh, which already write under MORK_OUT.

## Context & constraints
play.sh makes the shot's folder before the client draws (`mkdir -p "$(dirname "$shot")"`), so the new default needs no folder of its own. No doc, AGENTS.md, test or record names the old default; measure-test.sh's `shots/visit.png` is bundle-run.sh's, already under MORK_OUT.

### Origin
Promoted from backlog: B-WDALCXVYC2XSZPD5 mise run shot saves its default shot in the checkout's own folder

### Why
mise-tasks/shot defaults to $MORK_BUILD/shots/visit.png, which every checkout on the host shares, while its stamp and bundle-run.sh's shot are under MORK_OUT: two worktrees' shots replace each other and a stamp can sit beside another checkout's picture.

### Notes
- From overarching review 18. Default to `$MORK_OUT/shots/visit.png`; a path given stays as given.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
Close the unit once its branch is integrated.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Criterion 1 (default under MORK_OUT, a given path as given), commit b2cb266f, both runs on gpc21 with `MORK_SOFTWARE_RENDER=1`:
  - `mise run shot` printed `shot saved to /scratch/agent1/mork/93687fd79cdf/shots/visit.png`, the worktree's own MORK_OUT; nothing was written to the host-wide `/scratch/agent1/mork/shots/`.
  - `mise run shot <scratchpad>/U-ZA5JGHCFKP3OQOFP-given/visit.png`, into a folder that did not exist, printed `shot saved to` that same path; play.sh made the folder.
- Criterion 2 (check and test pass), at b2cb266f on gpc21, the loaded build host, so time was not judged:
  - `env -u MORK_OUT mise run check` exited 0 (36 s of its 60 s budget).
  - `mise run test` exited 0, the whole suite (unit-test 80 checks, ui-test 572 checks, 0 failed; 88 s of its 151 s budget). Neither known flake (B-EMEVXT7YPIUHKKVM, B-DK4TGFGXNF4FHYD2) came up.
- No doc, AGENTS.md, test or record names the old default (rg for `shots/` and `run shot`), so nothing else needed to change.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] perf: none; the change is the default path of one task's output file, run by no code in the game or the suite

## Log
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
- 2026-12-11 phase execute → finalize
- 2026-12-11 drive: merged after pi review (its one Must, the perf line, fixed); check and test passed on the merge (81 s, unmeasured)
