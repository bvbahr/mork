---
phase: execute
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
Run `env -u MORK_OUT mise run check` and `mise run test`, then finalize.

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
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
